//! Search page: instant fuzzy results over the local library (the titlebar
//! search field drives the same query), plus ad-free online results.

use crate::app::{Aether, ListId, Message};
use crate::ui::theme::*;
use crate::ui::views::track_list::{header_row, scrollbar, track_rows};
use iced::widget::{button, column, container, row, scrollable, text};
use iced::{Element, Fill};

pub fn view<'a>(app: &Aether) -> Element<'a, Message> {
    let palette = app.palette();
    let indices = app.cached_list(&ListId::Search);
    let mut col = column![
        text("Search").size(26).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)),
        text("Instant fuzzy search across your library. Press Ctrl+K for the command palette.")
            .size(13)
            .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)),
    ]
    .spacing(4);

    if app.search_query.trim().is_empty() {
        col = col.push(
            text("Type in the search bar above to search 50,000+ tracks in milliseconds.")
                .size(13)
                .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)),
        );
    } else {
        col = col.push(
            row![
                text(format!("Local matches · {}", indices.len()))
                    .size(16)
                    .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT))
                    .width(Fill),
                button(
                    text(if app.online_searching { "Searching YouTube…" } else { "Search online" })
                        .size(13)
                        .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT))
                )
                .padding([8, 14])
                .style(button_style(palette, BtnVariant::Plain))
                .on_press(Message::SearchOnlineSubmit),
            ]
            .spacing(10)
            .align_y(iced::Alignment::Center),
        );
        if indices.is_empty() {
            col = col.push(
                text("No local matches. Try online search above.")
                    .size(13)
                    .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)),
            );
        } else {
            col = col.push(header_row(palette, app));
            col = col.push(track_rows(app, &ListId::Search, indices));
        }
        if let Some(err) = &app.online_error {
            col = col.push(
                container(
                    text(err.clone())
                        .size(12)
                        .style(|_t: &iced::Theme| crate::ui::theme::txt(DANGER))
                        .width(iced::Length::Fixed(680.0)),
                )
                .padding([10, 14])
                .style(|_t: &iced::Theme| container::Style {
                    background: Some(SURFACE_ALT.into()),
                    border: iced::Border {
                        color: with_alpha(DANGER, 0.45),
                        width: 1.0,
                        radius: iced::border::Radius::new(12.0),
                    },
                    ..Default::default()
                }),
            );
        }
        if app.online_searching {
            col = col.push(
                text("Searching YouTube via yt-dlp — results will appear here.")
                    .size(12)
                    .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_FAINT)),
            );
        }
        if !app.online_results.is_empty() {
            col = col.push(
                text(format!("Online · {} (ad-free via {})", app.online_results.len(), app.provider_label()))
                    .size(16)
                    .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)),
            );
            let mut list = column![].spacing(2);
            for (i, t) in app.online_results.iter().enumerate() {
                list = list.push(online_row(app, palette, i, t));
            }
            col = col.push(scrollable(list).width(Fill).style(crate::ui::theme::scrollable_style(palette)));
        }
    }

    container(
        row![
            container(col.spacing(12).padding([16, 24])).width(Fill),
            scrollbar(app, indices.len(), palette),
        ]
        .spacing(8)
        .padding([0, 12]),
    )
    .width(Fill)
    .height(Fill)
    .into()
}

fn online_row<'a>(app: &Aether, palette: Palette, i: usize, t: &crate::integrations::streaming::OnlineTrack) -> Element<'a, Message> {
    let _ = app;
    container(
        row![
            text("◎").size(13).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)).width(22),
            column![
                text(t.title.clone()).size(14).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)),
                text(t.artist.clone()).size(12).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)),
            ]
            .spacing(1)
            .width(Fill),
            text(crate::library::model::format_time(t.duration_secs))
                .size(12)
                .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM))
                .width(56),
            button(text("Play").size(12).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)))
                .padding([6, 12])
                .style(button_style(palette, BtnVariant::Plain))
                .on_press(Message::PlayOnline(i)),
            button(text("+").size(15).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
                .padding([6, 10])
                .style(button_style(palette, BtnVariant::Icon))
                .on_press(Message::AddOnline(i)),
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center)
        .padding([8, 10]),
    )
    .style(|_t: &iced::Theme| container::Style {
        background: Some(SURFACE.into()),
        border: iced::Border {
            color: BORDER,
            width: 1.0,
            radius: iced::border::Radius::new(10.0),
        },
        ..Default::default()
    })
    .width(Fill)
    .into()
}
