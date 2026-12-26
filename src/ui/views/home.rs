//! Home: hero now-playing card with the live visualizer, recently played
//! albums and the full album/artist grids.

use crate::app::{Aether, ListId, Message};
use crate::ui::theme::*;
use crate::ui::visualizer::spectrum_view;
use crate::ui::views::track_list::initials;
use iced::widget::{button, column, container, mouse_area, row, scrollable, text, Image};
use iced::{Element, Fill, Length};

pub fn view<'a>(app: &'a Aether) -> Element<'a, Message> {
    let palette = app.palette();
    let mut col = column![hero(app, palette)].spacing(18);

    if !app.recent_albums.is_empty() {
        col = col.push(section_title("Recently played"));
        col = col.push(album_row(app, palette, &app.recent_albums));
    }
    if !app.top_artists.is_empty() {
        col = col.push(section_title("Your top artists"));
        col = col.push(artist_row(app, palette));
    }
    if !app.albums.is_empty() {
        col = col.push(section_title("All albums"));
        col = col.push(album_grid(app, palette));
    }
    if app.tracks.is_empty() {
        col = col.push(empty_state(app, palette));
    }

    scrollable(container(col.padding([20, 24])).width(Fill))
        .id(scrollable::Id::new("home-scroll"))
        .width(Fill)
        .height(Fill)
        .style(crate::ui::theme::scrollable_style(palette))
        .into()
}

fn section_title(s: &str) -> Element<'_, Message> {
    text(s.to_string()).size(20).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)).into()
}

fn hero<'a>(app: &Aether, palette: Palette) -> Element<'a, Message> {
    let current = app.current_track();
    let (title, artist, album, cover_track_idx) = match current {
        Some(t) => (
            t.title.clone(),
            t.display_artist().to_string(),
            t.album.clone(),
            app.tracks.iter().position(|x| x.id == t.id),
        ),
        None => match app.albums.first() {
            Some(a) => (
                a.title.clone(),
                a.artist.clone(),
                format!("{} tracks", a.track_indices.len()),
                a.track_indices.first().copied(),
            ),
            None => (
                "Welcome to AETHER".to_string(),
                "Add a music folder in Settings to get started".to_string(),
                String::new(),
                None,
            ),
        },
    };

    let cover: Element<Message> = match cover_track_idx
        .and_then(|i| app.tracks.get(i))
        .and_then(|t| app.cover_handle_for(t))
    {
        Some(h) => Image::new(h).width(168).height(168).into(),
        None => container(
            text(initials(&title)).size(44).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)),
        )
        .width(Length::Fixed(168.0))
        .height(Length::Fixed(168.0))
        .center_x(Length::Fixed(168.0))
        .center_y(Length::Fixed(168.0))
        .style(|_t: &iced::Theme| alt_container(12.0))
        .into(),
    };

    let play_label = if app.is_playing && current.is_some() { "❚❚" } else { "▶" };
    let label = if current.is_some() { "Now playing" } else { "Featured" };
    let play_msg = if current.is_some() {
        Message::TogglePlay
    } else {
        Message::PlayAll(ListId::All, false)
    };

    let right = column![
        text(label.to_uppercase()).size(11).style(move |_t: &iced::Theme| crate::ui::theme::txt(palette.accent)),
        text(title).size(34).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)),
        text(artist).size(16).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)),
        text(album).size(13).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_FAINT)),
        row![
            button(text(play_label).size(18).style(|_t: &iced::Theme| crate::ui::theme::txt(Color::BLACK)))
                .padding([10, 16])
                .style(button_style(palette, BtnVariant::Primary))
                .on_press(play_msg),
            button(text("Shuffle").size(14).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)))
                .padding([10, 16])
                .style(button_style(palette, BtnVariant::Plain))
                .on_press(Message::PlayAll(ListId::All, true)),
            button(text("Add folder").size(14).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)))
                .padding([10, 16])
                .style(button_style(palette, BtnVariant::Plain))
                .on_press(Message::Navigate(crate::app::ViewKind::Settings)),
        ]
        .spacing(10),
    ]
    .spacing(6);

    let visualizer = spectrum_view(
        app.spectrum.clone(),
        palette.accent,
        palette.accent_dim,
        Fill,
        Length::Fixed(120.0),
    );

    container(
        row![
            container(cover)
                .style(|_t: &iced::Theme| container::Style {
                    border: iced::Border {
                        color: BORDER,
                        width: 1.0,
                        radius: iced::border::Radius::new(12.0),
                    },
                    ..Default::default()
                })
                .padding(0),
            column![right, visualizer].spacing(14).width(Fill),
        ]
        .spacing(22)
        .padding(20),
    )
    .style(move |_t: &iced::Theme| container::Style {
        background: Some(SURFACE.into()),
        border: iced::Border {
            color: bordered_accent(palette),
            width: 1.0,
            radius: iced::border::Radius::new(14.0),
        },
        text_color: Some(TEXT),
        ..Default::default()
    })
    .width(Fill)
    .into()
}

