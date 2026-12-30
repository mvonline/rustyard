use super::*;
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, renderer, widget::Tree};
use iced::widget::column;
use iced::{Event, Rectangle, Size};

pub(super) const FIND: [&str; 2] = ["f", "k"];
pub(super) const BACK: &str = "[";
pub(super) const SLASH: &str = "/";

pub(super) fn keycap(t: I18n, key: impl text::IntoFragment<'static>) -> Element<'static, Message> {
    container(t.text(key).size(13).font(t.medium_font()))
        .padding([3, 8])
        .style(style::key)
        .into()
}

impl Rustyard {
    pub(super) fn shortcuts(&self) -> Element<'static, Message> {
        let t = self.t();
        let command = |key: &str| {
            let key = key.to_ascii_uppercase();
            if cfg!(target_os = "macos") {
                format!("⌘{key}")
            } else {
                t.shortcuts_command(key)
            }
        };
        let shortcut_row = |action: String, keys: Vec<String>| {
            let keys = iced::widget::Row::with_children(keys.into_iter().map(|key| keycap(t, key))).spacing(6);
            row![t.text(action).size(14).width(FILL), keys]
                .spacing(12)
                .align_y(Alignment::Center)
                .into()
        };
        let mut rows = vec![shortcut_row(
            t.shortcuts_search().into(),
            vec![SLASH.into(), command(FIND[0]), command(FIND[1])],
        )];
        let escape = t.shortcuts_escape();
        if self.detail.is_some() {
            let back = if cfg!(target_os = "macos") {
                "⌥←"
            } else {
                t.shortcuts_alt_left()
            };
            rows.push(shortcut_row(
                self.back_label(),
                vec![back.into(), command(BACK), escape.into()],
            ));
        } else if self.features_open {
            rows.push(shortcut_row(t.shortcuts_close_filters().into(), vec![escape.into()]));
        }
        rows.push(shortcut_row(
            t.shortcuts_dismiss().into(),
            vec![escape.into(), t.shortcuts_help_key().into()],
        ));
        column![
            t.text(t.shortcuts_title()).size(20).font(t.semibold_font()),
            group(rows),
            row![
                muted(t, t.shortcuts_input(escape)).size(13).width(FILL),
                small(t, t.common_close(), style::secondary).on_press(Message::Cancel)
            ]
            .spacing(16)
            .align_y(Alignment::Center)
        ]
        .spacing(16)
        .into()
    }
}

pub(super) struct BlockInput;

impl Widget<Message, Theme, iced::Renderer> for BlockInput {
    fn size(&self) -> Size<Length> {
        Size::new(FILL, FILL)
    }

    fn layout(&mut self, _: &mut Tree, _: &iced::Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn draw(
        &self,
        _: &Tree,
        _: &mut iced::Renderer,
        _: &Theme,
        _: &renderer::Style,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
    }

    fn update(
        &mut self,
        _: &mut Tree,
        event: &Event,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &iced::Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _: &Rectangle,
    ) {
        match event {
            Event::Keyboard(key @ iced::keyboard::Event::KeyPressed { .. }) => {
                if let Some(message @ (Message::Escape | Message::ToggleShortcuts)) = shortcut(key.clone()) {
                    shell.publish(message);
                }
            }
            Event::InputMethod(_) | Event::Mouse(mouse::Event::WheelScrolled { .. }) | Event::Touch(_) => {}
            _ => return,
        }
        shell.capture_event();
    }
}
