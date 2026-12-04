// WoW Cursors - app de escritorio (Rust + egui 0.37)
// Elegi un cursor para cada rol de Windows, mira como se ve y aplicalo con un click.

mod assets;
mod curwriter;
mod model;
mod winsys;

use eframe::egui;
use egui::{Align2, Color32, ColorImage, CornerRadius, FontId, Rect, Sense, Stroke, TextureHandle, TextureOptions, Vec2};
use model::{Config, Entry, Library, Status};
use std::collections::HashMap;

const GOLD: Color32 = Color32::from_rgb(255, 209, 0);
const GOLD_DIM: Color32 = Color32::from_rgb(178, 143, 32);
const BG: Color32 = Color32::from_rgb(20, 19, 17);
const PANEL: Color32 = Color32::from_rgb(32, 30, 27);
const PANEL_HI: Color32 = Color32::from_rgb(46, 43, 38);
const TEXT: Color32 = Color32::from_rgb(226, 222, 214);
const TEXT_DIM: Color32 = Color32::from_rgb(150, 145, 136);
const UV: Rect = Rect { min: egui::pos2(0.0, 0.0), max: egui::pos2(1.0, 1.0) };

struct Tex {
    frames: Vec<TextureHandle>,
    delay: u32,
}

pub struct App {
    lib: Library,
    cfg: Config,
    sel_role: usize,
    search: String,
    group: Option<String>,
    tex: HashMap<String, Option<Tex>>,
    status: String,
    status_kind: Status,
    show_help: bool,
}

