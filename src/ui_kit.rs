//! UI-кит: скевоморфизм/Frutiger Aero, без Material, без пастели.
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontId, Mesh, Painter, Pos2, Rect,
    Response, RichText, Rounding, Sense, Shape, Stroke, Ui, Vec2,
};

pub fn rgb(r: u8, g: u8, b: u8) -> Color32 { Color32::from_rgb(r, g, b) }
pub fn lighten(c: Color32, t: f32) -> Color32 { c.lerp_to_gamma(Color32::WHITE, t) }
pub fn darken(c: Color32, t: f32) -> Color32 { c.lerp_to_gamma(Color32::BLACK, t) }
pub fn mul_alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (c.a() as f32 * a.clamp(0.0,1.0)) as u8)
}

pub fn apply_theme(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill        = rgb(24,29,38);
    v.window_fill       = rgb(30,36,46);
    v.extreme_bg_color  = rgb(14,17,23);
    v.override_text_color = Some(rgb(224,232,242));
    v.selection.bg_fill = rgb(20,120,230);
    v.selection.stroke  = Stroke::new(1.0, Color32::WHITE);
    let r = Rounding::same(5.0);
    for w in [&mut v.widgets.noninteractive,&mut v.widgets.inactive,&mut v.widgets.hovered,&mut v.widgets.active,&mut v.widgets.open] {
        w.rounding = r;
    }
    v.widgets.inactive.bg_fill      = rgb(46,55,69);
    v.widgets.inactive.weak_bg_fill = rgb(46,55,69);
    v.widgets.hovered.bg_fill       = rgb(62,75,94);
    v.widgets.hovered.weak_bg_fill  = rgb(62,75,94);
    v.widgets.active.bg_fill        = rgb(20,120,230);
    v.widgets.active.weak_bg_fill   = rgb(20,120,230);
    ctx.set_visuals(v);
    let mut s = (*ctx.style()).clone();
    s.spacing.item_spacing = vec2(8.0,6.0);
    s.spacing.slider_width = 110.0;
    ctx.set_style(s);
}

pub fn vgrad(p: &Painter, r: Rect, top: Color32, bot: Color32) {
    let mut m = Mesh::default();
    m.colored_vertex(r.left_top(), top);
    m.colored_vertex(r.right_top(), top);
    m.colored_vertex(r.right_bottom(), bot);
    m.colored_vertex(r.left_bottom(), bot);
    m.add_triangle(0,1,2); m.add_triangle(0,2,3);
    p.add(Shape::mesh(m));
}

pub fn panel_bg(ui: &Ui) {
    let r = ui.max_rect(); let p = ui.painter();
    vgrad(p, r, rgb(40,49,64), rgb(21,26,35));
    p.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::from_black_alpha(180)));
    p.line_segment([r.left_top()+vec2(1.0,1.5), r.right_top()+vec2(-1.0,1.5)], Stroke::new(1.0, Color32::from_white_alpha(28)));
}

pub fn section(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(text).strong().size(14.0).color(rgb(120,200,255)));
    ui.add_space(2.0);
}

#[derive(Clone, Copy)]
pub enum Icon { Play, Pause, ToStart, Diamond(bool), Eye(bool), Up, Down, Close, Lock(bool), Link, Pen, Group }

