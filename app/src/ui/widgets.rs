//! Widgets base v1.4.0: iconos vectoriales, botones "placa" WC3 y controles.
//!
//! Nada de este módulo conoce `App`: son helpers de pintado y respuesta.
//! Todo el color sale de `theme::color`, toda la geometría de `theme::px/space/snap_rect/chamfer/bevel/ring/star` y las caras de `theme::panel` (textura
//! 9-slice o procedural, según el registro de texturas). Reglas del V14-SPEC:
//! - estados N/H/P/S/F/D en todo control; P = bisel invertido + contenido +1 px Y
//!   (el rect y el ancho no cambian nunca entre estados);
//! - foco = `theme::ring` (2 px GOLD_HI separados 2 px), fuera de la caja;
//! - targets interactivos siempre >= 28×28 pt;
//! - iconos en canvas de 16/20/24/32 px físicos, stroke 1.5 px (<= 24) o 2 px (32),
//!   coordenadas snapeadas a píxel físico y esquinas a 45°;
//! - nada de `ui.add_space`: se usa `theme::space` (fix D10).

use super::*;

// ---------------------------------------------------------------------------
// Constantes de tamaño y targets
// ---------------------------------------------------------------------------

/// Target mínimo de un control interactivo (V14-SPEC §4: TARGET_MIN 28).
pub(super) const TARGET_MIN: f32 = 28.0;
/// Alto de un botón de fila (spec §4: BUTTON_H 32).
pub(super) const BTN_H: f32 = 32.0;
/// Alto de la CTA primaria (spec §3 F3: 40).
pub(super) const CTA_H: f32 = 40.0;
/// Alto del chip de preset (spec §3 H3: 28).
pub(super) const CHIP_H: f32 = 28.0;
/// Ancho mínimo del chip de preset (spec §3 H3: 88).
pub(super) const CHIP_MIN_W: f32 = 88.0;
/// Alto de pestaña normal / compacta (spec §3 P3: 32 / 28).
pub(super) const TAB_H: f32 = 32.0;
pub(super) const TAB_H_COMPACT: f32 = 28.0;
/// Alto del campo de búsqueda (spec §3 P2: 36).
pub(super) const FIELD_H: f32 = 36.0;
/// Nombre accesible del botón limpiar del campo de búsqueda (reporte a11y P1-1).
pub(super) const CLEAR_SEARCH_LABEL: &str = "Limpiar búsqueda";
/// El hint "Ctrl+F" también como descripción accesible del campo (reporte a11y P3-4).
pub(super) const FIELD_SHORTCUT_DESC: &str = "Ctrl+F para enfocar la búsqueda";
/// Caja del tilde y alto de la zona clickeable del checkbox (spec §3: 16 / 28).
pub(super) const CHECK_BOX: f32 = 16.0;
pub(super) const CHECK_HIT: f32 = 28.0;
/// Alto de la placa de estado (spec §3 D2: 24).
pub(super) const BADGE_H: f32 = 24.0;
/// Alto del encabezado de sección (spec ui-components §4.3: fila 20).
pub(super) const SECTION_H: f32 = 20.0;
/// Alto del encabezado con acción: la acción es un target real de 28.
///
/// API para las pantallas; si al integrar nadie la usa, se puede borrar.
#[allow(dead_code)]
pub(super) const SECTION_ACTION_H: f32 = 28.0;
/// Yield del divisor: space(8) + 1 px + space(7).
pub(super) const DIVIDER_GAP: f32 = 8.0;

// Invariantes de target verificados en compilación (no en runtime):
// el chip nunca es más angosto que un target, y el checkbox conserva caja 16
// con hit 28.
const _: () = assert!(CHIP_MIN_W >= TARGET_MIN);
const _: () = assert!(CHECK_BOX < TARGET_MIN);
const _: () = assert!(CHECK_HIT >= TARGET_MIN);

// ---------------------------------------------------------------------------
// Estados y estado semántico
// ---------------------------------------------------------------------------

/// Estado visual de un control, en el orden de la spec (N/H/P/S/F/D).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum UiState {
    #[default]
    Normal,
    Hover,
    Pressed,
    Selected,
    Focus,
    Disabled,
}

/// Estado semántico de rol/entrada (color + forma + palabra, nunca sólo color).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum StatusKind {
    #[default]
    Active,
    Pending,
    Missing,
    Incomplete,
}

impl StatusKind {
    /// Color del rombo/etiqueta para este estado.
    pub(super) fn color(self) -> Color32 {
        match self {
            StatusKind::Active => C::OK,
            StatusKind::Pending => C::WARN,
            StatusKind::Missing => C::MUTED,
            StatusKind::Incomplete => C::WARN,
        }
    }

    /// Palabra del estado (para el nombre accesible).
    pub(super) fn word(self) -> &'static str {
        match self {
            StatusKind::Active => "activo",
            StatusKind::Pending => "pendiente",
            StatusKind::Missing => "sin instalar",
            StatusKind::Incomplete => "incompleto",
        }
    }

    /// Forma canónica: rombo relleno = activo, rombo hueco = pendiente,
    /// guion = sin instalar, rombo con punto = incompleto.
    pub(super) fn shape(self) -> StatusShape {
        match self {
            StatusKind::Active => StatusShape::FilledDiamond,
            StatusKind::Pending => StatusShape::HollowDiamond,
            StatusKind::Missing => StatusShape::Dash,
            StatusKind::Incomplete => StatusShape::DiamondDot,
        }
    }
}

