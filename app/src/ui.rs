//! Componentes pintados y pantallas de la app.
//!
//! Todo el look sale de theme.rs. Los widgets son propios para que las
//! microinteracciones (hover, foco, seleccion, scrub) sean las del mockup.

use crate::model::{Entry, Status};
use crate::theme::{self, color as C, metrics as M, size as S, text as T};
use crate::{assets, winsys, App, REPO};
use eframe::egui;
use egui::{
    Align, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Id, Key, Layout, Modifiers,
    Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2,
};

const UV: Rect = Rect {
    min: egui::pos2(0.0, 0.0),
    max: egui::pos2(1.0, 1.0),
};

// ---------------------------------------------------------------------------
// Iconos vectoriales
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Search,
    Check,
    Reset,
    Plus,
    Minus,
    Sparkle,
    Help,
    Info,
}

fn ip(rect: Rect, x: f32, y: f32) -> Pos2 {
    egui::pos2(
        rect.min.x + x * rect.width(),
        rect.min.y + y * rect.height(),
    )
}

/// Dibuja un icono centrado en rect, con el color y grosor pedidos.
pub fn icon(painter: &egui::Painter, rect: Rect, kind: Icon, color: Color32, width: f32) {
    let stroke = Stroke::new(width, color);
    let r = rect;
    match kind {
        Icon::Search => {
            painter.circle_stroke(ip(r, 0.42, 0.42), r.width() * 0.26, stroke);
            painter.line_segment([ip(r, 0.61, 0.61), ip(r, 0.84, 0.84)], stroke);
        }
        Icon::Check => {
            painter.line_segment([ip(r, 0.2, 0.53), ip(r, 0.42, 0.74)], stroke);
            painter.line_segment([ip(r, 0.42, 0.74), ip(r, 0.8, 0.28)], stroke);
        }
        Icon::Reset => {
            let c = ip(r, 0.5, 0.5);
            let rad = r.width() * 0.3;
            let mut pts = Vec::new();
            for i in 0..=26 {
                let a = 0.7 + i as f32 * (std::f32::consts::TAU - 0.7) / 26.0;
                pts.push(c + Vec2::new(a.cos() * rad, a.sin() * rad));
            }
            painter.add(egui::Shape::line(pts, stroke));
            painter.line_segment([ip(r, 0.72, 0.16), ip(r, 0.9, 0.22)], stroke);
            painter.line_segment([ip(r, 0.9, 0.22), ip(r, 0.84, 0.4)], stroke);
        }
        Icon::Plus => {
            painter.line_segment([ip(r, 0.5, 0.25), ip(r, 0.5, 0.75)], stroke);
            painter.line_segment([ip(r, 0.25, 0.5), ip(r, 0.75, 0.5)], stroke);
        }
        Icon::Minus => {
            painter.line_segment([ip(r, 0.25, 0.5), ip(r, 0.75, 0.5)], stroke);
        }
        Icon::Sparkle => {
            let c = ip(r, 0.5, 0.5);
            let outer = r.width() * 0.5;
            let inner = outer * 0.32;
            let mut pts = Vec::new();
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0 - std::f32::consts::FRAC_PI_2;
                let rad = if i % 2 == 0 { outer } else { inner };
                pts.push(c + Vec2::new(a.cos() * rad, a.sin() * rad));
            }
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Help => {
            painter.circle_stroke(ip(r, 0.5, 0.5), r.width() * 0.42, stroke);
            painter.text(
                ip(r, 0.5, 0.52),
                Align2::CENTER_CENTER,
                "?",
                FontId::new(r.height() * 0.62, theme::font::body_bold()),
                color,
            );
        }
        Icon::Info => {
            painter.circle_stroke(ip(r, 0.5, 0.5), r.width() * 0.42, stroke);
            painter.circle_filled(ip(r, 0.5, 0.28), width * 1.1, color);
            painter.line_segment([ip(r, 0.5, 0.44), ip(r, 0.5, 0.74)], stroke);
        }
    }
}

// ---------------------------------------------------------------------------
// Botones
// ---------------------------------------------------------------------------

fn font(size: f32, bold: bool) -> FontId {
    if bold {
        FontId::new(size, theme::font::body_bold())
    } else {
        FontId::new(size, FontFamily::Proportional)
    }
}

fn measure(ui: &Ui, text: &str, size: f32, bold: bool) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), font(size, bold), Color32::WHITE)
        .size()
        .x
}

fn paint_label(
    painter: &egui::Painter,
    pos: Pos2,
    anchor: Align2,
    text: &str,
    size: f32,
    bold: bool,
    color: Color32,
) {
    painter.text(pos, anchor, text, font(size, bold), color);
}

/// Botón primario dorado. Altura configurable (36 por defecto, 38 en el CTA).
pub fn primary(ui: &mut Ui, label: &str, enabled: bool, height: f32) -> Response {
    let size = S::LABEL;
    let w = measure(ui, label, size, true) + 30.0;
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, height), sense);
    let hover = enabled && resp.hovered();
    let down = enabled && resp.is_pointer_button_down_on();
    let fill = if !enabled {
        C::RAISED
    } else if down {
        C::GOLD_PRESSED
    } else if hover {
        C::GOLD_HOVER
    } else {
        C::GOLD
    };
    let fg = if enabled { C::ON_GOLD } else { C::FAINT };
    let stroke = if enabled {
        Stroke::new(1.0, C::GOLD_HOVER)
    } else {
        Stroke::new(1.0, C::LINE)
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(M::RADIUS_M),
        fill,
        stroke,
        StrokeKind::Inside,
    );
    paint_label(
        ui.painter(),
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        size,
        true,
        fg,
    );
    theme::focus_ring(ui, &resp, M::RADIUS_M);
    resp
}

/// Botón secundario con borde. Altura 32 por defecto.
pub fn secondary(ui: &mut Ui, label: &str) -> Response {
    let size = S::SMALL + 0.5;
    let w = measure(ui, label, size, false) + 24.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, M::BUTTON_H), Sense::click());
    let hover = resp.hovered();
    let fill = if hover {
        C::HOVER
    } else {
        Color32::TRANSPARENT
    };
    let stroke = if hover {
        Stroke::new(1.0, C::GOLD_DIM)
    } else {
        Stroke::new(1.0, C::LINE_STRONG)
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(M::RADIUS_S + 1),
        fill,
        stroke,
        StrokeKind::Inside,
    );
    paint_label(
        ui.painter(),
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        size,
        false,
        if hover { C::GOLD } else { C::TEXT },
    );
    theme::focus_ring(ui, &resp, M::RADIUS_S + 1);
    resp
}

/// Botón terciario sin caja (texto): para acciones destructivas o enlaces.
pub fn text_button(ui: &mut Ui, label: &str, color: Color32) -> Response {
    let size = S::SMALL + 0.5;
    let w = measure(ui, label, size, false) + 16.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(M::RADIUS_S), C::HOVER);
    }
    paint_label(
        ui.painter(),
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        size,
        false,
        if resp.hovered() { C::TEXT } else { color },
    );
    theme::focus_ring(ui, &resp, M::RADIUS_S);
    resp
}