pub fn paint_icon(p: &Painter, c: Pos2, s: f32, icon: Icon, col: Color32) {
    let poly = |pts: Vec<Pos2>| { p.add(Shape::convex_polygon(pts, col, Stroke::NONE)); };
    let st = Stroke::new(1.6, col);
    match icon {
        Icon::Play => poly(vec![pos2(c.x-s*0.6,c.y-s*0.9),pos2(c.x-s*0.6,c.y+s*0.9),pos2(c.x+s*0.9,c.y)]),
        Icon::Pause => { for dx in [-0.45f32,0.45] { p.rect_filled(Rect::from_center_size(pos2(c.x+dx*s,c.y),vec2(s*0.55,s*1.7)),1.0,col); } }
        Icon::ToStart => {
            p.rect_filled(Rect::from_center_size(pos2(c.x-s*0.75,c.y),vec2(s*0.3,s*1.7)),1.0,col);
            poly(vec![pos2(c.x+s*0.9,c.y-s*0.9),pos2(c.x+s*0.9,c.y+s*0.9),pos2(c.x-s*0.4,c.y)]);
        }
        Icon::Diamond(filled) => {
            let pts = vec![pos2(c.x,c.y-s),pos2(c.x+s,c.y),pos2(c.x,c.y+s),pos2(c.x-s,c.y)];
            if filled { poly(pts); } else { p.add(Shape::closed_line(pts, Stroke::new(1.5,col))); }
        }
        Icon::Eye(on) => {
            let c2 = if on { col } else { Color32::from_gray(110) };
            p.circle_stroke(c, s, Stroke::new(1.6,c2));
            if on { p.circle_filled(c, s*0.45, c2); }
        }
        Icon::Up   => poly(vec![pos2(c.x-s,c.y+s*0.5),pos2(c.x+s,c.y+s*0.5),pos2(c.x,c.y-s*0.7)]),
        Icon::Down => poly(vec![pos2(c.x-s,c.y-s*0.5),pos2(c.x+s,c.y-s*0.5),pos2(c.x,c.y+s*0.7)]),
        Icon::Close => {
            p.line_segment([pos2(c.x-s*0.7,c.y-s*0.7),pos2(c.x+s*0.7,c.y+s*0.7)],st);
            p.line_segment([pos2(c.x+s*0.7,c.y-s*0.7),pos2(c.x-s*0.7,c.y+s*0.7)],st);
        }
        Icon::Lock(locked) => {
            p.rect_filled(Rect::from_center_size(pos2(c.x,c.y+s*0.3),vec2(s*1.4,s*1.0)),2.0,col);
            let arc_st = Stroke::new(1.6,col);
            let rise = if locked { 0.6 } else { 0.3 };
            let pts: Vec<Pos2> = (0..=12).map(|i| {
                let a = std::f32::consts::PI * i as f32 / 12.0;
                pos2(c.x + s*0.5*a.cos(), c.y - s*0.3 - s*rise*a.sin())
            }).collect();
            p.add(Shape::line(pts, arc_st));
        }
        Icon::Link => {
            p.line_segment([pos2(c.x-s,c.y),pos2(c.x+s,c.y)],st);
            p.circle_stroke(pos2(c.x-s*0.5,c.y),s*0.5,Stroke::new(1.4,col));
            p.circle_stroke(pos2(c.x+s*0.5,c.y),s*0.5,Stroke::new(1.4,col));
        }
        Icon::Pen => {
            p.line_segment([pos2(c.x-s,c.y+s),pos2(c.x+s,c.y-s)],st);
            p.circle_filled(pos2(c.x+s,c.y-s),s*0.4,col);
        }
        Icon::Group => {
            p.rect_stroke(Rect::from_center_size(pos2(c.x,c.y),vec2(s*1.6,s*1.2)),2.0,Stroke::new(1.4,col));
            p.rect_stroke(Rect::from_center_size(pos2(c.x+s*0.4,c.y+s*0.4),vec2(s,s*0.7)),1.0,Stroke::new(1.0,col));
        }
    }
}

fn gloss_base(ui: &mut Ui, size: Vec2, active: bool) -> (Rect, Response) {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let (mut top, mut bot) = if active { (rgb(96,192,255),rgb(8,104,214)) } else { (rgb(98,110,126),rgb(40,48,60)) };
        if resp.hovered() { top = lighten(top,0.12); bot = lighten(bot,0.12); }
        if resp.is_pointer_button_down_on() { top = darken(top,0.25); bot = darken(bot,0.2); }
        let r = 6.0;
        p.rect_filled(rect, r, bot);
        let upper = Rect::from_min_max(rect.min, pos2(rect.max.x, rect.center().y));
        p.rect_filled(upper, Rounding{nw:r,ne:r,sw:0.0,se:0.0}, top);
        p.rect_stroke(rect, r, Stroke::new(1.0, Color32::from_black_alpha(200)));
        p.line_segment([pos2(rect.left()+r,rect.top()+1.5),pos2(rect.right()-r,rect.top()+1.5)], Stroke::new(1.0, Color32::from_white_alpha(70)));
    }
    (rect, resp)
}

pub fn icon_button(ui: &mut Ui, icon: Icon, size: Vec2, active: bool) -> Response {
    let (rect, resp) = gloss_base(ui, size, active);
    let s = size.x.min(size.y) * 0.28;
    paint_icon(ui.painter(), rect.center(), s, icon, Color32::WHITE);
    resp
}

pub fn text_button(ui: &mut Ui, label: &str, active: bool) -> Response {
    let font = FontId::proportional(13.0);
    let w = ui.fonts(|f| f.layout_no_wrap(label.to_owned(), font.clone(), Color32::WHITE).size().x);
    let (rect, resp) = gloss_base(ui, vec2(w+22.0, 26.0), active);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, font, Color32::WHITE);
    resp
}