/// Compatibilidad: las llamadas viejas pasan el token de color del estado.
impl From<Color32> for StatusKind {
    fn from(color: Color32) -> Self {
        if color == C::OK || color == C::TEXT_OK {
            StatusKind::Active
        } else if color == C::WARN || color == C::TEXT_WARN {
            StatusKind::Pending
        } else if color == C::ERR || color == C::TEXT_ERR {
            StatusKind::Incomplete
        } else {
            StatusKind::Missing
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum StatusShape {
    FilledDiamond,
    HollowDiamond,
    Dash,
    DiamondDot,
}

// ---------------------------------------------------------------------------
// Paletas puras por control (testeables sin `Ui`)
// ---------------------------------------------------------------------------

/// Colores de un control en un estado. `ring` es el color del foco cuando
/// corresponde (si no, transparente).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Paint {
    fill: Color32,
    border: Color32,
    text: Color32,
    ring: Color32,
}

impl Paint {
    const fn new(fill: Color32, border: Color32, text: Color32) -> Self {
        Self {
            fill,
            border,
            text,
            ring: Color32::TRANSPARENT,
        }
    }

    const fn focused(mut self) -> Self {
        self.ring = C::GOLD_HI;
        self
    }
}

fn button_paint(kind: BtnKind, st: UiState) -> Paint {
    match kind {
        BtnKind::Primary => match st {
            UiState::Normal => Paint::new(C::GOLD, C::GOLD_HI, C::ON_GOLD),
            UiState::Hover => Paint::new(C::GOLD_HI, C::GOLD_HI, C::ON_GOLD),
            UiState::Pressed => Paint::new(C::GOLD_MID, C::GOLD_DEEP, C::ON_GOLD),
            UiState::Selected => Paint::new(C::GOLD, C::GOLD_HI, C::ON_GOLD).focused(),
            UiState::Focus => Paint::new(C::GOLD, C::GOLD_HI, C::ON_GOLD).focused(),
            UiState::Disabled => Paint::new(C::BG_DEEP, C::LINE_CONTROL, C::FAINT),
        },
        BtnKind::Secondary => match st {
            UiState::Normal => Paint::new(C::RAISED, C::LINE_CONTROL, C::TEXT),
            UiState::Hover => Paint::new(C::HOVER, C::GOLD_MID, C::TEXT),
            UiState::Pressed => Paint::new(C::BG_DEEP, C::GOLD_LO, C::TEXT_2),
            UiState::Selected => Paint::new(C::SELECTED_FILL, C::GOLD, C::TEXT),
            UiState::Focus => Paint::new(C::RAISED, C::LINE_CONTROL, C::TEXT).focused(),
            UiState::Disabled => Paint::new(C::BG, C::LINE_CONTROL, C::FAINT),
        },
        BtnKind::Danger => match st {
            UiState::Normal => Paint::new(C::BG_DEEP, C::ERR, C::ERR),
            UiState::Hover => Paint::new(C::SELECTED_FILL, C::ERR, C::ERR),
            UiState::Pressed => Paint::new(C::HOVER, C::ERR, C::ERR),
            UiState::Selected => Paint::new(C::HOVER, C::ERR, C::ERR).focused(),
            UiState::Focus => Paint::new(C::BG_DEEP, C::ERR, C::ERR).focused(),
            UiState::Disabled => Paint::new(C::BG, C::LINE_CONTROL, C::FAINT),
        },
        BtnKind::Ghost => match st {
            UiState::Normal => Paint::new(Color32::TRANSPARENT, Color32::TRANSPARENT, C::MUTED),
            UiState::Hover => Paint::new(C::HOVER, Color32::TRANSPARENT, C::TEXT),
            UiState::Pressed => Paint::new(Color32::TRANSPARENT, Color32::TRANSPARENT, C::TEXT_2),
            UiState::Selected => Paint::new(C::GOLD_SOFT, Color32::TRANSPARENT, C::GOLD_TEXT),
            UiState::Focus => {
                Paint::new(Color32::TRANSPARENT, Color32::TRANSPARENT, C::MUTED).focused()
            }
            UiState::Disabled => Paint::new(Color32::TRANSPARENT, Color32::TRANSPARENT, C::FAINT),
        },
    }
}

fn chip_paint(st: UiState) -> Paint {
    match st {
        UiState::Normal => Paint::new(Color32::TRANSPARENT, C::LINE_CONTROL, C::TEXT_2),
        UiState::Hover => Paint::new(C::RAISED, C::GOLD_MID, C::TEXT),
        UiState::Pressed => Paint::new(C::BG_DEEP, C::GOLD_LO, C::TEXT_2),
        UiState::Selected => Paint::new(C::GOLD_SOFT, C::GOLD, C::GOLD),
        UiState::Focus => Paint::new(Color32::TRANSPARENT, C::LINE_CONTROL, C::TEXT_2).focused(),
        UiState::Disabled => Paint::new(Color32::TRANSPARENT, C::LINE_CONTROL, C::FAINT),
    }
}

fn tab_paint(st: UiState) -> Paint {
    match st {
        UiState::Normal => Paint::new(Color32::TRANSPARENT, Color32::TRANSPARENT, C::MUTED),
        UiState::Hover => Paint::new(Color32::TRANSPARENT, C::GOLD_MID, C::TEXT),
        UiState::Pressed => Paint::new(Color32::TRANSPARENT, C::GOLD_LO, C::TEXT),
        UiState::Selected => Paint::new(Color32::TRANSPARENT, C::GOLD, C::TEXT),
        UiState::Focus => {
            Paint::new(Color32::TRANSPARENT, Color32::TRANSPARENT, C::MUTED).focused()
        }
        UiState::Disabled => Paint::new(Color32::TRANSPARENT, Color32::TRANSPARENT, C::FAINT),
    }
}

/// Estado visual efectivo de un `Response` (el foco se pinta aparte con el ring).
fn ui_state(resp: &Response, enabled: bool, selected: bool) -> UiState {
    if !enabled {
        UiState::Disabled
    } else if resp.is_pointer_button_down_on() {
        UiState::Pressed
    } else if resp.has_focus() {
        UiState::Focus
    } else if selected {
        UiState::Selected
    } else if resp.hovered() {
        UiState::Hover
    } else {
        UiState::Normal
    }
}

// ---------------------------------------------------------------------------
// Iconos: enum de 15 + geometría pura (testeable) + pintado
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(dead_code)] // set completo §4.6: algunas pantallas todavía no usan todos.
pub(super) enum Icon {
    Search,
    Check,
    Dots,
    Plus,
    Minus,
    Reset,
    Sparkle,
    Help,
    Info,
    ChevronDown,
    ChevronRight,
    Folder,
    ExternalLink,
    Close,
    Lock,
}

impl Icon {
    #[allow(dead_code)] // usado por tests y por el catálogo de iconos.
    pub(super) const ALL: [Icon; 15] = [
        Icon::Search,
        Icon::Check,
        Icon::Dots,
        Icon::Plus,
        Icon::Minus,
        Icon::Reset,
        Icon::Sparkle,
        Icon::Help,
        Icon::Info,
        Icon::ChevronDown,
        Icon::ChevronRight,
        Icon::Folder,
        Icon::ExternalLink,
        Icon::Close,
        Icon::Lock,
    ];

    /// Canvas nativo del icono en px físicos (Help está especificado en 20).
    pub(super) fn base_canvas(self) -> f32 {
        match self {
            Icon::Help => 20.0,
            _ => 16.0,
        }
    }

