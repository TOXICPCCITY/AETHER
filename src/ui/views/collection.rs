//! Album, artist and playlist detail pages: header + virtualized track list.

use crate::app::{Aether, ListId, Message};
use crate::ui::theme::*;
use crate::ui::views::track_list::{header_row, scrollbar, track_rows};
use iced::widget::{button, column, container, row, text, Image};
use iced::{Element, Fill, Length};

pub fn view<'a>(app: &Aether, list_id: &ListId) -> Element<'a, Message> {
    let palette = app.palette();
    let indices = app.cached_list(list_id);
    let header: Element<Message> = match list_id {
        ListId::Album(key) => album_header(app, palette, key),
        ListId::Artist(name) => artist_header(app, palette, name),
        ListId::Playlist(id) => playlist_header(app, palette, id),
        ListId::Liked => simple_header(app, palette, "Liked Songs", format!("{} songs", indices.len()), ListId::Liked),
        ListId::Library => simple_header(app, palette, "Local Library", format!("{} songs", indices.len()), ListId::Library),
        ListId::Search => simple_header(app, palette, "Search results", format!("{} songs", indices.len()), ListId::Search),
        ListId::Recent => simple_header(app, palette, "Recently played", format!("{} songs", indices.len()), ListId::Recent),
        ListId::All => simple_header(app, palette, "All Songs", format!("{} songs", indices.len()), ListId::All),
    };

    let body: Element<Message> = if indices.is_empty() {
        container(text("Nothing here yet.").size(14).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
            .padding(24)
            .into()
    } else {
        row![
            column![header_row(palette, app), track_rows(app, list_id, indices)].width(Fill),
            scrollbar(app, indices.len(), palette),
        ]
        .spacing(8)
        .width(Fill)
        .into()
    };

    container(column![header, body].spacing(10).padding([16, 24]).width(Fill))
        .width(Fill)
        .height(Fill)
        .into()
}

fn play_buttons<'a>(palette: Palette, list_id: ListId) -> Element<'a, Message> {
    row![
        button(text("▶  Play").size(14).style(|_t: &iced::Theme| crate::ui::theme::txt(Color::BLACK)))
            .padding([9, 18])
            .style(button_style(palette, BtnVariant::Primary))
            .on_press(Message::PlayAll(list_id.clone(), false)),
        button(text("Shuffle").size(14).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)))
            .padding([9, 18])
            .style(button_style(palette, BtnVariant::Plain))
            .on_press(Message::PlayAll(list_id, true)),
    ]
    .spacing(10)
    .into()
}

fn simple_header<'a>(app: &Aether, palette: Palette, title: &str, sub: String, list_id: ListId) -> Element<'a, Message> {
    let _ = app;
    column![
        text(title.to_string()).size(30).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)),
        text(sub).size(13).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)),
        play_buttons(palette, list_id),
    ]
    .spacing(6)
    .into()
}

fn album_header<'a>(app: &Aether, palette: Palette, key: &str) -> Element<'a, Message> {
    let Some(album) = app.albums.iter().find(|a| a.key == key) else {
        return text("Album not found").size(16).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)).into();
    };
    let cover: Element<Message> = album
        .cover_path
        .as_ref()
        .and_then(|p| app.cover_handle_for_path(p))
        .map(|h| Image::new(h).width(150).height(150).into())
        .unwrap_or_else(|| {
            container(text(album_letters(&album.title)).size(36).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)))
                .width(Length::Fixed(150.0))
                .height(Length::Fixed(150.0))
                .center_x(Length::Fixed(150.0))
                .center_y(Length::Fixed(150.0))
                .style(|_t: &iced::Theme| alt_container(12.0))
                .into()
        });
    let year_label = if album.year > 0 { format!("{}", album.year) } else { String::new() };
    row![
        cover,
        column![
            text("ALBUM").size(11).style(move |_t: &iced::Theme| crate::ui::theme::txt(palette.accent)),
            text(album.title.clone()).size(32).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)),
            row![
                button(text(album.artist.clone()).size(14).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
                    .padding(0)
                    .style(button_style(palette, BtnVariant::Icon))
                    .on_press(Message::Navigate(crate::app::ViewKind::Artist(album.artist.clone()))),
                text(format!("· {} · {} tracks", year_label, album.track_indices.len()))
                    .size(13)
                    .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_FAINT)),
            ]
            .spacing(6)
            .align_y(iced::Alignment::Center),
            play_buttons(palette, ListId::Album(key.to_string())),
        ]
        .spacing(6),
    ]
    .spacing(20)
    .into()
}

fn artist_header<'a>(app: &Aether, palette: Palette, name: &str) -> Element<'a, Message> {
    let count = app.cached_list(&ListId::Artist(name.to_string())).len();
    column![
        text("ARTIST").size(11).style(move |_t: &iced::Theme| crate::ui::theme::txt(palette.accent)),
        text(name.to_string()).size(34).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)),
        text(format!("{count} songs")).size(13).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)),
        play_buttons(palette, ListId::Artist(name.to_string())),
    ]
    .spacing(6)
    .into()
}

fn playlist_header<'a>(app: &Aether, palette: Palette, id: &str) -> Element<'a, Message> {
    let Some(pl) = app.playlists.iter().find(|p| p.id == id) else {
        return text("Playlist not found").size(16).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)).into();
    };
    let count = app.cached_list(&ListId::Playlist(id.to_string())).len();
    row![
        column![
            text("PLAYLIST").size(11).style(move |_t: &iced::Theme| crate::ui::theme::txt(palette.accent)),
            text(pl.name.clone()).size(32).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)),
            text(format!("{count} songs")).size(13).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)),
            play_buttons(palette, ListId::Playlist(id.to_string())),
        ]
        .spacing(6)
        .width(Fill),
        button(text("Delete").size(13).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
            .padding([8, 14])
            .style(button_style(palette, BtnVariant::Danger))
            .on_press(Message::PlaylistDelete(id.to_string())),
    ]
    .spacing(16)
    .into()
}

fn album_letters(title: &str) -> String {
    crate::ui::views::track_list::initials(title)
}
