//! Модель проекта: слои, свойства, преобразования.
//! Новое: группировка, компоненты, произвольные узлы, Figma-подобный узловой редактор.

use crate::anim::{Ease, Track};
use crate::effects::Effects;
use crate::shapes::{self, Gen, Geometry, Preset};
use eframe::egui::{vec2, Color32, Vec2};
use serde::{Deserialize, Serialize};

pub const NPROPS: usize = 6;
pub const P_X: usize = 0;
pub const P_Y: usize = 1;
pub const P_W: usize = 2;
pub const P_H: usize = 3;
pub const P_ROT: usize = 4;
pub const P_OP: usize = 5;

pub const PROP_NAMES: [&str; NPROPS] = ["X", "Y", "Ширина", "Высота", "Поворот", "Прозрачн."];

/// Узел на контуре (для Figma-подобного pen tool).
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub pos: [f32; 2],
    pub cp_in: [f32; 2],   // контрольная точка входящей кривой
    pub cp_out: [f32; 2],  // контрольная точка исходящей кривой
    pub smooth: bool,      // зеркальные ручки
}

impl Node {
    pub fn pos(&self) -> Vec2 { vec2(self.pos[0], self.pos[1]) }
    pub fn cp_in(&self) -> Vec2 { vec2(self.cp_in[0], self.cp_in[1]) }
    pub fn cp_out(&self) -> Vec2 { vec2(self.cp_out[0], self.cp_out[1]) }
    pub fn new(p: Vec2) -> Self {
        Node { pos: [p.x, p.y], cp_in: [p.x - 30.0, p.y], cp_out: [p.x + 30.0, p.y], smooth: true }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct NodePath {
    pub nodes: Vec<Node>,
    pub closed: bool,
}

impl NodePath {
    /// Строит Geometry из сплайна (Cubic Bezier → линейная аппроксимация + триангуляция).
    pub fn build(&self) -> Geometry {
        let n = self.nodes.len();
        if n < 2 { return Geometry::default(); }
        let steps = 24usize;
        let segs = if self.closed { n } else { n - 1 };
        let mut pts: Vec<Vec2> = Vec::new();
        for s in 0..segs {
            let a = &self.nodes[s];
            let b = &self.nodes[(s + 1) % n];
            for k in 0..steps {
                let t = k as f32 / steps as f32;
                let u = 1.0 - t;
                let p = a.pos() * (u*u*u)
                    + a.cp_out() * (3.0*u*u*t)
                    + b.cp_in() * (3.0*u*t*t)
                    + b.pos() * (t*t*t);
                pts.push(p);
            }
        }
        if self.closed {
            crate::shapes::build_from_contour(pts)
        } else {
            Geometry { verts: pts.clone(), tris: Vec::new(), outlines: vec![pts], half: vec2(1.0, 1.0) }
        }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub enum LayerKind {
    Shape,
    NodePath,  // произвольный контур
    Group,     // группа (дочерние в children)
    Comp,      // компонент-экземпляр (ссылка на comp_id)
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct RasterImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub id: u64,
    pub name: String,
    pub kind: LayerKind,
    pub gen: Gen,
    pub params: [f32; 3],
    #[serde(skip)]
    pub geo: Geometry,
    pub path: NodePath,
    pub base: [f32; NPROPS],
    pub tracks: [Track; NPROPS],
    #[serde(with = "crate::ser::col")]
    pub fill: Color32,
    #[serde(with = "crate::ser::col")]
    pub stroke: Color32,
    pub stroke_w: f32,
    pub visible: bool,
    pub locked: bool,
    pub t_in: f32,
    pub t_out: f32,
    pub effects: Effects,
    pub children: Vec<Layer>,   // для GroupLayer
    pub comp_id: u64,           // для Comp
    #[serde(default)]
    pub raster: Option<RasterImage>,
}

impl Layer {
    pub fn new_shape(pr: &Preset, name: String, center: Vec2, color: Color32, dur: f32, id: u64) -> Layer {
        let mut base = [0.0f32; NPROPS];
        base[P_X] = center.x; base[P_Y] = center.y;
        base[P_W] = 300.0; base[P_H] = 300.0;
        base[P_ROT] = pr.rot; base[P_OP] = 1.0;
        Layer {
            id, name, kind: LayerKind::Shape,
            gen: pr.kind, params: pr.p,
            geo: shapes::build(pr.kind, pr.p),
            path: NodePath::default(), base,
            tracks: std::array::from_fn(|_| Track::default()),
            fill: color, stroke: Color32::WHITE, stroke_w: 0.0,
            visible: true, locked: false,
            t_in: 0.0, t_out: dur,
            effects: Effects::default(),
            children: Vec::new(), comp_id: 0, raster: None,
        }
    }

    pub fn new_path(name: String, center: Vec2, dur: f32, id: u64) -> Layer {
        let mut base = [0.0f32; NPROPS];
        base[P_X] = center.x; base[P_Y] = center.y;
        base[P_W] = 1.0; base[P_H] = 1.0; base[P_OP] = 1.0;
        Layer {
            id, name, kind: LayerKind::NodePath,
            gen: Gen::Ellipse, params: [0.0;3],
            geo: Geometry::default(), path: NodePath::default(), base,
            tracks: std::array::from_fn(|_| Track::default()),
            fill: Color32::from_rgb(80, 160, 255), stroke: Color32::WHITE, stroke_w: 2.0,
            visible: true, locked: false, t_in: 0.0, t_out: dur,
            effects: Effects::default(), children: Vec::new(), comp_id: 0, raster: None,
        }
    }

    pub fn rebuild_geo(&mut self) {
        if self.raster.is_some() {
            self.geo = Geometry {
                verts: vec![vec2(-1.0,-1.0), vec2(1.0,-1.0), vec2(1.0,1.0), vec2(-1.0,1.0)],
                tris: vec![0,1,2,0,2,3],
                outlines: vec![vec![vec2(-1.0,-1.0),vec2(1.0,-1.0),vec2(1.0,1.0),vec2(-1.0,1.0)]],
                half: vec2(1.0,1.0),
            };
            return;
        }
        match self.kind {
            LayerKind::Shape => { self.geo = shapes::build(self.gen, self.params); }
            LayerKind::NodePath => { self.geo = self.path.build(); }
            _ => {}
        }
    }

    pub fn value(&self, p: usize, t: f32) -> f32 { self.tracks[p].eval(t, self.base[p]) }

    pub fn set_value(&mut self, p: usize, t: f32, v: f32, ease: Ease) {
        if self.tracks[p].keys.is_empty() { self.base[p] = v; }
        else { self.tracks[p].set_key(t, v, ease); }
    }

    pub fn toggle_key(&mut self, p: usize, t: f32, ease: Ease) {
        let v = self.value(p, t);
        if self.tracks[p].key_at(t).is_some() {
            self.tracks[p].remove_at(t);
            if self.tracks[p].keys.is_empty() { self.base[p] = v; }
        } else { self.tracks[p].set_key(t, v, ease); }
    }

    pub fn remove_keys_at(&mut self, t: f32) {
        for p in 0..NPROPS {
            let v = self.value(p, t);
            self.tracks[p].remove_at(t);
            if self.tracks[p].keys.is_empty() { self.base[p] = v; }
        }
    }

    pub fn alive_at(&self, t: f32) -> bool { self.visible && t >= self.t_in && t <= self.t_out }

    pub fn all_key_times(&self) -> Vec<f32> {
        let mut v: Vec<f32> = Vec::new();
        for tr in &self.tracks {
            for k in &tr.keys {
                if !v.iter().any(|&x| (x - k.t).abs() < crate::anim::KEY_EPS) { v.push(k.t); }
            }
        }
        v
    }

    pub fn hit(&self, t: f32, pc: Vec2) -> bool {
        let xf = Xf::at(self, t);
        let q = xf.to_local(pc);
        let hx = self.geo.half.x * xf.w.abs() * 0.5;
        let hy = self.geo.half.y * xf.h.abs() * 0.5;
        q.x.abs() <= hx && q.y.abs() <= hy
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Xf { pub c: Vec2, pub w: f32, pub h: f32, pub rot: f32 }

impl Xf {
    pub fn at(l: &Layer, t: f32) -> Xf {
        Xf { c: vec2(l.value(P_X,t), l.value(P_Y,t)), w: l.value(P_W,t), h: l.value(P_H,t), rot: l.value(P_ROT,t).to_radians() }
    }
    pub fn to_canvas(&self, q: Vec2) -> Vec2 {
        let (s,c) = self.rot.sin_cos();
        vec2(self.c.x + q.x*c - q.y*s, self.c.y + q.x*s + q.y*c)
    }
    pub fn to_local(&self, p: Vec2) -> Vec2 {
        let d = p - self.c; let (s,c) = self.rot.sin_cos();
        vec2(d.x*c + d.y*s, -d.x*s + d.y*c)
    }
}

/// Вся сцена — стек слоёв + метаданные.
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Scene {
    pub layers: Vec<Layer>,
    #[serde(with = "crate::ser::v2")]
    pub canvas_size: Vec2,
    pub fps: f32,
    pub duration: f32,
    pub components: Vec<Layer>,   // мастер-компоненты
}

impl Scene {
    pub fn new() -> Self {
        Scene { layers: Vec::new(), canvas_size: vec2(1920.0, 1080.0), fps: 30.0, duration: 5.0, components: Vec::new() }
    }

    pub fn layer_by_id(&self, id: u64) -> Option<&Layer> { self.layers.iter().find(|l| l.id == id) }
    pub fn layer_by_id_mut(&mut self, id: u64) -> Option<&mut Layer> { self.layers.iter_mut().find(|l| l.id == id) }
}