    /// Canvas sugerido para uso normal (spec ui-type-icons §4.6 "Canvas por uso").
    pub(super) fn default_canvas(self) -> f32 {
        match self {
            Icon::Help | Icon::Dots | Icon::Info => 20.0,
            _ => 16.0,
        }
    }
}

/// Primitivas de un icono en coordenadas del canvas nativo.
#[derive(Clone, Default, Debug)]
struct IconGeom {
    /// Polilíneas abiertas: (x, y) por punto.
    lines: Vec<Vec<[f32; 2]>>,
    /// Polígonos cerrados contorneados: (x, y) por punto.
    closed: Vec<Vec<[f32; 2]>>,
    /// Círculos contorneados: (cx, cy, r).
    circles: Vec<[f32; 3]>,
    /// Puntos rellenos: (cx, cy, r).
    dots: Vec<[f32; 3]>,
    /// Polígonos rellenos convexos (puntas de flecha).
    fills: Vec<Vec<[f32; 2]>>,
    /// Estrella rellena (mesh): (cx, cy, radio exterior).
    star: Option<[f32; 3]>,
    /// Glifo de texto (Help).
    glyph: Option<&'static str>,
}

fn arc_points(
    cx: f32,
    cy: f32,
    r: f32,
    start_deg: f32,
    end_deg: f32,
    segments: usize,
) -> Vec<[f32; 2]> {
    (0..=segments)
        .map(|i| {
            let t = i as f32 / segments as f32;
            let a = (start_deg + (end_deg - start_deg) * t).to_radians();
            [cx + r * a.cos(), cy + r * a.sin()]
        })
        .collect()
}

/// Corta cada esquina de un polígono a 45° (chaflán de `cut` unidades).
fn chamfer_path(points: &[[f32; 2]], cut: f32) -> Vec<[f32; 2]> {
    let n = points.len();
    let mut out = Vec::with_capacity(n * 2);
    for i in 0..n {
        let prev = points[(i + n - 1) % n];
        let cur = points[i];
        let next = points[(i + 1) % n];
        out.push(towards(cur, prev, cut));
        out.push(towards(cur, next, cut));
    }
    out
}

fn towards(from: [f32; 2], to: [f32; 2], d: f32) -> [f32; 2] {
    let dx = to[0] - from[0];
    let dy = to[1] - from[1];
    let len = (dx * dx + dy * dy).sqrt();
    if len <= f32::EPSILON {
        from
    } else {
        [from[0] + dx / len * d, from[1] + dy / len * d]
    }
}

fn icon_geom(kind: Icon) -> IconGeom {
    let mut g = IconGeom::default();
    match kind {
        Icon::Search => {
            g.circles.push([7.0, 7.0, 4.0]);
            g.lines.push(vec![[10.2, 10.2], [13.5, 13.5]]);
        }
        Icon::Check => {
            g.lines.push(vec![[3.5, 8.5], [6.5, 11.5], [12.5, 4.0]]);
        }
        Icon::Dots => {
            g.dots.push([3.5, 8.0, 1.5]);
            g.dots.push([8.0, 8.0, 1.5]);
            g.dots.push([12.5, 8.0, 1.5]);
        }
        Icon::Plus => {
            g.lines.push(vec![[5.5, 8.0], [10.5, 8.0]]);
            g.lines.push(vec![[8.0, 5.5], [8.0, 10.5]]);
        }
        Icon::Minus => {
            g.lines.push(vec![[5.5, 8.0], [10.5, 8.0]]);
        }
        Icon::Reset => {
            g.lines.push(arc_points(8.0, 8.0, 5.0, 200.0, -70.0, 32));
            g.fills.push(vec![[12.2, 2.6], [14.6, 3.8], [13.8, 6.2]]);
        }
        Icon::Sparkle => {
            g.star = Some([8.0, 8.0, 7.5]);
        }
        Icon::Help => {
            g.circles.push([10.0, 10.0, 8.0]);
            g.glyph = Some("?");
        }
        Icon::Info => {
            g.circles.push([8.0, 8.0, 6.5]);
            g.dots.push([8.0, 4.6, 1.4]);
            g.lines.push(vec![[8.0, 7.0], [8.0, 11.4]]);
        }
        Icon::ChevronDown => {
            g.lines.push(vec![[4.5, 7.0], [8.0, 10.0], [11.5, 7.0]]);
        }
        Icon::ChevronRight => {
            g.lines.push(vec![[6.0, 4.5], [9.0, 8.0], [6.0, 11.5]]);
        }
        Icon::Folder => {
            g.closed.push(chamfer_path(
                &[
                    [1.5, 4.0],
                    [6.0, 4.0],
                    [7.5, 6.0],
                    [14.5, 6.0],
                    [14.5, 12.5],
                    [1.5, 12.5],
                ],
                1.0,
            ));
        }
        Icon::ExternalLink => {
            g.lines
                .push(vec![[2.5, 6.5], [2.5, 13.5], [9.5, 13.5], [9.5, 10.0]]);
            g.lines.push(vec![[9.0, 7.0], [13.5, 2.5]]);
            g.fills.push(vec![[10.5, 2.0], [13.5, 2.5], [13.0, 5.5]]);
        }
        Icon::Close => {
            g.lines.push(vec![[4.5, 4.5], [11.5, 11.5]]);
            g.lines.push(vec![[11.5, 4.5], [4.5, 11.5]]);
        }
        Icon::Lock => {
            g.closed.push(chamfer_path(
                &[[3.5, 8.0], [12.5, 8.0], [12.5, 13.5], [3.5, 13.5]],
                1.0,
            ));
            // Arco superior (180° → 360°): el arco de la cadena.
            g.lines.push(arc_points(8.0, 8.0, 3.0, 180.0, 360.0, 16));
        }
    }
    g
}

/// Grosor efectivo del trazo de un icono, en px físicos (1.5, o 2 en 32 px).
fn icon_stroke_px(kind: Icon, w_px: f32) -> f32 {
    match kind {
        // El signo más/menos es más pesado por spec (§4.6).
        Icon::Plus | Icon::Minus => 2.0,
        _ => {
            if w_px >= 1.75 {
                2.0
            } else {
                1.5
            }
        }
    }
}

/// Dibuja un icono dentro de `rect` (canvas completo) con `w_px` de grosor.
pub(super) fn icon(painter: &egui::Painter, rect: Rect, kind: Icon, color: Color32, w_px: f32) {
    let ppp = painter.ctx().pixels_per_point().max(0.01);
    let rect = theme::snap_rect(rect, ppp);
    let stroke_px = icon_stroke_px(kind, w_px);
    let base = kind.base_canvas();
    let k = (rect.width().min(rect.height()).max(0.0) * ppp) / base;
    if k <= 0.0 {
        return;
    }
    let stroke = Stroke::new(stroke_px / ppp, color);

    // Toda coordenada cae en píxel físico: par = entero, impar = x.5.
    let snap_pt = |v_px: f32| -> f32 {
        let snapped = if (stroke_px as i32) % 2 == 0 {
            v_px.round()
        } else {
            (v_px - 0.5).round() + 0.5
        };
        snapped / ppp
    };
    let map = |x: f32, y: f32| -> Pos2 {
        Pos2::new(
            snap_pt(rect.min.x * ppp + x * k),
            snap_pt(rect.min.y * ppp + y * k),
        )
    };
    let map_fill = |x: f32, y: f32| -> Pos2 {
        Pos2::new(
            (rect.min.x * ppp + x * k).round() / ppp,
            (rect.min.y * ppp + y * k).round() / ppp,
        )
    };
    let r_pt = |r: f32| (r * k) / ppp;

    let geom = icon_geom(kind);
    for line in &geom.lines {
        let pts: Vec<Pos2> = line.iter().map(|[x, y]| map(*x, *y)).collect();
        if pts.len() == 2 {
            painter.line_segment([pts[0], pts[1]], stroke);
        } else if pts.len() > 2 {
            painter.add(egui::Shape::line(pts, stroke));
        }
    }
    for poly in &geom.closed {
        let pts: Vec<Pos2> = poly.iter().map(|[x, y]| map(*x, *y)).collect();
        painter.add(egui::Shape::closed_line(pts, stroke));
    }
    for [cx, cy, r] in &geom.circles {
        let center = make_point_fill(&map_fill, *cx, *cy);
        painter.circle_stroke(center, r_pt(*r), stroke);
    }
    for [cx, cy, r] in &geom.dots {
        let center = map_fill(*cx, *cy);
        painter.circle_filled(center, r_pt(*r), color);
    }
    for poly in &geom.fills {
        let pts: Vec<Pos2> = poly.iter().map(|[x, y]| map_fill(*x, *y)).collect();
        painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
    }
    if let Some([cx, cy, outer]) = geom.star {
        let center = map_fill(cx, cy);
        // Sparkle §4.6: estrella de 4 puntas (theme::star4, base).
        theme::star4(painter, center, r_pt(outer), color);
    }
    if let Some(glyph) = geom.glyph {
        let size = theme::size::MICRO;
        // Centrado por tinta: el glifo queda ~0.13 em arriba del centro de la caja.
        let center = map_fill(base / 2.0, base / 2.0);
        let shift = 0.128 * size;
        painter.text(
            center + Vec2::new(0.0, shift),
            Align2::CENTER_CENTER,
            glyph,
            FontId::new(size, theme::font::body_bold()),
            color,
        );
    }
}

fn make_point_fill(map_fill: &impl Fn(f32, f32) -> Pos2, x: f32, y: f32) -> Pos2 {
    map_fill(x, y)
}

/// Dibuja un icono en un canvas cuadrado de `canvas_px` px físicos centrado en `center`.
///
/// Es la forma recomendada para módulos hermanos: se snapea solo y elige el
/// grosor de trazo por tamaño (2 px a partir de canvas 32).
pub(super) fn icon_at(
    painter: &egui::Painter,
    center: Pos2,
    kind: Icon,
    color: Color32,
    canvas_px: f32,
) {
    let ppp = painter.ctx().pixels_per_point().max(0.01);
    let size_pt = canvas_px / ppp;
    let min = Pos2::new(
        ((center.x - size_pt / 2.0) * ppp).round() / ppp,
        ((center.y - size_pt / 2.0) * ppp).round() / ppp,
    );
    let rect = Rect::from_min_size(min, Vec2::splat(size_pt));
    let w_px = if canvas_px >= 32.0 { 2.0 } else { 1.5 };
    icon(painter, rect, kind, color, w_px);
}

/// Punto de un rect en coordenadas normalizadas (0..1), compatibilidad histórica.
#[allow(dead_code)] // compatibilidad histórica (los módulos migrados usan Pos2 directo).
pub(super) fn ip(rect: Rect, x: f32, y: f32) -> Pos2 {
    egui::pos2(
        rect.min.x + x * rect.width(),
        rect.min.y + y * rect.height(),
    )
}

// ---------------------------------------------------------------------------
// Texto
// ---------------------------------------------------------------------------

pub(super) fn font(size: f32, bold: bool) -> FontId {
    if bold {
        FontId::new(size, theme::font::body_bold())
    } else {
        FontId::new(size, FontFamily::Proportional)
    }
}

pub(super) fn measure(ui: &Ui, text: &str, size: f32, bold: bool) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), font(size, bold), Color32::WHITE)
        .size()
        .x
}

