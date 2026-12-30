use super::*;
use iced::widget::column;
use packs::{PACKS, Status};

pub(super) struct Selection {
    index: usize,
    pub(super) ids: BTreeSet<String>,
}

impl Rustyard {
    pub(super) fn toggle_pack(&mut self, index: usize) {
        self.pack = PACKS
            .get(index)
            .filter(|_| self.pack.as_ref().is_none_or(|s| s.index != index))
            .map(|pack| Selection {
                index,
                ids: pack
                    .tools(&self.index)
                    .filter(|app| self.pack_status(app) == Status::Available)
                    .map(|app| app.id().to_owned())
                    .collect(),
            });
    }

    pub(super) fn picked_tools(&self) -> Vec<String> {
        let Some(selection) = &self.pack else { return Vec::new() };
        PACKS[selection.index]
            .tools(&self.index)
            .filter(|app| selection.ids.contains(app.id()) && self.pack_status(app) == Status::Available)
            .map(|app| app.id().to_owned())
            .collect()
    }

    pub(super) fn developer_packs(&self) -> Option<Element<'_, Message>> {
        let t = self.t();
        let mut tabs = row![].spacing(8);
        let mut body = None;
        let mut visible = false;
        for (index, pack) in PACKS.iter().enumerate() {
            if pack.tools(&self.index).next().is_none() {
                continue;
            }
            visible = true;
            let selected = self.pack.as_ref().filter(|s| s.index == index);
            tabs = tabs.push(apps::filter_button(
                t,
                pack.title(t),
                selected.is_some(),
                Message::ShowPack(index),
            ));
            if let Some(selected) = selected {
                let mut tools = column![].spacing(12);
                for app in pack.tools(&self.index) {
                    let id = app.id();
                    let name = &app.manifest.name;
                    let pick: Element<'_, Message> = match self.pack_status(app) {
                        Status::Available => checkbox(selected.ids.contains(id))
                            .label(name.as_str())
                            .font(t.semibold_font())
                            .text_size(15)
                            .on_toggle(move |on| Message::PickTool(id.to_owned(), on))
                            .into(),
                        status => row![
                            t.text(name.as_str()).font(t.semibold_font()).size(15),
                            match status {
                                Status::Installed => badge(t, t.common_installed(), Tone::Patina),
                                _ => muted(
                                    t,
                                    self.busy_label(id).unwrap_or_else(|| t.pack_unavailable().to_owned())
                                )
                                .size(13)
                                .into(),
                            }
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center)
                        .into(),
                    };
                    let description = match app.manifest.alternatives_to.first() {
                        Some(alt) => t.apps_for_old(self.index.incumbent_name(alt.name())),
                        None => app.description().to_string(),
                    };
                    tools = tools.push(
                        row![
                            self.framed(id, name, 34.0),
                            column![
                                pick,
                                muted(t, description).size(12.5).wrapping(text::Wrapping::WordOrGlyph)
                            ]
                            .spacing(2)
                            .width(FILL),
                            small(t, t.common_details(), style::quiet).on_press(Message::Open(id.to_owned())),
                        ]
                        .spacing(12)
                        .align_y(Alignment::Center),
                    );
                }
                let count = self.picked_tools().len();
                body = Some(panel(
                    column![
                        muted(t, t.pack_intro()).size(13.5),
                        tools,
                        soft_line(),
                        row![
                            small(t, t.pack_review(count), style::primary)
                                .on_press_maybe((count > 0).then_some(Message::ReviewPack)),
                            small(t, t.common_close(), style::quiet).on_press(Message::ShowPack(index)),
                        ]
                        .spacing(12)
                        .align_y(Alignment::Center),
                    ]
                    .spacing(14),
                ));
            }
        }
        visible.then(|| {
            column![group_title(t, t.pack_title()), tabs.wrap().vertical_spacing(8), body,]
                .spacing(12)
                .into()
        })
    }
}