/// Cuadrado solo-icono. size en puntos (default 32).
pub fn icon_button(ui: &mut Ui, kind: Icon, size: f32, tooltip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let hover = resp.hovered();
    if hover {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(M::RADIUS_S), C::RAISED);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(M::RADIUS_S),
            Stroke::new(1.0, C::LINE_STRONG),
            StrokeKind::Inside,
        );
    }
    let inner = rect.shrink(size * 0.3);
    icon(
        ui.painter(),
        inner,
        kind,
        if hover { C::TEXT } else { C::MUTED },
        (size / 16.0).clamp(1.0, 2.0),
    );
    theme::focus_ring(ui, &resp, M::RADIUS_S);
    if !tooltip.is_empty() {
        return resp.on_hover_text(tooltip);
    }
    resp
}

/// Chip de preset: borde dorado y texto dorado cuando esta seleccionado.
pub fn chip(ui: &mut Ui, label: &str, selected: bool) -> Response {
    let size = S::SMALL;
    let w = (measure(ui, label, size, selected) + 26.0).max(96.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::click());
    let hover = resp.hovered();
    let fill = if selected {
        C::GOLD_SOFT
    } else if hover {
        C::RAISED
    } else {
        Color32::TRANSPARENT
    };
    let stroke = if selected {
        Stroke::new(1.0, C::GOLD)
    } else if hover {
        Stroke::new(1.0, C::GOLD_DIM)
    } else {
        Stroke::new(1.0, C::LINE_STRONG)
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(M::RADIUS_S),
        fill,
        stroke,
        StrokeKind::Inside,
    );
    paint_label(
        ui.painter(),
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        size,
        selected,
        if selected {
            C::GOLD
        } else if hover {
            C::TEXT
        } else {
            C::TEXT_2
        },
    );
    theme::focus_ring(ui, &resp, M::RADIUS_S);
    resp
}

/// Pestaña con conteo y subrayado dorado.
pub fn tab(ui: &mut Ui, label: &str, count: usize, selected: bool) -> Response {
    let size = S::SMALL + 0.5;
    let lw = measure(ui, label, size, selected);
    let cw = measure(ui, &count.to_string(), S::CAPTION, false);
    let w = lw + cw + 16.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::click());
    let hover = resp.hovered();
    let y = rect.center().y - 2.0;
    paint_label(
        ui.painter(),
        egui::pos2(rect.left() + 4.0, y),
        Align2::LEFT_CENTER,
        label,
        size,
        selected,
        if selected {
            C::TEXT
        } else if hover {
            C::TEXT
        } else {
            C::MUTED
        },
    );
    paint_label(
        ui.painter(),
        egui::pos2(rect.left() + 4.0 + lw + 6.0, y + 0.5),
        Align2::LEFT_CENTER,
        &count.to_string(),
        S::CAPTION,
        false,
        if selected { C::GOLD_DIM } else { C::FAINT },
    );
    if selected {
        ui.painter().rect_filled(
            Rect::from_min_size(
                egui::pos2(rect.left(), rect.bottom() - 2.0),
                Vec2::new(rect.width(), 2.0),
            ),
            CornerRadius::same(1),
            C::GOLD,
        );
    }
    theme::focus_ring(ui, &resp, M::RADIUS_S);
    resp
}

/// Checkbox custom: caja de 16 px, check dorado.
pub fn checkbox(ui: &mut Ui, value: &mut bool, label: &str) -> Response {
    let size = S::SMALL + 0.5;
    let w = measure(ui, label, size, false) + 26.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::click());
    if resp.clicked() {
        *value = !*value;
    }
    let box_rect = Rect::from_center_size(
        egui::pos2(rect.left() + 8.0, rect.center().y),
        Vec2::new(16.0, 16.0),
    );
    let hover = resp.hovered();
    if *value {
        ui.painter().rect(
            box_rect,
            CornerRadius::same(4),
            C::GOLD,
            Stroke::new(1.0, C::GOLD_HOVER),
            StrokeKind::Inside,
        );
        icon(
            ui.painter(),
            box_rect.shrink(2.5),
            Icon::Check,
            C::ON_GOLD,
            1.8,
        );
    } else {
        ui.painter().rect(
            box_rect,
            CornerRadius::same(4),
            Color32::TRANSPARENT,
            Stroke::new(
                1.0,
                if hover {
                    C::LINE_CONTROL
                } else {
                    C::LINE_STRONG
                },
            ),
            StrokeKind::Inside,
        );
    }
    paint_label(
        ui.painter(),
        egui::pos2(box_rect.right() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        size,
        false,
        if hover { C::TEXT } else { C::TEXT_2 },
    );
    theme::focus_ring(ui, &resp, 4);
    resp
}

/// Campo de busqueda pintado, con icono y atajo. Devuelve el Response del texto.
pub fn search_box(ui: &mut Ui, text: &mut String, width: f32) -> Response {
    let (rect, bg_resp) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::click());
    let id = Id::unique("wowc-search");
    let focused = ui.memory(|m| m.has_focus(id));
    let stroke = if focused {
        Stroke::new(1.0, C::GOLD_DIM)
    } else {
        Stroke::new(1.0, C::LINE_STRONG)
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(M::RADIUS_M),
        C::WELL,
        stroke,
        StrokeKind::Inside,
    );
    icon(
        ui.painter(),
        Rect::from_center_size(
            egui::pos2(rect.left() + 18.0, rect.center().y),
            Vec2::splat(16.0),
        ),
        Icon::Search,
        if focused { C::TEXT_2 } else { C::MUTED },
        1.5,
    );

    // Atajo Ctrl+F.
    let mods = ui.input(|i| i.modifiers);
    let ctrl_f = mods.command && ui.input(|i| i.key_pressed(Key::F));
    let kbd = "Ctrl+F";
    let kw = measure(ui, kbd, S::MICRO, false) + 12.0;
    let kbd_rect = Rect::from_center_size(
        egui::pos2(rect.right() - kw / 2.0 - 8.0, rect.center().y),
        Vec2::new(kw, 18.0),
    );
    ui.painter().rect(
        kbd_rect,
        CornerRadius::same(4),
        Color32::TRANSPARENT,
        Stroke::new(1.0, C::LINE),
        StrokeKind::Inside,
    );
    paint_label(
        ui.painter(),
        kbd_rect.center(),
        Align2::CENTER_CENTER,
        kbd,
        S::MICRO,
        false,
        C::FAINT,
    );

    let text_rect = Rect::from_min_max(
        egui::pos2(rect.left() + 32.0, rect.top() + 6.0),
        egui::pos2(kbd_rect.left() - 8.0, rect.bottom() - 6.0),
    );
    let te = ui.put(
        text_rect,
        egui::TextEdit::singleline(text)
            .id(id)
            .frame(egui::Frame::NONE)
            .hint_text("Buscar cursor...")
            .font(font(S::BODY + 0.5, false)),
    );
    if bg_resp.clicked() || ctrl_f {
        te.request_focus();
    }
    te
}

/// Punto de estado de 6 px.
pub fn status_dot(painter: &egui::Painter, center: Pos2, radius: f32, color: Color32) {
    painter.circle_filled(center, radius, color);
}