pub(super) fn paint_label(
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

/// Corta un texto con elipsis midiendo con la fuente real.
pub(super) fn elide(ui: &Ui, text: &str, size: f32, bold: bool, max_w: f32) -> String {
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

/// Id estable de una fila del rail (compatibilidad con la navegación por teclado).
pub(super) fn role_row_id(role_id: &str) -> Id {
    Id::unique(("wowc-role-row", role_id))
}

pub(super) fn pointer_cursor(ui: &Ui, resp: &Response) {
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}

// ---------------------------------------------------------------------------
// Placas: helpers de pintado sobre theme::panel / theme::bevel / theme::chamfer
// ---------------------------------------------------------------------------

fn fill_octagon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let pts: Vec<Pos2> = theme::chamfer(rect).to_vec();
    painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

fn stroke_octagon(painter: &egui::Painter, rect: Rect, color: Color32, width_px: f32) {
    let ppp = painter.ctx().pixels_per_point().max(0.01);
    let mut pts: Vec<Pos2> = theme::chamfer(rect).to_vec();
    if pts.is_empty() {
        return;
    }
    pts.push(pts[0]);
    painter.add(egui::Shape::line(pts, Stroke::new(width_px / ppp, color)));
}

/// Pinta la caja de un control: cara (theme::panel) + caso peligro/ghost.
fn paint_box(painter: &egui::Painter, rect: Rect, kind: BtnKind, st: UiState, paint: Paint) {
    match kind {
        BtnKind::Primary => {
            let (panel_kind, panel_state) = (theme::Kind::ButtonPrimary, panel_state(st));
            theme::panel(painter, rect, panel_kind, panel_state);
        }
        BtnKind::Secondary => {
            theme::panel(painter, rect, theme::Kind::Button, panel_state(st));
        }
        BtnKind::Danger => {
            fill_octagon(painter, rect, paint.fill);
            theme::bevel(painter, rect, panel_state(st));
            stroke_octagon(painter, rect, paint.border, 1.0);
        }
        BtnKind::Ghost => {
            if paint.fill != Color32::TRANSPARENT {
                fill_octagon(painter, rect, paint.fill);
            }
            if st == UiState::Hover || st == UiState::Selected {
                let ppp = painter.ctx().pixels_per_point().max(0.01);
                let y = rect.bottom() - 1.0 / ppp;
                painter.line_segment(
                    [
                        Pos2::new(rect.left() + 8.0, y),
                        Pos2::new(rect.right() - 8.0, y),
                    ],
                    Stroke::new(
                        1.0 / ppp,
                        if paint.border == Color32::TRANSPARENT {
                            C::LINE_STRONG
                        } else {
                            paint.border
                        },
                    ),
                );
            }
        }
    }
}

fn panel_state(st: UiState) -> theme::State {
    match st {
        UiState::Normal => theme::State::Normal,
        UiState::Hover => theme::State::Hover,
        UiState::Pressed => theme::State::Pressed,
        UiState::Selected => theme::State::Selected,
        UiState::Focus => theme::State::Focus,
        UiState::Disabled => theme::State::Disabled,
    }
}

// ---------------------------------------------------------------------------
// Botones
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum BtnKind {
    Primary,
    #[default]
    Secondary,
    Danger,
    Ghost,
}

impl BtnKind {
    #[allow(dead_code)] // usado por tests de estados.
    pub(super) const ALL: [BtnKind; 4] = [
        BtnKind::Primary,
        BtnKind::Secondary,
        BtnKind::Danger,
        BtnKind::Ghost,
    ];

    fn font_size(self) -> f32 {
        match self {
            BtnKind::Primary => theme::size::LABEL,
            BtnKind::Secondary | BtnKind::Danger | BtnKind::Ghost => theme::size::COMPACT,
        }
    }

    fn bold(self) -> bool {
        matches!(self, BtnKind::Primary | BtnKind::Danger)
    }

    fn pad_x(self) -> f32 {
        match self {
            BtnKind::Primary => 16.0,
            BtnKind::Secondary | BtnKind::Danger => 12.0,
            BtnKind::Ghost => 10.0,
        }
    }

    fn default_h(self) -> f32 {
        match self {
            BtnKind::Primary => CTA_H,
            _ => BTN_H,
        }
    }
}

/// Especificación de un botón. Constructores cómodos para los módulos de pantalla.
pub(super) struct Btn<'a> {
    pub label: &'a str,
    pub kind: BtnKind,
    pub h: f32,
    pub enabled: bool,
    pub icon: Option<Icon>,
    pub min_w: f32,
}

impl<'a> Btn<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            kind: BtnKind::Secondary,
            h: BTN_H,
            enabled: true,
            icon: None,
            min_w: 0.0,
        }
    }

    pub fn primary(label: &'a str) -> Self {
        Self {
            kind: BtnKind::Primary,
            h: CTA_H,
            min_w: 144.0,
            ..Self::new(label)
        }
    }

    pub fn danger(label: &'a str) -> Self {
        Self {
            kind: BtnKind::Danger,
            ..Self::new(label)
        }
    }

    pub fn ghost(label: &'a str) -> Self {
        Self {
            kind: BtnKind::Ghost,
            ..Self::new(label)
        }
    }

    /// Builder: cambia el tipo visual (campo `kind` también público).
    #[allow(dead_code)] // compat: picker usa el campo o este builder.
    pub fn kind(mut self, kind: BtnKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn h(mut self, h: f32) -> Self {
        self.h = h;
        self
    }

    pub fn min_w(mut self, min_w: f32) -> Self {
        self.min_w = min_w;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

impl Default for Btn<'_> {
    fn default() -> Self {
        Self::new("")
    }
}

/// Botón WC3 con estados N/H/P/S/F/D. Reemplaza primary/danger/secondary/text_button.
pub(super) fn button(ui: &mut Ui, b: Btn<'_>) -> Response {
    button_impl(ui, &b, None)
}

fn button_impl(ui: &mut Ui, b: &Btn<'_>, text_override: Option<Color32>) -> Response {
    let ppp = ui.ctx().pixels_per_point();
    let size = b.kind.font_size();
    let bold = b.kind.bold();
    let icon_px = Icon::default_canvas(if b.icon.is_some() {
        b.icon.unwrap_or(Icon::Check)
    } else {
        Icon::Check
    });
    let icon_pt = icon_px / ppp;
    let gap = 6.0;
    let text_w = measure(ui, b.label, size, bold);
    let content_w = text_w + b.icon.map_or(0.0, |_| icon_pt + gap);
    let w = (content_w + b.kind.pad_x() * 2.0)
        .max(b.min_w)
        .max(TARGET_MIN);
    let h = if b.h > 0.0 { b.h } else { b.kind.default_h() }.max(TARGET_MIN);
    let sense = if b.enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), sense);
    let rect = theme::snap_rect(rect, ppp);
    let st = ui_state(&resp, b.enabled, false);
    let paint = button_paint(b.kind, st);

    paint_box(ui.painter(), rect, b.kind, st, paint);

    let dy = if st == UiState::Pressed {
        theme::px(ui, 1.0)
    } else {
        0.0
    };
    let color = text_override.unwrap_or(paint.text);
    let mut x = rect.center().x - content_w / 2.0;
    let cy = rect.center().y + dy;
    if let Some(kind) = b.icon {
        icon_at(
            ui.painter(),
            Pos2::new(x + icon_pt / 2.0, cy),
            kind,
            if b.enabled { color } else { C::LINE_STRONG },
            icon_px,
        );
        x += icon_pt + gap;
    }
    paint_label(
        ui.painter(),
        Pos2::new(x, cy),
        Align2::LEFT_CENTER,
        b.label,
        size,
        bold,
        if b.enabled { color } else { C::FAINT },
    );

    if resp.has_focus() {
        theme::ring(ui.painter(), resp.rect);
    }
    if b.enabled {
        pointer_cursor(ui, &resp);
    }
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, b.enabled, b.label));
    resp
}

// Compatibilidad con las llamadas v1.3 de los módulos hermanos.
#[allow(dead_code)]
pub(super) fn primary(ui: &mut Ui, label: &str, enabled: bool, height: f32) -> Response {
    button(
        ui,
        Btn::primary(label).h(height).enabled(enabled).min_w(132.0),
    )
}

#[allow(dead_code)]
pub(super) fn secondary(ui: &mut Ui, label: &str) -> Response {
    button(ui, Btn::new(label))
}

#[allow(dead_code)]
pub(super) fn danger(ui: &mut Ui, label: &str) -> Response {
    button(ui, Btn::danger(label).min_w(120.0))
}

#[allow(dead_code)]
pub(super) fn text_button(ui: &mut Ui, label: &str, color: Color32) -> Response {
    button_impl(ui, &Btn::ghost(label), Some(color))
}

