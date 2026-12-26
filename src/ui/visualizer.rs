//! Canvas widgets: the live spectrum visualizer and the interactive FFT
//! seekbar. Both render from the analyzer bars produced on the audio thread;
//! the seekbar publishes drag messages back to the app.

use crate::app::Message;
use iced::event;
use iced::mouse;
use iced::widget::canvas::event::Event;
use iced::widget::canvas::{self, Canvas, Geometry, Path};
use iced::{Color, Element, Point, Rectangle, Renderer, Size, Theme};
use std::sync::Arc;

/// Live spectrum bars (hero card + mini strip in the player bar).
#[derive(Clone)]
pub struct SpectrumVisualizer {
    pub bars: Arc<Vec<f32>>,
    pub accent: Color,
    pub dim: Color,
}

impl SpectrumVisualizer {
    pub fn new(bars: Arc<Vec<f32>>, accent: Color, dim: Color) -> SpectrumVisualizer {
        SpectrumVisualizer { bars, accent, dim }
    }
}

impl<Message> canvas::Program<Message> for SpectrumVisualizer {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        _renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = canvas::Frame::new(_renderer, bounds.size());
        let count = self.bars.len().max(1);
        let gap = 3.0f32;
        let bar_w = ((bounds.width - gap * (count as f32 - 1.0).max(0.0)) / count as f32).max(1.0);
        for (i, &level) in self.bars.iter().enumerate() {
            let h = (level.clamp(0.0, 1.0) * bounds.height).max(2.0);
            let x = i as f32 * (bar_w + gap);
            let color = lerp_color(self.dim, self.accent, level.clamp(0.0, 1.0));
            frame.fill_rectangle(Point::new(x, bounds.height - h), Size::new(bar_w, h), color);
        }
        vec![frame.into_geometry()]
    }
}

/// Seekbar with spectrum backdrop, click/drag seeking.
#[derive(Clone)]
pub struct SeekBar {
    pub progress: f32, // 0..1
    pub bars: Arc<Vec<f32>>,
    pub accent: Color,
    pub track: Color,
    pub knob: Color,
}

#[derive(Debug, Default)]
pub struct SeekState {
    pub dragging: bool,
}

impl canvas::Program<crate::app::Message> for SeekBar {
    type State = SeekState;

    fn draw(
        &self,
        _state: &Self::State,
        _renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = canvas::Frame::new(_renderer, bounds.size());
        let mid = bounds.height / 2.0;
        let track_h = 4.0f32;

        // Spectrum backdrop (subtle).
        let count = self.bars.len().max(1);
        let gap = 2.0f32;
        if bounds.width > 10.0 {
            let bar_w = ((bounds.width - gap * (count as f32 - 1.0).max(0.0)) / count as f32).max(1.0);
            for (i, &level) in self.bars.iter().enumerate() {
                let h = (level.clamp(0.0, 1.0) * bounds.height * 0.8).max(1.5);
                let x = i as f32 * (bar_w + gap);
                let mut c = self.accent;
                c.a = 0.16 + level.clamp(0.0, 1.0) * 0.25;
                frame.fill_rectangle(
                    Point::new(x, mid - h / 2.0),
                    Size::new(bar_w, h),
                    c,
                );
            }
        }

        // Track + progress.
        frame.fill_rectangle(
            Point::new(0.0, mid - track_h / 2.0),
            Size::new(bounds.width, track_h),
            self.track,
        );
        let filled_w = bounds.width * self.progress.clamp(0.0, 1.0);
        if filled_w > 0.0 {
            frame.fill_rectangle(
                Point::new(0.0, mid - track_h / 2.0),
                Size::new(filled_w, track_h),
                self.accent,
            );
        }
        // Knob.
        let knob = Path::new(|b| {
            b.circle(Point::new(filled_w, mid), 5.5);
        });
        frame.fill(&knob, self.knob);
        vec![frame.into_geometry()]
    }

    fn update(
        &self,
        state: &mut Self::State,
        event: canvas::event::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (event::Status, Option<crate::app::Message>) {
        let Some(pos) = cursor.position_in(bounds) else {
            return (event::Status::Ignored, None);
        };
        let frac = if bounds.width > 0.0 {
            (pos.x / bounds.width).clamp(0.0, 1.0)
        } else {
            0.0
        };
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                state.dragging = true;
                (event::Status::Captured, Some(Message::SeekPreview(Some(frac))))
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if state.dragging => {
                (event::Status::Captured, Some(Message::SeekPreview(Some(frac))))
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.dragging => {
                state.dragging = false;
                (event::Status::Captured, Some(Message::SeekCommit(frac)))
            }
            _ => (event::Status::Ignored, None),
        }
    }
}

pub fn spectrum_view<'a>(
    bars: Arc<Vec<f32>>,
    accent: Color,
    dim: Color,
    width: impl Into<iced::Length>,
    height: impl Into<iced::Length>,
) -> Element<'a, Message> {
    Canvas::new(SpectrumVisualizer::new(bars, accent, dim))
        .width(width.into())
        .height(height.into())
        .into()
}

pub fn seekbar_view<'a>(
    progress: f32,
    bars: Arc<Vec<f32>>,
    accent: Color,
    track: Color,
    knob: Color,
) -> Element<'a, Message> {
    Canvas::new(SeekBar { progress, bars, accent, track, knob })
        .width(iced::Length::Fill)
        .height(26.0)
        .into()
}

fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}
