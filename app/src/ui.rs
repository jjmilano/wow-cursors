//! Componentes pintados y pantallas de la app.
//!
//! Todo el look sale de theme.rs. Los widgets son propios para que las
//! microinteracciones (hover, foco, seleccion, scrub) sean las del mockup.

use crate::model::{Entry, Status};
use crate::theme::{self, color as C, metrics as M, size as S, text as T};
use crate::{assets, winsys, App, REPO};
use eframe::egui;
use egui::{
    Align, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Id, Key, Label, Layout,
    Modifiers, Pos2, Rect, Response, RichText, Role, Sense, Stroke, StrokeKind, TextureHandle, Ui,
    Vec2, ViewportCommand, WidgetInfo,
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

/// Corta un texto con elipsis midiendo con la fuente real. Para los textos que
/// se pintan a mano (no pasan por `egui::Label::truncate`).
fn elide(ui: &Ui, text: &str, size: f32, bold: bool, max_w: f32) -> String {
    if text.is_empty() || max_w <= 0.0 {
        return String::new();
    }
    if measure(ui, text, size, bold) <= max_w {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let mut candidate: String = chars[..mid].iter().collect();
        candidate.push('…');
        if measure(ui, &candidate, size, bold) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let mut out: String = chars[..lo].iter().collect();
    out.push('…');
    out
}

/// Id estable de una fila del rail: sobrevive a reordenamientos y permite que
/// la navegación por teclado distinga el foco del rail del resto de los widgets.
fn role_row_id(role_id: &str) -> Id {
    Id::unique(("wowc-role-row", role_id))
}

fn pointer_cursor(ui: &Ui, resp: &Response) {
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}

/// Botón primario dorado. Altura configurable (36 por defecto, 38 en el CTA).
/// Ancho mínimo 132 pt para que el CTA no baile al cambiar de texto.
pub fn primary(ui: &mut Ui, label: &str, enabled: bool, height: f32) -> Response {
    let size = S::LABEL;
    let w = (measure(ui, label, size, true) + 30.0).max(132.0);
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
    pointer_cursor(ui, &resp);
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    resp
}

/// Botón destructivo: fondo hundido con borde y texto de error. Nunca dorado.
pub fn danger(ui: &mut Ui, label: &str) -> Response {
    let size = S::SMALL + 0.5;
    let w = (measure(ui, label, size, true) + 28.0).max(120.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, M::BUTTON_H), Sense::click());
    let hover = resp.hovered();
    let down = resp.is_pointer_button_down_on();
    let fill = if down {
        Color32::from_rgba_unmultiplied(C::ERR.r(), C::ERR.g(), C::ERR.b(), 70)
    } else if hover {
        Color32::from_rgba_unmultiplied(C::ERR.r(), C::ERR.g(), C::ERR.b(), 36)
    } else {
        C::BG_DEEP
    };
    let stroke = if hover {
        Stroke::new(1.0, C::ERR)
    } else {
        Stroke::new(1.0, C::TEXT_ERR)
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
        true,
        C::TEXT_ERR,
    );
    theme::focus_ring(ui, &resp, M::RADIUS_S + 1);
    pointer_cursor(ui, &resp);
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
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
        Stroke::new(1.0, C::LINE_CONTROL)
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
    pointer_cursor(ui, &resp);
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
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
    pointer_cursor(ui, &resp);
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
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
            Stroke::new(1.0, C::LINE_CONTROL),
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
    pointer_cursor(ui, &resp);
    let info = if tooltip.is_empty() {
        "Botón"
    } else {
        tooltip
    };
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, info));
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
        Stroke::new(1.0, C::LINE_CONTROL)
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
    pointer_cursor(ui, &resp);
    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, label));
    resp
}

/// Pestaña con conteo y subrayado dorado. En ancho compacto achica padding y
/// tipografía para que entren más tabs antes de scrollear.
pub fn tab(ui: &mut Ui, label: &str, count: usize, selected: bool, compact: bool) -> Response {
    let size = if compact {
        S::CAPTION + 0.5
    } else {
        S::SMALL + 0.5
    };
    let count_size = if compact { S::MICRO } else { S::CAPTION };
    let lw = measure(ui, label, size, selected);
    let cw = measure(ui, &count.to_string(), count_size, false);
    let pad = if compact { 8.0 } else { 16.0 };
    let w = lw + cw + pad;
    let h = if compact { 30.0 } else { 34.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let hover = resp.hovered();
    let y = rect.center().y - 2.0;
    paint_label(
        ui.painter(),
        egui::pos2(rect.left() + 4.0, y),
        Align2::LEFT_CENTER,
        label,
        size,
        selected,
        if selected || hover { C::TEXT } else { C::MUTED },
    );
    paint_label(
        ui.painter(),
        egui::pos2(rect.left() + 4.0 + lw + 6.0, y + 0.5),
        Align2::LEFT_CENTER,
        &count.to_string(),
        count_size,
        false,
        if selected { C::GOLD_TEXT } else { C::FAINT },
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
    pointer_cursor(ui, &resp);
    resp.widget_info(|| {
        WidgetInfo::selected(Role::Tab, true, selected, format!("{} ({})", label, count))
    });
    resp
}

/// Checkbox custom: caja de 16 px, check dorado.
pub fn checkbox(ui: &mut Ui, value: &mut bool, label: &str) -> Response {
    let size = S::SMALL + 0.5;
    let w = measure(ui, label, size, false) + 26.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, M::CHECK_H), Sense::click());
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
    pointer_cursor(ui, &resp);
    resp.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, *value, label));
    resp
}