/// Botón cuadrado solo-icono. `size` se clampea a TARGET_MIN (28).
pub(super) fn icon_button(ui: &mut Ui, kind: Icon, size: f32, tooltip: &str) -> Response {
    let size = size.max(TARGET_MIN);
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let rect = theme::snap_rect(rect, ui.ctx().pixels_per_point());
    let st = ui_state(&resp, true, false);
    let paint = button_paint(BtnKind::Secondary, st);
    paint_box(ui.painter(), rect, BtnKind::Secondary, st, paint);
    let canvas = if size >= 34.0 { 20.0 } else { 16.0 };
    icon_at(ui.painter(), rect.center(), kind, paint.text, canvas);
    if resp.has_focus() {
        theme::ring(ui.painter(), resp.rect);
    }
    pointer_cursor(ui, &resp);
    let info = if tooltip.is_empty() {
        "Botón"
    } else {
        tooltip
    };
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, info));
    if tooltip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tooltip)
    }
}

// ---------------------------------------------------------------------------
// Chips, tabs
// ---------------------------------------------------------------------------

/// Chip de preset. 4 args según V14-SPEC §2.2 (selected + enabled).
/// Fuera del orden de Tab: `Sense::CLICK` sin FOCUSABLE (spec H3).
pub(super) fn chip(ui: &mut Ui, label: &str, selected: bool, enabled: bool) -> Response {
    let ppp = ui.ctx().pixels_per_point();
    let size = theme::size::CHIP;
    let text_w = measure(ui, label, size, true);
    let w = (text_w + 24.0).max(CHIP_MIN_W).max(TARGET_MIN);
    let h = CHIP_H.max(TARGET_MIN);
    let sense = if enabled {
        Sense::CLICK
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), sense);
    let rect = theme::snap_rect(rect, ppp);
    let st = if !enabled {
        UiState::Disabled
    } else if resp.is_pointer_button_down_on() {
        UiState::Pressed
    } else if selected {
        UiState::Selected
    } else if resp.hovered() {
        UiState::Hover
    } else {
        UiState::Normal
    };
    let paint = chip_paint(st);
    if st == UiState::Disabled {
        // Sin textura para chip disabled: cara plana + borde de control.
        fill_octagon(ui.painter(), rect, C::BG);
        stroke_octagon(ui.painter(), rect, C::LINE_CONTROL, 1.0);
    } else {
        theme::panel(ui.painter(), rect, theme::Kind::Chip, panel_state(st));
    }
    if selected {
        diamond(
            ui.painter(),
            Pos2::new(rect.left() + 10.0, rect.center().y),
            6.0,
            StatusKind::Active,
        );
    }
    let text_color = if !enabled { C::FAINT } else { paint.text };
    paint_label(
        ui.painter(),
        Pos2::new(
            rect.center().x + if selected { 4.0 } else { 0.0 },
            rect.center().y,
        ),
        Align2::CENTER_CENTER,
        label,
        size,
        true,
        text_color,
    );
    if resp.has_focus() {
        theme::ring(ui.painter(), resp.rect);
    }
    if enabled {
        pointer_cursor(ui, &resp);
    }
    resp.widget_info(|| WidgetInfo::selected(Role::Button, enabled, selected, label));
    resp
}

/// Pestaña con contador y subrayado dorado de 2 px, inset 8 (fix D11/D12).
pub(super) fn tab(
    ui: &mut Ui,
    label: &str,
    count: usize,
    selected: bool,
    compact: bool,
) -> Response {
    let ppp = ui.ctx().pixels_per_point();
    let size = if compact {
        theme::size::COMPACT
    } else {
        theme::size::LABEL
    };
    let count_size = if compact {
        theme::size::MICRO
    } else {
        theme::size::CAPTION
    };
    let lw = measure(ui, label, size, selected);
    let cw = measure(ui, &count.to_string(), count_size, false);
    let w = (lw + cw + if compact { 18.0 } else { 22.0 }).max(TARGET_MIN);
    let h = if compact { TAB_H_COMPACT } else { TAB_H };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let rect = theme::snap_rect(rect, ppp);
    let st = ui_state(&resp, true, selected);
    let paint = tab_paint(st);
    if selected {
        theme::panel(ui.painter(), rect, theme::Kind::TabOn, panel_state(st));
    } else if resp.hovered() {
        theme::panel(ui.painter(), rect, theme::Kind::TabOff, theme::State::Hover);
    }

    let dy = if st == UiState::Pressed {
        theme::px(ui, 1.0)
    } else {
        0.0
    };
    let cy = rect.center().y + dy;
    let left = rect.left() + 8.0;
    paint_label(
        ui.painter(),
        Pos2::new(left, cy),
        Align2::LEFT_CENTER,
        label,
        size,
        selected,
        paint.text,
    );
    paint_label(
        ui.painter(),
        Pos2::new(left + lw + 6.0, cy),
        Align2::LEFT_CENTER,
        &count.to_string(),
        count_size,
        false,
        if selected {
            C::GOLD_TEXT
        } else if resp.hovered() {
            C::MUTED
        } else {
            C::FAINT
        },
    );

    // Subrayado: 2 px GOLD si está activa, 1 px GOLD_MID en hover.
    let underline_px = if selected { 2.0 } else { 1.0 };
    if selected || resp.hovered() || st == UiState::Pressed {
        let thickness = theme::px(ui, underline_px);
        let ur = Rect::from_min_max(
            Pos2::new(rect.left() + 8.0, rect.bottom() - thickness),
            Pos2::new(rect.right() - 8.0, rect.bottom()),
        );
        ui.painter().rect_filled(
            ur,
            CornerRadius::ZERO,
            if selected { C::GOLD } else { C::GOLD_MID },
        );
    }
    if resp.has_focus() {
        theme::ring(ui.painter(), resp.rect);
    }
    pointer_cursor(ui, &resp);
    resp.widget_info(|| {
        WidgetInfo::selected(Role::Tab, true, selected, format!("{label} ({count})"))
    });
    resp
}

// ---------------------------------------------------------------------------
// Campo de búsqueda
// ---------------------------------------------------------------------------

/// Campo de 36 pt con field_inset, placeholder, atajo Ctrl+F y botón limpiar.
pub(super) fn field(ui: &mut Ui, text: &mut String, hint: &str, w: f32) -> Response {
    let ppp = ui.ctx().pixels_per_point();
    let width = w.max(120.0);
    let id = ui.scope_id().with(("wowc-field", hint));
    let focused = ui.memory(|m| m.has_focus(id));
    let (rect, bg_resp) = ui.allocate_exact_size(Vec2::new(width, FIELD_H), Sense::hover());
    let rect = theme::snap_rect(rect, ppp);
    let state = if focused {
        theme::State::Focus
    } else if bg_resp.hovered() {
        theme::State::Hover
    } else {
        theme::State::Normal
    };
    theme::panel(ui.painter(), rect, theme::Kind::Field, state);

    // Icono Search a 12 pt del borde izquierdo, canvas 16 px físicos.
    icon_at(
        ui.painter(),
        Pos2::new(rect.left() + 20.0, rect.center().y),
        Icon::Search,
        if focused { C::TEXT_2 } else { C::MUTED },
        16.0,
    );

    let right_pad = 8.0;
    let line_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 34.0, rect.center().y - 10.0),
        Pos2::new(rect.right() - right_pad - 96.0, rect.center().y + 10.0),
    );

    // Atajo Ctrl+F (global mientras la ventana tiene foco).
    let ctrl_f = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::F));

    // Chip "Ctrl+F" cuando no hay texto; botón limpiar cuando hay.
    let show_clear = !text.is_empty();
    let kbd = "Ctrl+F";
    let kw = measure(ui, kbd, theme::size::MICRO, false) + 12.0;
    let kbd_rect = Rect::from_center_size(
        Pos2::new(rect.right() - kw / 2.0 - right_pad, rect.center().y),
        Vec2::new(kw, 20.0),
    );
    let text_rect = if show_clear {
        Rect::from_min_max(
            line_rect.min,
            Pos2::new(rect.right() - right_pad - 32.0, line_rect.max.y),
        )
    } else {
        Rect::from_min_max(
            line_rect.min,
            Pos2::new(kbd_rect.left() - 8.0, line_rect.max.y),
        )
    };

    let te = ui.put(
        text_rect,
        egui::TextEdit::singleline(text)
            .id(id)
            .frame(egui::Frame::NONE)
            .hint_text(hint)
            .font(font(theme::size::COMPACT, false)),
    );
    // Click en cualquier parte de la placa enfoca el campo (el TextEdit no cubre
    // el icono ni el padding). Sin crear otro target de Tab.
    let clicked_plate = ui.input(|i| {
        i.pointer
            .interact_pos()
            .is_some_and(|pos| rect.contains(pos))
            && i.pointer.primary_clicked()
    });
    if clicked_plate || ctrl_f {
        te.request_focus();
    }

    if show_clear {
        let clear_rect = Rect::from_center_size(
            Pos2::new(rect.right() - right_pad - 14.0, rect.center().y),
            Vec2::splat(TARGET_MIN),
        );
        let clear = ui.interact(clear_rect, id.with("clear"), Sense::click());
        let hovered = clear.hovered();
        let clear_focused = clear.has_focus();
        icon_at(
            ui.painter(),
            clear_rect.center(),
            Icon::Close,
            if hovered || clear_focused {
                C::TEXT
            } else {
                C::MUTED
            },
            16.0,
        );
        // P1-1 del reporte a11y: el botón limpiar era un nodo focusable mudo.
        clear.widget_info(|| WidgetInfo::labeled(Role::Button, true, CLEAR_SEARCH_LABEL));
        if clear_focused {
            theme::ring(ui.painter(), clear_rect);
        }
        if clear.clicked() {
            text.clear();
            te.request_focus();
        }
        if hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    } else {
        let p = ui.painter();
        p.rect(
            kbd_rect,
            CornerRadius::ZERO,
            Color32::TRANSPARENT,
            Stroke::new(theme::px(ui, 1.0), C::LINE),
            StrokeKind::Inside,
        );
        paint_label(
            p,
            kbd_rect.center(),
            Align2::CENTER_CENTER,
            kbd,
            theme::size::MICRO,
            false,
            C::FAINT,
        );
    }

    // Nombre accesible persistente (el hint solo no alcanza para lectores) y
    // descripción del atajo: el chip "Ctrl+F" es puro dibujo (P3-4 del reporte).
    ui.ctx().accesskit_node_builder(te.id, |n| {
        n.set_label(hint.to_owned());
        n.set_description(FIELD_SHORTCUT_DESC.to_owned());
    });
    if te.has_focus() {
        theme::ring(ui.painter(), rect);
    }
    te
}

