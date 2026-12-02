#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code)]

mod anim;
mod effects;
mod math;
mod model;
mod project;
mod ser;
mod shapes;
mod ui_kit;
mod undo;

use anim::Ease;
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, FontId, Frame, Key, Layout,
    Mesh, Painter, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, Vec2,
};
use effects::BlendMode;
use model::*;
use shapes::{Cat, Geometry, PRESETS};
use std::f32::consts::FRAC_PI_2;
use std::collections::HashMap;
use ui_kit::*;

// Tools

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool { Select, Pen, Hand }

// Inspector tabs

#[derive(Clone, Copy, PartialEq, Eq)]
enum InspTab { Props, Effects, Nodes }

// Canvas handles

#[derive(Clone, Copy, PartialEq, Eq)]
enum Handle { None, Move, ResizeTL, ResizeTR, ResizeBR, ResizeBL, Rotate }

// Application state

struct App {
    scene: model::Scene,
    sel: Option<u64>,           // id выбранного слоя
    time: f32,
    playing: bool,
    ease: Ease,
    cat: Cat,
    thumbs: Vec<Geometry>,
    drag: Handle,
    drag_start_canvas: Vec2,    // позиция нажатия в canvas-координатах
    drag_start_base: [f32; NPROPS], // base[] при начале драга
    drag_start_node: Option<usize>,
    tool: Tool,
    insp_tab: InspTab,
    history: undo::History,
    next_id: u64,
    next_color: usize,
    pen_layer_id: Option<u64>,
    status: String,
    show_grid: bool,
    multi_sel: Vec<u64>,
    textures: HashMap<u64, egui::TextureHandle>,
    raster_tool: u8,
}

const PALETTE: [(u8,u8,u8); 6] = [(0,150,255),(255,90,40),(50,200,90),(250,195,30),(180,70,240),(240,50,110)];

fn main() -> eframe::Result<()> {
    eframe::run_native("Lumine", eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1480.0, 900.0])
            .with_min_inner_size([1000.0, 600.0])
            .with_title("Lumine — motion studio"),
        multisampling: 4,
        ..Default::default()
    }, Box::new(|cc| { apply_theme(&cc.egui_ctx); Ok(Box::new(App::new())) }))
}

impl App {
    fn new() -> Self {
        let mut a = App {
            scene: Scene::new(),
            sel: None, time: 0.0, playing: false,
            ease: Ease::InOut, cat: Cat::Basic,
            thumbs: PRESETS.iter().map(|p| shapes::build(p.kind, p.p)).collect(),
            drag: Handle::None, drag_start_canvas: Vec2::ZERO,
            drag_start_base: [0.0;NPROPS], drag_start_node: None,
            tool: Tool::Select, insp_tab: InspTab::Props,
            history: undo::History::new(), next_id: 1,
            next_color: 0,
            pen_layer_id: None,
            status: String::new(),
            show_grid: true,
            multi_sel: Vec::new(),
            textures: HashMap::new(),
            raster_tool: 0,
        };
        a
    }

    fn gen_id(&mut self) -> u64 { let id = self.next_id; self.next_id += 1; id }

    fn col(&mut self) -> Color32 {
        let (r,g,b) = PALETTE[self.next_color % PALETTE.len()];
        self.next_color += 1;
        rgb(r,g,b)
    }

    fn layer(&self) -> Option<&Layer> { self.sel.and_then(|id| self.scene.layer_by_id(id)) }
    fn layer_mut(&mut self) -> Option<&mut Layer> { self.sel.and_then(|id| self.scene.layer_by_id_mut(id)) }

    fn snapshot(&mut self) { self.history.push(&self.scene); }

    fn add_shape(&mut self, idx: usize) {
        self.snapshot();
        let pr = &PRESETS[idx];
        let id = self.gen_id(); let c = self.col();
        let dur = self.scene.duration; let cs = self.scene.canvas_size;
        let l = Layer::new_shape(pr, format!("{} {}",pr.name,self.scene.layers.len()+1), cs*0.5, c, dur, id);
        self.scene.layers.push(l);
        self.sel = Some(id);
        self.multi_sel.clear();
    }

    fn delete_sel(&mut self) {
        if let Some(id) = self.sel {
            self.snapshot();
            self.scene.layers.retain(|l| l.id != id);
            self.sel = None; self.multi_sel.clear();
        }
    }

    fn group_sel(&mut self) {
        if self.multi_sel.len() < 2 { return; }
        self.snapshot();
        let ids: Vec<u64> = self.multi_sel.clone();
        let children: Vec<Layer> = self.scene.layers.iter().filter(|l| ids.contains(&l.id)).cloned().collect();
        self.scene.layers.retain(|l| !ids.contains(&l.id));
        let gid = self.gen_id(); let dur = self.scene.duration; let cs = self.scene.canvas_size;
        let mut g = Layer::new_shape(&PRESETS[0], format!("Группа {}",gid), cs*0.5, Color32::TRANSPARENT, dur, gid);
        g.kind = LayerKind::Group;
        g.children = children;
        self.scene.layers.push(g);
        self.sel = Some(gid); self.multi_sel.clear();
    }

    fn dup_sel(&mut self) {
        if let Some(id) = self.sel {
            if let Some(src) = self.scene.layer_by_id(id).cloned() {
                self.snapshot();
                let new_id = self.gen_id();
                let mut copy = src;
                copy.id = new_id;
                copy.name = format!("{} (копия)", copy.name);
                copy.base[P_X] += 20.0; copy.base[P_Y] += 20.0;
                self.scene.layers.push(copy);
                self.sel = Some(new_id);
            }
        }
    }

    fn start_pen_path(&mut self) {
        self.snapshot();
        let id = self.gen_id(); let dur = self.scene.duration; let cs = self.scene.canvas_size;
        let l = Layer::new_path(format!("Путь {}",id), cs*0.5, dur, id);
        self.scene.layers.push(l);
        self.sel = Some(id);
        self.pen_layer_id = Some(id);
    }


    fn add_raster_layer(&mut self, width: u32, height: u32, rgba: Vec<u8>, name: String) {
        if width == 0 || height == 0 || width > 8192 || height > 8192 || width as u64 * height as u64 > 32_000_000 || rgba.len() != (width as usize * height as usize * 4) {
            self.status = "Недопустимый размер изображения".into();
            return;
        }
        self.snapshot();
        let id = self.gen_id();
        let mut layer = Layer::new_shape(&PRESETS[0], name, self.scene.canvas_size * 0.5,
            Color32::WHITE, self.scene.duration, id);
        layer.name = format!("{} {}", layer.name, self.scene.layers.len() + 1);
        layer.base[P_W] = width as f32;
        layer.base[P_H] = height as f32;
        layer.geo = Geometry {
            verts: vec![vec2(-1.0,-1.0), vec2(1.0,-1.0), vec2(1.0,1.0), vec2(-1.0,1.0)],
            tris: vec![0,1,2,0,2,3],
            outlines: vec![vec![vec2(-1.0,-1.0),vec2(1.0,-1.0),vec2(1.0,1.0),vec2(-1.0,1.0)]],
            half: vec2(1.0,1.0),
        };
        layer.raster = Some(RasterImage { width, height, rgba });
        self.scene.layers.push(layer);
        self.sel = Some(id);
        self.multi_sel.clear();
        self.textures.remove(&id);
        self.raster_tool = 0;
    }

