//! Эффекты слоя: тени, свечение, обводка, размытие (CPU-приближение).

use serde::{Deserialize, Serialize};
use eframe::egui::Color32;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Shadow {
    pub enabled: bool,
    #[serde(with = "crate::ser::col")]
    pub color: Color32,
    pub dx: f32,
    pub dy: f32,
    pub blur: f32,
    pub opacity: f32,
}

impl Default for Shadow {
    fn default() -> Self {
        Shadow { enabled: false, color: Color32::BLACK, dx: 4.0, dy: 4.0, blur: 8.0, opacity: 0.7 }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Glow {
    pub enabled: bool,
    #[serde(with = "crate::ser::col")]
    pub color: Color32,
    pub radius: f32,
    pub opacity: f32,
}

impl Default for Glow {
    fn default() -> Self {
        Glow { enabled: false, color: Color32::from_rgb(80, 160, 255), radius: 20.0, opacity: 0.9 }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub enum BlendMode {
    Normal,
    Add,
    Multiply,
    Screen,
}

impl BlendMode {
    pub const ALL: [BlendMode; 4] = [BlendMode::Normal, BlendMode::Add, BlendMode::Multiply, BlendMode::Screen];
    pub fn name(&self) -> &'static str {
        match self {
            BlendMode::Normal => "Обычный",
            BlendMode::Add => "Сложение",
            BlendMode::Multiply => "Умножение",
            BlendMode::Screen => "Экран",
        }
    }
    /// Смешать два нормализованных float-цвета [0..1].
    pub fn blend(&self, src: [f32; 3], dst: [f32; 3]) -> [f32; 3] {
        match self {
            BlendMode::Normal => src,
            BlendMode::Add => [
                (src[0] + dst[0]).min(1.0),
                (src[1] + dst[1]).min(1.0),
                (src[2] + dst[2]).min(1.0),
            ],
            BlendMode::Multiply => [src[0] * dst[0], src[1] * dst[1], src[2] * dst[2]],
            BlendMode::Screen => [
                1.0 - (1.0 - src[0]) * (1.0 - dst[0]),
                1.0 - (1.0 - src[1]) * (1.0 - dst[1]),
                1.0 - (1.0 - src[2]) * (1.0 - dst[2]),
            ],
        }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Effects {
    pub shadow: Shadow,
    pub glow: Glow,
    pub blend: BlendMode,
    /// Общий масштаб скорости (0.5 = вдвое медленнее, 2.0 = вдвое быстрее).
    pub time_scale: f32,
}

impl Default for Effects {
    fn default() -> Self {
        Effects {
            shadow: Shadow::default(),
            glow: Glow::default(),
            blend: BlendMode::Normal,
            time_scale: 1.0,
        }
    }
}
