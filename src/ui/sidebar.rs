//! Left sidebar (collapsible): primary navigation, playlists, and the
//! collapse toggle. Collapsed mode shows only glyphs.

use crate::app::{Aether, Message, ViewKind};
use crate::ui::theme::*;
use iced::widget::{button, column, container, row, scrollable, text, vertical_rule};
use iced::{Alignment, Element, Fill, Length};

pub fn view<'a>(app: &Aether) -> Element<'a, Message> {
    let palette = app.palette();
    let collapsed = app.sidebar_collapsed;
    let width: f32 = if collapsed { 68.0 } else { 232.0 };

    let logo: Element<Message> = if collapsed {
        container(text("Æ").size(20).style(move |_t: &iced::Theme| crate::ui::theme::txt(palette.accent)))
            .center_x(Length::Fixed(width))
            .into()
    } else {
        row![
            container(text("Æ").size(18).style(move |_t: &iced::Theme| crate::ui::theme::txt(palette.accent))).width(28),
            text("AETHER").size(15).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)),
        ]
        .align_y(Alignment::Center)
        .padding([2, 6])
        .into()
    };

    let nav_item = |label: &'static str, glyph: &'static str, target: ViewKind| -> Element<'a, Message> {
        let active = app.view == target;
        let variant = if active { BtnVariant::NavActive } else { BtnVariant::Nav };
        let content: Element<Message> = if collapsed {
            text(glyph).size(16).style(move |_t: &iced::Theme| crate::ui::theme::txt(if active { TEXT } else { TEXT_DIM })).into()
        } else {
            row![
                text(glyph).size(14).style(move |_t: &iced::Theme| crate::ui::theme::txt(if active { palette.accent } else { TEXT_DIM })).width(26),
                text(label).size(14).style(move |_t: &iced::Theme| crate::ui::theme::txt(if active { TEXT } else { TEXT_DIM })),
            ]
            .spacing(4)
            .align_y(Alignment::Center)
            .into()
        };
        button(content)
            .width(Fill)
            .padding([9, 10])
            .style(button_style(palette, variant))
            .on_press(Message::Navigate(target))
            .into()
    };

    let mut col = column![
        logo,
        vertical_rule(1),
        nav_item("Home", "⌂", ViewKind::Home),
        nav_item("Search", "⌕", ViewKind::Search),
        nav_item("Liked Songs", "♥", ViewKind::Liked),
        nav_item("Local Library", "▤", ViewKind::Library),
    ]
    .spacing(4)
    .padding([14, 10]);

    if !collapsed {
        let mut pl_col = column![text("PLAYLISTS").size(10).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_FAINT))].spacing(2);
        for pl in &app.playlists {
            let active = app.view == ViewKind::Playlist(pl.id.clone());
            let variant = if active { BtnVariant::NavActive } else { BtnVariant::Nav };
            pl_col = pl_col.push(
                button(
                    text(pl.name.clone())
                        .size(13)
                        .style(move |_t: &iced::Theme| crate::ui::theme::txt(if active { TEXT } else { TEXT_DIM })),
                )
                .width(Fill)
                .padding([7, 10])
                .style(button_style(palette, variant))
                .on_press(Message::Navigate(ViewKind::Playlist(pl.id.clone()))),
            );
        }
        pl_col = pl_col.push(
            button(text("+ New playlist").size(13).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
                .width(Fill)
                .padding([7, 10])
                .style(button_style(palette, BtnVariant::Nav))
                .on_press(Message::PlaylistNew),
        );
        col = col.push(scrollable(pl_col).height(Fill).width(Fill).style(crate::ui::theme::scrollable_style(palette)));
    } else {
        col = col.push(iced::widget::vertical_space().height(Fill));
    }

    col = col.push(nav_item("Equalizer", "☰", ViewKind::Equalizer));
    col = col.push(nav_item("Settings", "⚙", ViewKind::Settings));
    col = col.push(
        button(
            text(if collapsed { "»" } else { "« Collapse" })
                .size(13)
                .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)),
        )
        .width(Fill)
        .padding([9, 10])
        .style(button_style(palette, BtnVariant::Nav))
        .on_press(Message::ToggleSidebar),
    );

    container(col)
        .width(Length::Fixed(width))
        .height(Fill)
        .style(|_t: &iced::Theme| container::Style {
            background: Some(SURFACE.into()),
            border: iced::Border {
                color: BORDER,
                width: 1.0,
                radius: iced::border::Radius::new(0.0),
            },
            text_color: Some(TEXT),
            ..Default::default()
        })
        .into()
}