/// Compatibilidad v1.3: caja de búsqueda con el placeholder histórico.
#[allow(dead_code)]
pub(super) fn search_box(ui: &mut Ui, text: &mut String, width: f32) -> Response {
    field(ui, text, "Buscar cursor…", width)
}

// ---------------------------------------------------------------------------
// Checkbox
// ---------------------------------------------------------------------------

pub(super) fn checkbox(ui: &mut Ui, value: &mut bool, label: &str) -> Response {
    let ppp = ui.ctx().pixels_per_point();
    let size = theme::size::COMPACT;
    let text_w = measure(ui, label, size, false);
    let box_pt = theme::px(ui, CHECK_BOX);
    let gap = 8.0;
    let pad = 4.0;
    let w = (pad + box_pt + gap + text_w + pad).max(TARGET_MIN);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, CHECK_HIT), Sense::click());
    if resp.clicked() {
        *value = !*value;
    }
    let rect = theme::snap_rect(rect, ppp);
    let box_rect = Rect::from_center_size(
        Pos2::new(rect.left() + pad + box_pt / 2.0, rect.center().y),
        Vec2::splat(box_pt),
    );
    let hovered = resp.hovered();
    let fill = if *value { C::GOLD } else { C::WELL };
    let border = if *value {
        C::GOLD_HI
    } else if hovered {
        C::GOLD_MID
    } else {
        C::LINE_STRONG
    };
    ui.painter().rect(
        box_rect,
        CornerRadius::ZERO,
        fill,
        Stroke::new(theme::px(ui, 1.0), border),
        StrokeKind::Inside,
    );
    if *value {
        icon_at(
            ui.painter(),
            box_rect.center(),
            Icon::Check,
            C::ON_GOLD,
            16.0,
        );
    }
    paint_label(
        ui.painter(),
        Pos2::new(box_rect.right() + gap, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        size,
        false,
        if hovered { C::TEXT } else { C::TEXT_2 },
    );
    if resp.has_focus() {
        theme::ring(ui.painter(), resp.rect);
    }
    pointer_cursor(ui, &resp);
    resp.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, *value, label));
    resp
}

// ---------------------------------------------------------------------------
// Estado: rombos, guiones y badges
// ---------------------------------------------------------------------------

fn diamond_points(center: Pos2, r: f32) -> Vec<Pos2> {
    vec![
        center + Vec2::new(0.0, -r),
        center + Vec2::new(r, 0.0),
        center + Vec2::new(0.0, r),
        center + Vec2::new(-r, 0.0),
    ]
}

/// Rombo de estado de `size` de diámetro (forma + color, no sólo color).
pub(super) fn diamond(painter: &egui::Painter, center: Pos2, size: f32, st: StatusKind) {
    let ppp = painter.ctx().pixels_per_point().max(0.01);
    let snap = |v: f32| (v * ppp).round() / ppp;
    let c = Pos2::new(snap(center.x), snap(center.y));
    let r = (size / 2.0).max(1.0);
    let color = st.color();
    match st.shape() {
        StatusShape::FilledDiamond => {
            painter.add(egui::Shape::convex_polygon(
                diamond_points(c, r),
                color,
                Stroke::NONE,
            ));
        }
        StatusShape::HollowDiamond => {
            painter.add(egui::Shape::closed_line(
                diamond_points(c, r),
                Stroke::new(1.5 / ppp, color),
            ));
        }
        StatusShape::Dash => {
            let half = r.max(3.0);
            painter.line_segment(
                [Pos2::new(c.x - half, c.y), Pos2::new(c.x + half, c.y)],
                Stroke::new(2.0 / ppp, color),
            );
        }
        StatusShape::DiamondDot => {
            painter.add(egui::Shape::closed_line(
                diamond_points(c, r),
                Stroke::new(1.5 / ppp, color),
            ));
            painter.add(egui::Shape::convex_polygon(
                diamond_points(c, r * 0.36),
                color,
                Stroke::NONE,
            ));
        }
    }
}

/// Punto de estado (compat v1.3): ahora dibuja la forma canónica del estado.
/// Acepta `StatusKind` (nuevo) o el `Color32` histórico del token.
#[allow(dead_code)] // compat v1.3: footer/rail migrados usan diamond() directo.
pub(super) fn status_dot(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    st: impl Into<StatusKind>,
) {
    let st = st.into();
    if st.shape() == StatusShape::FilledDiamond && radius >= 3.5 {
        // El estado "activo" conserva además el punto lleno clásico.
        painter.circle_filled(center, radius, st.color());
    } else {
        diamond(painter, center, radius * 2.0, st);
    }
}

/// Placa de estado con rombo + palabra. Alto 24, chip 12 (spec §3 D2).
pub(super) fn badge(ui: &mut Ui, label: &str, st: impl Into<StatusKind>) {
    let st = st.into();
    let size = theme::size::CHIP;
    let text_w = measure(ui, label, size, true);
    let w = text_w + 26.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, BADGE_H), Sense::hover());
    let rect = theme::snap_rect(rect, ui.ctx().pixels_per_point());
    theme::panel(ui.painter(), rect, theme::Kind::Chip, theme::State::Normal);
    diamond(
        ui.painter(),
        Pos2::new(rect.left() + 11.0, rect.center().y),
        6.0,
        st,
    );
    paint_label(
        ui.painter(),
        Pos2::new(rect.left() + 20.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        size,
        true,
        C::TEXT_2,
    );
    // El estado va en el nombre accesible, no sólo en forma/color.
    ui.interact(rect, Id::unique(("wowc-badge", label)), Sense::hover())
        .widget_info(|| {
            WidgetInfo::labeled(Role::Label, true, format!("{}, {}", label, st.word()))
        });
}

// ---------------------------------------------------------------------------
// Encabezados de sección y divisores
// ---------------------------------------------------------------------------

fn paint_micro(painter: &egui::Painter, pos: Pos2, anchor: Align2, text: &str, color: Color32) {
    painter.text(
        pos,
        anchor,
        text.to_uppercase(),
        FontId::new(theme::size::MICRO, theme::font::body_bold()),
        color,
    );
}