/// Campo de busqueda pintado, con icono y atajo. Devuelve el Response del texto.
pub fn search_box(ui: &mut Ui, text: &mut String, width: f32) -> Response {
    let (rect, bg_resp) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::click());
    let id = Id::unique("wowc-search");
    let focused = ui.memory(|m| m.has_focus(id));
    let stroke = if focused {
        Stroke::new(1.0, C::GOLD_TEXT)
    } else {
        Stroke::new(1.0, C::LINE_CONTROL)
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
    // Si el ancho no alcanza para etiqueta + caption, la etiqueta se recorta
    // con elipsis en vez de superponerse (ventana mínima).
    let right_w = right.map_or(0.0, |r| measure(ui, r, S::CAPTION, false) + 10.0);
    let label = elide(
        ui,
        &label.to_uppercase(),
        S::MICRO,
        true,
        (rect.width() - right_w).max(40.0),
    );
    paint_label(
        ui.painter(),
        egui::pos2(rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        &label,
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
    // La acción siempre se ve; la etiqueta cede espacio con elipsis si hace falta.
    let action_w = measure(ui, action, S::CAPTION, false) + 10.0;
    let label = elide(
        ui,
        &label.to_uppercase(),
        S::MICRO,
        true,
        (rect.width() - action_w).max(40.0),
    );
    paint_label(
        ui.painter(),
        egui::pos2(rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        &label,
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
        if hover { C::GOLD_HOVER } else { C::GOLD_TEXT },
    );
    theme::focus_ring(ui, &resp, M::RADIUS_S);
    pointer_cursor(ui, &resp);
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, action));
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
        Stroke::new(1.0, if hover { C::GOLD_DIM } else { C::LINE_CONTROL }),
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
    pointer_cursor(ui, &resp);
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Ayuda"));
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
    pointer_cursor(ui, &resp);
    resp.widget_info(|| WidgetInfo::labeled(Role::Link, true, text.clone()));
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

        // Cerrar con cambios sin aplicar: frenamos el cierre y preguntamos.
        let close_confirmed = ctx.memory(|m| {
            m.data
                .get_temp::<bool>(Id::unique("wowc-close-confirmed"))
                .unwrap_or(false)
        });
        if ctx.input(|i| i.viewport().close_requested())
            && !close_confirmed
            && self.pending_count() > 0
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.memory_mut(|m| {
                m.data.insert_temp(Id::unique("wowc-close-modal"), true);
                m.data.insert_temp(Id::unique("wowc-close-focus"), true);
            });
        }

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
        // A 960 pt el estado y las acciones no entran en una fila: el footer
        // pasa a dos filas y la ventana le reserva la altura correspondiente.
        let footer_h = if width < 1120.0 {
            M::FOOTER_H_TWO_ROWS
        } else {
            M::FOOTER_H
        };
        egui::Panel::bottom("wowc-footer")
            .exact_size(footer_h)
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
        self.close_modal(&ctx);

        // Animar sólo el cursor del preview: al ritmo real de la animación y no
        // pidiendo repintados si la ventana no tiene foco (ahí queda congelado).
        if self.saw_anim && ctx.input(|i| i.focused) {
            let delay = ctx.memory(|m| {
                m.data
                    .get_temp::<u32>(Id::unique("wowc-anim-delay"))
                    .unwrap_or(16)
            });
            ctx.request_repaint_after(std::time::Duration::from_millis(delay.max(16) as u64));
        }
    }

    fn keyboard_nav(&mut self, ctx: &egui::Context) {
        if ctx.text_edit_focused() || self.show_help || self.confirm_restore || self.first_run {
            return;
        }
        if self.lib.roles.is_empty() {
            return;
        }
        // No robar foco: la navegación global sólo actúa si el foco está en el
        // rail (una fila de rol) o en ningún widget. Si hay foco en otro
        // control, las flechas son de ese control (slider, texto, scroll).
        let rail_focused = match ctx.memory(|m| m.focused()) {
            None => true,
            Some(id) => self.lib.roles.iter().any(|r| role_row_id(&r.id) == id),
        };
        if !rail_focused {
            return;
        }
        let n = self.lib.roles.len();
        let (left, right, up, down, home, end, page_up, page_down) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowLeft),
                i.consume_key(Modifiers::NONE, Key::ArrowRight),
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::Home),
                i.consume_key(Modifiers::NONE, Key::End),
                i.consume_key(Modifiers::NONE, Key::PageUp),
                i.consume_key(Modifiers::NONE, Key::PageDown),
            )
        });
        let step = n.min(5);
        let mut next = self.sel_role;
        let mut moved = false;
        if left || up {
            next = (next + n - 1) % n;
            moved = true;
        }
        if right || down {
            next = (next + 1) % n;
            moved = true;
        }
        if home {
            next = 0;
            moved = true;
        }
        if end {
            next = n - 1;
            moved = true;
        }
        if page_up {
            next = (next + n - step) % n;
            moved = true;
        }
        if page_down {
            next = (next + step) % n;
            moved = true;
        }
        if moved {
            self.sel_role = next;
            self.scrub = None;
            // Que la fila elegida quede a la vista aunque haya quedado fuera.
            ctx.memory_mut(|m| {
                m.data.insert_temp(Id::unique("wowc-rail-scroll"), true);
            });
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
                    self.open_help(ui.ctx());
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
        // "Activos" = roles cuyo cursor asignado es el que Windows tiene puesto.
        let total = self.lib.roles.len();
        let active = total.saturating_sub(self.pending_count());
        // Primer arranque: nada instalado todavia, "0/17 activos" se leeria como un
        // error de la app. Se dice "sin instalar" en vez de mostrar un cero raro.
        let sin_instalar = total > 0 && active == 0 && self.installed.by_role.is_empty();
        let (rect, header_resp) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 18.0), Sense::hover());
        let counter = if sin_instalar {
            "sin instalar".to_string()
        } else {
            format!("{}/{} activos", active, total)
        };
        header_resp.widget_info(|| {
            WidgetInfo::labeled(Role::Label, true, format!("ROLES DE WINDOWS: {}", counter))
        });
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
            &counter,
            S::CAPTION,
            false,
            if !sin_instalar && total > 0 && active == total {
                C::TEXT_OK
            } else {
                C::MUTED
            },
        );
        ui.add_space(6.0);
        let rows = self.lib.roles.clone();
        let scroll_to_sel = ui.ctx().memory(|m| {
            m.data
                .get_temp::<bool>(Id::unique("wowc-rail-scroll"))
                .unwrap_or(false)
        });
        let mut pick: Option<usize> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .id_salt("wowc-rail-scroll")
            .show(ui, |ui| {
                for (i, role) in rows.iter().enumerate() {
                    if self.role_row(ui, i, role, scroll_to_sel) {
                        pick = Some(i);
                    }
                }
            });
        if scroll_to_sel {
            ui.ctx().memory_mut(|m| {
                m.data.remove_temp::<bool>(Id::unique("wowc-rail-scroll"));
            });
        }
        if let Some(i) = pick {
            self.sel_role = i;
            self.scrub = None;
        }
    }

    fn role_row(
        &mut self,
        ui: &mut Ui,
        idx: usize,
        role: &crate::model::RoleDef,
        scroll_to_me: bool,
    ) -> bool {
        let ctx = ui.ctx().clone();
        let w = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, M::ROW_H), Sense::hover());
        // Id estable por rol: la navegación por teclado distingue el foco del
        // rail del resto de los widgets de la app.
        let resp = ui.interact(rect, role_row_id(&role.id), Sense::click());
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
                p.with_clip_rect(thumb)
                    .image(h.id(), thumb, UV, Color32::WHITE);
            }
        }
        let entry_label = assets::find(&self.lib, &eid)
            .map(|e| e.label.clone())
            .unwrap_or_else(|| "sin asignar".to_string());
        let (chip, _col) = self.role_status(&role.id);
        let status_col = C::status_color(chip);
        let text_left = rect.left() + 32.0;
        let text_right = rect.right() - 16.0;
        let name = elide(ui, role_name(role), 13.0, true, text_right - text_left);
        p.text(
            egui::pos2(text_left, rect.center().y - 7.0),
            Align2::LEFT_CENTER,
            &name,
            font(13.0, true),
            if selected { C::TEXT } else { C::TEXT_2 },
        );
        // Sub-línea: "cursor · estado", con el estado en su color semántico.
        let sep = " · ";
        let sep_w = measure(ui, sep, S::CAPTION, false);
        let chip_w = measure(ui, chip, S::CAPTION, false);
        let label_w = (text_right - text_left - sep_w - chip_w).max(24.0);
        let entry_label = elide(ui, &entry_label, S::CAPTION, false, label_w);
        let y2 = rect.center().y + 9.0;
        p.text(
            egui::pos2(text_left, y2),
            Align2::LEFT_CENTER,
            &entry_label,
            font(S::CAPTION, false),
            C::MUTED,
        );
        let x2 = text_left + measure(ui, &entry_label, S::CAPTION, false);
        p.text(
            egui::pos2(x2, y2),
            Align2::LEFT_CENTER,
            sep,
            font(S::CAPTION, false),
            C::MUTED,
        );
        p.text(
            egui::pos2(x2 + sep_w, y2),
            Align2::LEFT_CENTER,
            chip,
            font(S::CAPTION, false),
            status_col,
        );
        status_dot(
            &p,
            egui::pos2(rect.right() - 9.0, rect.center().y),
            3.2,
            status_col,
        );
        theme::focus_ring(ui, &resp, M::RADIUS_S);
        pointer_cursor(ui, &resp);
        // Con la fila enfocada las flechas son de la app: ↑ ↓ / Home / End /
        // PgUp / PgDn mueven la selección sin que el foco se vaya a otro widget.
        if resp.has_focus() {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    resp.id,
                    egui::EventFilter {
                        tab: false,
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: false,
                    },
                );
            });
        }
        resp.widget_info(|| {
            WidgetInfo::selected(
                Role::ListBoxOption,
                true,
                selected,
                role_name(role).to_string(),
            )
        });
        if scroll_to_me && selected {
            resp.scroll_to_me(Some(Align::Center));
        }
        let tooltip = format!("{} · {} · {}", role_name(role), entry_label, chip);
        resp.on_hover_text(tooltip).clicked()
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
        // Al cambiar de rol el detalle vuelve arriba, si no queda a mitad de scroll.
        let prev = ctx.memory(|m| m.data.get_temp::<usize>(Id::unique("wowc-detail-role")));
        let role_changed = prev != Some(self.sel_role);
        ctx.memory_mut(|m| {
            m.data
                .insert_temp(Id::unique("wowc-detail-role"), self.sel_role);
        });
        theme::card().inner_margin(16).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let mut scroll = egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .id_salt("wowc-detail-scroll");
            if role_changed {
                scroll = scroll.vertical_scroll_offset(0.0);
            }
            scroll.show(ui, |ui| {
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
                let (chip, _col) = self.role_status(&role.id);
                badge(ui, chip, C::status_color(chip));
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
        // El estado ya se ve en el badge de arriba: acá no se repite el chip.
        let text_left = rect.left() + 42.0;
        let entry_label = elide(ui, &entry_label, S::LABEL, true, rect.right() - text_left);
        p.text(
            egui::pos2(text_left, rect.center().y - 8.0),
            Align2::LEFT_CENTER,
            &entry_label,
            font(S::LABEL, true),
            C::TEXT,
        );
        let meta_left = elide(ui, &meta_left, S::CAPTION, false, rect.right() - text_left);
        p.text(
            egui::pos2(text_left, rect.center().y + 9.0),
            Align2::LEFT_CENTER,
            &meta_left,
            font(S::CAPTION, false),
            C::MUTED,
        );
        divider(ui);

        // Controles del visor. El detalle deja ~292-302 pt de ancho: la fila
        // del stepper no alcanza para Restablecer, así que el botón va en su
        // propia línea alineado a la derecha (si comparte fila queda clipado).
        let narrow = ui.available_width() < 320.0;
        let mut reset = false;
        ui.horizontal(|ui| {
            if icon_button(ui, Icon::Minus, 26.0, "Menos zoom").clicked() {
                self.zoom = self.zoom.saturating_sub(1).max(2);
            }
            let (zr, zoom_resp) = ui.allocate_exact_size(Vec2::new(42.0, 26.0), Sense::hover());
            zoom_resp.widget_info(|| {
                WidgetInfo::labeled(Role::Label, true, format!("Aumento {}x", self.zoom))
            });
            zoom_resp.on_hover_text("Aumento del cursor en el visor");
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
                    if self.reset_button(ui, &role.id) {
                        reset = true;
                    }
                });
            }
        });
        if narrow {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.reset_button(ui, &role.id) {
                        reset = true;
                    }
                });
            });
        }
        if reset {
            self.do_reset_role(&role.id);
        }
        ui.add_space(8.0);

        // Preview: losa con el cursor pixelado, hotspot y scrub. El lado del
        // well sale del ancho y alto realmente disponibles en el panel, y el
        // cursor se escala para entrar siempre (margen de 8 pt).
        let (idx, nframes) = match &entry {
            Some(e) => (self.preview_index(ctx, e), e.frames.len().max(1)),
            None => (0, 0),
        };
        let avail_w = ui.available_width();
        let avail_h = ui.available_height();
        let side = avail_w.min(avail_h).clamp(140.0, 300.0);
        let (area, _) = ui.allocate_exact_size(Vec2::new(avail_w, side), Sense::hover());
        let well = Rect::from_center_size(area.center(), Vec2::splat(side));
        let p = ui.painter().clone();
        p.rect(
            well,
            CornerRadius::same(M::RADIUS_L),
            C::WELL,
            Stroke::new(1.0, C::LINE_CONTROL),
            StrokeKind::Inside,
        );
        let zoom = self.zoom as f32;
        let max_dim = entry
            .as_ref()
            .map(|e| e.width.max(e.height).max(1) as f32)
            .unwrap_or(1.0);
        let fit = ((side - 16.0) / max_dim).max(0.5);
        let scale = zoom.min(fit);
        let art = entry.as_ref().and_then(|e| {
            let clipped = p.with_clip_rect(well.shrink(1.0));
            self.draw_cursor(ctx, &clipped, well.center(), e, scale, idx)
        });
        if let (Some(e), Some(img)) = (entry.as_ref(), art) {
            if self.show_hotspot {
                // Clavado al arte dibujado, no al borde del well.
                let hx = (img.left() + e.hotspot[0] as f32 * scale)
                    .clamp(img.left() + 2.0, img.right() - 2.0);
                let hy = (img.top() + e.hotspot[1] as f32 * scale)
                    .clamp(img.top() + 2.0, img.bottom() - 2.0);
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
                    format!("cuadro {} de {}", idx + 1, nframes)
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
                // La tira se recorta a lo que entra: no invade los controles vecinos.
                let clip =
                    Rect::from_min_size(ui.cursor().min, Vec2::new(ui.available_width(), 24.0));
                for i in 0..shown {
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                    let p = ui.painter().with_clip_rect(clip);
                    p.rect_filled(r, CornerRadius::same(3), C::WELL);
                    let sel = self.scrub == Some(i);
                    if let Some(e) = &entry {
                        if let Some(h) = self.tex_at(ctx, &e.id, i) {
                            p.image(h.id(), r.shrink(1.0), UV, Color32::WHITE);
                        }
                    }
                    if sel {
                        p.rect_stroke(
                            r,
                            CornerRadius::same(3),
                            Stroke::new(1.5, C::GOLD),
                            StrokeKind::Inside,
                        );
                    }
                    theme::focus_ring(ui, &resp, 3);
                    pointer_cursor(ui, &resp);
                    resp.widget_info(|| {
                        WidgetInfo::selected(
                            Role::Button,
                            true,
                            sel,
                            format!("Cuadro {} de {}", i + 1, nframes),
                        )
                    });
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
            if text_button(ui, "¿Qué es este rol?", C::GOLD_TEXT).clicked() {
                self.open_help(ui.ctx());
            }
            ui.label(T::caption("→"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(T::caption("← → ↑ ↓ cambian de rol"));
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
            // Repintar al ritmo real de la animación, no a 40 ms fijos.
            let delay = e.delay.max(16);
            ctx.memory_mut(|m| {
                m.data.insert_temp(Id::unique("wowc-anim-delay"), delay);
            });
            return crate::frame_index(ctx, n, delay);
        }
        0
    }

    /// Restablecer en dos pasos, sin modal: el primer clic arma el botón
    /// (queda en "¿Restablecer?") y el segundo, dentro de 4 s, lo ejecuta.
    fn reset_button(&mut self, ui: &mut Ui, role_id: &str) -> bool {
        let now = ui.ctx().input(|i| i.time);
        let arm_id = Id::unique(("wowc-reset-arm", role_id));
        let armed_at = ui.ctx().memory(|m| m.data.get_temp::<f64>(arm_id));
        let armed = armed_at.map(|t| now - t < 4.0).unwrap_or(false);
        if armed_at.is_some() && !armed {
            ui.ctx().memory_mut(|m| m.data.remove_temp::<f64>(arm_id));
        }
        let label = if armed {
            "¿Restablecer?"
        } else {
            "Restablecer"
        };
        let color = if armed { C::TEXT_WARN } else { C::MUTED };
        let resp = text_button(ui, label, color);
        if !resp.clicked() {
            return false;
        }
        if armed {
            ui.ctx().memory_mut(|m| m.data.remove_temp::<f64>(arm_id));
            return true;
        }
        ui.ctx().memory_mut(|m| m.data.insert_temp(arm_id, now));
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs_f64(4.0));
        false
    }

    /// Abre la ayuda y pide que el modal scrollee al rol seleccionado y que
    /// arranque con foco (para poder cerrarlo con Enter/Escape).
    fn open_help(&mut self, ctx: &egui::Context) {
        self.show_help = true;
        ctx.memory_mut(|m| {
            m.data.insert_temp(Id::unique("wowc-help-scroll"), true);
            m.data.insert_temp(Id::unique("wowc-help-focus"), true);
        });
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

        // Foco de la búsqueda: si lo tenía, se conserva al asignar un cursor.
        let search_id = Id::unique("wowc-search");
        let search_had_focus = ui.memory(|m| m.has_focus(search_id));
        // En ancho chico los tabs van compactos para que entren más.
        let compact_tabs = ui.available_width() < 620.0;
        // Al cambiar de rol el selector vuelve arriba.
        let prev_role = ui.memory(|m| m.data.get_temp::<usize>(Id::unique("wowc-picker-role")));
        let role_changed = prev_role != Some(self.sel_role);
        ui.memory_mut(|m| {
            m.data
                .insert_temp(Id::unique("wowc-picker-role"), self.sel_role);
        });

        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.label(T::heading("Cursores"));
            ui.add_space(4.0);
            ui.label(T::small(total.to_string()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // En ancho chico la etiqueta del rol se recorta con elipsis y el
                // texto completo queda en el tooltip.
                let full = format!("para {}", role_name(&role));
                let avail = ui.available_width();
                if avail > 60.0 {
                    let shown = elide(ui, &full, S::SMALL, false, avail);
                    ui.label(T::small(shown)).on_hover_text(full);
                }
            });
        });
        ui.add_space(10.0);
        search_box(ui, &mut self.search, ui.available_width());
        ui.add_space(8.0);
        let mut new_filter = self.filter;
        // En ancho chico los 5 filtros no entran de una: scroll horizontal con
        // barra fina visible cuando hace falta (es la affordance) y rueda del
        // mouse sobre los tabs para desplazarlos.
        egui::ScrollArea::horizontal()
            .id_salt("wowc-tabs-scroll")
            .auto_shrink([false, true])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .scroll_source(egui::scroll_area::ScrollSource {
                mouse_wheel: true,
                ..egui::scroll_area::ScrollSource::ALL
            })
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    if tab(ui, "Todos", total, self.filter == Filter::All, compact_tabs).clicked() {
                        new_filter = Filter::All;
                    }
                    if tab(
                        ui,
                        "Animados",
                        anim,
                        self.filter == Filter::Animated,
                        compact_tabs,
                    )
                    .clicked()
                    {
                        new_filter = Filter::Animated;
                    }
                    if tab(
                        ui,
                        "Recomendados",
                        rec_count,
                        self.filter == Filter::Recommended,
                        compact_tabs,
                    )
                    .clicked()
                    {
                        new_filter = Filter::Recommended;
                    }
                    if tab(ui, "WoW", wow, self.filter == Filter::Wow, compact_tabs).clicked() {
                        new_filter = Filter::Wow;
                    }
                    if tab(
                        ui,
                        "Dibujados",
                        drawn,
                        self.filter == Filter::Drawn,
                        compact_tabs,
                    )
                    .clicked()
                    {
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
        let mut picker_scroll = egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .id_salt("wowc-picker-scroll");
        if role_changed {
            picker_scroll = picker_scroll.vertical_scroll_offset(0.0);
        }
        picker_scroll.show(ui, |ui| {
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
                let cw = ((avail - gap * (shown as f32 - 1.0)) / shown as f32).clamp(132.0, 196.0);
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
            // Aire abajo para que la última fila no quede cortada.
            ui.add_space(12.0);
        });

        if let Some(id) = pick {
            self.assign_entry(&role.id, &id);
            // Asignar no tiene que sacarte de la búsqueda.
            if search_had_focus {
                ui.ctx().memory_mut(|m| m.request_focus(search_id));
            }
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
                    C::LINE_CONTROL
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
        // Etiqueta con elipsis real: "Flecha animada 1 (pulso)" no se corta
        // a lo bruto contra el borde del tile.
        let label = elide(ui, &e.label, S::SMALL, true, rect.width() - pad * 2.0);
        p.with_clip_rect(clip).text(
            egui::pos2(rect.center().x, ly),
            Align2::CENTER_CENTER,
            &label,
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
        resp.widget_info(|| {
            WidgetInfo::selected(
                Role::Button,
                true,
                selected,
                format!("{}: {}", e.label, e.desc),
            )
        });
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
        // El footer tiene alto fijo: espaciado vertical propio y ajustado para
        // que el contenido entre de verdad (si se pasa, el panel se corre).
        ui.spacing_mut().item_spacing.y = 2.0;
        let (hr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
        theme::hairline(ui, hr);
        let pending = self.pending_count();
        let total = self.lib.roles.len();
        // Sin nada instalado todavía no son "cambios sin aplicar": es la
        // primera instalación de la biblioteca entera.
        let first_install = total > 0 && pending == total && self.installed.by_role.is_empty();
        let title = if pending == 0 {
            "Todo aplicado".to_string()
        } else if first_install {
            "Listo para instalar".to_string()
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
        let cta = if pending > 0 {
            if first_install {
                format!("Instalar los {} cursores", total)
            } else {
                format!("Aplicar {} {}", pending, plural(pending))
            }
        } else {
            "Reaplicar".to_string()
        };
        // El footer tiene alto fijo: cada fila se arma con alto explícito, porque
        // un contenedor que reserva el alto disponible (horizontal_centered)
        // empuja el contenido fuera del panel y el panel se corre de lugar.
        const STATUS_H: f32 = 34.0;
        if ui.available_width() < 1120.0 {
            // A ~960 pt el estado y las acciones no conviven en una fila: el
            // footer pasa a dos filas en vez de superponerse.
            ui.add_space(4.0);
            self.footer_status(ui, &title, pending, col, first_install, STATUS_H);
            ui.add_space(1.0);
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.footer_actions(ui, &cta);
                });
            });
        } else {
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), M::CTA_H + 4.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.add_space(18.0);
                        // Se reserva el ancho de las acciones antes de dibujar
                        // el estado, así el texto no se les va por debajo.
                        // 620 pt: ancho real de CTA + Restaurar + menú + checkbox
                        // de autostart con sus espaciados. Si se reserva menos,
                        // el layout right_to_left envuelve las acciones.
                        let status_w = (ui.available_width() - 620.0).max(240.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(status_w, STATUS_H),
                            Layout::top_down(Align::Min),
                            |ui| {
                                self.footer_status(
                                    ui,
                                    &title,
                                    pending,
                                    col,
                                    first_install,
                                    STATUS_H,
                                );
                            },
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            self.footer_actions(ui, &cta);
                        });
                    },
                );
            });
        }
    }

    /// Estado del footer: punto de color, título y subtítulo con elipsis.
    fn footer_status(
        &mut self,
        ui: &mut Ui,
        title: &str,
        pending: usize,
        col: Color32,
        first_install: bool,
        row_h: f32,
    ) {
        let w = ui.available_width();
        ui.allocate_ui_with_layout(
            Vec2::new(w, row_h),
            Layout::left_to_right(Align::Center),
            |ui| {
                let (dr, _) = ui.allocate_exact_size(Vec2::splat(6.0), Sense::hover());
                status_dot(ui.painter(), dr.center(), 3.2, col);
                ui.add_space(3.0);
                let text_w = (w - 26.0).max(120.0);
                ui.vertical(|ui| {
                    ui.set_width(text_w);
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(
                        RichText::new(title.to_string())
                            .font(font(12.5, true))
                            .color(C::TEXT),
                    );
                    let sub = if !self.status.is_empty() {
                        self.status.clone()
                    } else if pending == 0 {
                        format!(
                            "Windows está usando este esquema · v{}",
                            env!("CARGO_PKG_VERSION")
                        )
                    } else if first_install {
                        format!(
                            "Se copian a %LOCALAPPDATA%\\Microsoft\\Windows\\Cursors\\{} · v{}",
                            winsys::FOLDER,
                            env!("CARGO_PKG_VERSION")
                        )
                    } else {
                        format!(
                            "Aplicá para que Windows los use · se guardan en %LOCALAPPDATA%\\Microsoft\\Windows\\Cursors\\{} · v{}",
                            winsys::FOLDER,
                            env!("CARGO_PKG_VERSION")
                        )
                    };
                    let shown = elide(ui, &sub, S::CAPTION, false, text_w - 4.0);
                    let resp = ui.add(Label::new(T::caption(shown)).truncate());
                    // El texto completo queda en el tooltip si se cortó.
                    resp.on_hover_text(sub);
                });
            },
        );
    }

    /// Botones de acción del footer, incluido el menú ⋯ de configuración.
    fn footer_actions(&mut self, ui: &mut Ui, cta: &str) {
        ui.add_space(16.0);
        if primary(ui, cta, true, M::CTA_H).clicked() {
            self.do_apply();
        }
        ui.add_space(2.0);
        if secondary(ui, "Restaurar").clicked() {
            self.request_restore();
        }
        ui.add_space(2.0);
        let mut toggle_updates: Option<bool> = None;
        // U+2026 y no U+22EF: la cara Lato Bold no trae el punto medio
        // horizontal y el botón quedaba en blanco.
        let menu = ui.menu_button(
            RichText::new("…").font(font(18.0, true)).color(C::MUTED),
            |ui| {
                ui.set_min_width(230.0);
                if ui.button("Reparar archivos").clicked() {
                    self.do_repair();
                    ui.close();
                }
                if ui.button("Buscar actualización ahora").clicked() {
                    self.start_update_check();
                    ui.close();
                }
                ui.separator();
                let mut check = self.cfg.check_updates;
                if ui
                    .checkbox(&mut check, "Buscar actualizaciones al iniciar")
                    .clicked()
                {
                    toggle_updates = Some(check);
                }
                ui.separator();
                if ui.button("Abrir carpeta de cursores").clicked() {
                    open_cursors_folder();
                    ui.close();
                }
            },
        );
        menu.response
            .widget_info(|| WidgetInfo::labeled(Role::Button, true, "Más opciones"));
        if let Some(on) = toggle_updates {
            let prev = self.cfg.check_updates;
            self.cfg.check_updates = on;
            if let Err(e) = assets::try_save_config(&self.cfg) {
                self.cfg.check_updates = prev;
                self.status = format!("No pude guardar la preferencia: {e}");
                self.status_kind = Status::Err;
            } else {
                self.status_kind = Status::Idle;
            }
        }
        ui.add_space(6.0);
        let mut auto = self.cfg.autostart;
        if checkbox(ui, &mut auto, "Reaplicar al iniciar sesión").clicked()
            && auto != self.cfg.autostart
        {
            self.set_autostart(auto);
        }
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

/// "2026-12-09T21:00:00Z" -> "09/12/2026 a las 21:00". Si la fecha no se
/// puede leer, se muestra el texto original.
fn stamp_legible(iso: &str) -> String {
    let date = iso.get(0..10).unwrap_or("");
    let time = iso.get(11..16).unwrap_or("");
    if let (Some(y), Some(m), Some(d)) = (
        date.get(0..4).and_then(|s| s.parse::<u16>().ok()),
        date.get(5..7).and_then(|s| s.parse::<u16>().ok()),
        date.get(8..10).and_then(|s| s.parse::<u16>().ok()),
    ) {
        let extra = if time.is_empty() {
            String::new()
        } else {
            format!(" a las {time}")
        };
        return format!("{d:02}/{m:02}/{y}{extra}");
    }
    iso.to_string()
}

impl App {
    fn help_modal(&mut self, ctx: &egui::Context) {
        if !self.show_help {
            return;
        }
        let content = ctx.content_rect();
        // Ancho y alto del cuerpo relativos a la pantalla: en ventanas bajas el
        // modal no se desborda.
        let width = (content.width() - 64.0).clamp(320.0, 560.0);
        let scroll_h = (content.height() * 0.45).clamp(220.0, 340.0);
        let scroll_to_role = ctx
            .memory(|m| m.data.get_temp::<bool>(Id::unique("wowc-help-scroll")))
            .unwrap_or(false);
        let focus_first = ctx
            .memory(|m| m.data.get_temp::<bool>(Id::unique("wowc-help-focus")))
            .unwrap_or(false);
        let mut close = false;
        let modal_id = Id::unique("wowc-help-modal");
        let modal = egui::Modal::new(modal_id)
            .frame(theme::raised_card().inner_margin(24.0))
            .backdrop_color(Color32::from_black_alpha(170))
            .area(egui::Modal::default_area(modal_id).role(Role::Dialog))
            .show(ctx, |ui| {
                ui.set_width(width);
                modal_head(
                    ui,
                    Icon::Help,
                    "Cómo funciona",
                    "Un cursor de World of Warcraft para cada rol de Windows",
                );
                ui.add_space(14.0);
                ui.label(T::body_dim(
                    "Windows no usa un solo puntero: pide cursores distintos según lo que estás \
                     haciendo. Al pasar sobre un link Windows quiere la manito; mientras una app \
                     carga, el reloj de arena; cuando podés escribir, la I; si arrastrás el \
                     borde de una ventana, la flecha de resize. Esta app le da a cada uno de esos \
                     17 roles el cursor de WoW que le corresponde.",
                ));
                ui.add_space(16.0);
                section_header(ui, "LOS 17 ROLES", Some("y cuándo aparece cada uno"));
                ui.add_space(6.0);
                egui::ScrollArea::vertical()
                    .id_salt("wowc-help-scroll")
                    .max_height(scroll_h)
                    .show(ui, |ui| {
                        for (i, role) in self.lib.roles.iter().enumerate() {
                            let selected = i == self.sel_role;
                            let row = ui.horizontal_top(|ui| {
                                let (num, _) =
                                    ui.allocate_exact_size(Vec2::new(22.0, 18.0), Sense::hover());
                                paint_label(
                                    ui.painter(),
                                    num.left_center(),
                                    Align2::LEFT_CENTER,
                                    &format!("{:02}", i + 1),
                                    S::MICRO,
                                    false,
                                    if selected { C::GOLD_TEXT } else { C::MUTED },
                                );
                                ui.add_space(6.0);
                                ui.vertical(|ui| {
                                    if selected {
                                        ui.label(
                                            RichText::new(role_name(role))
                                                .font(font(S::LABEL, true))
                                                .color(C::TEXT),
                                        );
                                    } else {
                                        ui.label(T::label(role_name(role).to_string()));
                                    }
                                    ui.label(T::caption(role.why.clone()));
                                    ui.add_space(6.0);
                                });
                            });
                            if selected && scroll_to_role {
                                // Al abrir, la ayuda queda en el rol elegido.
                                row.response.scroll_to_me(Some(Align::Center));
                            }
                        }
                    });
                ui.add_space(14.0);
                theme::hairline(ui, ui.available_rect_before_wrap());
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    // lib.version es la versión del formato de library.json
                    // (un entero), no la de la app: se muestra la de la app.
                    ui.label(T::caption(format!(
                        "{} roles · {} cursores en la biblioteca · v{}",
                        self.lib.roles.len(),
                        self.lib.entries.len(),
                        env!("CARGO_PKG_VERSION")
                    )));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let go = primary(ui, "Entendido", true, M::BUTTON_H);
                        if focus_first {
                            go.request_focus();
                        }
                        if go.clicked() {
                            close = true;
                        }
                    });
                });
            });
        if close || modal.should_close() {
            self.show_help = false;
        }
        if scroll_to_role {
            ctx.memory_mut(|m| {
                m.data.remove_temp::<bool>(Id::unique("wowc-help-scroll"));
            });
        }
        if focus_first {
            ctx.memory_mut(|m| {
                m.data.remove_temp::<bool>(Id::unique("wowc-help-focus"));
            });
        }
    }

    fn restore_modal(&mut self, ctx: &egui::Context) {
        if !self.confirm_restore {
            return;
        }
        let content = ctx.content_rect();
        let width = (content.width() - 64.0).clamp(330.0, 470.0);
        // Al abrirse, el foco arranca en "Cancelar": la acción segura.
        let seen = ctx
            .memory(|m| m.data.get_temp::<bool>(Id::unique("wowc-restore-seen")))
            .unwrap_or(false);
        ctx.memory_mut(|m| m.data.insert_temp(Id::unique("wowc-restore-seen"), true));
        let focus_first = !seen;
        let mut cancel = false;
        let mut confirm = false;
        let modal = egui::Modal::new(Id::unique("wowc-restore-modal"))
            .frame(theme::raised_card().inner_margin(24.0))
            .backdrop_color(Color32::from_black_alpha(170))
            .show(ctx, |ui| {
                ui.set_width(width);
                modal_head(
                    ui,
                    Icon::Reset,
                    "Restaurar Windows",
                    "Volver a los punteros originales",
                );
                ui.add_space(14.0);
                let body = match self.cfg.backup.as_ref() {
                    Some(backup) => {
                        let when = backup
                            .captured_at
                            .as_deref()
                            .map(stamp_legible)
                            .unwrap_or_else(|| "al instalar la app".to_string());
                        format!(
                            "Vas a volver a tu esquema anterior (capturado el {}). También se \
                             apaga Reaplicar al iniciar sesión.",
                            when
                        )
                    }
                    None => "No hay un backup guardado: vas a volver a los punteros por defecto \
                            de Windows. Los cursores que tenías antes de instalar la app no se \
                            pueden recuperar desde acá."
                        .to_string(),
                };
                ui.label(T::body_dim(body));
                ui.add_space(8.0);
                ui.label(T::caption(
                    "Si te arrepentís, podés volver a instalar el esquema cuando quieras.",
                ));
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    // "Cancelar" es la acción destacada; restaurar va en rojo.
                    let go = primary(ui, "Cancelar", true, M::BUTTON_H);
                    if focus_first {
                        go.request_focus();
                    }
                    if go.clicked() {
                        cancel = true;
                    }
                    ui.add_space(8.0);
                    if danger(ui, "Restaurar Windows").clicked() {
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
            self.status = "Listo, no toqué nada.".to_string();
            self.status_kind = Status::Idle;
        }
        if !self.confirm_restore {
            ctx.memory_mut(|m| {
                m.data.remove_temp::<bool>(Id::unique("wowc-restore-seen"));
            });
        }
    }

    fn welcome_modal(&mut self, ctx: &egui::Context) {
        if !self.first_run {
            return;
        }
        let content = ctx.content_rect();
        let width = (content.width() - 64.0).clamp(330.0, 520.0);
        let seen = ctx
            .memory(|m| m.data.get_temp::<bool>(Id::unique("wowc-welcome-seen")))
            .unwrap_or(false);
        ctx.memory_mut(|m| m.data.insert_temp(Id::unique("wowc-welcome-seen"), true));
        let first = !seen;
        // Si no hay nada instalado, el primario instala todo de una; si ya hay
        // algo instalado, el primario sólo cierra y deja seguir revisando.
        let nothing_installed = self.installed.by_role.is_empty();
        let total = self.lib.roles.len();
        let cta = if nothing_installed {
            format!("Instalar los {} cursores", total)
        } else {
            "Empezar".to_string()
        };
        let mut start = false;
        let mut review = false;
        let modal = egui::Modal::new(Id::unique("wowc-welcome-modal"))
            .frame(theme::raised_card().inner_margin(26.0))
            .backdrop_color(Color32::from_black_alpha(190))
            .show(ctx, |ui| {
                ui.set_width(width);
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
                    "Tres pasos y tenés los 17 roles con arte de WoW, cada uno donde corresponde.",
                ));
                ui.add_space(18.0);
                for (n, title, body) in [
                    (
                        "1",
                        "Elegí un rol",
                        "En la lista de la izquierda están los 17 roles de Windows y para qué se usa cada uno.",
                    ),
                    (
                        "2",
                        "Elegí su cursor",
                        "En el selector ves animados, recomendados y los dibujados. Un clic en un cursor de la derecha lo asigna.",
                    ),
                    (
                        "3",
                        "Aplicá los cambios",
                        "Al final, el botón dorado copia los archivos y registra el esquema en Windows.",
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
                            C::GOLD_TEXT,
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
                ui.label(T::caption(format!(
                    "Todo queda en %LOCALAPPDATA%\\Microsoft\\Windows\\Cursors\\{}",
                    winsys::FOLDER
                )));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let go = primary(ui, &cta, true, M::CTA_H);
                        if first {
                            go.request_focus();
                        }
                        if go.clicked() {
                            start = true;
                        }
                        ui.add_space(8.0);
                        if secondary(ui, "Revisar primero").clicked() {
                            review = true;
                        }
                    });
                });
            });
        if start {
            self.first_run = false;
            let _ = assets::try_save_config(&self.cfg);
            self.do_apply();
        } else if review || modal.should_close() {
            self.first_run = false;
            let _ = assets::try_save_config(&self.cfg);
            self.status = "Listo. Elegí un rol de la izquierda para empezar.".to_string();
            self.status_kind = Status::Idle;
        }
        ctx.memory_mut(|m| {
            m.data.remove_temp::<bool>(Id::unique("wowc-welcome-seen"));
        });
    }

    /// Modal de cierre con cambios sin aplicar: "Seguir acá" (seguro) o
    /// "Salir sin aplicar" (destructivo, en rojo).
    fn close_modal(&mut self, ctx: &egui::Context) {
        let pending = self.pending_count();
        let open = ctx
            .memory(|m| m.data.get_temp::<bool>(Id::unique("wowc-close-modal")))
            .unwrap_or(false);
        if !open {
            return;
        }
        if pending == 0 {
            ctx.memory_mut(|m| {
                m.data.remove_temp::<bool>(Id::unique("wowc-close-modal"));
            });
            return;
        }
        let width = (ctx.content_rect().width() - 64.0).clamp(320.0, 430.0);
        let focus_first = ctx
            .memory(|m| m.data.get_temp::<bool>(Id::unique("wowc-close-focus")))
            .unwrap_or(false);
        let mut follow = false;
        let mut leave = false;
        let modal = egui::Modal::new(Id::unique("wowc-close-modal"))
            .frame(theme::raised_card().inner_margin(24.0))
            .backdrop_color(Color32::from_black_alpha(170))
            .show(ctx, |ui| {
                ui.set_width(width);
                modal_head(
                    ui,
                    Icon::Info,
                    "Cambios sin aplicar",
                    "Todavía no se aplicaron al sistema",
                );
                ui.add_space(14.0);
                ui.label(T::body_dim(format!(
                    "Tenés {} {} sin aplicar. Si cerrás ahora, Windows sigue con lo que tenía.",
                    pending,
                    plural(pending)
                )));
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    let seguir = primary(ui, "Seguir acá", true, M::BUTTON_H);
                    if focus_first {
                        // El foco arranca en la opción segura (no cerrar).
                        seguir.request_focus();
                    }
                    if seguir.clicked() {
                        follow = true;
                    }
                    ui.add_space(8.0);
                    if danger(ui, "Salir sin aplicar").clicked() {
                        leave = true;
                    }
                });
            });
        if focus_first {
            ctx.memory_mut(|m| {
                m.data.remove_temp::<bool>(Id::unique("wowc-close-focus"));
            });
        }
        if leave {
            ctx.memory_mut(|m| {
                m.data.insert_temp(Id::unique("wowc-close-confirmed"), true);
                m.data.remove_temp::<bool>(Id::unique("wowc-close-modal"));
            });
            ctx.send_viewport_cmd(ViewportCommand::Close);
        } else if follow || modal.should_close() {
            ctx.memory_mut(|m| {
                m.data.remove_temp::<bool>(Id::unique("wowc-close-modal"));
            });
            self.status = "Seguís acá: los cambios siguen sin aplicar.".to_string();
            self.status_kind = Status::Idle;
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