    fn import_raster(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Изображения", &["png","jpg","jpeg","webp"])
            .pick_file()
        {
            match std::fs::read(&path).map_err(|e| e.to_string())
                .and_then(|bytes| image::load_from_memory(&bytes).map_err(|e| e.to_string()))
            {
                Ok(img) => {
                    let img = img.to_rgba8();
                    let (w,h) = img.dimensions();
                    self.add_raster_layer(w,h,img.into_raw(),path.file_stem().and_then(|s|s.to_str()).unwrap_or("Изображение").to_string());
                    self.status = format!("Импортировано: {}×{}",w,h);
                }
                Err(e) => self.status = format!("Ошибка импорта: {}",e),
            }
        }
    }

    fn new_raster(&mut self) {
        let w = 1024u32;
        let h = 1024u32;
        self.add_raster_layer(w,h,vec![0; (w*h*4) as usize],"Холст".into());
        self.status = "Создан прозрачный холст 1024×1024".into();
    }

    fn export_raster(&mut self) {
        let Some(id) = self.sel else { self.status = "Сначала выберите растровый слой".into(); return; };
        let Some(layer) = self.scene.layer_by_id(id) else { return; };
        let Some(data) = layer.raster.as_ref() else { self.status = "Выбранный слой не является изображением".into(); return; };
        let Some(path) = rfd::FileDialog::new().set_file_name("image.png")
            .add_filter("PNG", &["png"]).add_filter("JPEG", &["jpg","jpeg"]).save_file() else { return; };
        let format = match path.extension().and_then(|s|s.to_str()).unwrap_or("png").to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" => image::ImageFormat::Jpeg,
            _ => image::ImageFormat::Png,
        };
        let Some(buffer) = image::RgbaImage::from_raw(data.width,data.height,data.rgba.clone()) else {
            self.status = "Повреждены данные изображения".into(); return;
        };
        let result = if format == image::ImageFormat::Jpeg {
            image::DynamicImage::ImageRgba8(buffer).to_rgb8().save_with_format(&path,format)
        } else {
            buffer.save_with_format(&path,format)
        };
        match result {
            Ok(_) => self.status = format!("Экспортировано: {}",path.display()),
            Err(e) => self.status = format!("Ошибка экспорта: {}",e),
        }
    }

    // Update

    fn advance(&mut self, ctx: &egui::Context) {
        if self.playing {
            let dt = ctx.input(|i| i.stable_dt);
            self.time = (self.time + dt) % self.scene.duration;
            ctx.request_repaint();
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() { return; }
        ctx.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.mac_cmd;
            let shift = i.modifiers.shift;
            if i.key_pressed(Key::Space) { self.playing = !self.playing; }
            if i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace) { self.delete_sel(); }
            if ctrl && shift && i.key_pressed(Key::Z) { self.redo_action(); }
            else if ctrl && i.key_pressed(Key::Z) { self.undo_action(); }
            if ctrl && i.key_pressed(Key::Y) { self.redo_action(); }
            if ctrl && i.key_pressed(Key::D) { self.dup_sel(); }
            if ctrl && i.key_pressed(Key::G) { self.group_sel(); }
            if ctrl && i.key_pressed(Key::S) { self.save_project(false); }
            if ctrl && shift && i.key_pressed(Key::S) { self.save_project(true); }
            if ctrl && i.key_pressed(Key::O) { self.load_project(); }
            if i.key_pressed(Key::ArrowLeft)  { self.time = (self.time - 1.0/self.scene.fps).max(0.0); }
            if i.key_pressed(Key::ArrowRight) { self.time = (self.time + 1.0/self.scene.fps).min(self.scene.duration); }
            if i.key_pressed(Key::V) { self.tool = Tool::Select; }
            if i.key_pressed(Key::P) { self.tool = Tool::Pen; if self.pen_layer_id.is_none() { self.start_pen_path(); } }
            if i.key_pressed(Key::H) { self.tool = Tool::Hand; }
        });
    }

    fn undo_action(&mut self) {
        if let Some(s) = self.history.undo(&self.scene) {
            self.textures.clear();
            self.scene = s;
            for l in self.scene.layers.iter_mut() { l.rebuild_geo(); }
            self.sel = None;
        }
    }

    fn redo_action(&mut self) {
        if let Some(s) = self.history.redo(&self.scene) {
            self.textures.clear();
            self.scene = s;
            for l in self.scene.layers.iter_mut() { l.rebuild_geo(); }
            self.sel = None;
        }
    }

    fn save_project(&mut self, _save_as: bool) {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("project.lmn")
            .add_filter("Lumine project", &["lmn","json"])
            .save_file()
        {
            match project::save(&self.scene, &path) {
                Ok(_) => self.status = format!("Сохранено: {}",path.display()),
                Err(e) => self.status = format!("Ошибка: {}",e),
            }
        }
    }

    fn load_project(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Lumine project", &["lmn","json"])
            .pick_file()
        {
            match project::load(&path) {
                Ok(s) => { self.snapshot(); self.textures.clear(); self.scene = s; self.sel = None; self.status = "Загружено".into(); }
                Err(e) => { self.status = format!("Ошибка: {}",e); }
            }
        }
    }

    // Panels

    fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top").exact_height(44.0).frame(Frame::none()).show(ctx, |ui| {
            let r = ui.max_rect();
            vgrad(ui.painter(), r, rgb(58,72,94), rgb(22,28,38));
            ui.painter().line_segment([r.left_bottom(),r.right_bottom()], Stroke::new(1.0,Color32::BLACK));
            ui.horizontal_centered(|ui| {
                ui.add_space(14.0);
                ui.label(RichText::new("LUMINE").size(20.0).strong().color(rgb(110,210,255)));
                ui.add_space(14.0);
                // Меню
                ui.menu_button("Файл", |ui| {
                    if ui.button("Открыть… (Ctrl+O)").clicked() { self.load_project(); ui.close_menu(); }
                    if ui.button("Сохранить… (Ctrl+S)").clicked() { self.save_project(false); ui.close_menu(); }
                    ui.separator();
                    if ui.button("Импортировать изображение…").clicked() { self.import_raster(); ui.close_menu(); }
                    if ui.button("Новый растровый холст").clicked() { self.new_raster(); ui.close_menu(); }
                    if ui.button("Экспортировать выбранный слой…").clicked() { self.export_raster(); ui.close_menu(); }
                });
                ui.menu_button("Правка", |ui| {
                    let can_u = self.history.can_undo(); let can_r = self.history.can_redo();
                    if ui.add_enabled(can_u, egui::Button::new("Отменить (Ctrl+Z)")).clicked() { self.undo_action(); ui.close_menu(); }
                    if ui.add_enabled(can_r, egui::Button::new("Повторить (Ctrl+Y)")).clicked() { self.redo_action(); ui.close_menu(); }
                    ui.separator();
                    if ui.button("Дублировать (Ctrl+D)").clicked() { self.dup_sel(); ui.close_menu(); }
                    if ui.button("Группировать (Ctrl+G)").clicked() { self.group_sel(); ui.close_menu(); }
                    ui.separator();
                    if ui.button("Удалить").clicked() { self.delete_sel(); ui.close_menu(); }
                });
                ui.menu_button("Вид", |ui| {
                    ui.checkbox(&mut self.show_grid, "Сетка");
                    ui.separator();
                    ui.label(RichText::new(format!("{}×{}  {:.0}к/с",
                        self.scene.canvas_size.x as i32, self.scene.canvas_size.y as i32, self.scene.fps)).size(12.0).color(Color32::from_gray(170)));
                });
                ui.add_space(12.0);
                // Инструменты
                for (t, label, tip) in [(Tool::Select,"V","Выделение"),(Tool::Pen,"P","Перо"),(Tool::Hand,"H","Рука")] {
                    let active = self.tool == t;
                    if text_button(ui, label, active).on_hover_text(tip).clicked() {
                        self.tool = t;
                        if t == Tool::Pen && self.pen_layer_id.is_none() { self.start_pen_path(); }
                    }
                }
                if text_button(ui, "Кисть", self.raster_tool==1).on_hover_text("Рисование по выбранному растровому слою").clicked() { self.raster_tool = if self.raster_tool==1 {0} else {1}; }
                if text_button(ui, "Ластик", self.raster_tool==2).on_hover_text("Стирание пикселей выбранного растрового слоя").clicked() { self.raster_tool = if self.raster_tool==2 {0} else {2}; }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(14.0);
                    if !self.status.is_empty() {
                        ui.label(RichText::new(&self.status).size(12.0).color(rgb(100,220,100)));
                    }
                });
            });
        });
    }

    fn left_panel(&mut self, ctx: &egui::Context) {
        let mut to_add: Option<usize> = None;
        egui::SidePanel::left("lib").exact_width(252.0).resizable(false).frame(Frame::none()).show(ctx, |ui| {
            panel_bg(ui);
            Frame::none().inner_margin(8.0).show(ui, |ui| {
                section(ui, "Фигуры");
                ui.horizontal_wrapped(|ui| {
                    for c in Cat::ALL {
                        if text_button(ui, c.name(), self.cat==c).clicked() { self.cat=c; }
                    }
                });
                ui.add_space(6.0);
                egui::ScrollArea::vertical().id_source("lib_scroll").auto_shrink([false,false]).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (i,pr) in PRESETS.iter().enumerate() {
                            if pr.cat != self.cat { continue; }
                            let (rect,resp) = ui.allocate_exact_size(vec2(66.0,66.0), Sense::click());
                            paint_thumb(ui.painter(), rect, &self.thumbs[i], pr.rot, resp.hovered());
                            if resp.clicked() { to_add=Some(i); }
                            resp.on_hover_text(pr.name);
                        }
                    });
                });
            });
        });
        if let Some(i) = to_add { self.add_shape(i); }
    }

    fn right_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("props").exact_width(295.0).resizable(false).frame(Frame::none()).show(ctx, |ui| {
            panel_bg(ui);
            Frame::none().inner_margin(8.0).show(ui, |ui| {
                egui::ScrollArea::vertical().id_source("props_scroll").auto_shrink([false,false]).show(ui, |ui| {
                    section(ui, "Слои");
                    self.layers_list(ui);
                    ui.add_space(6.0); ui.separator(); ui.add_space(4.0);
                    // Вкладки инспектора
                    if self.sel.is_some() {
                        ui.horizontal(|ui| {
                            for (tab, label) in [(InspTab::Props,"Свойства"),(InspTab::Effects,"Эффекты"),(InspTab::Nodes,"Узлы")] {
                                if text_button(ui, label, self.insp_tab==tab).clicked() { self.insp_tab=tab; }
                            }
                        });
                        ui.add_space(4.0);
                        match self.insp_tab {
                            InspTab::Props   => self.inspector_props(ui),
                            InspTab::Effects => self.inspector_effects(ui),
                            InspTab::Nodes   => self.inspector_nodes(ui),
                        }
                    } else {
                        ui.label(RichText::new("Слой не выбран").color(Color32::from_gray(140)));
                    }
                });
            });
        });
    }

    fn layers_list(&mut self, ui: &mut Ui) {
        enum Act { Sel(u64), Vis(u64), Lock(u64), Up(u64), Down(u64), Del(u64) }
        let mut act: Option<Act> = None;
        let n = self.scene.layers.len();
        egui::ScrollArea::vertical().id_source("layers_scroll").max_height(200.0).show(ui, |ui| {
            for i in (0..n).rev() {
                let l = &self.scene.layers[i];
                let (id,vis,locked,name) = (l.id,l.visible,l.locked,l.name.clone());
                ui.horizontal(|ui| {
                    if icon_button(ui, Icon::Eye(vis), vec2(24.0,22.0), false).clicked() { act=Some(Act::Vis(id)); }
                    if icon_button(ui, Icon::Lock(locked), vec2(24.0,22.0), false).clicked() { act=Some(Act::Lock(id)); }
                    let lbl = match l.kind { LayerKind::Group => format!("▸ {}", name), _ => name };
                    if ui.selectable_label(self.sel==Some(id), lbl).clicked() { act=Some(Act::Sel(id)); }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, Icon::Close, vec2(22.0,22.0), false).clicked() { act=Some(Act::Del(id)); }
                        if icon_button(ui, Icon::Down, vec2(22.0,22.0), false).clicked() { act=Some(Act::Down(id)); }
                        if icon_button(ui, Icon::Up,   vec2(22.0,22.0), false).clicked() { act=Some(Act::Up(id)); }
                    });
                });
            }
            if n==0 { ui.label(RichText::new("Нажмите на фигуру слева").color(Color32::from_gray(140))); }
        });
        match act {
            Some(Act::Sel(id))  => { self.sel=Some(id); self.multi_sel.clear(); }
            Some(Act::Vis(id))  => { if let Some(l)=self.scene.layer_by_id_mut(id) { l.visible=!l.visible; } }
            Some(Act::Lock(id)) => { if let Some(l)=self.scene.layer_by_id_mut(id) { l.locked=!l.locked; } }
            Some(Act::Up(id))   => { let pos=self.scene.layers.iter().position(|l|l.id==id); if let Some(i)=pos { if i+1<self.scene.layers.len() { self.scene.layers.swap(i,i+1); } } }
            Some(Act::Down(id)) => { let pos=self.scene.layers.iter().position(|l|l.id==id); if let Some(i)=pos { if i>0 { self.scene.layers.swap(i,i-1); } } }
            Some(Act::Del(id))  => { self.snapshot(); self.scene.layers.retain(|l|l.id!=id); if self.sel==Some(id) { self.sel=None; } }
            None => {}
        }
    }

    fn inspector_props(&mut self, ui: &mut Ui) {
        let Some(id) = self.sel else { return; };
        let (t, ease, dur) = (self.time, self.ease, self.scene.duration);
        let Some(l) = self.scene.layer_by_id_mut(id) else { return; };

        section(ui, "Трансформ");
        ui.horizontal(|ui| { ui.label("Имя"); ui.text_edit_singleline(&mut l.name); });
        prop_row(ui, l, P_X,   t, ease, 1.0, -5000.0, 8000.0, " px");
        prop_row(ui, l, P_Y,   t, ease, 1.0, -5000.0, 8000.0, " px");
        prop_row(ui, l, P_W,   t, ease, 1.0,     4.0, 8000.0, " px");
        prop_row(ui, l, P_H,   t, ease, 1.0,     4.0, 8000.0, " px");
        prop_row(ui, l, P_ROT, t, ease, 0.5, -3600.0, 3600.0, "°");
        prop_row(ui, l, P_OP,  t, ease, 0.005,   0.0,    1.0, "");

        if matches!(l.kind, LayerKind::Shape) {
            section(ui, "Параметры формы");
            let infos = l.gen.info();
            let mut changed = false;
            for k in 0..3 {
                let inf = infos[k];
                if inf.label.is_empty() { continue; }
                let mut s = egui::Slider::new(&mut l.params[k], inf.min..=inf.max).text(inf.label);
                if inf.int { s=s.integer(); }
                if ui.add(s).changed() { changed=true; }
            }
            if changed { l.rebuild_geo(); }
        }

        section(ui, "Цвет и обводка");
        ui.horizontal(|ui| {
            ui.label("Заливка");
            egui::color_picker::color_edit_button_srgba(ui, &mut l.fill, egui::color_picker::Alpha::Opaque);
            ui.label("Обводка");
            egui::color_picker::color_edit_button_srgba(ui, &mut l.stroke, egui::color_picker::Alpha::Opaque);
        });
        ui.horizontal(|ui| {
            ui.label("Толщина");
            ui.add(egui::DragValue::new(&mut l.stroke_w).range(0.0..=80.0).speed(0.2).suffix(" px"));
        });

        section(ui, "На таймлайне");
        ui.horizontal(|ui| {
            ui.label("С");
            ui.add(egui::DragValue::new(&mut l.t_in).range(0.0..=dur).speed(0.02).suffix(" с"));
            ui.label("По");
            ui.add(egui::DragValue::new(&mut l.t_out).range(0.0..=dur).speed(0.02).suffix(" с"));
        });
    }

    fn inspector_effects(&mut self, ui: &mut Ui) {
        let Some(id) = self.sel else { return; };
        let Some(l) = self.scene.layer_by_id_mut(id) else { return; };
        let fx = &mut l.effects;

        section(ui, "Тень");
        ui.checkbox(&mut fx.shadow.enabled, "Включена");
        if fx.shadow.enabled {
            ui.horizontal(|ui| {
                ui.label("Цвет");
                egui::color_picker::color_edit_button_srgba(ui, &mut fx.shadow.color, egui::color_picker::Alpha::Opaque);
            });
            ui.add(egui::Slider::new(&mut fx.shadow.dx,  -50.0..=50.0).text("Сдвиг X"));
            ui.add(egui::Slider::new(&mut fx.shadow.dy,  -50.0..=50.0).text("Сдвиг Y"));
            ui.add(egui::Slider::new(&mut fx.shadow.blur, 0.0..=80.0).text("Размытие"));
            ui.add(egui::Slider::new(&mut fx.shadow.opacity, 0.0..=1.0).text("Непрозрачность"));
        }

        section(ui, "Свечение");
        ui.checkbox(&mut fx.glow.enabled, "Включено");
        if fx.glow.enabled {
            ui.horizontal(|ui| {
                ui.label("Цвет");
                egui::color_picker::color_edit_button_srgba(ui, &mut fx.glow.color, egui::color_picker::Alpha::Opaque);
            });
            ui.add(egui::Slider::new(&mut fx.glow.radius,  0.0..=120.0).text("Радиус"));
            ui.add(egui::Slider::new(&mut fx.glow.opacity, 0.0..=1.0).text("Непрозрачность"));
        }

        section(ui, "Режим смешивания");
        egui::ComboBox::from_id_source("blend").selected_text(fx.blend.name()).show_ui(ui, |ui| {
            for b in BlendMode::ALL { ui.selectable_value(&mut fx.blend, b.clone(), b.name()); }
        });

        section(ui, "Скорость времени");
        ui.add(egui::Slider::new(&mut fx.time_scale, 0.1..=4.0).text("×").logarithmic(true));
    }

    fn inspector_nodes(&mut self, ui: &mut Ui) {
        let Some(id) = self.sel else { return; };
        let Some(l) = self.scene.layer_by_id_mut(id) else { return; };
        if !matches!(l.kind, LayerKind::NodePath) {
            ui.label(RichText::new("Узлы доступны только для фигур-путей.\nВыберите инструмент Перо (P) чтобы создать путь.").color(Color32::from_gray(170)));
            return;
        }
        section(ui, "Узлы контура");
        ui.checkbox(&mut l.path.closed, "Замкнутый контур");
        let n = l.path.nodes.len();
        ui.label(format!("Узлов: {}", n));
        egui::ScrollArea::vertical().id_source("nodes_scroll").max_height(240.0).show(ui, |ui| {
            for (i, node) in l.path.nodes.iter_mut().enumerate() {
                ui.collapsing(format!("Узел {}", i+1), |ui| {
                    ui.horizontal(|ui| {
                        ui.label("X");
                        ui.add(egui::DragValue::new(&mut node.pos[0]).speed(1.0));
                        ui.label("Y");
                        ui.add(egui::DragValue::new(&mut node.pos[1]).speed(1.0));
                    });
                    ui.checkbox(&mut node.smooth, "Плавный (зеркальные ручки)");
                });
            }
        });
        if n > 0 {
            ui.add_space(4.0);
            if ui.button("Пересобрать форму").clicked() { l.rebuild_geo(); }
        }
    }

    fn timeline(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("timeline")
            .resizable(true).default_height(230.0).height_range(140.0..=520.0)
            .frame(Frame::none()).show(ctx, |ui| {
                panel_bg(ui);
                Frame::none().inner_margin(egui::Margin::symmetric(10.0,6.0)).show(ui, |ui| {
                    self.transport(ui);
                    ui.add_space(4.0);
                    self.tracks_ui(ui);
                });
            });
    }

    fn transport(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if icon_button(ui, Icon::ToStart, vec2(36.0,28.0), false).clicked() { self.time=0.0; }
            let icon = if self.playing { Icon::Pause } else { Icon::Play };
            if icon_button(ui, icon, vec2(46.0,28.0), self.playing).clicked() { self.playing=!self.playing; }
            ui.add_space(8.0);
            ui.label(RichText::new(format!("{:05.2} с",self.time)).monospace().size(15.0).color(rgb(120,210,255)));
            ui.label(RichText::new(format!("/ {:.1} с",self.scene.duration)).color(Color32::from_gray(150)));
            ui.separator();
            ui.label("Плавность:");
            egui::ComboBox::from_id_source("ease").selected_text(self.ease.name()).show_ui(ui, |ui| {
                for e in Ease::ALL { ui.selectable_value(&mut self.ease, e, e.name()); }
            });
            ui.separator();
            ui.label("Длит.");
            ui.add(egui::DragValue::new(&mut self.scene.duration).range(1.0..=600.0).speed(0.1).suffix(" с"));
            ui.separator();
            ui.label("к/с");
            ui.add(egui::DragValue::new(&mut self.scene.fps).range(1.0..=120.0).speed(0.5));
        });
    }

    fn tracks_ui(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical().id_source("tl_scroll").auto_shrink([false,false]).show(ui, |ui| {
            let n = self.scene.layers.len();
            let (row_h,ruler_h,name_w) = (26.0f32,22.0f32,172.0f32);
            let width = ui.available_width();
            let (rect,_) = ui.allocate_exact_size(vec2(width, ruler_h + n as f32 * row_h + 4.0), Sense::hover());
            let painter = ui.painter_at(rect);
            let x0 = rect.left()+name_w;
            let x1 = rect.right()-12.0;
            let pps = ((x1-x0)/self.scene.duration).max(1.0);
            let tx  = |t: f32| x0 + t*pps;

            // линейка
            let ruler = Rect::from_min_max(pos2(x0,rect.top()), pos2(x1,rect.top()+ruler_h));
            vgrad(&painter, ruler, rgb(66,80,100), rgb(34,42,54));
            let mut step = 0.1f32;
            for s in [0.1f32,0.25,0.5,1.0,2.0,5.0,10.0,30.0] {
                step=s; if s*pps>=70.0 { break; }
            }
            let mut t=0.0f32;
            while t <= self.scene.duration+1e-4 {
                let x=tx(t);
                painter.line_segment([pos2(x,ruler.bottom()-8.0),pos2(x,ruler.bottom())], Stroke::new(1.0,Color32::from_gray(170)));
                painter.text(pos2(x+3.0,ruler.top()+2.0), Align2::LEFT_TOP, format!("{:.1}",t), FontId::monospace(10.0), Color32::from_gray(190));
                t+=step;
            }
            let rr = ui.interact(ruler, ui.id().with("ruler"), Sense::click_and_drag());
            if rr.dragged()||rr.clicked() {
                if let Some(p)=rr.interact_pointer_pos() {
                    let raw=((p.x-x0)/pps).clamp(0.0,self.scene.duration);
                    self.time=((raw*self.scene.fps).round()/self.scene.fps).clamp(0.0,self.scene.duration);
                }
            }

            // строки
            for (row,i) in (0..n).rev().enumerate() {
                let y = rect.top()+ruler_h+row as f32*row_h;
                let row_rect = Rect::from_min_max(pos2(rect.left(),y),pos2(rect.right(),y+row_h));
                let lid = self.scene.layers[i].id;
                let selected = self.sel==Some(lid);
                let bg = if selected { rgb(32,62,102) } else if row%2==0 { rgb(26,31,40) } else { rgb(31,37,48) };
                painter.rect_filled(row_rect, 0.0, bg);

                let name_rect = Rect::from_min_max(row_rect.min, pos2(x0-6.0,y+row_h));
                let nr = ui.interact(name_rect, ui.id().with(("tl_name",lid)), Sense::click());
                if nr.clicked() { self.sel=Some(lid); }
                painter.text(pos2(name_rect.left()+10.0,y+row_h*0.5), Align2::LEFT_CENTER,
                    &self.scene.layers[i].name, FontId::proportional(13.0), Color32::from_gray(225));

                let (ti,to,base) = (self.scene.layers[i].t_in, self.scene.layers[i].t_out, self.scene.layers[i].fill);
                let bar = Rect::from_min_max(pos2(tx(ti),y+4.0), pos2(tx(to).max(tx(ti)+4.0),y+row_h-4.0));
                painter.rect_filled(bar, 5.0, darken(base,0.45));
                let upper = Rect::from_min_max(bar.min, pos2(bar.max.x,bar.center().y));
                painter.rect_filled(upper, egui::Rounding{nw:5.0,ne:5.0,sw:0.0,se:0.0}, darken(base,0.15));
                painter.rect_stroke(bar, 5.0, Stroke::new(1.0,Color32::from_black_alpha(190)));

                let body = ui.interact(bar.shrink2(vec2(6.0,0.0)), ui.id().with(("bar",lid)), Sense::click_and_drag());
                if body.clicked() { self.sel=Some(lid); }
                if body.dragged() {
                    let dt=body.drag_delta().x/pps; let dur=self.scene.duration;
                    let l=&mut self.scene.layers[i];
                    let len=l.t_out-l.t_in;
                    let ni=(l.t_in+dt).max(0.0).min((dur-len).max(0.0));
                    l.t_in=ni; l.t_out=ni+len; self.sel=Some(lid);
                }
                // тяга за края бара
                let lh=Rect::from_min_size(bar.left_top(),vec2(6.0,bar.height()));
                let rh=Rect::from_min_size(pos2(bar.right()-6.0,bar.top()),vec2(6.0,bar.height()));
                let lr=ui.interact(lh,ui.id().with(("lh",lid)),Sense::drag());
                if lr.dragged() { let dt=lr.drag_delta().x/pps; let l=&mut self.scene.layers[i]; l.t_in=(l.t_in+dt).max(0.0).min((l.t_out-0.05).max(0.0)); }
                let rr2=ui.interact(rh,ui.id().with(("rh",lid)),Sense::drag());
                if rr2.dragged() { let dt=rr2.drag_delta().x/pps; let dur=self.scene.duration; let l=&mut self.scene.layers[i]; l.t_out=(l.t_out+dt).max(l.t_in+0.05).min(dur); }

                // ключи
                let times = self.scene.layers[i].all_key_times();
                for kt in times {
                    let c=pos2(tx(kt),y+row_h*0.5);
                    let kr=Rect::from_center_size(c,vec2(16.0,16.0));
                    let kresp=ui.interact(kr,ui.id().with(("key",lid,(kt*1000.0)as i32)),Sense::click());
                    let on_head=(kt-self.time).abs()<anim::KEY_EPS;
                    let col=if on_head { rgb(255,214,60) } else { Color32::WHITE };
                    paint_icon(&painter, c, 6.5, Icon::Diamond(true), Color32::BLACK);
                    paint_icon(&painter, c, 5.0, Icon::Diamond(true), col);
                    if kresp.clicked() { self.time=kt; self.sel=Some(lid); }
                    kresp.context_menu(|ui| {
                        for e in Ease::ALL {
                            if ui.button(e.name()).clicked() {
                                let l=&mut self.scene.layers[i];
                                for tr in l.tracks.iter_mut() { for k in tr.keys.iter_mut() { if (k.t-kt).abs()<anim::KEY_EPS { k.ease=e; } } }
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        if ui.button("Удалить ключи").clicked() { self.scene.layers[i].remove_keys_at(kt); ui.close_menu(); }
                    });
                }
            }

            // головка воспроизведения
            let px=tx(self.time);
            painter.line_segment([pos2(px,rect.top()),pos2(px,rect.bottom())], Stroke::new(1.5,rgb(255,70,60)));
            painter.add(Shape::convex_polygon(vec![pos2(px-6.0,rect.top()),pos2(px+6.0,rect.top()),pos2(px,rect.top()+10.0)],rgb(255,70,60),Stroke::NONE));
        });
    }

    // Canvas

    fn canvas(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().frame(Frame::none().fill(rgb(12,15,20))).show(ctx, |ui| {
            let area = ui.available_rect_before_wrap();
            let resp = ui.allocate_rect(area, Sense::click_and_drag());
            let painter = ui.painter_at(area);

            let margin = 32.0;
            let cs = self.scene.canvas_size;
            let zoom = ((area.width()-2.0*margin)/cs.x).min((area.height()-2.0*margin)/cs.y).max(0.05);
            let size = cs*zoom;
            let origin = area.center()-size*0.5;
            let frame = Rect::from_min_size(origin, size);
            let to_screen  = |c: Vec2| pos2(origin.x+c.x*zoom, origin.y+c.y*zoom);
            let to_canvas  = |p: Pos2| vec2((p.x-origin.x)/zoom, (p.y-origin.y)/zoom);

            // тень кадра + фон
            painter.rect_filled(frame.translate(vec2(0.0,6.0)).expand(5.0), 8.0, Color32::from_black_alpha(120));
            vgrad(&painter, frame, rgb(38,47,62), rgb(18,23,32));
            painter.rect_stroke(frame, 0.0, Stroke::new(1.0,Color32::from_black_alpha(220)));

            // сетка
            if self.show_grid {
                let step = if zoom >= 0.1 { 100.0 } else { 500.0 };
                let gc = Color32::from_white_alpha(10);
                let clip = painter.with_clip_rect(frame);
                let mut x = (origin.x/zoom / step).ceil()*step;
                while x<=cs.x { clip.line_segment([to_screen(vec2(x,0.0)),to_screen(vec2(x,cs.y))],Stroke::new(1.0,gc)); x+=step; }
                let mut y = 0.0f32;
                while y<=cs.y { clip.line_segment([to_screen(vec2(0.0,y)),to_screen(vec2(cs.x,y))],Stroke::new(1.0,gc)); y+=step; }
            }

            // Обновляем GPU-текстуры только для новых/изменённых растровых слоёв.
            for l in &self.scene.layers {
                if let Some(img) = &l.raster {
                    if !self.textures.contains_key(&l.id) {
                        let color = egui::ColorImage::from_rgba_unmultiplied([img.width as usize,img.height as usize], &img.rgba);
                        let tex = ctx.load_texture(format!("raster-{}",l.id), color, egui::TextureOptions::LINEAR);
                        self.textures.insert(l.id,tex);
                    }
                }
            }

            // слои
            let clip = painter.with_clip_rect(frame);
            for l in &self.scene.layers {
                if !l.alive_at(self.time) { continue; }
                // тень
                if l.effects.shadow.enabled {
                    let sh = &l.effects.shadow;
                    let op = l.value(P_OP,self.time).clamp(0.0,1.0)*sh.opacity;
                    let sc = mul_alpha(sh.color, op as f32);
                    let off = vec2(sh.dx, sh.dy);
                    // приближение: рисуем слой смещённым полупрозрачным
                    draw_layer_offset(&clip, l, self.time, origin, zoom, off, sc);
                }
                // свечение (несколько слоёв нарастающей прозрачности)
                if l.effects.glow.enabled {
                    let gw = &l.effects.glow;
                    for step in 1..=4u32 {
                        let r = gw.radius * step as f32 * 0.3;
                        let op = gw.opacity / step as f32 * 0.5 * l.value(P_OP,self.time).clamp(0.0,1.0);
                        let gc = mul_alpha(gw.color, op);
                        draw_layer_scaled(&clip, l, self.time, origin, zoom, 1.0+r/150.0, gc);
                    }
                }
                if l.raster.is_some() {
                    if let Some(tex) = self.textures.get(&l.id) {
                        draw_raster(&clip,l,self.time,origin,zoom,tex);
                    }
                } else {
                    draw_layer(&clip, l, self.time, origin, zoom);
                }
            }
            if self.scene.layers.is_empty() {
                painter.text(frame.center(), Align2::CENTER_CENTER, "Выберите фигуру в библиотеке слева",
                    FontId::proportional(18.0), Color32::from_gray(130));
            }

            // рамка выделения
            if let Some(id) = self.sel {
                if let Some(l) = self.scene.layer_by_id(id) {
                    if l.alive_at(self.time) {
                        let xf = Xf::at(l, self.time);
                        let hx = l.geo.half.x*xf.w.abs()*0.5;
                        let hy = l.geo.half.y*xf.h.abs()*0.5;
                        let sp = |q: Vec2| to_screen(xf.to_canvas(q));
                        let corners = [sp(vec2(-hx,-hy)),sp(vec2(hx,-hy)),sp(vec2(hx,hy)),sp(vec2(-hx,hy))];
                        let top_mid = sp(vec2(0.0,-hy));
                        let rot_h   = sp(vec2(0.0,-hy-30.0/zoom));
                        let accent = rgb(60,170,255);
                        painter.add(Shape::closed_line(corners.to_vec(), Stroke::new(1.5,accent)));
                        painter.line_segment([top_mid,rot_h], Stroke::new(1.0,accent));
                        painter.circle_filled(rot_h, 5.5, Color32::WHITE);
                        painter.circle_stroke(rot_h, 5.5, Stroke::new(1.5,accent));
                        for c in corners.iter() {
                            let r=Rect::from_center_size(*c,vec2(10.0,10.0));
                            painter.rect_filled(r,2.0,Color32::WHITE);
                            painter.rect_stroke(r,2.0,Stroke::new(1.5,accent));
                        }
                    }
                }
            }

            // взаимодействие
            let ptr = resp.interact_pointer_pos();

            // Кисть и ластик работают непосредственно с пикселями выбранного растрового слоя.
            if self.raster_tool != 0 {
                if resp.drag_started() { self.snapshot(); }
                if resp.dragged() {
                    if let (Some(id),Some(pp)) = (self.sel,ptr) {
                        if let Some(layer) = self.scene.layer_by_id_mut(id) {
                            let xf = Xf::at(layer,self.time);
                            if let Some(img) = layer.raster.as_mut() {
                                let local = xf.to_local(to_canvas(pp));
                                let px = ((local.x / xf.w + 0.5) * img.width as f32) as i32;
                                let py = ((local.y / xf.h + 0.5) * img.height as f32) as i32;
                                paint_pixels(img,px,py,14,self.raster_tool==2);
                                self.textures.remove(&id);
                            }
                        }
                    }
                }
                return;
            }

            // Pen tool — добавление узлов
            if self.tool == Tool::Pen {
                if resp.clicked() {
                    if let Some(pp) = ptr {
                        let pc = to_canvas(pp);
                        // нет активного пути — создать
                        if self.pen_layer_id.is_none() { self.start_pen_path(); }
                        if let Some(pid) = self.pen_layer_id {
                            if let Some(l) = self.scene.layer_by_id_mut(pid) {
                                let node = model::Node::new(pc);
                                l.path.nodes.push(node);
                                l.rebuild_geo();
                            }
                        }
                    }
                }
                // рисуем предпросмотр пути
                if let Some(pid) = self.pen_layer_id {
                    if let Some(l) = self.scene.layer_by_id(pid) {
                        let nodes = &l.path.nodes;
                        for (i, nd) in nodes.iter().enumerate() {
                            let p = to_screen(nd.pos());
                            painter.circle_filled(p, 5.0, rgb(80,180,255));
                            painter.circle_stroke(p, 5.0, Stroke::new(1.5,Color32::WHITE));
                            // ручки
                            let cp_in  = to_screen(nd.cp_in());
                            let cp_out = to_screen(nd.cp_out());
                            painter.line_segment([p,cp_in],  Stroke::new(1.0,Color32::from_gray(170)));
                            painter.line_segment([p,cp_out], Stroke::new(1.0,Color32::from_gray(170)));
                            painter.circle_filled(cp_in,  3.5, Color32::from_gray(220));
                            painter.circle_filled(cp_out, 3.5, Color32::from_gray(220));
                            // соединение с предыдущим
                            if i > 0 {
                                let prev = &nodes[i-1];
                                let p0 = to_screen(prev.pos());
                                painter.line_segment([p0,p], Stroke::new(1.0,rgb(80,160,255)));
                            }
                        }
                    }
                }
                return; // остальное взаимодействие не нужно в режиме Pen
            }

            // Select tool — drag/resize/rotate
            if resp.drag_started() {
                self.drag = Handle::None;
                let start = ui.input(|i| i.pointer.press_origin()).or(ptr);
                if let Some(pp) = start {
                    if let Some(id) = self.sel {
                        if let Some(l) = self.scene.layer_by_id(id) {
                            if l.alive_at(self.time) {
                                let xf = Xf::at(l, self.time);
                                let hx = l.geo.half.x*xf.w.abs()*0.5;
                                let hy = l.geo.half.y*xf.h.abs()*0.5;
                                let sp = |q: Vec2| to_screen(xf.to_canvas(q));
                                let rot_h = sp(vec2(0.0,-hy-30.0/zoom));
                                let corners = [sp(vec2(-hx,-hy)),sp(vec2(hx,-hy)),sp(vec2(hx,hy)),sp(vec2(-hx,hy))];
                                let handles = [Handle::ResizeTL,Handle::ResizeTR,Handle::ResizeBR,Handle::ResizeBL];
                                if pp.distance(rot_h)<10.0 { self.drag=Handle::Rotate; }
                                else {
                                    for (&h,&c) in handles.iter().zip(corners.iter()) {
                                        if pp.distance(c)<10.0 { self.drag=h; break; }
                                    }
                                }
                            }
                        }
                    }
                    if self.drag==Handle::None {
                        let pc=to_canvas(pp);
                        // выбор слоя
                        let hit = {
                            let mut found=None;
                            if let Some(id)=self.sel {
                                if let Some(l)=self.scene.layer_by_id(id) {
                                    if l.alive_at(self.time)&&l.hit(self.time,pc) { found=Some(id); }
                                }
                            }
                            if found.is_none() {
                                for l in self.scene.layers.iter().rev() {
                                    if l.alive_at(self.time)&&l.hit(self.time,pc) { found=Some(l.id); break; }
                                }
                            }
                            found
                        };
                        if let Some(hit_id)=hit {
                            self.sel=Some(hit_id);
                            if let Some(l)=self.scene.layer_by_id(hit_id) {
                                self.drag_start_base=l.base;
                            }
                            self.drag=Handle::Move;
                            self.snapshot();
                        } else {
                            self.sel=None;
                        }
                    } else {
                        self.snapshot();
                    }
                    self.drag_start_canvas=to_canvas(pp);
                    if let Some(id)=self.sel {
                        if let Some(l)=self.scene.layer_by_id(id) { self.drag_start_base=l.base; }
                    }
                }
            }

            if resp.dragged() {
                if let (Some(pp),Some(id))=(ptr,self.sel) {
                    if let Some(l)=self.scene.layer_by_id_mut(id) {
                        if !l.locked {
                            let pc=to_canvas(pp);
                            let (t,e)=(self.time,self.ease);
                            let shift=ui.input(|i| i.modifiers.shift);
                            let delta=pc-self.drag_start_canvas;
                            match self.drag {
                                Handle::Move => {
                                    l.set_value(P_X,t,self.drag_start_base[P_X]+delta.x,e);
                                    l.set_value(P_Y,t,self.drag_start_base[P_Y]+delta.y,e);
                                }
                                Handle::ResizeTR|Handle::ResizeBR|Handle::ResizeTL|Handle::ResizeBL => {
                                    let xf=Xf::at(l,t);
                                    let q=xf.to_local(pc);
                                    let half=l.geo.half;
                                    let mut w=(2.0*q.x.abs()/half.x.max(1e-3)).max(8.0);
                                    let mut h=(2.0*q.y.abs()/half.y.max(1e-3)).max(8.0);
                                    if shift { let k=(w/xf.w.abs().max(1.0)).max(h/xf.h.abs().max(1.0)); w=xf.w.abs()*k; h=xf.h.abs()*k; }
                                    l.set_value(P_W,t,w,e); l.set_value(P_H,t,h,e);
                                }
                                Handle::Rotate => {
                                    let xf=Xf::at(l,t);
                                    let ang=(pc.y-xf.c.y).atan2(pc.x-xf.c.x)+FRAC_PI_2;
                                    let mut deg=ang.to_degrees();
                                    if shift { deg=(deg/15.0).round()*15.0; }
                                    l.set_value(P_ROT,t,deg,e);
                                }
                                Handle::None => {}
                            }
                        }
                    }
                }
            }
            if resp.drag_stopped() { self.drag=Handle::None; }
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.advance(ctx);
        self.shortcuts(ctx);
        self.top_bar(ctx);
        self.timeline(ctx);
        self.left_panel(ctx);
        self.right_panel(ctx);
        self.canvas(ctx);
    }
}

// Drawing


fn draw_raster(p: &Painter, l: &Layer, t: f32, origin: Pos2, zoom: f32, tex: &egui::TextureHandle) {
    let op = l.value(P_OP,t).clamp(0.0,1.0);
    if op <= 0.001 { return; }
    let xf = Xf::at(l,t);
    let map = |v: Vec2| {
        let c = xf.to_canvas(v);
        pos2(origin.x+c.x*zoom,origin.y+c.y*zoom)
    };
    let mut mesh = Mesh::with_texture(tex.id());
    let tint = Color32::from_white_alpha((op*255.0) as u8);
    mesh.colored_vertex(map(vec2(-xf.w*0.5,-xf.h*0.5)),tint);
    mesh.colored_vertex(map(vec2( xf.w*0.5,-xf.h*0.5)),tint);
    mesh.colored_vertex(map(vec2( xf.w*0.5, xf.h*0.5)),tint);
    mesh.colored_vertex(map(vec2(-xf.w*0.5, xf.h*0.5)),tint);
    mesh.add_triangle(0,1,2); mesh.add_triangle(0,2,3);
    mesh.vertices[0].uv = egui::pos2(0.0,0.0);
    mesh.vertices[1].uv = egui::pos2(1.0,0.0);
    mesh.vertices[2].uv = egui::pos2(1.0,1.0);
    mesh.vertices[3].uv = egui::pos2(0.0,1.0);
    p.add(Shape::mesh(mesh));
}

fn paint_pixels(img: &mut RasterImage, cx: i32, cy: i32, radius: i32, erase: bool) {
    let r2 = radius*radius;
    for y in (cy-radius).max(0)..=(cy+radius).min(img.height as i32-1) {
        for x in (cx-radius).max(0)..=(cx+radius).min(img.width as i32-1) {
            let dx=x-cx; let dy=y-cy;
            if dx*dx+dy*dy > r2 { continue; }
            let i=((y as usize*img.width as usize+x as usize)*4) as usize;
            if erase { img.rgba[i+3]=0; }
            else { img.rgba[i]=20; img.rgba[i+1]=20; img.rgba[i+2]=24; img.rgba[i+3]=255; }
        }
    }
}


fn draw_layer(p: &Painter, l: &Layer, t: f32, origin: Pos2, zoom: f32) {
    let op = l.value(P_OP,t).clamp(0.0,1.0);
    if op<=0.001 { return; }
    let xf = Xf::at(l,t);
    let col = mul_alpha(l.fill, op);
    blit_geo(p, &l.geo, xf, origin, zoom, col, l.stroke, l.stroke_w, op);
}

fn draw_layer_offset(p: &Painter, l: &Layer, t: f32, origin: Pos2, zoom: f32, off: Vec2, col: Color32) {
    let xf = Xf::at(l,t);
    let xf2 = Xf { c: xf.c + off, ..xf };
    blit_geo(p, &l.geo, xf2, origin, zoom, col, Color32::TRANSPARENT, 0.0, 1.0);
}

fn draw_layer_scaled(p: &Painter, l: &Layer, t: f32, origin: Pos2, zoom: f32, scale: f32, col: Color32) {
    let xf = Xf::at(l,t);
    let xf2 = Xf { w: xf.w*scale, h: xf.h*scale, ..xf };
    blit_geo(p, &l.geo, xf2, origin, zoom, col, Color32::TRANSPARENT, 0.0, 1.0);
}

fn blit_geo(p: &Painter, geo: &Geometry, xf: Xf, origin: Pos2, zoom: f32, fill: Color32, stroke: Color32, stroke_w: f32, op: f32) {
    if geo.verts.is_empty() { return; }
    let map = |v: Vec2| {
        let c = xf.to_canvas(vec2(v.x*xf.w*0.5, v.y*xf.h*0.5));
        pos2(origin.x+c.x*zoom, origin.y+c.y*zoom)
    };
    let mut mesh = Mesh::default();
    for v in &geo.verts { mesh.colored_vertex(map(*v), fill); }
    mesh.indices.extend_from_slice(&geo.tris);
    p.add(Shape::mesh(mesh));
    if stroke_w>0.01 {
        let sc = mul_alpha(stroke, op);
        for o in &geo.outlines {
            let pts: Vec<Pos2> = o.iter().map(|v| map(*v)).collect();
            p.add(Shape::closed_line(pts, Stroke::new(stroke_w*zoom, sc)));
        }
    }
}

fn paint_thumb(p: &Painter, rect: Rect, g: &Geometry, rot_deg: f32, hovered: bool) {
    let (top,bot) = if hovered { (rgb(66,80,102),rgb(30,38,50)) } else { (rgb(48,58,74),rgb(24,30,40)) };
    vgrad(p, rect, top, bot);
    p.rect_stroke(rect, 4.0, Stroke::new(1.0, if hovered { rgb(80,180,255) } else { Color32::from_black_alpha(200) }));
    let (s,c) = rot_deg.to_radians().sin_cos();
    let k = rect.width()*0.36;
    let ctr = rect.center();
    let mut mesh = Mesh::default();
    for v in &g.verts {
        let (x,y) = (v.x*c-v.y*s, v.x*s+v.y*c);
        let tt = ((y+1.0)*0.5).clamp(0.0,1.0);
        let col = rgb(176,228,255).lerp_to_gamma(rgb(24,132,232), tt);
        mesh.colored_vertex(pos2(ctr.x+x*k, ctr.y+y*k), col);
    }
    mesh.indices.extend_from_slice(&g.tris);
    p.add(Shape::mesh(mesh));
}

fn prop_row(ui: &mut Ui, l: &mut Layer, p: usize, t: f32, ease: Ease, speed: f64, lo: f32, hi: f32, suffix: &str) {
    let name = model::PROP_NAMES[p];
    ui.horizontal(|ui| {
        ui.add_sized([72.0,18.0], egui::Label::new(name));
        let mut v = l.value(p,t);
        let r = ui.add(egui::DragValue::new(&mut v).speed(speed).range(lo..=hi).suffix(suffix));
        if r.changed() { l.set_value(p,t,v,ease); }
        let animated = !l.tracks[p].keys.is_empty();
        let on_key   = l.tracks[p].key_at(t).is_some();
        if icon_button(ui, Icon::Diamond(on_key), vec2(26.0,22.0), animated).clicked() { l.toggle_key(p,t,ease); }
    });
}
