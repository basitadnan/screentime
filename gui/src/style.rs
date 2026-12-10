//! Look: warm neutral paper and ink. App colours (from their icons) are the
//! only strong colour; controls and selection are drawn in ink.
//!
//! Type is Bricolage Grotesque (OFL-1.1): text cuts at a small optical size,
//! one display cut for the dial. Tabular figures are baked into the default
//! digits, so every duration lines up. See assets/fonts.

use iced::font::{Family, Weight};
use iced::widget::{button, container, scrollable, toggler};
use iced::{border, Background, Border, Color, Font, Shadow, Theme, Vector};

/// The system UI font; no font bytes are bundled into the app.
pub const TEXT: Font = Font { family: Family::Name("Segoe UI Variable"), ..Font::DEFAULT };
pub const MEDIUM: Font = Font { weight: Weight::Medium, ..TEXT };
pub const SEMIBOLD: Font = Font { weight: Weight::Semibold, ..TEXT };
pub const DISPLAY: Font = Font { weight: Weight::Semibold, ..TEXT };

/// Type scale (logical px). One size per role.
pub mod size {
    pub const DIAL: f32 = 40.0;
    pub const TITLE: f32 = 34.0;
    pub const HEADING: f32 = 16.0;
    pub const BODY: f32 = 14.0;
    pub const CAPTION: f32 = 12.5;
}

/// Spacing scale (logical px): inside a group, between groups, page margin.
pub const GAP: f32 = 12.0;
pub const SECTION: f32 = 32.0;
pub const MARGIN: f32 = 24.0;

#[derive(Debug, Clone, Copy)]
pub struct Colors {
    pub dark: bool,
    pub bg: Color,
    /// Hover and selected rows.
    pub surface: Color,
    /// Pressed.
    pub surface_strong: Color,
    /// Separators and outlines.
    pub hairline: Color,
    pub ink: Color,
    pub ink2: Color,
    /// Tertiary text; still 4.5:1 on `bg` and `surface`.
    pub ink3: Color,
    /// The dial's track: the rest of the day, and the part already lived.
    pub track: Color,
    pub track_past: Color,
}

const fn rgb(hex: u32) -> Color {
    Color::from_rgb(
        ((hex >> 16) & 0xFF) as f32 / 255.0,
        ((hex >> 8) & 0xFF) as f32 / 255.0,
        (hex & 0xFF) as f32 / 255.0,
    )
}

pub const LIGHT: Colors = Colors {
    dark: false,
    bg: rgb(0xF7F8FA),
    surface: rgb(0xFFFFFF),
    surface_strong: rgb(0xE8ECF2),
    hairline: rgb(0xC4CBD5),
    ink: rgb(0x14171B),
    ink2: rgb(0x353B43),
    ink3: rgb(0x4A515B),
    track: rgb(0xC8D0DA),
    track_past: rgb(0x7D8C9D),
};

pub const DARK: Colors = Colors {
    dark: true,
    bg: rgb(0x0B1220),
    surface: rgb(0xFFFFFF),
    surface_strong: rgb(0x273244),
    hairline: rgb(0x546075),
    ink: rgb(0xF6F8FA),
    ink2: rgb(0xD9DFE8),
    ink3: rgb(0xBBC4D0),
    track: rgb(0x334154),
    track_past: rgb(0x7C91A8),
};

pub fn colors(dark: bool) -> Colors {
    if dark {
        DARK
    } else {
        LIGHT
    }
}

impl Colors {
    /// Translucent surfaces for glass. `bg` stays opaque for button text and
    /// the theme palette; the window tint is applied in `window`.
    pub fn glass(self) -> Self {
        let (bg, surface, strong, hair) = if self.dark {
            (0.18, 0.08, 0.14, 0.22)
        } else {
            (0.30, 0.50, 0.78, 0.85)
        };
        Self {
            bg: alpha(self.bg, bg),
            surface: alpha(self.surface, surface),
            surface_strong: alpha(self.surface_strong, strong),
            hairline: alpha(self.hairline, hair),
            ..self
        }
    }
}

pub fn theme(c: &Colors) -> Theme {
    Theme::custom(
        if c.dark { "Screentime Dark" } else { "Screentime Light" }.to_string(),
        iced::theme::Palette {
            background: c.bg,
            text: c.ink,
            primary: c.ink,
            success: c.ink,
            warning: c.ink,
            danger: c.ink,
        },
    )
}

pub const fn alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

// ------------------------------------------------------------------ styles

/// A light wash over the cached canvas, not a second opaque background.
pub fn window(c: Colors) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style { background: Some(c.bg.into()), text_color: Some(c.ink), ..Default::default() }
}

/// The reusable frosted panel. Radius 26; `pill` below is fully rounded.
pub fn glass_card(c: Colors, radius: f32) -> impl Fn(&Theme) -> container::Style {
    let fill = if c.dark { alpha(Color::WHITE, 0.08) } else { alpha(Color::WHITE, 0.52) };
    let edge = if c.dark { alpha(Color::WHITE, 0.14) } else { alpha(Color::WHITE, 0.70) };
    let shadow = if c.dark {
        Shadow { color: alpha(Color::BLACK, 0.40), offset: Vector::new(0.0, 8.0), blur_radius: 24.0 }
    } else {
        Shadow { color: alpha(Color::BLACK, 0.10), offset: Vector::new(0.0, 6.0), blur_radius: 18.0 }
    };
    move |_| container::Style {
        background: Some(fill.into()),
        border: Border { color: edge, width: 1.0, ..border::rounded(radius) },
        shadow,
        text_color: Some(c.ink),
        ..Default::default()
    }
}

