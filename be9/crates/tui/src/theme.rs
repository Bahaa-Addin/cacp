//! The palette of DESIGN.md section 2.

use ratatui::style::{Color, Modifier, Style};

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub ground: Color,
    pub surface: Color,
    pub line: Color,
    pub ink: Color,
    pub mist: Color,
    pub dim: Color,
    pub straw: Color,
    pub settled: Color,
    pub later: Color,
    pub person: Color,
    /// Text on a filled button.
    pub on_fill: Color,
    /// The course line and the gate before it lights up.
    pub faint: Color,
}

const fn hex(v: u32) -> Color {
    Color::Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

impl Theme {
    pub const FULL: Theme = Theme {
        ground: hex(0x14251c),
        surface: hex(0x20372b),
        line: hex(0x35523f),
        ink: hex(0xf6f7ea),
        mist: hex(0xc3d0b8),
        dim: hex(0x8fa391),
        straw: hex(0xdfe076),
        settled: hex(0x9aa85a),
        later: hex(0x5f7a68),
        person: hex(0xff5a26),
        on_fill: hex(0x14251c),
        faint: hex(0x657040),
    };

    /// For terminals with 256 colours. Keeps the terminal's own background.
    pub const INDEXED: Theme = Theme {
        ground: Color::Reset,
        surface: Color::Reset,
        line: Color::Indexed(240),
        ink: Color::Reset,
        mist: Color::Indexed(151),
        dim: Color::Indexed(108),
        straw: Color::Indexed(186),
        settled: Color::Indexed(143),
        later: Color::Indexed(65),
        person: Color::Indexed(202),
        on_fill: Color::Indexed(16),
        faint: Color::Indexed(101),
    };

    pub fn detect() -> Theme {
        let var = |k: &str| std::env::var(k).unwrap_or_default().to_lowercase();
        let full = matches!(var("COLORTERM").as_str(), "truecolor" | "24bit") || var("TERM").contains("direct");
        if full { Self::FULL } else { Self::INDEXED }
    }

    /// The same colour at 55%, for what is not in focus.
    pub fn faded(&self, c: Color) -> Style {
        match (c, self.ground) {
            (Color::Rgb(r, g, b), Color::Rgb(x, y, z)) => {
                let mix = |a: u8, b: u8| ((a as u32 * 55 + b as u32 * 45) / 100) as u8;
                Style::new().fg(Color::Rgb(mix(r, x), mix(g, y), mix(b, z)))
            }
            _ => Style::new().fg(c).add_modifier(Modifier::DIM),
        }
    }
}