fn frame_index(ctx: &egui::Context, n: usize, delay: u32) -> usize {
    if n <= 1 {
        return 0;
    }
    let t = ctx.input(|i| i.time);
    let ms = (t * 1000.0) as u64;
    ((ms / delay.max(16) as u64) % n as u64) as usize
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = BG;
        visuals.window_fill = PANEL;
        visuals.override_text_color = Some(TEXT);
        visuals.selection.bg_fill = GOLD_DIM;
        visuals.widgets.inactive.bg_fill = PANEL_HI;
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(70, 63, 40);
        visuals.widgets.active.bg_fill = GOLD_DIM;
        cc.egui_ctx.set_visuals(visuals);

        let mut app = App::build_app();
        app.status = "Listo. Elegi un rol a la izquierda y un cursor a la derecha.".to_string();
        app
    }

    fn build_app() -> Self {
        let lib = match assets::load_library() {
            Ok(l) => l,
            Err(e) => Library { version: 0, name: format!("ERROR: {}", e), roles: vec![], entries: vec![] },
        };
        let mut cfg = assets::load_config();
        for r in &lib.roles {
            cfg.assign.entry(r.id.clone()).or_insert_with(|| r.default.clone());
        }
        App {
            lib,
            cfg,
            sel_role: 0,
            search: String::new(),
            group: None,
            tex: HashMap::new(),
            status: String::new(),
            status_kind: Status::Idle,
            show_help: false,
        }
    }

    fn entry_of(&self, role: &str) -> Option<Entry> {
        let id = self.cfg.assign.get(role).cloned()?;
        assets::find(&self.lib, &id).cloned()
    }

    fn textures(&mut self, ctx: &egui::Context, id: &str) -> Option<&Tex> {
        if !self.tex.contains_key(id) {
            let root = assets::asset_root();
            let entry = assets::find(&self.lib, id).cloned();
            let built = entry.and_then(|e| {
                let mut frames = Vec::new();
                for rel in &e.frames {
                    if let Ok(f) = assets::load_frame(&root, rel) {
                        let img = ColorImage::from_rgba_unmultiplied([f.w as usize, f.h as usize], &f.px);
                        let name = format!("{}-{}", e.id, frames.len());
                        frames.push(ctx.load_texture(name, img, TextureOptions::NEAREST));
                    }
                }
                if frames.is_empty() { None } else { Some(Tex { frames, delay: e.delay.max(16) }) }
            });
            self.tex.insert(id.to_string(), built);
        }
        self.tex.get(id).and_then(|o| o.as_ref())
    }

    fn tex_frame(&mut self, ctx: &egui::Context, id: &str) -> Option<TextureHandle> {
        let (n, d) = match self.textures(ctx, id) {
            Some(t) => (t.frames.len(), t.delay),
            None => return None,
        };
        let idx = frame_index(ctx, n, d);
        let t = self.textures(ctx, id)?;
        t.frames.get(idx).cloned()
    }

    fn do_apply(&mut self) {
        let root = assets::asset_root();
        let dir = winsys::cursors_dir();
        if let Err(e) = std::fs::create_dir_all(&dir) {
            self.status = format!("No pude crear {}: {}", dir.display(), e);
            self.status_kind = Status::Err;
            return;
        }
        let mut paths: Vec<(String, String)> = Vec::new();
        let mut errs: Vec<String> = Vec::new();
        for role in self.lib.roles.clone() {
            let eid = self.cfg.assign.get(&role.id).cloned().unwrap_or_else(|| role.default.clone());
            let entry = match assets::find(&self.lib, &eid) {
                Some(e) => e.clone(),
                None => { errs.push(format!("{}: falta '{}'", role.id, eid)); continue; }
            };
            let mut frames = Vec::new();
            for rel in &entry.frames {
                match assets::load_frame(&root, rel) {
                    Ok(f) => frames.push(f),
                    Err(e) => errs.push(e),
                }
            }
            if frames.is_empty() { continue; }
            let hx = entry.hotspot[0].clamp(0, 31) as u16;
            let hy = entry.hotspot[1].clamp(0, 31) as u16;
            let (data, ext) = if frames.len() > 1 {
                let delays = vec![entry.delay; frames.len()];
                (curwriter::build_ani(&frames, &delays, hx, hy, &role.id), "ani")
            } else {
                (curwriter::build_cur(&frames[0], hx, hy), "cur")
            };
            let fname = format!("wow-{}.{}", role.id.to_lowercase(), ext);
            let path = dir.join(fname);
            if let Err(e) = std::fs::write(&path, data) {
                errs.push(format!("{}: {}", path.display(), e));
                continue;
            }
            paths.push((role.id.clone(), path.to_string_lossy().to_string()));
        }

        match winsys::write_scheme(&paths) {
            Ok(_) => {
                let ok = winsys::apply();
                self.cfg.last_applied = winsys::SCHEME_NAME.to_string();
                assets::save_config(&self.cfg);
                self.status = if ok {
                    format!("Aplicado: {} cursores. Windows ya los esta usando.", paths.len())
                } else {
                    "Registro escrito, pero Windows no recargo los cursores (proba cerrar y abrir una app).".to_string()
                };
                self.status_kind = if ok { Status::Ok } else { Status::Err };
            }
            Err(e) => {
                self.status = format!("Error escribiendo el registro: {}", e);
                self.status_kind = Status::Err;
            }
        }
        if !errs.is_empty() {
            self.status = format!("{} | avisos: {}", self.status, errs.join("; "));
        }
    }

    fn do_restore(&mut self) {
        match winsys::clear_scheme() {
            Ok(_) => {
                let ok = winsys::apply();
                self.cfg.last_applied.clear();
                assets::save_config(&self.cfg);
                self.status = if ok { "Restaurado a los cursores de Windows.".to_string() } else { "Restaurado en el registro (Windows no recargo).".to_string() };
                self.status_kind = Status::Ok;
            }
            Err(e) => {
                self.status = format!("Error: {}", e);
                self.status_kind = Status::Err;
            }
        }
    }

    fn preset_classic(&mut self) {
        for r in self.lib.roles.clone() {
            self.cfg.assign.insert(r.id.clone(), r.default.clone());
        }
        assets::save_config(&self.cfg);
        self.status = "Preset 'WoW completo' cargado. Apreta Aplicar.".to_string();
        self.status_kind = Status::Idle;
    }

    fn preset_minimal(&mut self) {
        let map: [(&str, &str); 17] = [
            ("Arrow", "gauntlet"), ("Help", "quest-done"), ("AppStarting", "gauntlet"),
            ("Wait", "gauntlet-cast"), ("Crosshair", "crosshairs"), ("IBeam", "custom-ibeam"),
            ("NWPen", "custom-ibeam"), ("No", "custom-no"), ("SizeAll", "cursormove"),
            ("SizeNS", "cursormove"), ("SizeWE", "cursormove"), ("SizeNWSE", "size-right"),
            ("SizeNESW", "size-left"), ("UpArrow", "openhand-small"), ("Hand", "openhand"),
            ("Person", "talk"), ("Pin", "map-pin"),
        ];
        for (r, e) in map {
            self.cfg.assign.insert(r.to_string(), e.to_string());
        }
        assets::save_config(&self.cfg);
        self.status = "Preset 'Minimal' cargado (sin animaciones). Apreta Aplicar.".to_string();
        self.status_kind = Status::Idle;
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.add_space(14.0);
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("WoW Cursors").size(26.0).color(GOLD).strong());
                ui.label(egui::RichText::new("Cursores de World of Warcraft para Windows, por rol").size(12.0).color(TEXT_DIM));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(14.0);
                if ui.add(egui::Button::new(egui::RichText::new("Ayuda").size(13.0))).clicked() {
                    self.show_help = !self.show_help;
                }
                if ui.add(egui::Button::new(egui::RichText::new("Restaurar Windows").size(13.0))).clicked() {
                    self.do_restore();
                }
                let btn = egui::Button::new(egui::RichText::new("Aplicar (1 click)").size(15.0).color(Color32::BLACK).strong())
                    .fill(GOLD)
                    .min_size(egui::vec2(150.0, 30.0));
                if ui.add(btn).clicked() {
                    self.do_apply();
                }
            });
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(14.0);
            let col = match self.status_kind {
                Status::Ok => Color32::from_rgb(120, 200, 110),
                Status::Err => Color32::from_rgb(230, 110, 100),
                Status::Idle => TEXT_DIM,
            };
            ui.label(egui::RichText::new(&self.status).size(12.0).color(col));
        });
        ui.add_space(8.0);
    }

    fn roles_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Roles de Windows").size(14.0).color(GOLD).strong());
        });
        ui.add_space(4.0);
        for i in 0..self.lib.roles.len() {
            let role = self.lib.roles[i].clone();
            let current = self.entry_of(&role.id);
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 50.0), Sense::click());
            let selected = i == self.sel_role;
            let bg = if selected { PANEL_HI } else if resp.hovered() { Color32::from_rgb(40, 37, 32) } else { PANEL };
            ui.painter().rect_filled(rect.shrink2(Vec2::new(6.0, 2.0)), CornerRadius::same(6), bg);
            if selected {
                ui.painter().rect_stroke(rect.shrink2(Vec2::new(6.0, 2.0)), CornerRadius::same(6), Stroke::new(1.5, GOLD), egui::StrokeKind::Inside);
            }

            let pv = Rect::from_min_size(rect.min + Vec2::new(12.0, 7.0), Vec2::new(36.0, 36.0));
            ui.painter().rect_filled(pv, CornerRadius::same(4), Color32::from_rgb(58, 56, 50));
            if let Some(eid) = self.cfg.assign.get(&role.id).cloned() {
                if let Some(h) = self.tex_frame(ctx, &eid) {
                    ui.painter().image(h.id(), pv.shrink(2.0), UV, Color32::WHITE);
                }
            }

            let label = current.map(|e| e.label).unwrap_or_else(|| "(sin asignar)".to_string());
            ui.painter().text(rect.min + Vec2::new(58.0, 15.0), Align2::LEFT_CENTER, &role.label, FontId::proportional(14.0), TEXT);
            ui.painter().text(rect.min + Vec2::new(58.0, 33.0), Align2::LEFT_CENTER, &label, FontId::proportional(11.5), GOLD_DIM);
            if resp.clicked() {
                self.sel_role = i;
            }
            resp.on_hover_text(&role.why);
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            if ui.add(egui::Button::new("WoW completo").small()).clicked() { self.preset_classic(); }
            if ui.add(egui::Button::new("Minimal").small()).clicked() { self.preset_minimal(); }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(format!("Se instala en ...\\Cursors\\{}", winsys::FOLDER)).size(10.0).color(TEXT_DIM));
        });
    }

    /// Dibuja un cursor de la libreria. Devuelve true si lo clickearon.
    fn tile(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, e: &Entry, current: &str, rec: bool) -> bool {
        let tile = Vec2::new(104.0, 118.0);
        let (rect, resp) = ui.allocate_exact_size(tile, Sense::click());
        let is_cur = e.id == current;
        let bg = if is_cur { PANEL_HI } else if resp.hovered() { Color32::from_rgb(42, 39, 34) } else { PANEL };
        ui.painter().rect_filled(rect, CornerRadius::same(8), bg);
        if is_cur {
            ui.painter().rect_stroke(rect, CornerRadius::same(8), Stroke::new(2.0, GOLD), egui::StrokeKind::Inside);
        } else if rec {
            ui.painter().rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, GOLD_DIM), egui::StrokeKind::Inside);
        }
        let pv = Rect::from_center_size(rect.center() - Vec2::new(0.0, 22.0), Vec2::new(64.0, 64.0));
        ui.painter().rect_filled(pv.expand(4.0), CornerRadius::same(6), Color32::from_rgb(60, 58, 52));
        if let Some(h) = self.tex_frame(ctx, &e.id) {
            ui.painter().image(h.id(), pv, UV, Color32::WHITE);
        }
        let hx = e.hotspot[0].clamp(0, 31) as f32;
        let hy = e.hotspot[1].clamp(0, 31) as f32;
        let hp = pv.min + Vec2::new((hx + 0.5) * pv.width() / 32.0, (hy + 0.5) * pv.height() / 32.0);
        let red = Color32::from_rgb(230, 60, 60);
        ui.painter().line_segment([hp - Vec2::new(4.0, 0.0), hp + Vec2::new(4.0, 0.0)], Stroke::new(1.0, red));
        ui.painter().line_segment([hp - Vec2::new(0.0, 4.0), hp + Vec2::new(0.0, 4.0)], Stroke::new(1.0, red));

        let galley = ui.painter().layout(e.label.clone(), FontId::proportional(11.0), TEXT, tile.x - 12.0);
        let gpos = egui::pos2(rect.center().x - galley.size().x / 2.0, rect.max.y - 30.0);
        ui.painter().galley(gpos, galley, TEXT);
        if e.animated {
            ui.painter().text(rect.max - Vec2::new(8.0, 6.0), Align2::RIGHT_BOTTOM, format!("{}f", e.nframes), FontId::proportional(9.5), GOLD_DIM);
        }
        if rec {
            // rombito dorado: este cursor esta recomendado para el rol elegido
            let c = rect.min + Vec2::new(13.0, 13.0);
            ui.painter().add(egui::Shape::convex_polygon(
                vec![c + Vec2::new(0.0, -4.5), c + Vec2::new(4.5, 0.0), c + Vec2::new(0.0, 4.5), c + Vec2::new(-4.5, 0.0)],
                GOLD,
                Stroke::NONE,
            ));
        }
        let clicked = resp.clicked();
        resp.on_hover_text(format!("{}\n\n{}", e.desc, e.id));
        clicked
    }

    fn picker(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let role = match self.lib.roles.get(self.sel_role) { Some(r) => r.clone(), None => return };
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(format!("{}  -  {}", role.label, role.id)).size(18.0).color(GOLD).strong());
                ui.label(egui::RichText::new(&role.why).size(12.0).color(TEXT_DIM));
                let cur = self.cfg.assign.get(&role.id).cloned().unwrap_or_else(|| "-".to_string());
                let lbl = self.entry_of(&role.id).map(|e| e.label).unwrap_or_else(|| "sin asignar".to_string());
                ui.label(egui::RichText::new(format!("Asignado: {}  ({})", lbl, cur)).size(11.0).color(GOLD_DIM));
            });
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Buscar cursor...").desired_width(190.0));
            ui.add_space(6.0);
            for g in ["Todos", "wow", "custom", "4u"] {
                let sel = (g == "Todos" && self.group.is_none()) || self.group.as_deref() == Some(g);
                let label = match g { "wow" => "WoW", "custom" => "Dibujados", "4u" => "Animados", _ => "Todos" };
                if ui.add(egui::Button::selectable(sel, label)).clicked() {
                    self.group = if g == "Todos" { None } else { Some(g.to_string()) };
                }
            }
        });
        ui.add_space(8.0);

        let search = self.search.to_lowercase();
        let group = self.group.clone();
        let items: Vec<Entry> = self.lib.entries.iter()
            .filter(|e| group.as_ref().map(|g| &e.group == g).unwrap_or(true))
            .filter(|e| search.is_empty()
                || e.label.to_lowercase().contains(&search)
                || e.id.to_lowercase().contains(&search)
                || e.desc.to_lowercase().contains(&search))
            .cloned()
            .collect();

        let current_id = self.cfg.assign.get(&role.id).cloned().unwrap_or_default();
        let mut pick: Option<String> = None;

        let recs: Vec<Entry> = role.recs.iter()
            .filter_map(|id| assets::find(&self.lib, id).cloned())
            .collect();
        let rec_ids: Vec<String> = recs.iter().map(|e| e.id.clone()).collect();

        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(4.0);
            if !recs.is_empty() {
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new("Recomendados para este rol").size(13.5).color(GOLD).strong());
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(format!("{} cursores que le quedan bien", recs.len())).size(11.0).color(TEXT_DIM));
                });
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(10.0);
                    for e in &recs {
                        if self.tile(ui, ctx, e, &current_id, true) { pick = Some(e.id.clone()); }
                    }
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new(format!("Todos los cursores ({})", items.len())).size(12.5).color(TEXT_DIM).strong());
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("el rombito dorado marca los recomendados").size(10.5).color(Color32::from_rgb(110, 104, 94)));
                });
                ui.add_space(2.0);
            }
            ui.horizontal_wrapped(|ui| {
                ui.add_space(10.0);
                for e in &items {
                    let rec = rec_ids.iter().any(|r| r == &e.id);
                    if self.tile(ui, ctx, e, &current_id, rec) { pick = Some(e.id.clone()); }
                }
            });
            ui.add_space(10.0);
        });

        if let Some(id) = pick {
            self.cfg.assign.insert(role.id.clone(), id);
            assets::save_config(&self.cfg);
            self.status = format!("{} asignado. Apreta Aplicar para que Windows lo use.", role.label);
            self.status_kind = Status::Idle;
        }
    }

    fn help_window(&mut self, ctx: &egui::Context) {
        if !self.show_help { return; }
        let mut open = self.show_help;
        egui::Window::new("Que es cada rol")
            .open(&mut open)
            .resizable(true)
            .default_width(560.0)
            .show(ctx, |ui| {
                ui.label(egui::RichText::new("Windows tiene 17 roles de cursor. Cada uno se dispara en un momento distinto:").size(12.5));
                ui.add_space(6.0);
                egui::Grid::new("roles_help").num_columns(2).striped(true).show(ui, |ui| {
                    for r in &self.lib.roles {
                        ui.label(egui::RichText::new(&r.label).color(GOLD).strong());
                        ui.label(egui::RichText::new(&r.why).size(11.5));
                        ui.end_row();
                    }
                });
                ui.add_space(8.0);
                ui.label(egui::RichText::new("La app escribe los .cur/.ani en tu carpeta de usuario y actualiza HKCU\\Control Panel\\Cursors. No toca archivos del sistema.").size(11.0).color(TEXT_DIM));
            });
        self.show_help = open;
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        ctx.request_repaint_after(std::time::Duration::from_millis(40));

        egui::Panel::top("header").frame(egui::Frame::NONE.fill(PANEL)).show(ui, |ui| self.header(ui));
        egui::Panel::left("roles")
            .resizable(true)
            .default_size(370.0)
            .min_size(300.0)
            .frame(egui::Frame::NONE.fill(BG))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.roles_panel(ui, &ctx));
            });
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(BG)).show(ui, |ui| self.picker(ui, &ctx));
        self.help_window(&ctx);
    }
}