/// Pill con punto y texto (activo / pendiente / no instalado).
pub fn badge(ui: &mut Ui, label: &str, color: Color32) {
    let size = S::CAPTION;
    let w = measure(ui, label, size, true) + 30.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::hover());
    ui.painter().rect(
        rect,
        CornerRadius::same(11),
        C::RAISED,
        Stroke::new(1.0, C::LINE),
        StrokeKind::Inside,
    );
    status_dot(
        ui.painter(),
        egui::pos2(rect.left() + 12.0, rect.center().y),
        3.2,
        color,
    );
    paint_label(
        ui.painter(),
        egui::pos2(rect.left() + 20.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        size,
        true,
        color,
    );
}

/// Encabezado de seccion: micro etiqueta a la izquierda, caption opcional a la derecha.
pub fn section_header(ui: &mut Ui, label: &str, right: Option<&str>) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 18.0), Sense::hover());
    paint_label(
        ui.painter(),
        egui::pos2(rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        &label.to_uppercase(),
        S::MICRO,
        true,
        C::MUTED,
    );
    if let Some(right) = right {
        paint_label(
            ui.painter(),
            egui::pos2(rect.right(), rect.center().y),
            Align2::RIGHT_CENTER,
            right,
            S::CAPTION,
            false,
            C::MUTED,
        );
    }
}

/// Encabezado de seccion con una accion clickeable a la derecha.
fn section_header_action(ui: &mut Ui, label: &str, action: &str) -> Response {
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 18.0), Sense::click());
    let hover = resp.hovered();
    if hover {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    paint_label(
        ui.painter(),
        egui::pos2(rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        &label.to_uppercase(),
        S::MICRO,
        true,
        C::MUTED,
    );
    paint_label(
        ui.painter(),
        egui::pos2(rect.right(), rect.center().y),
        Align2::RIGHT_CENTER,
        action,
        S::CAPTION,
        false,
        if hover { C::GOLD_HOVER } else { C::GOLD_DIM },
    );
    resp
}

/// Separador de 1 px con aire.
pub fn divider(ui: &mut Ui) {
    ui.add_space(8.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    theme::hairline(ui, rect);
    ui.add_space(8.0);
}

// ---------------------------------------------------------------------------
// Filtros y helpers de pantalla
// ---------------------------------------------------------------------------

/// Pestanas del selector.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Filter {
    #[default]
    All,
    Animated,
    Recommended,
    Wow,
    Drawn,
}

fn role_name(role: &crate::model::RoleDef) -> &str {
    role.label_es.as_deref().unwrap_or(&role.label)
}

fn plural(n: usize) -> &'static str {
    if n == 1 {
        "cambio"
    } else {
        "cambios"
    }
}

fn help_button(ui: &mut Ui) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(94.0, M::BUTTON_H), Sense::click());
    let hover = resp.hovered();
    ui.painter().rect(
        rect,
        CornerRadius::same(M::RADIUS_S + 1),
        if hover {
            C::HOVER
        } else {
            Color32::TRANSPARENT
        },
        Stroke::new(1.0, if hover { C::GOLD_DIM } else { C::LINE_STRONG }),
        StrokeKind::Inside,
    );
    icon(
        ui.painter(),
        Rect::from_center_size(
            egui::pos2(rect.left() + 17.0, rect.center().y),
            Vec2::splat(14.0),
        ),
        Icon::Help,
        if hover { C::GOLD } else { C::TEXT_2 },
        1.3,
    );
    paint_label(
        ui.painter(),
        egui::pos2(rect.left() + 29.0, rect.center().y),
        Align2::LEFT_CENTER,
        "Ayuda",
        S::SMALL + 0.5,
        false,
        if hover { C::GOLD } else { C::TEXT },
    );
    theme::focus_ring(ui, &resp, M::RADIUS_S + 1);
    if hover {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn update_notice(ui: &mut Ui, tag: &str) -> Response {
    let text = format!("Hay una versión nueva: {}", tag);
    let w = measure(ui, &text, S::SMALL, false) + 34.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click());
    icon(
        ui.painter(),
        Rect::from_center_size(
            egui::pos2(rect.left() + 9.0, rect.center().y),
            Vec2::splat(14.0),
        ),
        Icon::Info,
        C::INFO,
        1.2,
    );
    paint_label(
        ui.painter(),
        egui::pos2(rect.left() + 21.0, rect.center().y),
        Align2::LEFT_CENTER,
        &text,
        S::SMALL,
        false,
        C::INFO,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text("Abrir la página de descargas")
}

fn open_external(target: &str) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", ""])
            .arg(target)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(target).spawn();
    }
}

fn open_releases() {
    open_external(&format!("https://github.com/{}/releases/latest", REPO));
}

fn open_cursors_folder() {
    open_external(&winsys::cursors_dir().display().to_string());
}

// ---------------------------------------------------------------------------
// Pantalla principal
// ---------------------------------------------------------------------------

impl App {
    pub(crate) fn ui_root(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.saw_anim = false;
        self.poll_update();
        self.handle_dropped(&ctx);
        self.keyboard_nav(&ctx);

        let width = ctx.content_rect().width();
        let compact = width < 1180.0;
        let rail_w = if compact {
            M::RAIL_W_COMPACT
        } else {
            M::RAIL_W
        };
        let detail_w = if compact {
            M::DETAIL_W_COMPACT
        } else {
            M::DETAIL_W
        };

        egui::Panel::top("wowc-header")
            .exact_size(M::HEADER_H)
            .frame(Frame::NONE.fill(C::SURFACE))
            .show(ui, |ui| self.header(ui));
        egui::Panel::bottom("wowc-footer")
            .exact_size(M::FOOTER_H)
            .frame(Frame::NONE.fill(C::SURFACE))
            .show(ui, |ui| self.footer(ui));
        egui::Panel::left("wowc-rail")
            .exact_size(rail_w)
            .resizable(false)
            .frame(
                Frame::NONE
                    .fill(C::BG)
                    .inner_margin(egui::Margin::symmetric(10, 8)),
            )
            .show(ui, |ui| self.rail(ui));
        egui::Panel::left("wowc-detail")
            .exact_size(detail_w)
            .resizable(false)
            .frame(
                Frame::NONE
                    .fill(C::BG)
                    .inner_margin(egui::Margin::symmetric(8, 8)),
            )
            .show(ui, |ui| self.detail(ui));
        egui::CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(C::BG)
                    .inner_margin(egui::Margin::symmetric(12, 8)),
            )
            .show(ui, |ui| self.picker(ui));

        self.help_modal(&ctx);
        self.restore_modal(&ctx);
        self.welcome_modal(&ctx);