fn bordered_accent(p: Palette) -> Color {
    // Hero border leans on the dynamic accent without shouting.
    Color {
        r: p.accent.r * 0.45 + BORDER.r * 0.55,
        g: p.accent.g * 0.45 + BORDER.g * 0.55,
        b: p.accent.b * 0.45 + BORDER.b * 0.55,
        a: 1.0,
    }
}

fn album_card<'a>(app: &Aether, palette: Palette, album_idx: usize) -> Element<'a, Message> {
    let Some(album) = app.albums.get(album_idx) else {
        return iced::widget::vertical_space().into();
    };
    let cover: Element<Message> = album
        .cover_path
        .as_ref()
        .and_then(|p| app.cover_handle_for_path(p))
        .map(|h| Image::new(h).width(150).height(150).into())
        .unwrap_or_else(|| {
            container(text(initials(&album.title)).size(28).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)))
                .width(Length::Fixed(150.0))
                .height(Length::Fixed(150.0))
                .center_x(Length::Fixed(150.0))
                .center_y(Length::Fixed(150.0))
                .style(|_t: &iced::Theme| alt_container(10.0))
                .into()
        });
    let card = column![
        cover,
        text(album.title.clone()).size(14).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)),
        text(format!("{} · {} tracks", album.artist, album.track_indices.len()))
            .size(12)
            .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)),
    ]
    .spacing(6)
    .padding(8);
    mouse_area(
        container(card)
            .style(|_t: &iced::Theme| surface_container(12.0))
            .width(Length::Fixed(168.0)),
    )
    .on_press(Message::Navigate(crate::app::ViewKind::Album(album.key.clone())))
    .into()
}

fn album_row<'a>(app: &Aether, palette: Palette, album_indices: &[usize]) -> Element<'a, Message> {
    let mut r = row![].spacing(12);
    for &idx in album_indices.iter().take(8) {
        r = r.push(album_card(app, palette, idx));
    }
    scrollable(r.width(Fill))
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new(),
        ))
        .width(Fill)
        .style(crate::ui::theme::scrollable_style(palette))
        .into()
}

fn album_grid<'a>(app: &Aether, palette: Palette) -> Element<'a, Message> {
    let mut col = column![].spacing(12);
    let per_row = 4usize;
    // Cap the grid: rendering thousands of album cards every frame is the
    // main home-screen slowdown on large libraries.
    let limit = app.albums.len().min(24);
    let mut i = 0usize;
    while i < limit {
        let mut r = row![].spacing(12);
        for _ in 0..per_row {
            if i >= limit {
                break;
            }
            r = r.push(album_card(app, palette, i));
            i += 1;
        }
        col = col.push(r);
    }
    col.spacing(12).into()
}

fn artist_row<'a>(app: &Aether, palette: Palette) -> Element<'a, Message> {
    let mut r = row![].spacing(12);
    for artist in app.top_artists.iter().take(8) {
        let count = app
            .cached_list(&ListId::Artist(artist.clone()))
            .len();
        let chip = container(
            column![
                container(text(initials(artist)).size(24).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)))
                    .width(Length::Fixed(84.0))
                    .height(Length::Fixed(84.0))
                    .center_x(Length::Fixed(84.0))
                    .center_y(Length::Fixed(84.0))
                    .style(|_t: &iced::Theme| alt_container(42.0)),
                text(artist.clone()).size(13).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)),
                text(format!("{count} songs")).size(11).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)),
            ]
            .spacing(6)
            .align_x(iced::Alignment::Center),
        )
        .padding(10)
        .style(|_t: &iced::Theme| surface_container(12.0));
        r = r.push(
            mouse_area(chip)
                .on_press(Message::Navigate(crate::app::ViewKind::Artist(artist.clone()))),
        );
    }
    scrollable(r.width(Fill))
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new(),
        ))
        .width(Fill)
        .style(crate::ui::theme::scrollable_style(palette))
        .into()
}

fn empty_state(app: &Aether, palette: Palette) -> Element<'_, Message> {
    container(
        column![
            text("Your library is empty").size(20).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)),
            text("Add a music folder in Settings, or search online above.")
                .size(13)
                .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)),
            button(text("Open Settings").size(14).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)))
                .padding([10, 18])
                .style(button_style(palette, BtnVariant::Plain))
                .on_press(Message::Navigate(crate::app::ViewKind::Settings)),
        ]
        .spacing(12)
        .align_x(iced::Alignment::Center),
    )
    .center_x(Fill)
    .padding(40)
    .into()
}