fn main() -> eframe::Result<()> {
    // Modo consola: wow-cursors.exe --apply | --restore | --list
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(cmd) = args.first() {
        match cmd.as_str() {
            "--apply" => {
                let mut app = App::build_app();
                if app.lib.roles.is_empty() {
                    println!("ERROR: {}", app.lib.name);
                    return Ok(());
                }
                app.do_apply();
                println!("{}", app.status);
                return Ok(());
            }
            "--restore" => {
                let mut app = App::build_app();
                app.do_restore();
                println!("{}", app.status);
                return Ok(());
            }
            "--list" => {
                let app = App::build_app();
                println!("{:<18} {:<26} {}", "ROL", "NOMBRE DE WINDOWS", "CURSOR ASIGNADO");
                for r in &app.lib.roles {
                    let cur = app.cfg.assign.get(&r.id).cloned().unwrap_or_default();
                    println!("{:<18} {:<26} {}", r.id, r.label, cur);
                }
                return Ok(());
            }
            "--help" | "-h" => {
                println!("WoW Cursors");
                println!("  (sin argumentos)  abre la app");
                println!("  --apply           aplica la configuracion actual");
                println!("  --restore         vuelve a los cursores de Windows");
                println!("  --list            muestra rol -> cursor asignado");
                return Ok(());
            }
            _ => {}
        }
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1000.0, 700.0])
            .with_min_inner_size([820.0, 560.0])
            .with_title("WoW Cursors"),
        centered: true,
        ..Default::default()
    };
    eframe::run_native("WoW Cursors", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
