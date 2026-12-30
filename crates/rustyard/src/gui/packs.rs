use super::*;
use rustyard_core::compat::Outcome;
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Topic {
    Terminal,
    Git,
    Python,
    Web,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Pack {
    topic: Topic,
    apps: Vec<String>,
}

pub(super) static PACKS: LazyLock<Vec<Pack>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../assets/developer-packs.json")).expect("valid developer packs")
});

impl Pack {
    pub(super) fn title(&self, t: I18n) -> &'static str {
        match self.topic {
            Topic::Terminal => t.category_terminal(),
            Topic::Git => t.pack_git(),
            Topic::Python => t.pack_python(),
            Topic::Web => t.pack_web(),
        }
    }

    pub(super) fn tools<'a>(&'a self, index: &'a Index) -> impl Iterator<Item = &'a App> {
        self.apps
            .iter()
            .filter_map(|id| index.app(id))
            .filter(|app| app.manifest.kind == Kind::Application && !app.partial_rust())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Status {
    Installed,
    Available,
    Unavailable,
}

impl Rustyard {
    pub(super) fn pack_status(&self, app: &App) -> Status {
        let id = app.id();
        if self.receipt(id).is_some() || self.unmanaged(id).is_some() {
            return Status::Installed;
        }
        let plan = self.plans.get(id);
        if matches!(plan, Some(Ok(p)) if p.adopts()) {
            return Status::Installed;
        }
        let version = app.meta.latest_version.as_deref();
        if !self.available_here(app)
            || self.busy.contains_key(id)
            || matches!(plan, Some(Err(_)))
            || self.index.block(id, version, None).is_some()
            || app
                .tested_on(self.host.platform)
                .is_some_and(|r| r.outcome == Outcome::Fails)
        {
            return Status::Unavailable;
        }
        Status::Available
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn developer_packs_have_distinct_tools_in_the_bundled_registry() {
        let index = Index::parse(registry::bundled().as_bytes()).unwrap();
        let mut titles = BTreeSet::new();
        assert!(!PACKS.is_empty());
        for pack in PACKS.iter() {
            assert!(titles.insert(pack.title(I18n::en())));
            let ids: BTreeSet<_> = pack.tools(&index).map(App::id).collect();
            assert!(ids.len() > 1);
            assert_eq!(ids.len(), pack.apps.len(), "{:?}", pack.apps);
        }
    }
}
