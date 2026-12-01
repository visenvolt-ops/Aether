//! Аффинные преобразования 2×3 и геометрия точек.
use eframe::egui::{vec2, Vec2};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct M {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub e: f32,
    pub f: f32,
}

impl M {
    pub const ID: M = M { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0 };

    /// Масштаб, затем поворот (радианы), затем перенос.
    pub fn trs(x: f32, y: f32, rot: f32, sx: f32, sy: f32) -> M {
        let (s, c) = rot.sin_cos();
        M { a: c * sx, b: s * sx, c: -s * sy, d: c * sy, e: x, f: y }
    }

    /// self ∘ o: сначала применяется o, потом self.
    pub fn mul(self, o: M) -> M {
        M {
            a: self.a * o.a + self.c * o.b,
            b: self.b * o.a + self.d * o.b,
            c: self.a * o.c + self.c * o.d,
            d: self.b * o.c + self.d * o.d,
            e: self.a * o.e + self.c * o.f + self.e,
            f: self.b * o.e + self.d * o.f + self.f,
        }
    }

    pub fn apply(self, p: Vec2) -> Vec2 {
        vec2(self.a * p.x + self.c * p.y + self.e, self.b * p.x + self.d * p.y + self.f)
    }

    pub fn apply_vec(self, v: Vec2) -> Vec2 {
        vec2(self.a * v.x + self.c * v.y, self.b * v.x + self.d * v.y)
    }

    pub fn inverse(self) -> M {
        let det = self.a * self.d - self.b * self.c;
        if det.abs() < 1e-12 {
            return M::ID;
        }
        let (a, b, c, d) = (self.d / det, -self.b / det, -self.c / det, self.a / det);
        M { a, b, c, d, e: -(a * self.e + c * self.f), f: -(b * self.e + d * self.f) }
    }
}

/// Точка внутри простого многоугольника (правило чётности).
pub fn point_in_poly(p: Vec2, poly: &[Vec2]) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let (a, b) = (poly[i], poly[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Расстояние от точки до отрезка.
pub fn dist_seg(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let l2 = (ab.x * ab.x + ab.y * ab.y).max(1e-9);
    let t = (((p.x - a.x) * ab.x + (p.y - a.y) * ab.y) / l2).clamp(0.0, 1.0);
    (p - (a + ab * t)).length()
}
