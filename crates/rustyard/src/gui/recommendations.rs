use super::*;
use iced::widget::column;
use packs::{PACKS, Pack, Status};
use std::cmp::Reverse;

const LIMIT: usize = 3;

pub(super) struct Suggestion<'a> {
    pub(super) app: &'a App,
    pack: &'static Pack,
    installed: Vec<&'a str>,
}

impl Rustyard {
    pub(super) fn missing_tools(&self) -> Vec<Suggestion<'_>> {
        if self.suggestions_hidden {
            return Vec::new();
        }
        let mut suggestions = Vec::new();
        for pack in PACKS.iter() {
            let mut installed = Vec::new();
            let mut missing = Vec::new();
            for app in pack.tools(&self.index) {
                match self.pack_status(app) {
                    Status::Installed => installed.push(app.manifest.name.as_str()),
                    Status::Available => missing.push(app),
                    Status::Unavailable => {}
                }
            }
            if !installed.is_empty() {
                suggestions.extend(missing.into_iter().map(|app| Suggestion {
                    app,
                    pack,
                    installed: installed.clone(),
                }));
            }
        }
        suggestions.sort_by_key(|s| Reverse(s.installed.len()));
        let mut seen = BTreeSet::new();
        suggestions.retain(|s| seen.insert(s.app.id()));
        suggestions.truncate(LIMIT);
        suggestions
    }

    pub(super) fn pack_suggestions(&self) -> Option<Element<'_, Message>> {
        let tools = self.missing_tools();
        if tools.is_empty() {
            return None;
        }
        let t = self.t();
        let rows = tools
            .into_iter()
            .map(|s| {
                let name = &s.app.manifest.name;
                let id = s.app.id();
                row![
                    self.framed(id, name, 38.0),
                    column![
                        t.text(name.as_str()).font(t.semibold_font()).size(15),
                        muted(t, t.recommend_reason(s.pack.title(t), t.and_list(s.installed)))
                            .size(13.5)
                            .wrapping(text::Wrapping::WordOrGlyph),
                    ]
                    .spacing(2)
                    .width(FILL),
                    small(t, t.apps_see_details(), style::secondary).on_press(Message::Open(id.to_owned())),
                ]
                .spacing(12)
                .align_y(Alignment::Center)
                .into()
            })
            .collect();
        let head = row![
            group_title(t, t.recommend_title()).width(FILL),
            small(t, t.common_not_now(), style::quiet).on_press(Message::HideSuggestions),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        Some(column![head, list(rows, [12, 14])].spacing(12).into())
    }
}
