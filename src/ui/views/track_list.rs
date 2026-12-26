//! Virtualized track list: only the visible rows (plus a small overscan) are
//! rendered, so 50,000-track libraries stay at full frame rate. Scrolling is
//! driven by mouse-wheel / keyboard state in the app (`list_offset_rows`).

use crate::app::{Aether, ListId, Message};
use crate::library::model::Track;
use crate::ui::theme::*;
use iced::widget::{button, column, container, mouse_area, row, text, Image};
use iced::{Element, Fill, Length};

pub const ROW_H: f32 = 56.0;

/// How many rows to render around the viewport.
fn visible_rows(app: &Aether) -> usize {
    // Window height minus titlebar, player bar, list header and paddings.
    let avail = (app.window_height - 320.0).max(200.0);
    let n = (avail / ROW_H).ceil() as usize + 6;
    n.clamp(8, 80)
}

pub fn track_rows<'a>(
    app: &Aether,
    list_id: &ListId,
    indices: &[usize],
) -> Element<'a, Message> {
    let palette = app.palette();
    let current_id = app.current_track().map(|t| t.id.clone());
    let total = indices.len();
    let height_rows = visible_rows(app);
    let start = (app.list_offset_rows.floor() as usize).min(total.saturating_sub(1));
    let end = (start + height_rows).min(total);

    let mut col = column![];
    if start > 0 {
        col = col.push(
            iced::widget::vertical_space().height(Length::Fixed(start as f32 * ROW_H)),
        );
    }
    for pos in start..end {
        let Some(&idx) = indices.get(pos) else { continue };
        let Some(track) = app.tracks.get(idx) else { continue };
        col = col.push(track_row(app, palette, list_id.clone(), pos, track, current_id.as_deref()));
    }
    if end < total {
        col = col.push(
            iced::widget::vertical_space()
                .height(Length::Fixed((total - end) as f32 * ROW_H)),
        );
    }
    col.spacing(0).width(Fill).into()
}

pub fn header_row<'a>(palette: Palette, _app: &Aether) -> Element<'a, Message> {
    let label = |s: &'static str| text(s).size(11).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_FAINT));
    row![
        text("").width(40),
        label("#"),
        text("Title").size(11).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_FAINT)).width(Fill),
        text("Artist").size(11).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_FAINT)).width(Length::Fixed(210.0)),
        text("Album").size(11).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_FAINT)).width(Length::Fixed(210.0)),
        text("Time").size(11).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_FAINT)).width(56),
        text("").width(118),
    ]
    .spacing(10)
    .padding([6, 12])
    .into()
}

fn track_row<'a>(
    app: &Aether,
    palette: Palette,
    list_id: ListId,
    pos: usize,
    track: &Track,
    current_id: Option<&str>,
) -> Element<'a, Message> {
    let is_current = current_id == Some(track.id.as_str());
    let is_selected = app.selected_row == pos;
    let title_color = if is_current { palette.accent } else { TEXT };
    let dim = TEXT_DIM;

    let play_icon: &'static str = if is_current && app.is_playing { "❚❚" } else { "▶" };
    let number: Element<Message> = if is_current || is_selected {
        text(play_icon).size(12).style(move |_t: &iced::Theme| crate::ui::theme::txt(title_color)).width(28).into()
    } else {
        text(format!("{}", pos + 1)).size(13).style(move |_t: &iced::Theme| crate::ui::theme::txt(dim)).width(28).into()
    };

    let cover: Element<Message> = match app.cover_handle_for(track) {
        Some(handle) => Image::new(handle).width(38).height(38).into(),
        None => container(
            text(initials(&track.title))
                .size(11)
                .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)),
        )
        .width(38)
        .height(38)
        .center_x(Length::Fixed(38.0))
        .center_y(Length::Fixed(38.0))
        .style(move |_t: &iced::Theme| alt_container(6.0))
        .into(),
    };

    let like_label = if track.favorite { "♥" } else { "♡" };
    let like_color = if track.favorite { palette.accent } else { TEXT_DIM };

    let row_el = row![
        number,
        cover,
        column![
            text(track.title.clone()).size(14).style(move |_t: &iced::Theme| crate::ui::theme::txt(title_color)),
            text(track.display_artist().to_string())
                .size(12)
                .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)),
        ]
        .spacing(1)
        .width(Fill),
        text(track.artist.clone())
            .size(13)
            .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM))
            .width(Length::Fixed(210.0)),
        text(track.album.clone())
            .size(13)
            .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM))
            .width(Length::Fixed(210.0)),
        text(track.duration_label()).size(13).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)).width(56),
        row![
            button(text(like_label).size(15).style(move |_t: &iced::Theme| crate::ui::theme::txt(like_color)))
                .padding([4, 7])
                .style(button_style(palette, BtnVariant::Icon))
                .on_press(Message::LikeToggleTrackByIndex(pos, list_id.clone())),
            button(text("+").size(16).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
                .padding([4, 8])
                .style(button_style(palette, BtnVariant::Icon))
                .on_press(Message::AddToQueue(pos, list_id.clone())),
            button(text("≡").size(15).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
                .padding([4, 7])
                .style(button_style(palette, BtnVariant::Icon))
                .on_press(Message::AddTrackToPlaylist(pos, list_id.clone())),
        ]
        .spacing(2),
    ]
    .align_y(iced::Alignment::Center)
    .spacing(10)
    .padding([0, 12])
    .height(ROW_H);

    let bg = if is_selected {
        SURFACE_ALT
    } else {
        Color::TRANSPARENT
    };
    let wrapped = container(row_el)
        .width(Fill)
        .height(ROW_H)
        .style(move |_t: &iced::Theme| container::Style {
            background: Some(bg.into()),
            border: iced::Border {
                color: BORDER,
                width: 0.0,
                radius: iced::border::Radius::new(8.0),
            },
            ..Default::default()
        });

    mouse_area(wrapped)
        .on_press(Message::PlayFromList(list_id, pos))
        .into()
}

pub fn initials(title: &str) -> String {
    let mut out = String::new();
    for word in title.split_whitespace().take(2) {
        if let Some(c) = word.chars().next() {
            out.push(c.to_ascii_uppercase());
        }
    }
    if out.is_empty() {
        "?".to_string()
    } else {
        out
    }
}

pub fn scrollbar<'a>(app: &Aether, total: usize, palette: Palette) -> Element<'a, Message> {
    if total == 0 {
        return iced::widget::vertical_space().into();
    }
    let view = visible_rows(app) as f32;
    let thumb_ratio = (view / total as f32).clamp(0.02, 1.0);
    let progress = if total > 1 {
        (app.list_offset_rows / (total - 1) as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let track = container(
        column![
            iced::widget::vertical_space()
                .height(Length::Fixed(progress * 300.0)),
            container(iced::widget::vertical_space())
                .width(4)
                .height(Length::Fixed((thumb_ratio * 300.0).max(18.0)))
                .style(move |_t: &iced::Theme| container::Style {
                    background: Some(palette.accent_dim.into()),
                    border: iced::Border {
                        color: palette.accent_dim,
                        width: 0.0,
                        radius: iced::border::Radius::new(2.0),
                    },
                    ..Default::default()
                }),
        ]
        .height(340),
    )
    .width(6)
    .style(|_t: &iced::Theme| container::Style {
        background: Some(SURFACE_ALT.into()),
        border: iced::Border {
            color: BORDER,
            width: 0.0,
            radius: iced::border::Radius::new(3.0),
        },
        ..Default::default()
    });
    track.into()
}