        if self.saw_anim {
            ctx.request_repaint_after(std::time::Duration::from_millis(40));
        }
    }

    fn keyboard_nav(&mut self, ctx: &egui::Context) {
        if ctx.text_edit_focused() || self.show_help || self.confirm_restore || self.first_run {
            return;
        }
        if self.lib.roles.is_empty() {
            return;
        }
        let (left, right) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowLeft),
                i.consume_key(Modifiers::NONE, Key::ArrowRight),
            )
        });
        let n = self.lib.roles.len();
        if left {
            self.sel_role = (self.sel_role + n - 1) % n;
            self.scrub = None;
        }
        if right {
            self.sel_role = (self.sel_role + 1) % n;
            self.scrub = None;
        }
    }

    // -----------------------------------------------------------------------
    // Header
    // -----------------------------------------------------------------------

    fn header(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            ui.add_space(16.0);
            let (spark, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
            icon(ui.painter(), spark.shrink(2.0), Icon::Sparkle, C::GOLD, 1.6);
            ui.add_space(9.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(T::display("WoW Cursors"));
                ui.label(T::caption(
                    "Cursores de World of Warcraft para los 17 roles de Windows",
                ));
            });
            ui.add_space(28.0);
            let active = self.active_preset();
            let presets = self.lib.presets.clone();
            ui.label(T::micro("Presets"));
            ui.add_space(10.0);
            for p in &presets {
                if chip(ui, &p.label, active.as_deref() == Some(p.id.as_str())).clicked() {
                    self.apply_preset(p);
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(16.0);
                if help_button(ui).clicked() {
                    self.show_help = true;
                }
                if let Some(tag) = self.update_available.clone() {
                    if update_notice(ui, &tag).clicked() {
                        open_releases();
                    }
                }
            });
        });
    }

    fn active_preset(&self) -> Option<String> {
        self.lib
            .presets
            .iter()
            .find(|p| {
                !p.assign.is_empty()
                    && p.assign
                        .iter()
                        .all(|(role, eid)| self.cfg.assign.get(role) == Some(eid))
            })
            .map(|p| p.id.clone())
    }

    // -----------------------------------------------------------------------
    // Rail de roles
    // -----------------------------------------------------------------------

    fn rail(&mut self, ui: &mut Ui) {
        let active = self.installed.by_role.len();
        let total = self.lib.roles.len();
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 18.0), Sense::hover());
        paint_label(
            ui.painter(),
            egui::pos2(rect.left(), rect.center().y),
            Align2::LEFT_CENTER,
            "ROLES DE WINDOWS",
            S::MICRO,
            true,
            C::MUTED,
        );
        paint_label(
            ui.painter(),
            egui::pos2(rect.right(), rect.center().y),
            Align2::RIGHT_CENTER,
            &format!("{}/{} activos", active, total),
            S::CAPTION,
            false,
            if active == total { C::OK } else { C::MUTED },
        );
        ui.add_space(6.0);
        let rows = self.lib.roles.clone();
        let mut pick: Option<usize> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .id_salt("wowc-rail-scroll")
            .show(ui, |ui| {
                for (i, role) in rows.iter().enumerate() {
                    if self.role_row(ui, i, role) {
                        pick = Some(i);
                    }
                }
            });
        if let Some(i) = pick {
            self.sel_role = i;
            self.scrub = None;
        }
    }

    fn role_row(&mut self, ui: &mut Ui, idx: usize, role: &crate::model::RoleDef) -> bool {
        let ctx = ui.ctx().clone();
        let w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, M::ROW_H), Sense::click());
        let selected = idx == self.sel_role;
        let p = ui.painter().clone();
        if selected {
            p.rect_filled(rect, CornerRadius::same(M::RADIUS_S), C::RAISED);
            p.rect_filled(
                Rect::from_min_size(rect.min, Vec2::new(2.0, rect.height())),
                CornerRadius::same(1),
                C::GOLD,
            );
        } else if resp.hovered() {
            p.rect_filled(rect, CornerRadius::same(M::RADIUS_S), C::HOVER);
        }
        let thumb = Rect::from_center_size(
            egui::pos2(rect.left() + 15.0, rect.center().y),
            Vec2::splat(22.0),
        );
        p.rect_filled(thumb, CornerRadius::same(4), C::ART);
        let eid = self.cfg.assign.get(&role.id).cloned().unwrap_or_default();
        if !eid.is_empty() {
            if let Some(h) = self.tex_at(&ctx, &eid, 0) {
                p.image(h.id(), thumb, UV, Color32::WHITE);
            }
        }
        let entry_label = assets::find(&self.lib, &eid)
            .map(|e| e.label.clone())
            .unwrap_or_else(|| "sin asignar".to_string());
        let (chip, col) = self.role_status(&role.id);
        p.text(
            egui::pos2(rect.left() + 32.0, rect.center().y - 7.0),
            Align2::LEFT_CENTER,
            role_name(role),
            font(13.0, true),
            if selected { C::TEXT } else { C::TEXT_2 },
        );
        let sub = format!("{} · {}", entry_label, chip);
        let clip = Rect::from_min_max(
            egui::pos2(rect.left() + 32.0, rect.center().y + 1.0),
            egui::pos2(rect.right() - 18.0, rect.bottom()),
        );
        p.with_clip_rect(clip).text(
            egui::pos2(rect.left() + 32.0, rect.center().y + 9.0),
            Align2::LEFT_CENTER,
            sub,
            font(S::CAPTION, false),
            C::MUTED,
        );
        status_dot(
            &p,
            egui::pos2(rect.right() - 9.0, rect.center().y),
            3.2,
            col,
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        resp.clicked()
    }

    // -----------------------------------------------------------------------
    // Detalle del rol
    // -----------------------------------------------------------------------

    fn detail(&mut self, ui: &mut Ui) {
        let role = match self.lib.roles.get(self.sel_role) {
            Some(r) => r.clone(),
            None => return,
        };
        let ctx = ui.ctx().clone();
        theme::card().inner_margin(16).show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .id_salt("wowc-detail-scroll")
                .show(ui, |ui| {
                    self.detail_body(ui, &ctx, &role);
                });
        });
    }

    fn detail_body(&mut self, ui: &mut Ui, ctx: &egui::Context, role: &crate::model::RoleDef) {
        ui.spacing_mut().item_spacing.y = 5.0;
        let total = self.lib.roles.len();
        ui.horizontal(|ui| {
            ui.label(T::micro(format!("ROL {} DE {}", self.sel_role + 1, total)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (chip, col) = self.role_status(&role.id);
                badge(ui, chip, col);
            });
        });
        ui.add_space(6.0);
        ui.label(T::title(role_name(role)));
        ui.add_space(4.0);
        ui.label(T::body(role.why.clone()));
        divider(ui);
        section_header(ui, "Asignado a este rol", None);
        ui.add_space(8.0);

        let entry = self.entry_of(&role.id);
        let (thumb, entry_label, meta_left) = match &entry {
            Some(e) => (
                self.tex_at(ctx, &e.id, 0),
                e.label.clone(),
                if e.animated {
                    format!("{} cuadros · {} ms", e.nframes, e.delay.max(16))
                } else {
                    "estático · 1 cuadro".to_string()
                },
            ),
            None => (
                None,
                "sin asignar".to_string(),
                "elegí un cursor".to_string(),
            ),
        };
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::hover());
        let p = ui.painter().clone();
        let tr = Rect::from_center_size(
            egui::pos2(rect.left() + 17.0, rect.center().y),
            Vec2::splat(32.0),
        );
        p.rect_filled(tr, CornerRadius::same(M::RADIUS_S), C::WELL);
        if let Some(h) = thumb {
            p.image(h.id(), tr.shrink(1.0), UV, Color32::WHITE);
        }
        p.text(
            egui::pos2(rect.left() + 42.0, rect.center().y - 8.0),
            Align2::LEFT_CENTER,
            entry_label,
            font(S::LABEL, true),
            C::TEXT,
        );
        p.text(
            egui::pos2(rect.left() + 42.0, rect.center().y + 9.0),
            Align2::LEFT_CENTER,
            meta_left.clone(),
            font(S::CAPTION, false),
            C::MUTED,
        );
        let (chip, col) = self.role_status(&role.id);
        p.text(
            egui::pos2(rect.right(), rect.center().y),
            Align2::RIGHT_CENTER,
            chip,
            font(S::CAPTION, true),
            col,
        );
        divider(ui);

        let narrow = ui.available_width() < 280.0;
        let mut reset = false;
        ui.horizontal(|ui| {
            if icon_button(ui, Icon::Minus, 26.0, "Menos zoom").clicked() {
                self.zoom = self.zoom.saturating_sub(1).max(2);
            }
            let (zr, _) = ui.allocate_exact_size(Vec2::new(42.0, 26.0), Sense::hover());
            ui.painter().rect(
                zr,
                CornerRadius::same(4),
                C::WELL,
                Stroke::new(1.0, C::LINE),
                StrokeKind::Inside,
            );
            paint_label(
                ui.painter(),
                zr.center(),
                Align2::CENTER_CENTER,
                &format!("{}×", self.zoom),
                S::SMALL + 0.5,
                true,
                C::TEXT,
            );
            if icon_button(ui, Icon::Plus, 26.0, "Más zoom").clicked() {
                self.zoom = (self.zoom + 1).min(8);
            }
            ui.add_space(if narrow { 6.0 } else { 10.0 });
            checkbox(ui, &mut self.show_hotspot, "Hotspot");
            if !narrow {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if text_button(ui, "Restablecer", C::MUTED).clicked() {
                        reset = true;
                    }
                });
            }
        });
        if narrow {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if text_button(ui, "Restablecer", C::MUTED).clicked() {
                        reset = true;
                    }
                });
            });
        }
        if reset {
            self.do_reset_role(&role.id);
        }
        ui.add_space(8.0);

        // Preview: losa cuadrada con el cursor pixelado, hotspot y scrub.
        let (idx, nframes) = match &entry {
            Some(e) => (self.preview_index(ctx, e), e.frames.len().max(1)),
            None => (0, 0),
        };
        let h = ctx.content_rect().height();
        let side = ui.available_width().min((h - 700.0).clamp(156.0, 300.0));
        let (area, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), side), Sense::hover());
        let well = Rect::from_center_size(area.center(), Vec2::splat(side));
        let p = ui.painter().clone();
        p.rect(
            well,
            CornerRadius::same(M::RADIUS_L),
            C::WELL,
            Stroke::new(1.0, C::LINE),
            StrokeKind::Inside,
        );
        let zoom = self.zoom as f32;
        if let (Some(e), Some(img)) = (
            entry.as_ref(),
            entry
                .as_ref()
                .and_then(|e| self.draw_cursor(ctx, &p, well.center(), e, zoom, idx)),
        ) {
            if self.show_hotspot {
                let hx = (img.left() + e.hotspot[0] as f32 * zoom)
                    .clamp(well.left() + 4.0, well.right() - 4.0);
                let hy = (img.top() + e.hotspot[1] as f32 * zoom)
                    .clamp(well.top() + 4.0, well.bottom() - 4.0);
                let halo = Color32::from_rgba_unmultiplied(
                    C::HOTSPOT.r(),
                    C::HOTSPOT.g(),
                    C::HOTSPOT.b(),
                    40,
                );
                p.line_segment(
                    [
                        egui::pos2(hx, well.top() + 5.0),
                        egui::pos2(hx, well.bottom() - 5.0),
                    ],
                    Stroke::new(1.0, C::HOTSPOT),
                );
                p.line_segment(
                    [
                        egui::pos2(well.left() + 5.0, hy),
                        egui::pos2(well.right() - 5.0, hy),
                    ],
                    Stroke::new(1.0, C::HOTSPOT),
                );
                p.circle_filled(egui::pos2(hx, hy), 3.2, C::HOTSPOT);
                p.circle_filled(egui::pos2(hx, hy), 8.0, halo);
            }
        }
        if entry.is_none() {
            p.text(
                well.center(),
                Align2::CENTER_CENTER,
                "Sin cursor asignado",
                font(S::SMALL, false),
                C::FAINT,
            );
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let hs = entry
                .as_ref()
                .map(|e| format!("hotspot {},{}", e.hotspot[0], e.hotspot[1]))
                .unwrap_or_else(|| "hotspot —".to_string());
            ui.label(T::mono(hs));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let right = if nframes > 1 {
                    format!("▶ {} / {}", idx + 1, nframes)
                } else {
                    "estático".to_string()
                };
                ui.label(T::caption(right));
            });
        });
        if nframes > 1 {
            ui.add_space(6.0);
            let per = ((ui.available_width() + 4.0) / 28.0).floor().max(1.0) as usize;
            let shown = nframes.min(per);
            let mut pick: Option<usize> = None;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for i in 0..shown {
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                    let p = ui.painter().clone();
                    p.rect_filled(r, CornerRadius::same(3), C::WELL);
                    if let Some(e) = &entry {
                        if let Some(h) = self.tex_at(ctx, &e.id, i) {
                            p.image(h.id(), r.shrink(1.0), UV, Color32::WHITE);
                        }
                    }
                    if self.scrub == Some(i) {
                        p.rect_stroke(
                            r,
                            CornerRadius::same(3),
                            Stroke::new(1.5, C::GOLD),
                            StrokeKind::Inside,
                        );
                    }
                    if resp.clicked() {
                        pick = Some(i);
                    }
                }
            });
            if let Some(i) = pick {
                self.scrub = if self.scrub == Some(i) { None } else { Some(i) };
            }
        }
        divider(ui);
        let fmt = match &entry {
            Some(e) => format!("{}×{} px", e.width, e.height),
            None => "—".to_string(),
        };
        let formato = if nframes > 1 { ".ani" } else { ".cur" };
        let cuadros = if nframes > 0 {
            nframes.to_string()
        } else {
            "—".to_string()
        };
        ui.columns(3, |cols| {
            let items = [
                ("TAMAÑO", fmt.as_str()),
                ("FORMATO", formato),
                ("CUADROS", cuadros.as_str()),
            ];
            for (i, (k, v)) in items.iter().enumerate() {
                cols[i].label(T::micro(*k));
                cols[i].label(T::small(*v));
            }
        });
        divider(ui);
        ui.horizontal(|ui| {
            if text_button(ui, "¿Qué es este rol?", C::GOLD).clicked() {
                self.show_help = true;
            }
            ui.label(T::caption("→"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(T::caption("← → cambian de rol"));
            });
        });
    }

    fn preview_index(&mut self, ctx: &egui::Context, e: &Entry) -> usize {
        let n = e.frames.len().max(1);
        if let Some(i) = self.scrub {
            return i.min(n - 1);
        }
        if e.animated && n > 1 {
            self.saw_anim = true;
            return crate::frame_index(ctx, n, e.delay);
        }
        0
    }

    fn draw_cursor(
        &mut self,
        ctx: &egui::Context,
        p: &egui::Painter,
        center: Pos2,
        e: &Entry,
        scale: f32,
        idx: usize,
    ) -> Option<Rect> {
        let handle = self.tex_at(ctx, &e.id, idx)?;
        let rect = Rect::from_center_size(
            center,
            Vec2::new(
                e.width.max(1) as f32 * scale,
                e.height.max(1) as f32 * scale,
            ),
        );
        p.image(handle.id(), rect, UV, Color32::WHITE);
        Some(rect)
    }

    fn tex_at(&mut self, ctx: &egui::Context, id: &str, idx: usize) -> Option<TextureHandle> {
        let tex = self.textures(ctx, id)?;
        if tex.frames.is_empty() {
            return None;
        }
        let i = idx.min(tex.frames.len() - 1);
        tex.frames.get(i).cloned()
    }

    // -----------------------------------------------------------------------
    // Selector
    // -----------------------------------------------------------------------

    fn picker(&mut self, ui: &mut Ui) {
        let role = match self.lib.roles.get(self.sel_role) {
            Some(r) => r.clone(),
            None => return,
        };
        let total = self.lib.entries.len();
        let anim = self.lib.entries.iter().filter(|e| e.animated).count();
        let wow = self.lib.entries.iter().filter(|e| e.group == "wow").count();
        let drawn = self
            .lib
            .entries
            .iter()
            .filter(|e| e.group == "custom")
            .count();
        let rec_count = role.recs.len();
        let current = self.cfg.assign.get(&role.id).cloned().unwrap_or_default();
        let rec_entries: Vec<Entry> = role
            .recs
            .iter()
            .filter_map(|id| assets::find(&self.lib, id).cloned())
            .collect();
        let rec_ids: Vec<String> = rec_entries.iter().map(|e| e.id.clone()).collect();

        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.label(T::heading("Cursores"));
            ui.add_space(4.0);
            ui.label(T::small(total.to_string()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(T::small(format!("para {}", role_name(&role))));
            });
        });
        ui.add_space(10.0);
        search_box(ui, &mut self.search, ui.available_width());
        ui.add_space(8.0);
        let mut new_filter = self.filter;
        egui::ScrollArea::horizontal()
            .id_salt("wowc-tabs-scroll")
            .auto_shrink([false, true])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    if tab(ui, "Todos", total, self.filter == Filter::All).clicked() {
                        new_filter = Filter::All;
                    }
                    if tab(ui, "Animados", anim, self.filter == Filter::Animated).clicked() {
                        new_filter = Filter::Animated;
                    }
                    if tab(
                        ui,
                        "Recomendados",
                        rec_count,
                        self.filter == Filter::Recommended,
                    )
                    .clicked()
                    {
                        new_filter = Filter::Recommended;
                    }
                    if tab(ui, "WoW", wow, self.filter == Filter::Wow).clicked() {
                        new_filter = Filter::Wow;
                    }
                    if tab(ui, "Dibujados", drawn, self.filter == Filter::Drawn).clicked() {
                        new_filter = Filter::Drawn;
                    }
                });
            });
        if new_filter != self.filter {
            self.filter = new_filter;
        }
        ui.add_space(12.0);

        let q = self.search.trim().to_lowercase();
        let filter = self.filter;
        let visible: Vec<Entry> = self
            .lib
            .entries
            .iter()
            .filter(|e| match filter {
                Filter::All => true,
                Filter::Animated => e.animated,
                Filter::Recommended => rec_ids.iter().any(|r| r == &e.id),
                Filter::Wow => e.group == "wow",
                Filter::Drawn => e.group == "custom",
            })
            .filter(|e| {
                q.is_empty()
                    || e.label.to_lowercase().contains(&q)
                    || e.desc.to_lowercase().contains(&q)
                    || e.id.to_lowercase().contains(&q)
            })
            .cloned()
            .collect();

        let mut pick: Option<String> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .id_salt("wowc-picker-scroll")
            .show(ui, |ui| {
                if filter == Filter::All && !rec_entries.is_empty() {
                    let gap = 10.0;
                    let avail = ui.available_width();
                    let shown = (((avail + gap) / (150.0 + gap)).floor() as usize)
                        .clamp(1, 3)
                        .min(rec_entries.len());
                    let mut go_recs = false;
                    if rec_entries.len() > shown {
                        if section_header_action(
                            ui,
                            "Recomendados para este rol",
                            &format!("ver los {} →", rec_entries.len()),
                        )
                        .clicked()
                        {
                            go_recs = true;
                        }
                    } else {
                        section_header(
                            ui,
                            "Recomendados para este rol",
                            Some(&format!("{} opciones", rec_entries.len())),
                        );
                    }
                    ui.add_space(8.0);
                    let cw =
                        ((avail - gap * (shown as f32 - 1.0)) / shown as f32).clamp(132.0, 196.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for e in rec_entries.iter().take(shown) {
                            let selected = e.id == current;
                            if self
                                .entry_tile(ui, e, selected, true, Vec2::new(cw, M::REC_H))
                                .clicked()
                            {
                                pick = Some(e.id.clone());
                            }
                        }
                    });
                    ui.add_space(16.0);
                    if go_recs {
                        self.filter = Filter::Recommended;
                        self.search.clear();
                    }
                }
                let title = match filter {
                    Filter::All => "Todos los cursores",
                    Filter::Animated => "Cursores animados",
                    Filter::Recommended => "Recomendados para este rol",
                    Filter::Wow => "Cursores de WoW",
                    Filter::Drawn => "Cursores dibujados",
                };
                section_header(ui, title, Some(&visible.len().to_string()));
                ui.add_space(2.0);
                if filter == Filter::All {
                    ui.label(T::caption(
                        "El rombo dorado marca los recomendados para este rol",
                    ));
                    ui.add_space(8.0);
                }
                if visible.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(28.0);
                        let (ir, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                        icon(ui.painter(), ir, Icon::Search, C::FAINT, 1.4);
                        ui.add_space(6.0);
                        ui.label(T::heading("Sin resultados"));
                        ui.label(T::body_dim(
                            "Probá con otra búsqueda o mirá todos los cursores.",
                        ));
                        ui.add_space(12.0);
                        if secondary(ui, "Limpiar filtros").clicked() {
                            self.search.clear();
                            self.filter = Filter::All;
                        }
                    });
                } else {
                    let gap = 8.0;
                    let avail = ui.available_width();
                    let cols = (((avail + gap) / (M::TILE_W + gap)).floor() as usize).max(2);
                    let cols = cols.min(4);
                    let tile_w =
                        ((avail - gap * (cols as f32 - 1.0)) / cols as f32).clamp(104.0, 168.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(gap, 10.0);
                        for e in &visible {
                            let selected = e.id == current;
                            let rec = rec_ids.iter().any(|r| r == &e.id);
                            if self
                                .entry_tile(ui, e, selected, rec, Vec2::new(tile_w, M::TILE_H))
                                .clicked()
                            {
                                pick = Some(e.id.clone());
                            }
                        }
                    });
                }
            });

        if let Some(id) = pick {
            self.assign_entry(&role.id, &id);
        }
    }

    fn entry_tile(
        &mut self,
        ui: &mut Ui,
        e: &Entry,
        selected: bool,
        rec: bool,
        size: Vec2,
    ) -> Response {
        let ctx = ui.ctx().clone();
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        let hover = resp.hovered();
        let p = ui.painter().clone();
        let fill = if selected {
            C::SELECTED_FILL
        } else if hover {
            C::HOVER
        } else {
            C::SURFACE
        };
        p.rect(
            rect,
            CornerRadius::same(M::RADIUS_M),
            fill,
            Stroke::new(
                if selected { 1.5 } else { 1.0 },
                if selected {
                    C::GOLD
                } else if hover {
                    C::LINE_STRONG
                } else {
                    C::LINE
                },
            ),
            StrokeKind::Inside,
        );
        let pad = 8.0;
        let art_h = if rec { 94.0 } else { M::TILE_ART };
        let art = Rect::from_min_size(
            egui::pos2(rect.left() + pad, rect.top() + pad),
            Vec2::new(rect.width() - pad * 2.0, art_h),
        );
        p.rect_filled(art, CornerRadius::same(5), C::ART);
        let max_dim = e.width.max(e.height).max(1) as f32;
        let mut scale = (art.height() * 0.8 / max_dim).floor().max(1.0);
        if scale * max_dim > art.width() - 8.0 {
            scale = ((art.width() - 8.0) / max_dim).floor().max(1.0);
        }
        let img_rect = Rect::from_center_size(
            art.center(),
            Vec2::new(
                e.width.max(1) as f32 * scale,
                e.height.max(1) as f32 * scale,
            ),
        );
        if let Some(h) = self.tex_at(&ctx, &e.id, 0) {
            p.image(h.id(), img_rect, UV, Color32::WHITE);
        }
        let ly = rect.bottom() - 32.0;
        let clip = Rect::from_min_max(
            egui::pos2(rect.left() + pad, ly - 8.0),
            egui::pos2(rect.right() - pad, ly + 8.0),
        );
        p.with_clip_rect(clip).text(
            egui::pos2(rect.center().x, ly),
            Align2::CENTER_CENTER,
            &e.label,
            font(S::SMALL, true),
            if selected { C::TEXT } else { C::TEXT_2 },
        );
        let meta = if e.animated {
            format!("{} cuadros", e.nframes)
        } else {
            "estático".to_string()
        };
        p.text(
            egui::pos2(rect.center().x, rect.bottom() - 13.0),
            Align2::CENTER_CENTER,
            meta,
            font(S::CAPTION, false),
            C::MUTED,
        );
        if rec {
            theme::diamond(
                &p,
                egui::pos2(rect.left() + 13.0, rect.top() + 13.0),
                4.0,
                C::GOLD,
            );
        }
        if selected {
            p.circle_filled(
                egui::pos2(rect.right() - 13.0, rect.top() + 13.0),
                8.0,
                C::GOLD,
            );
            icon(
                &p,
                Rect::from_center_size(
                    egui::pos2(rect.right() - 13.0, rect.top() + 13.0),
                    Vec2::splat(9.0),
                ),
                Icon::Check,
                C::ON_GOLD,
                1.6,
            );
        }
        if hover {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        theme::focus_ring(ui, &resp, M::RADIUS_M);
        resp.on_hover_text(e.desc.clone())
    }

    fn assign_entry(&mut self, role_id: &str, entry_id: &str) {
        if self
            .cfg
            .assign
            .get(role_id)
            .map(|s| s == entry_id)
            .unwrap_or(false)
        {
            return;
        }
        let label = assets::find(&self.lib, entry_id)
            .map(|e| e.label.clone())
            .unwrap_or_else(|| entry_id.to_string());
        self.cfg
            .assign
            .insert(role_id.to_string(), entry_id.to_string());
        assets::save_config(&self.cfg);
        self.scrub = None;
        if self.pending_count() == 0 {
            self.status.clear();
            self.status_kind = Status::Ok;
        } else {
            self.status = format!("{} asignado. Aplicá para que Windows lo use.", label);
            self.status_kind = Status::Idle;
        }
    }

    // -----------------------------------------------------------------------
    // Footer
    // -----------------------------------------------------------------------

    pub(crate) fn pending_count(&self) -> usize {
        self.lib
            .roles
            .iter()
            .filter(|r| {
                let assigned = self.cfg.assign.get(&r.id);
                let inst = self.installed.by_role.get(&r.id);
                match (assigned, inst) {
                    (Some(a), Some(i)) => a != i,
                    (None, None) => false,
                    _ => true,
                }
            })
            .count()
    }

    fn footer(&mut self, ui: &mut Ui) {
        let (hr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
        theme::hairline(ui, hr);
        let pending = self.pending_count();
        let title = if pending == 0 {
            "Todo aplicado".to_string()
        } else {
            format!("{} {} sin aplicar", pending, plural(pending))
        };
        let col = if self.status_kind == Status::Err {
            C::ERR
        } else if pending == 0 {
            C::OK
        } else {
            C::WARN
        };
        ui.horizontal_centered(|ui| {
            ui.add_space(18.0);
            let (dr, _) = ui.allocate_exact_size(Vec2::splat(6.0), Sense::hover());
            status_dot(ui.painter(), dr.center(), 3.2, col);
            ui.add_space(3.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(RichText::new(title.clone()).font(font(12.5, true)).color(C::TEXT));
                let sub = if !self.status.is_empty() {
                    self.status.clone()
                } else if pending > 0 {
                    format!(
                        "Aplicá para que Windows los use · se guardan en %LOCALAPPDATA%\\Microsoft\\Windows\\Cursors\\{} · v{}",
                        winsys::FOLDER,
                        env!("CARGO_PKG_VERSION")
                    )
                } else {
                    format!("Windows está usando este esquema · v{}", env!("CARGO_PKG_VERSION"))
                };
                ui.label(T::caption(sub));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(16.0);
                let label = if pending > 0 {
                    format!("Aplicar {} {}", pending, plural(pending))
                } else {
                    "Reaplicar".to_string()
                };
                if primary(ui, &label, true, M::CTA_H).clicked() {
                    self.do_apply();
                }
                ui.add_space(2.0);
                if secondary(ui, "Restaurar").clicked() {
                    self.request_restore();
                }
                ui.add_space(2.0);
                ui.menu_button(RichText::new("⋯").font(font(16.0, true)).color(C::MUTED), |ui| {
                    ui.set_min_width(210.0);
                    if ui.button("Reparar archivos").clicked() {
                        self.do_repair();
                        ui.close();
                    }
                    if ui.button("Buscar actualización").clicked() {
                        self.start_update_check();
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Abrir carpeta de cursores").clicked() {
                        open_cursors_folder();
                        ui.close();
                    }
                });
                ui.add_space(6.0);
                let mut auto = self.cfg.autostart;
                if checkbox(ui, &mut auto, "Reaplicar al iniciar sesión").clicked()
                    && auto != self.cfg.autostart
                {
                    self.set_autostart(auto);
                }
            });
        });
    }
}