pub const CARD_RADIUS: f32 = 26.0;
pub const PILL_RADIUS: f32 = 99.0;

/// The desktop widget's tile: the same glass tint as the window, rounded on
/// its own because it can be parented below the rounded-corner DWM frame.
pub fn widget_tile(c: Colors) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(c.bg.into()),
        border: Border { color: c.hairline, width: 1.0, ..border::rounded(22.0) },
        shadow: if c.dark {
            Shadow { color: alpha(Color::BLACK, 0.40), offset: Vector::new(0.0, 8.0), blur_radius: 24.0 }
        } else {
            Shadow { color: alpha(Color::BLACK, 0.10), offset: Vector::new(0.0, 6.0), blur_radius: 18.0 }
        },
        text_color: Some(c.ink),
        ..Default::default()
    }
}

/// Our own title bar: no Windows frame, so no mismatched strip.
pub fn titlebar(c: Colors) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(alpha(c.bg, if c.dark { 0.24 } else { 0.36 }).into()),
        text_color: Some(c.ink),
        ..Default::default()
    }
}

pub fn fill(color: Color, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style { background: Some(color.into()), border: border::rounded(radius), ..Default::default() }
}

/// A translucent panel: a thin light edge makes the blur read as glass.
pub fn panel(color: Color, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(color.into()),
        border: Border {
            color: if color.a < 1.0 { alpha(Color::WHITE, 0.28) } else { Color::TRANSPARENT },
            width: 1.0,
            ..border::rounded(radius)
        },
        ..Default::default()
    }
}

/// Hollow ring (the "paused" status mark).
pub fn ring(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        border: Border { radius: PILL_RADIUS.into(), width: 1.5, color },
        ..Default::default()
    }
}

fn pressable(c: Colors, status: button::Status, base: Option<Color>) -> Option<Background> {
    match status {
        button::Status::Hovered => Some(c.surface.into()),
        button::Status::Pressed => Some(c.surface_strong.into()),
        _ => base.map(Background::Color),
    }
}

/// A navigation tab: text only, ink when active. The underline is drawn by
/// the view so it can sit on the header's baseline.
pub fn tab(c: Colors, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: None,
        text_color: if active || matches!(status, button::Status::Hovered | button::Status::Pressed) { c.ink } else { c.ink3 },
        border: Border::default(),
        shadow: Shadow::default(),
        snap: true,
    }
}

/// A full-width list row: tinted on hover, a step darker when pressed, and
/// tinted while selected.
pub fn row(c: Colors, selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: pressable(c, status, selected.then_some(c.surface)),
        text_color: c.ink,
        border: border::rounded(10.0),
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Plain text button (back links, steppers, choices).
pub fn quiet(c: Colors, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: pressable(c, status, active.then_some(c.surface)),
        text_color: match status {
            button::Status::Disabled => c.ink3,
            _ if active => c.ink,
            _ => c.ink2,
        },
        border: border::rounded(8.0),
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Outlined button for real actions (Export, Start tracking).
pub fn outline(c: Colors) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: pressable(c, status, None),
        text_color: c.ink,
        border: Border { radius: 8.0.into(), width: 1.0, color: c.hairline },
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Filled ink button for the one choice that matters on a card.
pub fn solid(c: Colors) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: Some(Background::Color(match status {
            button::Status::Hovered => alpha(c.ink, 0.86),
            button::Status::Pressed => alpha(c.ink, 0.74),
            _ => c.ink,
        })),
        text_color: c.bg,
        border: border::rounded(8.0),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn toggle(c: Colors) -> impl Fn(&Theme, toggler::Status) -> toggler::Style {
    move |_, status| {
        let (on, hovered) = match status {
            toggler::Status::Active { is_toggled } => (is_toggled, false),
            toggler::Status::Hovered { is_toggled } => (is_toggled, true),
            toggler::Status::Disabled { is_toggled } => (is_toggled, false),
        };
        let off = if hovered { c.surface_strong } else { c.hairline };
        toggler::Style {
            background: if on { c.ink } else { off }.into(),
            background_border_width: 0.0,
            background_border_color: Color::TRANSPARENT,
            foreground: if on { c.bg } else { rgb(0xFFFFFF) }.into(),
            foreground_border_width: 0.0,
            foreground_border_color: Color::TRANSPARENT,
            text_color: Some(c.ink),
            border_radius: None,
            padding_ratio: 0.12,
        }
    }
}

pub fn scroll(c: Colors) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    move |theme, status| {
        let mut s = scrollable::default(theme, status);
        let rail = scrollable::Rail {
            background: None,
            border: border::rounded(4.0),
            scroller: scrollable::Scroller {
                background: match status {
                    scrollable::Status::Active { .. } => Color::TRANSPARENT,
                    _ => alpha(c.ink3, 0.5),
                }
                .into(),
                border: border::rounded(4.0),
            },
        };
        s.vertical_rail = rail;
        s.horizontal_rail = rail;
        s.container = container::Style::default();
        s
    }
}
