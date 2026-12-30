use super::*;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Size {
    pub bytes: u64,
    pub partial: bool,
}

impl Size {
    pub fn known_bytes(&self) -> Option<u64> {
        (!self.partial || self.bytes > 0).then_some(self.bytes)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Sizes {
    pub total: Size,
    pub by_app: HashMap<String, Size>,
}

type FileId = (u64, u128);

fn identity(_path: &Path, _metadata: &fs::Metadata) -> Option<FileId> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Some((_metadata.dev(), _metadata.ino().into()))
    }
    #[cfg(windows)]
    {
        crate::pathenv::file_id(_path).map(|(volume, id)| (volume, u128::from_le_bytes(id)))
    }
    #[cfg(not(any(unix, windows)))]
    {
        None
    }
}

fn link(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

fn safe_parent(root: &Path, path: &Path) -> bool {
    let Ok(relative) = path.strip_prefix(root) else {
        return false;
    };
    let mut parent = root.to_path_buf();
    for part in relative.components() {
        if !fs::symlink_metadata(&parent).is_ok_and(|m| m.is_dir() && !link(&m)) {
            return false;
        }
        parent.push(part);
    }
    true
}

enum Entry {
    App,
    Member,
    Shortcut,
    Command,
}

fn entry(paths: &Paths, receipt: &Receipt, path: &Path) -> Option<Entry> {
    if !paths.is_managed(path) || !crate::manifest::is_valid_id(&receipt.id) {
        return None;
    }
    let (root, kind) = if path.starts_with(paths.apps.join(&receipt.id)) {
        (&paths.apps, Entry::App)
    } else if path.parent() == Some(&paths.mac_apps)
        && path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("app"))
        && receipt.launch.as_deref() == Some(path)
    {
        (&paths.mac_apps, Entry::App)
    } else if path.parent() == Some(&paths.bin) && receipt.executables.iter().any(|exe| exe == path) {
        (&paths.bin, Entry::Command)
    } else if path == paths.desktop_entries.join(format!("rustyard-{}.desktop", receipt.id))
        || path == start_menu::entry(paths, &receipt.name)
    {
        (&paths.desktop_entries, Entry::Shortcut)
    } else {
        return None;
    };
    safe_parent(root, path).then_some(kind)
}

fn recorded_copy(receipt: &Receipt, path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    receipt
        .copies
        .get(name)
        .is_some_and(|expected| net::sha256_file(path).is_ok_and(|actual| actual == *expected))
}

pub fn measure(paths: &Paths, installed: &[Receipt]) -> Sizes {
    let mut sizes = Sizes::default();
    let mut all = HashSet::new();
    for r in installed.iter().filter(|r| matches!(r.method, Method::Managed { .. })) {
        let mut size = Size {
            partial: r.files.is_empty(),
            ..Size::default()
        };
        let mut seen = HashSet::new();
        let mut pending = Vec::new();
        for path in r.executables.iter().chain(&r.files) {
            match entry(paths, r, path) {
                Some(kind) => pending.push((path.clone(), kind)),
                None => size.partial = true,
            }
        }
        while let Some((path, kind)) = pending.pop() {
            let Ok(metadata) = fs::symlink_metadata(&path) else {
                size.partial = true;
                continue;
            };
            if link(&metadata) {
                size.partial |= matches!(kind, Entry::App | Entry::Shortcut);
                continue;
            }
            if metadata.is_dir() && matches!(kind, Entry::App | Entry::Member) {
                let Ok(entries) = fs::read_dir(path) else {
                    size.partial = true;
                    continue;
                };
                for entry in entries {
                    match entry {
                        Ok(e) => pending.push((e.path(), Entry::Member)),
                        Err(_) => size.partial = true,
                    }
                }
                continue;
            }
            if !metadata.is_file() {
                size.partial = true;
                continue;
            }
            let Some(id) = identity(&path, &metadata) else {
                size.partial = true;
                continue;
            };
            if seen.contains(&id) {
                continue;
            }
            if matches!(kind, Entry::Command) && !recorded_copy(r, &path) {
                size.partial = true;
                continue;
            }
            seen.insert(id);
            size.bytes = size.bytes.saturating_add(metadata.len());
            if all.insert(id) {
                sizes.total.bytes = sizes.total.bytes.saturating_add(metadata.len());
            }
        }
        sizes.total.partial |= size.partial;
        sizes.by_app.insert(r.id.clone(), size);
    }
    sizes
}