// ---------------------------------------------------------------------------
// Modales: ayuda, restaurar, bienvenida
// ---------------------------------------------------------------------------

/// Encabezado comun de los modales: icono dorado, titulo y subtitulo.
fn modal_head(ui: &mut Ui, kind: Icon, title: &str, sub: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
        icon(ui.painter(), rect, kind, C::GOLD, 1.7);
        ui.add_space(10.0);
        ui.vertical(|ui| {
            ui.label(T::title(title.to_string()));
            ui.label(T::caption(sub.to_string()));
        });
    });
}

impl App {
    fn help_modal(&mut self, ctx: &egui::Context) {
        if !self.show_help {
            return;
        }
        let mut close = false;
        let modal = egui::Modal::new(Id::unique("wowc-help-modal"))
            .frame(theme::raised_card().inner_margin(24.0))
            .backdrop_color(Color32::from_black_alpha(170))
            .show(ctx, |ui| {
                ui.set_width(560.0);
                modal_head(
                    ui,
                    Icon::Help,
                    "Como funciona",
                    "Un cursor de World of Warcraft para cada rol de Windows",
                );
                ui.add_space(14.0);
                ui.label(T::body_dim(
                    "Windows no usa un solo puntero: pide cursores distintos segun lo que estas \
                     haciendo. Al pasar sobre un link Windows quiere la manito; mientras una app \
                     carga, el reloj de arena; cuando podes escribir, la I; si arrastras un \
                     borde de ventana, la flecha de resize. Esta app le da a cada uno de esos 17 \
                     roles el cursor de WoW que le corresponde.",
                ));
                ui.add_space(16.0);
                section_header(ui, "LOS 17 ROLES", Some("y cuando aparece cada uno"));
                ui.add_space(6.0);
                egui::ScrollArea::vertical()
                    .id_salt("wowc-help-scroll")
                    .max_height(292.0)
                    .show(ui, |ui| {
                        for (i, role) in self.lib.roles.iter().enumerate() {
                            ui.horizontal_top(|ui| {
                                let (num, _) =
                                    ui.allocate_exact_size(Vec2::new(22.0, 18.0), Sense::hover());
                                paint_label(
                                    ui.painter(),
                                    num.left_center(),
                                    Align2::LEFT_CENTER,
                                    &format!("{:02}", i + 1),
                                    S::MICRO,
                                    false,
                                    C::GOLD_DIM,
                                );
                                ui.add_space(6.0);
                                ui.vertical(|ui| {
                                    ui.label(T::label(role_name(role).to_string()));
                                    ui.label(T::caption(role.why.clone()));
                                    ui.add_space(6.0);
                                });
                            });
                        }
                    });
                ui.add_space(14.0);
                theme::hairline(ui, ui.available_rect_before_wrap());
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.label(T::caption(format!(
                        "{} roles · {} cursores en la biblioteca · v{}",
                        self.lib.roles.len(),
                        self.lib.entries.len(),
                        self.lib.version
                    )));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if primary(ui, "Entendido", true, M::BUTTON_H).clicked() {
                            close = true;
                        }
                    });
                });
            });
        if close || modal.should_close() {
            self.show_help = false;
        }
    }

    fn restore_modal(&mut self, ctx: &egui::Context) {
        if !self.confirm_restore {
            return;
        }
        let mut cancel = false;
        let mut confirm = false;
        let modal = egui::Modal::new(Id::unique("wowc-restore-modal"))
            .frame(theme::raised_card().inner_margin(24.0))
            .backdrop_color(Color32::from_black_alpha(170))
            .show(ctx, |ui| {
                ui.set_width(430.0);
                modal_head(
                    ui,
                    Icon::Reset,
                    "Restaurar Windows",
                    "Volver a los punteros originales",
                );
                ui.add_space(14.0);
                ui.label(T::body_dim(
                    "Voy a sacar el esquema WoW Cursors y dejar los punteros por defecto de \
                     Windows. Esta version no guardo un backup de tu esquema anterior, asi que \
                     los cursores que tenias antes de la app no se pueden recuperar desde aca.",
                ));
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    if secondary(ui, "Cancelar").clicked() {
                        cancel = true;
                    }
                    ui.add_space(8.0);
                    if primary(ui, "Restaurar igual", true, M::BUTTON_H).clicked() {
                        confirm = true;
                    }
                });
            });
        if modal.should_close() && !confirm {
            cancel = true;
        }
        if confirm {
            self.confirm_restore = false;
            self.do_restore_now();
        } else if cancel {
            self.confirm_restore = false;
            self.status = "Listo, no toque nada.".to_string();
            self.status_kind = Status::Idle;
        }
    }

    fn welcome_modal(&mut self, ctx: &egui::Context) {
        if !self.first_run {
            return;
        }
        let mut start = false;
        let modal = egui::Modal::new(Id::unique("wowc-welcome-modal"))
            .frame(theme::raised_card().inner_margin(26.0))
            .backdrop_color(Color32::from_black_alpha(190))
            .show(ctx, |ui| {
                ui.set_width(520.0);
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                    icon(ui.painter(), rect, Icon::Sparkle, C::GOLD, 1.8);
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.label(T::display("WoW Cursors"));
                        ui.label(T::caption("Cursores de World of Warcraft para Windows"));
                    });
                });
                ui.add_space(8.0);
                ui.label(T::body_dim(
                    "Tres pasos y tenes los 17 roles con arte de WoW, cada uno donde corresponde."
                ));
                ui.add_space(18.0);
                for (n, title, body) in [
                    (
                        "1",
                        "Elegi un rol",
                        "En la lista de la izquierda estan los 17 roles de Windows y para que se usa cada uno.",
                    ),
                    (
                        "2",
                        "Elegi su cursor",
                        "En el selector ves animados, recomendados y los dibujados. Doble clic o Enter para asignar.",
                    ),
                    (
                        "3",
                        "Aplica los cambios",
                        "Al final, el boton dorado copia los archivos y registra el esquema en Windows.",
                    ),
                ] {
                    ui.horizontal_top(|ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::new(22.0, 22.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 11.0, C::GOLD_SOFT);
                        paint_label(
                            ui.painter(),
                            r.center(),
                            Align2::CENTER_CENTER,
                            n,
                            S::SMALL,
                            true,
                            C::GOLD,
                        );
                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            ui.label(T::label(title.to_string()));
                            ui.label(T::caption(body.to_string()));
                            ui.add_space(12.0);
                        });
                    });
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(T::caption(
                        "Todo queda en %LOCALAPPDATA%\\Microsoft\\Windows\\Cursors\\WoWCursors",
                    ));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if primary(ui, "Empezar", true, M::CTA_H).clicked() {
                            start = true;
                        }
                    });
                });
            });
        if start || modal.should_close() {
            self.first_run = false;
            let _ = assets::try_save_config(&self.cfg);
        }
    }
}

// ---------------------------------------------------------------------------
// eframe
// ---------------------------------------------------------------------------

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.ui_root(ui);
    }
}
