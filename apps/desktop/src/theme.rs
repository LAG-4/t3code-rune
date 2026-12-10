//! T3 Code's palette: black canvas, zinc surfaces, a white primary in dark and near-black in
//! light. Values mirror `apps/web/src/index.css` in the T3 Code repository.

use rune::Color;
use rune::color;

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color,
    pub sidebar: Color,
    pub card: Color,
    pub selected: Color,
    pub hover: Color,
    pub text: Color,
    pub text_dim: Color,
    pub text_faint: Color,
    pub border: Color,
    pub primary: Color,
    pub on_primary: Color,
    pub danger: Color,
    pub success: Color,
    pub warning: Color,
    pub composer: Color,
}

fn rgba(hex: &str, alpha: f32) -> Color {
    color::hex(hex).unwrap_or(Color::WHITE).alpha(alpha)
}

pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            dark,
            bg: color::hex("#000000").unwrap_or(Color::BLACK),
            sidebar: color::hex("#0a0a0a").unwrap_or(Color::BLACK),
            card: color::hex("#141416").unwrap_or(Color::BLACK),
            selected: color::hex("#1b1b1e").unwrap_or(Color::BLACK),
            hover: rgba("#ffffff", 0.06),
            text: color::hex("#f1f3f7").unwrap_or(Color::WHITE),
            text_dim: color::hex("#a3a3a3").unwrap_or(Color::WHITE),
            text_faint: color::hex("#6b6b70").unwrap_or(Color::WHITE),
            border: rgba("#ffffff", 0.09),
            primary: color::hex("#f1f3f7").unwrap_or(Color::WHITE),
            on_primary: color::hex("#09090b").unwrap_or(Color::BLACK),
            danger: color::hex("#f87171").unwrap_or(Color::WHITE),
            success: color::hex("#4ade80").unwrap_or(Color::WHITE),
            warning: color::hex("#fbbf24").unwrap_or(Color::WHITE),
            composer: color::hex("#111113").unwrap_or(Color::BLACK),
        }
    } else {
        Palette {
            dark,
            bg: color::hex("#fafafa").unwrap_or(Color::WHITE),
            sidebar: color::hex("#fafafa").unwrap_or(Color::WHITE),
            card: color::hex("#ffffff").unwrap_or(Color::WHITE),
            selected: color::hex("#f0f0f1").unwrap_or(Color::WHITE),
            hover: rgba("#000000", 0.04),
            text: color::hex("#18181b").unwrap_or(Color::BLACK),
            text_dim: color::hex("#71717a").unwrap_or(Color::BLACK),
            text_faint: color::hex("#a1a1aa").unwrap_or(Color::BLACK),
            border: rgba("#000000", 0.10),
            primary: color::hex("#18181b").unwrap_or(Color::BLACK),
            on_primary: color::hex("#ffffff").unwrap_or(Color::WHITE),
            danger: color::hex("#dc2626").unwrap_or(Color::BLACK),
            success: color::hex("#16a34a").unwrap_or(Color::BLACK),
            warning: color::hex("#d97706").unwrap_or(Color::BLACK),
            composer: color::hex("#ffffff").unwrap_or(Color::WHITE),
        }
    }
}

pub fn status_color(status: &str, p: &Palette) -> Color {
    match status {
        "preparing" | "starting" => p.warning,
        "running" => p.success,
        "waiting" => p.warning,
        "failed" | "error" => p.danger,
        "cancelled" | "interrupted" => p.text_faint,
        _ => p.text_faint,
    }
}

pub fn status_label(status: &str) -> &str {
    match status {
        "" | "idle" => "Idle",
        "preparing" => "Preparing",
        "starting" => "Starting",
        "running" => "Running",
        "waiting" => "Waiting",
        "completed" => "Done",
        "failed" => "Failed",
        "cancelled" => "Cancelled",
        "interrupted" => "Interrupted",
        other => other,
    }
}