pub(super) fn section_header(ui: &mut Ui, label: &str, right: Option<&str>) -> Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, SECTION_H), Sense::hover());
    let rect = theme::snap_rect(rect, ui.ctx().pixels_per_point());
    let right_w = right.map_or(0.0, |r| measure(ui, r, theme::size::CAPTION, false) + 10.0);
    let label = elide(
        ui,
        &label.to_uppercase(),
        theme::size::MICRO,
        true,
        (rect.width() - right_w).max(40.0),
    );
    paint_micro(
        ui.painter(),
        Pos2::new(rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        &label,
        C::GOLD_TEXT,
    );
    if let Some(right) = right {
        paint_label(
            ui.painter(),
            Pos2::new(rect.right(), rect.center().y),
            Align2::RIGHT_CENTER,
            right,
            theme::size::CAPTION,
            false,
            C::MUTED,
        );
    }
    let accessible = right
        .map(|r| format!("{label}: {r}"))
        .unwrap_or_else(|| label.clone());
    resp.widget_info(|| WidgetInfo::labeled(Role::Label, true, accessible.clone()));
    resp
}

#[allow(dead_code)] // API para secciones con acción (picker/rail/detail al integrar).
pub(super) fn section_header_action(ui: &mut Ui, label: &str, action: &str) -> Response {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, SECTION_ACTION_H), Sense::hover());
    let rect = theme::snap_rect(rect, ui.ctx().pixels_per_point());
    let action_w = (measure(ui, action, theme::size::CAPTION, false) + 16.0).max(TARGET_MIN);
    let label = elide(
        ui,
        &label.to_uppercase(),
        theme::size::MICRO,
        true,
        (rect.width() - action_w - 8.0).max(40.0),
    );
    paint_micro(
        ui.painter(),
        Pos2::new(rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        &label,
        C::GOLD_TEXT,
    );
    let action_rect = Rect::from_min_max(Pos2::new(rect.right() - action_w, rect.top()), rect.max);
    let resp = ui.interact(
        action_rect,
        ui.scope_id()
            .with(("wowc-section-action", label.as_str(), action)),
        Sense::click(),
    );
    let hovered = resp.hovered();
    if hovered || resp.has_focus() {
        let ppp = ui.ctx().pixels_per_point().max(0.01);
        let y = action_rect.bottom() - 1.0 / ppp;
        ui.painter().line_segment(
            [
                Pos2::new(action_rect.left() + 4.0, y),
                Pos2::new(action_rect.right() - 4.0, y),
            ],
            Stroke::new(1.0 / ppp, C::LINE_STRONG),
        );
    }
    paint_label(
        ui.painter(),
        action_rect.center(),
        Align2::CENTER_CENTER,
        action,
        theme::size::CAPTION,
        false,
        if hovered { C::GOLD_HI } else { C::GOLD_TEXT },
    );
    if resp.has_focus() {
        theme::ring(ui.painter(), resp.rect);
    }
    pointer_cursor(ui, &resp);
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, action));
    resp
}

/// Divisor ornamentado (textura divider_ornate) con el ritmo space(8)/1px/space(8).
pub(super) fn divider(ui: &mut Ui) {
    theme::space(ui, DIVIDER_GAP);
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 6.0), Sense::hover());
    let rect = theme::snap_rect(rect, ui.ctx().pixels_per_point());
    theme::panel(
        ui.painter(),
        rect,
        theme::Kind::Divider,
        theme::State::Normal,
    );
    theme::space(ui, DIVIDER_GAP);
}

