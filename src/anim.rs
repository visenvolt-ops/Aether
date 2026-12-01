//! Ключевые кадры и кривые плавности.
use serde::{Deserialize, Serialize};

pub const KEY_EPS: f32 = 0.008;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ease {
    Linear,
    In,
    Out,
    InOut,
    Hold,
}

impl Ease {
    pub const ALL: [Ease; 5] = [Ease::Linear, Ease::In, Ease::Out, Ease::InOut, Ease::Hold];

    pub fn name(self) -> &'static str {
        match self {
            Ease::Linear => "Линейная",
            Ease::In => "Разгон",
            Ease::Out => "Торможение",
            Ease::InOut => "Плавная",
            Ease::Hold => "Ступенька",
        }
    }

    pub fn apply(self, u: f32) -> f32 {
        match self {
            Ease::Linear => u,
            Ease::In => u * u * u,
            Ease::Out => 1.0 - (1.0 - u).powi(3),
            Ease::InOut => {
                if u < 0.5 {
                    4.0 * u * u * u
                } else {
                    1.0 - (-2.0 * u + 2.0).powi(3) * 0.5
                }
            }
            Ease::Hold => 0.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Keyframe {
    pub t: f32,
    pub v: f32,
    pub ease: Ease,
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub keys: Vec<Keyframe>,
}

impl Track {
    pub fn eval(&self, t: f32, base: f32) -> f32 {
        let k = &self.keys;
        if k.is_empty() {
            return base;
        }
        if t <= k[0].t {
            return k[0].v;
        }
        let last = k[k.len() - 1];
        if t >= last.t {
            return last.v;
        }
        for i in 0..k.len() - 1 {
            let (a, b) = (k[i], k[i + 1]);
            if t >= a.t && t < b.t {
                let u = (t - a.t) / (b.t - a.t).max(1e-6);
                return a.v + (b.v - a.v) * a.ease.apply(u);
            }
        }
        last.v
    }

    pub fn key_at(&self, t: f32) -> Option<usize> {
        self.keys.iter().position(|k| (k.t - t).abs() < KEY_EPS)
    }

    pub fn set_key(&mut self, t: f32, v: f32, ease: Ease) {
        if let Some(i) = self.key_at(t) {
            self.keys[i].v = v;
        } else {
            let pos = self.keys.iter().position(|k| k.t > t).unwrap_or(self.keys.len());
            self.keys.insert(pos, Keyframe { t, v, ease });
        }
    }

    pub fn remove_at(&mut self, t: f32) {
        self.keys.retain(|k| (k.t - t).abs() >= KEY_EPS);
    }
}
