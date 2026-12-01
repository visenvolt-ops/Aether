//! Процедурная библиотека фигур (66 пресетов, 17 генераторов).
//! Новое: контуры Bezier-сплайнов, текстовые фигуры, многоугольник-произвольный (узловой редактор).

use eframe::egui::{vec2, Vec2};
use serde::{Deserialize, Serialize};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, PartialEq, Default)]
pub struct Geometry {
    pub verts: Vec<Vec2>,
    pub tris: Vec<u32>,
    pub outlines: Vec<Vec<Vec2>>,
    pub half: Vec2,
}

#[derive(Clone, Copy, PartialEq)]
pub struct ParamInfo {
    pub label: &'static str,
    pub min: f32,
    pub max: f32,
    pub int: bool,
}

const NONE: ParamInfo = ParamInfo { label: "", min: 0.0, max: 1.0, int: false };
const fn pf(label: &'static str, min: f32, max: f32) -> ParamInfo { ParamInfo { label, min, max, int: false } }
const fn pn(label: &'static str, min: f32, max: f32) -> ParamInfo { ParamInfo { label, min, max, int: true } }

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gen {
    Polygon, Star, RoundRect, Ellipse, Gear, Flower, Pie,
    Quad, Arrow, Chevron, Plus, Heart, Bolt, Drop, Moon, Bubble, Wave,
}

impl Gen {
    pub fn info(self) -> [ParamInfo; 3] {
        use Gen::*;
        match self {
            Polygon   => [pn("Стороны",3.0,12.0), NONE, pf("Отверстие",0.0,0.9)],
            Star      => [pn("Лучи",3.0,24.0), pf("Глубина",0.1,0.95), pf("Отверстие",0.0,0.9)],
            RoundRect => [pf("Скругление",0.0,1.0), pf("Ширина",0.2,3.0), NONE],
            Ellipse   => [pf("Ширина",0.2,1.0), NONE, pf("Отверстие",0.0,0.92)],
            Gear      => [pn("Зубцы",5.0,32.0), pf("Высота зуба",0.05,0.4), pf("Отверстие",0.0,0.8)],
            Flower    => [pn("Лепестки",3.0,16.0), pf("Глубина",0.05,0.6), pf("Отверстие",0.0,0.8)],
            Pie       => [pf("Угол",20.0,360.0), pf("Внутр. радиус",0.0,0.92), NONE],
            Quad      => [pf("Верх",0.1,1.0), pf("Сдвиг",-1.0,1.0), NONE],
            Arrow     => [pf("Голова",0.2,0.9), pf("Толщина",0.1,0.8), NONE],
            Chevron   => [pf("Толщина",0.3,1.0), NONE, NONE],
            Plus      => [pf("Толщина",0.15,0.8), NONE, NONE],
            Heart     => [NONE, NONE, NONE],
            Bolt      => [NONE, NONE, NONE],
            Drop      => [pf("Острота",0.5,3.0), NONE, NONE],
            Moon      => [pf("Смещение",0.2,1.6), pf("Радиус выреза",0.5,1.0), NONE],
            Bubble    => [pf("Скругление",0.0,0.8), NONE, NONE],
            Wave      => [pf("Амплитуда",0.05,0.6), pf("Частота",0.5,4.0), pf("Толщина",0.1,0.8)],
        }
    }
}

pub fn build(kind: Gen, p: [f32; 3]) -> Geometry {
    let g = match kind {
        Gen::Polygon => {
            let n = p[0].round().max(3.0) as usize;
            let s: Vec<(f32,f32)> = (0..n).map(|i| (-FRAC_PI_2 + TAU * i as f32 / n as f32, 1.0)).collect();
            polar(&s, p[2])
        }
        Gen::Star => {
            let n = p[0].round().max(3.0) as usize;
            let s: Vec<(f32,f32)> = (0..2*n).map(|i| {
                let r = if i % 2 == 0 { 1.0 } else { p[1] };
                (-FRAC_PI_2 + PI * i as f32 / n as f32, r)
            }).collect();
            polar(&s, p[2])
        }
        Gen::Ellipse => {
            let mut g = polar(&circle_samples(80), p[2]);
            scale_x(&mut g, p[0]);
            g
        }
        Gen::Gear => {
            let n = p[0].round().max(5.0) as usize;
            let step = TAU / n as f32;
            let rin = 1.0 - p[1];
            let prof = [(0.0f32,rin),(0.12,1.0),(0.38,1.0),(0.5,rin),(0.75,rin)];
            let mut s = Vec::new();
            for i in 0..n {
                let a0 = i as f32 * step - FRAC_PI_2;
                for &(f,r) in prof.iter() { s.push((a0 + f * step, r)); }
            }
            polar(&s, p[2])
        }
        Gen::Flower => {
            let n = p[0].round().max(3.0);
            let d = p[1];
            let cnt = 160;
            let s: Vec<(f32,f32)> = (0..cnt).map(|i| {
                let a = TAU * i as f32 / cnt as f32;
                (a - FRAC_PI_2, 1.0 - d * (1.0 - (n * a).cos()) * 0.5)
            }).collect();
            polar(&s, p[2])
        }
        Gen::RoundRect => {
            let (hx, hy) = (p[1], 1.0f32);
            let short = hx.min(hy);
            let rad = (p[0] * short).min(short);
            let seg = if rad > 0.001 { 10 } else { 1 };
            let corners = [(hx-rad,-(hy-rad),-FRAC_PI_2),(hx-rad,hy-rad,0.0),(-(hx-rad),hy-rad,FRAC_PI_2),(-(hx-rad),-(hy-rad),PI)];
            let mut pts = Vec::new();
            for (cx,cy,a0) in corners {
                for k in 0..=seg {
                    let a = a0 + FRAC_PI_2 * k as f32 / seg as f32;
                    pts.push(vec2(cx + rad * a.cos(), cy + rad * a.sin()));
                }
            }
            pts.dedup_by(|a,b| (*a - *b).length() < 1e-5);
            fan(pts)
        }
        Gen::Pie => {
            let sweep_deg = p[0].clamp(20.0,360.0);
            if sweep_deg >= 359.0 { return finish(polar(&circle_samples(80), p[1])); }
            let sweep = sweep_deg.to_radians();
            let n = ((sweep_deg / 4.0).ceil() as usize).max(4);
            let ang = |k: usize| -sweep*0.5 + sweep * k as f32 / n as f32;
            let outer: Vec<Vec2> = (0..=n).map(|k| { let a = ang(k); vec2(a.cos(), a.sin()) }).collect();
            if p[1] < 0.02 {
                let mut g = Geometry::default();
                g.verts = outer.clone();
                g.verts.push(Vec2::ZERO);
                let c = (n+1) as u32;
                for k in 0..n { g.tris.extend_from_slice(&[k as u32, (k+1) as u32, c]); }
                let mut o = vec![Vec2::ZERO]; o.extend(outer); g.outlines.push(o); g
            } else {
                let inner: Vec<Vec2> = (0..=n).map(|k| { let a = ang(k); vec2(a.cos()*p[1], a.sin()*p[1]) }).collect();
                strip(outer, inner, false)
            }
        }
        Gen::Quad   => poly(vec![vec2(-p[0]+p[1],-1.0),vec2(p[0]+p[1],-1.0),vec2(1.0,1.0),vec2(-1.0,1.0)]),
        Gen::Arrow  => {
            let hx = 1.0 - p[0]*1.6; let st = p[1]*0.5;
            poly(vec![vec2(-1.0,-st),vec2(hx,-st),vec2(hx,-1.0),vec2(1.0,0.0),vec2(hx,1.0),vec2(hx,st),vec2(-1.0,st)])
        }
        Gen::Chevron => {
            let s = p[0];
            poly(vec![vec2(-0.7,-1.0),vec2(-0.7+s,-1.0),vec2(0.7,0.0),vec2(-0.7+s,1.0),vec2(-0.7,1.0),vec2(0.7-s,0.0)])
        }
        Gen::Plus => {
            let t = p[0];
            poly(vec![vec2(-t,-1.0),vec2(t,-1.0),vec2(t,-t),vec2(1.0,-t),vec2(1.0,t),vec2(t,t),vec2(t,1.0),vec2(-t,1.0),vec2(-t,t),vec2(-1.0,t),vec2(-1.0,-t),vec2(-t,-t)])
        }
        Gen::Heart => {
            let n = 72;
            poly((0..n).map(|i| {
                let t = TAU * i as f32 / n as f32;
                vec2(16.0*t.sin().powi(3), -(13.0*t.cos()-5.0*(2.0*t).cos()-2.0*(3.0*t).cos()-(4.0*t).cos()))
            }).collect())
        }
        Gen::Bolt => poly(vec![vec2(0.25,-1.0),vec2(-0.5,0.1),vec2(-0.05,0.1),vec2(-0.3,1.0),vec2(0.55,-0.2),vec2(0.1,-0.2),vec2(0.5,-1.0)]),
        Gen::Drop  => {
            let k = p[0];
            poly((0..64).map(|i| { let t = TAU * i as f32 / 64.0; vec2(t.sin()*(t*0.5).sin().max(0.0).powf(k), -t.cos()) }).collect())
        }
        Gen::Moon => {
            let rho = p[1];
            let d = p[0].clamp((1.0-rho).abs()+0.05, 1.0+rho-0.05);
            let x0 = (d*d+1.0-rho*rho)/(2.0*d);
            let y0 = (1.0-x0*x0).max(1e-4).sqrt();
            let alpha = y0.atan2(x0);
            let beta  = y0.atan2(x0-d);
            let n = 40;
            let mut pts = Vec::new();
            for k in 0..=n { let a = alpha+(TAU-2.0*alpha)*k as f32/n as f32; pts.push(vec2(a.cos(),a.sin())); }
            for k in 1..n  { let ph = (TAU-beta)-(TAU-2.0*beta)*k as f32/n as f32; pts.push(vec2(d+rho*ph.cos(),rho*ph.sin())); }
            poly(pts)
        }
        Gen::Bubble => {
            let (top,bot) = (-0.8f32, 0.45f32);
            let rad = p[0]*0.6; let seg = if rad > 0.001 { 8 } else { 1 };
            let arc = |pts: &mut Vec<Vec2>, cx: f32, cy: f32, a0: f32| {
                for k in 0..=seg { let a = a0+FRAC_PI_2*k as f32/seg as f32; pts.push(vec2(cx+rad*a.cos(),cy+rad*a.sin())); }
            };
            let mut pts = Vec::new();
            arc(&mut pts,1.0-rad,top+rad,-FRAC_PI_2); arc(&mut pts,1.0-rad,bot-rad,0.0);
            pts.push(vec2(0.35,bot)); pts.push(vec2(-0.55,bot+0.6)); pts.push(vec2(-0.1,bot));
            arc(&mut pts,-1.0+rad,bot-rad,FRAC_PI_2); arc(&mut pts,-1.0+rad,top+rad,PI);
            poly(pts)
        }
        Gen::Wave => {
            let (a,f,th) = (p[0],p[1],p[2]);
            let n = 64;
            let top: Vec<Vec2> = (0..=n).map(|k| { let x = -1.0+2.0*k as f32/n as f32; vec2(x, a*(x*PI*f).sin()) }).collect();
            let bot: Vec<Vec2> = top.iter().map(|v| vec2(v.x, v.y+th)).collect();
            strip(top, bot, false)
        }
    };
    finish(g)
}

fn circle_samples(n: usize) -> Vec<(f32,f32)> { (0..n).map(|i| (TAU*i as f32/n as f32,1.0)).collect() }
fn scale_x(g: &mut Geometry, k: f32) { for v in g.verts.iter_mut() { v.x *= k; } for o in g.outlines.iter_mut() { for v in o.iter_mut() { v.x *= k; } } }

fn polar(samples: &[(f32,f32)], hole: f32) -> Geometry {
    let outer: Vec<Vec2> = samples.iter().map(|&(a,r)| vec2(a.cos()*r,a.sin()*r)).collect();
    if hole > 0.01 {
        let min_r = samples.iter().map(|s| s.1).fold(f32::MAX, f32::min);
        let hr = hole * min_r;
        let inner: Vec<Vec2> = samples.iter().map(|&(a,_)| vec2(a.cos()*hr,a.sin()*hr)).collect();
        strip(outer, inner, true)
    } else { fan(outer) }
}

fn fan(outer: Vec<Vec2>) -> Geometry {
    let n = outer.len();
    let mut g = Geometry::default();
    g.verts = outer.clone(); g.verts.push(Vec2::ZERO);
    let c = n as u32;
    for i in 0..n { g.tris.extend_from_slice(&[i as u32, ((i+1)%n) as u32, c]); }
    g.outlines.push(outer); g
}

fn strip(outer: Vec<Vec2>, inner: Vec<Vec2>, closed: bool) -> Geometry {
    let n = outer.len();
    let mut g = Geometry::default();
    g.verts.extend_from_slice(&outer); g.verts.extend_from_slice(&inner);
    let m = if closed { n } else { n-1 };
    for i in 0..m {
        let j = (i+1)%n;
        let (a,b,c,d) = (i as u32, j as u32, (n+j) as u32, (n+i) as u32);
        g.tris.extend_from_slice(&[a,b,c,a,c,d]);
    }
    if closed { g.outlines.push(outer); g.outlines.push(inner); }
    else { let mut o = outer; o.extend(inner.into_iter().rev()); g.outlines.push(o); }
    g
}

fn poly(mut pts: Vec<Vec2>) -> Geometry {
    pts.dedup_by(|a,b| (*a-*b).length() < 1e-5);
    if pts.len() > 1 && (pts[0]-pts[pts.len()-1]).length() < 1e-5 { pts.pop(); }
    let tris = triangulate(&pts);
    Geometry { verts: pts.clone(), tris, outlines: vec![pts], half: Vec2::ZERO }
}

fn cross(a: Vec2, b: Vec2) -> f32 { a.x*b.y - a.y*b.x }
fn signed_area(p: &[Vec2]) -> f32 { let n = p.len(); (0..n).map(|i| cross(p[i],p[(i+1)%n])).sum::<f32>()*0.5 }
fn in_tri(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    let (d1,d2,d3) = (cross(b-a,p-a),cross(c-b,p-b),cross(a-c,p-c));
    let neg = d1<0.0||d2<0.0||d3<0.0; let pos = d1>0.0||d2>0.0||d3>0.0; !(neg&&pos)
}

fn triangulate(poly: &[Vec2]) -> Vec<u32> {
    let n = poly.len();
    if n < 3 { return Vec::new(); }
    let mut idx: Vec<usize> = (0..n).collect();
    if signed_area(poly) < 0.0 { idx.reverse(); }
    let mut out = Vec::with_capacity((n-2)*3);
    while idx.len() > 3 {
        let m = idx.len();
        let mut clipped = false;
        for i in 0..m {
            let (a,b,c) = (idx[(i+m-1)%m], idx[i], idx[(i+1)%m]);
            let (pa,pb,pc) = (poly[a],poly[b],poly[c]);
            if cross(pb-pa,pc-pb) <= 1e-9 { continue; }
            let ok = idx.iter().all(|&k| k==a||k==b||k==c || !in_tri(poly[k],pa,pb,pc));
            if ok { out.extend_from_slice(&[a as u32,b as u32,c as u32]); idx.remove(i); clipped=true; break; }
        }
        if !clipped {
            let (a,b,c) = (idx[idx.len()-1],idx[0],idx[1]);
            out.extend_from_slice(&[a as u32,b as u32,c as u32]); idx.remove(0);
        }
    }
    if idx.len()==3 { out.extend(idx.iter().map(|&i| i as u32)); }
    out
}

fn finish(mut g: Geometry) -> Geometry {
    if g.verts.is_empty() { return g; }
    let (mut lo,mut hi) = (vec2(f32::MAX,f32::MAX),vec2(f32::MIN,f32::MIN));
    for v in &g.verts { lo.x=lo.x.min(v.x); lo.y=lo.y.min(v.y); hi.x=hi.x.max(v.x); hi.y=hi.y.max(v.y); }
    let c = (lo+hi)*0.5;
    let e = ((hi.x-lo.x).max(hi.y-lo.y)*0.5).max(1e-4);
    for v in g.verts.iter_mut() { *v = (*v-c)/e; }
    for o in g.outlines.iter_mut() { for v in o.iter_mut() { *v = (*v-c)/e; } }
    g.half = (hi-lo)*0.5/e; g
}

// ───────── каталог ─────────

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Cat { Basic, Segments, Stars, Arrows, Symbols, Patterns }

impl Cat {
    pub const ALL: [Cat;6] = [Cat::Basic,Cat::Segments,Cat::Stars,Cat::Arrows,Cat::Symbols,Cat::Patterns];
    pub fn name(self) -> &'static str {
        match self { Cat::Basic=>"Основные", Cat::Segments=>"Сегменты", Cat::Stars=>"Звёзды", Cat::Arrows=>"Стрелки", Cat::Symbols=>"Символы", Cat::Patterns=>"Узоры" }
    }
}

pub struct Preset { pub name: &'static str, pub cat: Cat, pub kind: Gen, pub p: [f32;3], pub rot: f32 }
const fn pr(name: &'static str, cat: Cat, kind: Gen, p: [f32;3], rot: f32) -> Preset { Preset{name,cat,kind,p,rot} }

pub static PRESETS: &[Preset] = &[
    pr("Прямоугольник",Cat::Basic,Gen::RoundRect,[0.0,1.7,0.0],0.0),
    pr("Квадрат",Cat::Basic,Gen::RoundRect,[0.0,1.0,0.0],0.0),
    pr("Скруглённый квадрат",Cat::Basic,Gen::RoundRect,[0.35,1.0,0.0],0.0),
    pr("Таблетка",Cat::Basic,Gen::RoundRect,[1.0,2.2,0.0],0.0),
    pr("Круг",Cat::Basic,Gen::Ellipse,[1.0,0.0,0.0],0.0),
    pr("Овал",Cat::Basic,Gen::Ellipse,[0.6,0.0,0.0],0.0),
    pr("Кольцо",Cat::Basic,Gen::Ellipse,[1.0,0.0,0.65],0.0),
    pr("Тонкое кольцо",Cat::Basic,Gen::Ellipse,[1.0,0.0,0.88],0.0),
    pr("Треугольник",Cat::Basic,Gen::Polygon,[3.0,0.0,0.0],0.0),
    pr("Ромб",Cat::Basic,Gen::Polygon,[4.0,0.0,0.0],0.0),
    pr("Пятиугольник",Cat::Basic,Gen::Polygon,[5.0,0.0,0.0],0.0),
    pr("Шестиугольник",Cat::Basic,Gen::Polygon,[6.0,0.0,0.0],0.0),
    pr("Семиугольник",Cat::Basic,Gen::Polygon,[7.0,0.0,0.0],0.0),
    pr("Восьмиугольник",Cat::Basic,Gen::Polygon,[8.0,0.0,0.0],0.0),
    pr("Десятиугольник",Cat::Basic,Gen::Polygon,[10.0,0.0,0.0],0.0),
    pr("Шестиугольная рамка",Cat::Basic,Gen::Polygon,[6.0,0.0,0.62],0.0),
    pr("Трапеция",Cat::Basic,Gen::Quad,[0.5,0.0,0.0],0.0),
    pr("Параллелограмм",Cat::Basic,Gen::Quad,[1.0,0.5,0.0],0.0),
    pr("Прямоугольный треугольник",Cat::Basic,Gen::Quad,[0.1,-0.9,0.0],0.0),
    pr("Полукруг",Cat::Segments,Gen::Pie,[180.0,0.0,0.0],-90.0),
    pr("Четверть круга",Cat::Segments,Gen::Pie,[90.0,0.0,0.0],-45.0),
    pr("Сектор 60°",Cat::Segments,Gen::Pie,[60.0,0.0,0.0],0.0),
    pr("Пакман",Cat::Segments,Gen::Pie,[300.0,0.0,0.0],180.0),
    pr("Пирог",Cat::Segments,Gen::Pie,[270.0,0.0,0.0],135.0),
    pr("Дуга",Cat::Segments,Gen::Pie,[200.0,0.85,0.0],-90.0),
    pr("Полукольцо",Cat::Segments,Gen::Pie,[180.0,0.55,0.0],-90.0),
    pr("Арка",Cat::Segments,Gen::Pie,[300.0,0.7,0.0],90.0),
    pr("Звезда 4",Cat::Stars,Gen::Star,[4.0,0.38,0.0],0.0),
    pr("Звезда 5",Cat::Stars,Gen::Star,[5.0,0.5,0.0],0.0),
    pr("Звезда 6",Cat::Stars,Gen::Star,[6.0,0.55,0.0],0.0),
    pr("Звезда 8",Cat::Stars,Gen::Star,[8.0,0.62,0.0],0.0),
    pr("Острая звезда",Cat::Stars,Gen::Star,[5.0,0.36,0.0],0.0),
    pr("Взрыв 12",Cat::Stars,Gen::Star,[12.0,0.78,0.0],0.0),
    pr("Взрыв 20",Cat::Stars,Gen::Star,[20.0,0.84,0.0],0.0),
    pr("Печать",Cat::Stars,Gen::Star,[16.0,0.92,0.0],0.0),
    pr("Звёздная рамка",Cat::Stars,Gen::Star,[5.0,0.5,0.35],0.0),
    pr("Стрелка вправо",Cat::Arrows,Gen::Arrow,[0.5,0.3,0.0],0.0),
    pr("Стрелка влево",Cat::Arrows,Gen::Arrow,[0.5,0.3,0.0],180.0),
    pr("Стрелка вверх",Cat::Arrows,Gen::Arrow,[0.5,0.3,0.0],-90.0),
    pr("Стрелка вниз",Cat::Arrows,Gen::Arrow,[0.5,0.3,0.0],90.0),
    pr("Толстая стрелка",Cat::Arrows,Gen::Arrow,[0.6,0.6,0.0],0.0),
    pr("Шеврон вправо",Cat::Arrows,Gen::Chevron,[0.55,0.0,0.0],0.0),
    pr("Шеврон влево",Cat::Arrows,Gen::Chevron,[0.55,0.0,0.0],180.0),
    pr("Шеврон вверх",Cat::Arrows,Gen::Chevron,[0.55,0.0,0.0],-90.0),
    pr("Шеврон вниз",Cat::Arrows,Gen::Chevron,[0.55,0.0,0.0],90.0),
    pr("Сердце",Cat::Symbols,Gen::Heart,[0.0,0.0,0.0],0.0),
    pr("Молния",Cat::Symbols,Gen::Bolt,[0.0,0.0,0.0],0.0),
    pr("Капля",Cat::Symbols,Gen::Drop,[1.0,0.0,0.0],0.0),
    pr("Острая капля",Cat::Symbols,Gen::Drop,[2.0,0.0,0.0],0.0),
    pr("Луна",Cat::Symbols,Gen::Moon,[0.55,0.85,0.0],0.0),
    pr("Тонкий месяц",Cat::Symbols,Gen::Moon,[0.35,0.9,0.0],0.0),
    pr("Плюс",Cat::Symbols,Gen::Plus,[0.3,0.0,0.0],0.0),
    pr("Тонкий плюс",Cat::Symbols,Gen::Plus,[0.15,0.0,0.0],0.0),
    pr("Крест",Cat::Symbols,Gen::Plus,[0.3,0.0,0.0],45.0),
    pr("Облачко речи",Cat::Symbols,Gen::Bubble,[0.5,0.0,0.0],0.0),
    pr("Квадратное облачко",Cat::Symbols,Gen::Bubble,[0.08,0.0,0.0],0.0),
    pr("Шестерня 8",Cat::Patterns,Gen::Gear,[8.0,0.2,0.35],0.0),
    pr("Шестерня 12",Cat::Patterns,Gen::Gear,[12.0,0.16,0.4],0.0),
    pr("Шестерня 20",Cat::Patterns,Gen::Gear,[20.0,0.1,0.55],0.0),
    pr("Цветок 5",Cat::Patterns,Gen::Flower,[5.0,0.35,0.0],0.0),
    pr("Цветок 8",Cat::Patterns,Gen::Flower,[8.0,0.25,0.0],0.0),
    pr("Клевер",Cat::Patterns,Gen::Flower,[4.0,0.55,0.0],0.0),
    pr("Ромашка",Cat::Patterns,Gen::Flower,[12.0,0.2,0.2],0.0),
    pr("Волна",Cat::Patterns,Gen::Wave,[0.25,1.5,0.3],0.0),
    pr("Тонкая волна",Cat::Patterns,Gen::Wave,[0.3,2.0,0.12],0.0),
    pr("Частая волна",Cat::Patterns,Gen::Wave,[0.2,4.0,0.2],0.0),
];

/// Строит Geometry из замкнутого контура (используется NodePath).
pub fn build_from_contour(pts: Vec<Vec2>) -> Geometry {
    let tris = crate::shapes::triangulate_pub(&pts);
    let mut g = Geometry { verts: pts.clone(), tris, outlines: vec![pts], half: Vec2::ZERO };
    crate::shapes::finish_pub(&mut g);
    g
}

/// Публичные обёртки для triangulate/finish (NodePath их вызывает из model.rs).
pub fn triangulate_pub(pts: &[Vec2]) -> Vec<u32> { triangulate(pts) }
pub fn finish_pub(g: &mut Geometry) {
    if g.verts.is_empty() { return; }
    let (mut lo,mut hi) = (vec2(f32::MAX,f32::MAX),vec2(f32::MIN,f32::MIN));
    for v in &g.verts { lo.x=lo.x.min(v.x); lo.y=lo.y.min(v.y); hi.x=hi.x.max(v.x); hi.y=hi.y.max(v.y); }
    let c=(lo+hi)*0.5;
    let e=((hi.x-lo.x).max(hi.y-lo.y)*0.5).max(1e-4);
    for v in g.verts.iter_mut() { *v=(*v-c)/e; }
    for o in g.outlines.iter_mut() { for v in o.iter_mut() { *v=(*v-c)/e; } }
    g.half=(hi-lo)*0.5/e;
}