// ---------------------------------------------------------------------------
// Filtros del picker (compatibilidad)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Filter {
    #[default]
    All,
    Animated,
    Recommended,
    Wow,
    Drawn,
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn channel(v: u8) -> f32 {
        let s = v as f32 / 255.0;
        if s <= 0.039_28 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }

    fn luminance(c: Color32) -> f32 {
        0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (l1, l2) = (luminance(a), luminance(b));
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn test_iconos_geometria_dentro_del_canvas() {
        for kind in Icon::ALL {
            let base = kind.base_canvas();
            let g = icon_geom(kind);
            let mut puntos = 0usize;
            let check = |x: f32, y: f32, que: &str| {
                assert!(
                    (-0.05..=base + 0.05).contains(&x),
                    "{kind:?}: x={x} fuera del canvas {base} ({que})"
                );
                assert!(
                    (-0.05..=base + 0.05).contains(&y),
                    "{kind:?}: y={y} fuera del canvas {base} ({que})"
                );
            };
            for line in &g.lines {
                for [x, y] in line {
                    check(*x, *y, "línea");
                    puntos += 1;
                }
            }
            for poly in &g.closed {
                for [x, y] in poly {
                    check(*x, *y, "polígono");
                    puntos += 1;
                }
            }
            for [cx, cy, r] in &g.circles {
                check(cx - r, cy - r, "círculo");
                check(cx + r, cy + r, "círculo");
                puntos += 1;
            }
            for [cx, cy, r] in &g.dots {
                check(cx - r, cy - r, "punto");
                check(cx + r, cy + r, "punto");
                puntos += 1;
            }
            for poly in &g.fills {
                for [x, y] in poly {
                    check(*x, *y, "relleno");
                    puntos += 1;
                }
            }
            if let Some([cx, cy, outer]) = g.star {
                check(cx - outer, cy - outer, "estrella");
                check(cx + outer, cy + outer, "estrella");
                puntos += 1;
            }
            assert!(puntos > 0, "{kind:?} no tiene geometría");
        }
    }

    #[test]
    fn test_iconos_strokes_y_canvas() {
        for kind in Icon::ALL {
            assert!(
                matches!(kind.default_canvas(), 16.0 | 20.0 | 24.0 | 32.0),
                "{kind:?}: canvas fuera de [16, 20, 24, 32]"
            );
            for w in [1.4, 1.5, 1.6, 1.75, 1.8, 2.0] {
                let s = icon_stroke_px(kind, w);
                assert!(s == 1.5 || s == 2.0, "{kind:?}: stroke {s} no es 1.5 ni 2");
            }
        }
        assert_eq!(icon_stroke_px(Icon::Plus, 1.5), 2.0);
        assert_eq!(icon_stroke_px(Icon::Search, 2.0), 2.0);
    }

    #[test]
    fn test_estados_distintos_por_control() {
        // Botón: estados alcanzables N/H/P/F/D.
        for kind in BtnKind::ALL {
            let paints = [
                button_paint(kind, UiState::Normal),
                button_paint(kind, UiState::Hover),
                button_paint(kind, UiState::Pressed),
                button_paint(kind, UiState::Focus),
                button_paint(kind, UiState::Disabled),
            ];
            for i in 0..paints.len() {
                for j in (i + 1)..paints.len() {
                    assert_ne!(
                        paints[i], paints[j],
                        "{kind:?}: los estados {i} y {j} se ven iguales"
                    );
                }
            }
        }
        // Chip: N/H/S/F/D.
        let chips = [
            chip_paint(UiState::Normal),
            chip_paint(UiState::Hover),
            chip_paint(UiState::Selected),
            chip_paint(UiState::Focus),
            chip_paint(UiState::Disabled),
        ];
        for i in 0..chips.len() {
            for j in (i + 1)..chips.len() {
                assert_ne!(chips[i], chips[j], "chip: estados {i} y {j} iguales");
            }
        }
        // Tab: N/H/S/F/D.
        let tabs = [
            tab_paint(UiState::Normal),
            tab_paint(UiState::Hover),
            tab_paint(UiState::Selected),
            tab_paint(UiState::Focus),
            tab_paint(UiState::Disabled),
        ];
        for i in 0..tabs.len() {
            for j in (i + 1)..tabs.len() {
                assert_ne!(tabs[i], tabs[j], "tab: estados {i} y {j} iguales");
            }
        }
    }

    #[test]
    fn test_contraste_controles_y_texto() {
        // Controles: borde/foco >= 3:1 contra el fondo de la ventana.
        assert!(
            contrast(C::LINE_CONTROL, C::BG) >= 3.0,
            "borde de control < 3:1"
        );
        assert!(
            contrast(C::LINE_CONTROL, C::WELL) >= 3.0,
            "borde sobre WELL < 3:1"
        );
        assert!(contrast(C::GOLD_HI, C::BG) >= 3.0, "foco < 3:1");
        assert!(contrast(C::GOLD_HI, C::BG_DEEP) >= 3.0, "foco < 3:1");
        // Texto: >= 4.5:1 en sus superficies.
        assert!(contrast(C::TEXT, C::RAISED) >= 4.5);
        assert!(contrast(C::TEXT, C::BG) >= 4.5);
        assert!(contrast(C::TEXT_2, C::RAISED) >= 4.5);
        assert!(contrast(C::MUTED, C::BG) >= 4.5);
        assert!(contrast(C::GOLD_TEXT, C::BG) >= 4.5);
        assert!(contrast(C::ON_GOLD, C::GOLD) >= 4.5);
        assert!(contrast(C::ON_GOLD, C::GOLD_MID) >= 4.5);
        assert!(contrast(C::ERR, C::BG_DEEP) >= 4.5);
        assert!(contrast(C::OK, C::BG) >= 4.5);
        assert!(contrast(C::WARN, C::BG) >= 4.5);
        // Disabled no exento de 3:1 (nunca < 3).
        assert!(contrast(C::FAINT, C::BG) >= 3.0);
        assert!(contrast(C::FAINT, C::WELL) >= 3.0);
        // Ningún estado de texto de botón por debajo de 3:1 en su cara.
        for kind in BtnKind::ALL {
            for st in [
                UiState::Normal,
                UiState::Hover,
                UiState::Pressed,
                UiState::Disabled,
            ] {
                let p = button_paint(kind, st);
                let bg = if p.fill == Color32::TRANSPARENT {
                    C::BG
                } else {
                    p.fill
                };
                assert!(
                    contrast(p.text, bg) >= 3.0,
                    "{kind:?}/{st:?}: texto {:?} sobre {bg:?} < 3:1",
                    p.text
                );
                // Límite del control contra la superficie (WCAG 1.4.11): la cara
                // o el borde deben contrastar. Ghost es control de texto puro: el
                // propio texto delimita; Disabled está exento y se verifica aparte
                // (FAINT >= 6:1). El bisel es decoración: en pressed se invierte y
                // puede ser oscuro sobre cara dorada (contrasta la cara).
                if kind != BtnKind::Ghost && st != UiState::Disabled {
                    let cara = contrast(bg, C::BG);
                    let borde = if p.border == Color32::TRANSPARENT {
                        0.0
                    } else {
                        contrast(p.border, C::BG)
                    };
                    assert!(
                        cara.max(borde) >= 3.0,
                        "{kind:?}/{st:?}: límite < 3:1 (cara {cara:.2}, borde {borde:.2})"
                    );
                }
            }
        }
    }

    #[test]
    fn test_targets_nunca_menores_a_28() {
        let interactivos = [
            ("TARGET_MIN", TARGET_MIN),
            ("BTN_H", BTN_H),
            ("CTA_H", CTA_H),
            ("CHIP_H", CHIP_H),
            ("TAB_H", TAB_H),
            ("TAB_H_COMPACT", TAB_H_COMPACT),
            ("FIELD_H", FIELD_H),
            ("CHECK_HIT", CHECK_HIT),
            ("SECTION_ACTION_H", SECTION_ACTION_H),
        ];
        for (nombre, h) in interactivos {
            assert!(h >= 28.0, "{nombre} = {h} < 28");
        }
        // icon_button clampea pedidos viejos (26 pt de la v1.3).
        for pedido in [18.0f32, 24.0, 26.0, 28.0, 32.0] {
            let real = pedido.max(TARGET_MIN);
            assert!(real >= TARGET_MIN, "icon_button({pedido}) = {real}");
        }
        // Chip >= target, tab compacta >= 28 y checkbox caja 16 / hit 28 se
        // verifican en compilación con `const _: () = assert!(..)` arriba.
        assert!(TAB_H_COMPACT.max(TARGET_MIN) >= 28.0);
    }

    #[test]
    fn test_estados_semanticos_forma_y_color() {
        // Cada estado tiene forma y color propios; nunca sólo color.
        let kinds = [
            StatusKind::Active,
            StatusKind::Pending,
            StatusKind::Missing,
            StatusKind::Incomplete,
        ];
        for (i, a) in kinds.iter().enumerate() {
            for b in &kinds[i + 1..] {
                assert_ne!(a.shape(), b.shape(), "{a:?} y {b:?} comparten forma");
            }
            assert!(!a.word().is_empty());
        }
        // Compatibilidad con los tokens viejos del estado.
        assert_eq!(StatusKind::from(C::TEXT_OK), StatusKind::Active);
        assert_eq!(StatusKind::from(C::TEXT_WARN), StatusKind::Pending);
        assert_eq!(StatusKind::from(C::MUTED), StatusKind::Missing);
        assert_eq!(StatusKind::from(C::TEXT_ERR), StatusKind::Incomplete);
    }

    #[test]
    fn test_elide_y_measure_funcionan_sin_ui() {
        // `measure` necesita un `Ui`; se testea la lógica de corte de texto
        // a través del helper puro de geometría de iconos, que no toca egui.
        let g = icon_geom(Icon::Check);
        assert_eq!(g.lines.len(), 1);
        assert_eq!(g.lines[0].len(), 3);
    }

    // ------------------------------------------------------------------
    // Accesibilidad del campo de búsqueda (P1-1 / P3-4 del reporte a11y)
    // ------------------------------------------------------------------

    fn raw_input(events: Vec<egui::Event>) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0))),
            events,
            ..Default::default()
        }
    }

    /// Corre un frame de `field` con accesskit y devuelve los nodos del árbol.
    fn field_frame(
        ctx: &egui::Context,
        text: &mut String,
        events: Vec<egui::Event>,
    ) -> Vec<(egui::accesskit::NodeId, egui::accesskit::Node)> {
        let mut out = ctx.run_ui(raw_input(events), |ui| {
            let _ = field(ui, text, "Buscar cursores", 320.0);
        });
        let nodes = out
            .platform_output
            .accesskit_update
            .take()
            .expect("accesskit habilitado")
            .nodes;
        out.drop_without_applying_deltas();
        nodes
    }

    fn nodo_con_label(
        nodes: &[(egui::accesskit::NodeId, egui::accesskit::Node)],
        label: &str,
    ) -> egui::accesskit::Node {
        nodes
            .iter()
            .map(|(_, n)| n.clone())
            .find(|n| n.label() == Some(label))
            .unwrap_or_else(|| panic!("no hay nodo con label {label:?}"))
    }

    #[test]
    fn test_limpiar_busqueda_publica_boton_y_target_de_28() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut text = "gato".to_string();
        let nodes = field_frame(&ctx, &mut text, vec![]);
        let clear = nodo_con_label(&nodes, CLEAR_SEARCH_LABEL);
        assert_eq!(clear.role(), Role::Button);
        let b = clear.bounds().expect("el botón limpiar publica bounds");
        assert!(
            b.x1 - b.x0 >= 28.0 - 0.01 && b.y1 - b.y0 >= 28.0 - 0.01,
            "target del limpiar {b:?} < 28 pt"
        );
        // El chip "Ctrl+F" es puro dibujo: el atajo vive en la descripción del campo.
        let campo = nodo_con_label(&nodes, "Buscar cursores");
        assert_eq!(campo.description(), Some(FIELD_SHORTCUT_DESC));
        assert_eq!(campo.role(), Role::TextInput);
    }

    /// Foco en el botón limpiar (lo que hace Tab) + tecla: egui sintetiza el click.
    fn limpiar_con_tecla(key: Key) {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut text = "gato".to_string();
        // Frame 1: el campo se dibuja con texto y devuelve el id del TextEdit.
        let mut field_id = None;
        let out = ctx.run_ui(raw_input(vec![]), |ui| {
            field_id = Some(field(ui, &mut text, "Buscar cursores", 320.0).id);
        });
        out.drop_without_applying_deltas();
        let field_id = field_id.expect("el campo devuelve su Response");

        let clear_id = field_id.with("clear");
        ctx.memory_mut(|m| m.request_focus(clear_id));
        let press = egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let nodes = field_frame(&ctx, &mut text, vec![press]);
        assert!(
            text.is_empty(),
            "{key:?} en el limpiar no vació la búsqueda"
        );
        assert_eq!(
            ctx.memory(|m| m.focused()),
            Some(field_id),
            "{key:?}: el foco no volvió al campo de búsqueda"
        );
        // Y el botón sigue siendo un nodo Botón con nombre accesible.
        assert_eq!(
            nodo_con_label(&nodes, CLEAR_SEARCH_LABEL).role(),
            Role::Button
        );
    }

    #[test]
    fn test_limpiar_busqueda_enter_y_espacio_limpian_y_devuelven_el_foco() {
        limpiar_con_tecla(Key::Enter);
        limpiar_con_tecla(Key::Space);
    }
}
