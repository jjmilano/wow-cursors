//! Sistema de diseño de WoW Cursors v1.4.0 — dirección "Hierro y oro" (V14-SPEC).
//!
//! Regla: ningún otro archivo debería tener un hex suelto ni un FontId a mano;
//! se pide por rol (\`theme::color::GOLD\`, \`theme::text::title(...)\`, \`theme::panel(...)\`).
//!
//! Contrato congelado en \`preview/ui/design/V14-SPEC.md\` §1 y §2.2:
//! - 31 tokens de color (§1.1) con alias de compatibilidad para nombres viejos.
//! - 11 tokens tipográficos (§1.3) con LH explícito.
//! - API de pintado procedural/texturada (\`panel\`, \`nine_slice\`, \`chamfer\`, \`bevel\`,
//!   \`ring\`, \`shadow\`, \`hairline\`, \`star\`, \`snap\`, \`px\`, \`space\`).
//!
//! Los helpers de pintado varios (diamond, star4) se mantienen con su firma original.

use crate::ui::textures::{self, Tex};
use eframe::egui;
use egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Painter,
    Pos2, Rect, RichText, Shadow, Stroke, StrokeKind, TextStyle, Ui, Visuals,
};
use std::sync::Arc;

// ---------------------------------------------------------------------------
// Color — 31 tokens de V14-SPEC §1.1
// ---------------------------------------------------------------------------

pub mod color {
    use super::*;

    // Superficies, de la más hundida a la más elevada.
    /// Fondo de ventana / backdrop base.
    pub const BG_DEEP: Color32 = Color32::from_rgb(0x0A, 0x09, 0x08);
    /// Fondo de paneles (rail, detalle, central).
    pub const BG: Color32 = Color32::from_rgb(0x12, 0x10, 0x0E);
    /// Pozos: preview, field, arte de tarjeta, scrub.
    pub const WELL: Color32 = Color32::from_rgb(0x17, 0x14, 0x10);
    /// Bandas header/footer, cara de panel_lo.
    pub const SURFACE: Color32 = Color32::from_rgb(0x1A, 0x17, 0x12);
    /// Cara de tarjeta, modal, control en reposo.
    pub const RAISED: Color32 = Color32::from_rgb(0x22, 0x1E, 0x18);
    /// Cara en hover.
    pub const HOVER: Color32 = Color32::from_rgb(0x2A, 0x25, 0x1E);
    /// Fila/tarjeta seleccionada (relleno, sin borde).
    pub const SELECTED_FILL: Color32 = Color32::from_rgb(0x30, 0x27, 0x19);
    /// Relleno placeholder del arte del cursor (§1.1; en v1.4 el arte usa WELL).
    #[allow(dead_code)] // Token congelado §1.1 sin consumidores: se conserva por contrato.
    pub const ART: Color32 = Color32::from_rgb(0x2A, 0x29, 0x26);

    // Bordes.
    /// Hairline decorativo — nunca borde de control.
    pub const LINE: Color32 = Color32::from_rgb(0x3A, 0x3A, 0x36);
    /// Borde de todo control (3.1:1 sobre WELL).
    pub const LINE_CONTROL: Color32 = Color32::from_rgb(0x6A, 0x65, 0x5C);
    /// Borde enfatizado / hover de borde.
    pub const LINE_STRONG: Color32 = Color32::from_rgb(0x7C, 0x77, 0x70);

    // Texto.
    /// Texto primario.
    pub const TEXT: Color32 = Color32::from_rgb(0xEF, 0xEA, 0xE0);
    /// Texto secundario.
    pub const TEXT_2: Color32 = Color32::from_rgb(0xCD, 0xC5, 0xB6);
    /// Texto terciario (no sobre STONE = LINE).
    pub const MUTED: Color32 = Color32::from_rgb(0xA7, 0x9E, 0x8E);
    /// Disabled/placeholder (solo sobre BG/WELL).
    pub const FAINT: Color32 = Color32::from_rgb(0x9A, 0x90, 0x80);

    // Acento.
    /// Acento, borde de selección, cifras.
    pub const GOLD: Color32 = Color32::from_rgb(0xE8, 0xC2, 0x4E);
    /// Focus ring, filo, glow.
    pub const GOLD_HI: Color32 = Color32::from_rgb(0xFF, 0xE3, 0x6A);
    /// Marco superior/izq, brillo interior.
    pub const GOLD_MID: Color32 = Color32::from_rgb(0xC2, 0xA0, 0x3C);
    /// Marco inferior/der — NUNCA texto ni icono.
    pub const GOLD_LO: Color32 = Color32::from_rgb(0x8A, 0x6A, 0x22);
    /// Contacto del marco — NUNCA texto ni icono.
    pub const GOLD_DEEP: Color32 = Color32::from_rgb(0x5C, 0x44, 0x15);
    /// Texto con acento sobre oscuro.
    pub const GOLD_TEXT: Color32 = Color32::from_rgb(0xD9, 0xB4, 0x5F);
    /// Relleno chip/badge activo.
    pub const GOLD_SOFT: Color32 = Color32::from_rgb(0x3A, 0x30, 0x1C);
    /// Texto sobre CTA dorado (10.8:1).
    pub const ON_GOLD: Color32 = Color32::from_rgb(0x1A, 0x12, 0x06);

    // Semántica.
    pub const OK: Color32 = Color32::from_rgb(0x93, 0xC4, 0x6F);
    pub const WARN: Color32 = Color32::from_rgb(0xE8, 0xB4, 0x4C);
    pub const ERR: Color32 = Color32::from_rgb(0xE0, 0x70, 0x5F);
    pub const INFO: Color32 = Color32::from_rgb(0x7F, 0xA8, 0xC8);
    /// Punto del hotspot en el preview.
    pub const HOTSPOT: Color32 = Color32::from_rgb(0xE2, 0x59, 0x4E);

    // Relieve y contacto.
    /// Bisel claro (= LINE_CONTROL).
    pub const BEV_LIGHT: Color32 = Color32::from_rgb(0x6A, 0x65, 0x5C);
    /// Bisel oscuro.
    pub const BEV_DARK: Color32 = Color32::from_rgb(0x10, 0x0D, 0x0A);
    /// Línea de contacto / sombra dura (§1.1; v1.4 usa LINE).
    #[allow(dead_code)] // Token congelado §1.1 sin consumidores: se conserva por contrato.
    pub const HAIR: Color32 = Color32::from_rgb(0x07, 0x06, 0x05);

    // Alias de compatibilidad (mismos valores, nombres viejos).
    //
    // §1.1 congela los tres alias GOLD_* aunque v1.4 no los consuma; sus valores
    // están verificados en test_tokens_alias.
    #[allow(dead_code)]
    pub const GOLD_HOVER: Color32 = GOLD_HI;
    #[allow(dead_code)]
    pub const GOLD_PRESSED: Color32 = GOLD_MID;
    #[allow(dead_code)]
    pub const GOLD_DIM: Color32 = GOLD_LO;
    pub const TEXT_OK: Color32 = OK;
    pub const TEXT_WARN: Color32 = WARN;
    pub const TEXT_ERR: Color32 = ERR;

    /// Sombra suave para popups (las tarjetas/modales usan \`theme::shadow\`).
    pub fn soft_shadow() -> Shadow {
        Shadow {
            offset: [0, 4],
            blur: 8,
            spread: 0,
            color: Color32::from_black_alpha(60),
        }
    }

    /// Visuals dark de la app; radio 0 en toda caja (V14-SPEC §1.2).
    pub fn visuals() -> Visuals {
        let mut v = Visuals::dark();
        v.dark_mode = true;
        v.override_text_color = None;
        v.weak_text_color = Some(MUTED);

        v.panel_fill = BG;
        v.window_fill = SURFACE;
        v.faint_bg_color = SURFACE;
        v.extreme_bg_color = BG_DEEP;
        v.text_edit_bg_color = Some(WELL);
        v.hyperlink_color = GOLD;
        v.warn_fg_color = WARN;
        v.error_fg_color = ERR;
        v.window_stroke = Stroke::new(1.0, LINE_CONTROL);
        v.window_corner_radius = CornerRadius::ZERO;
        v.window_shadow = soft_shadow();
        v.popup_shadow = soft_shadow();
        v.menu_corner_radius = CornerRadius::ZERO;
        v.striped = false;
        // Sin cursor global: cada botón propio pide la manito y los TextEdit,
        // scrollbars y campos de texto conservan su cursor nativo.
        v.interact_cursor = None;

        v.selection = egui::style::Selection {
            bg_fill: GOLD_SOFT,
            stroke: Stroke::new(1.0, GOLD),
        };

        v.widgets.noninteractive.bg_fill = Color32::TRANSPARENT;
        v.widgets.noninteractive.weak_bg_fill = Color32::TRANSPARENT;
        v.widgets.noninteractive.bg_stroke = Stroke::new(0.0, Color32::TRANSPARENT);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.noninteractive.corner_radius = CornerRadius::ZERO;

        v.widgets.inactive.bg_fill = RAISED;
        v.widgets.inactive.weak_bg_fill = SURFACE;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, LINE_CONTROL);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.inactive.corner_radius = CornerRadius::ZERO;

        v.widgets.hovered.bg_fill = HOVER;
        v.widgets.hovered.weak_bg_fill = HOVER;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, GOLD_MID);
        v.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.hovered.corner_radius = CornerRadius::ZERO;

        v.widgets.active.bg_fill = SELECTED_FILL;
        v.widgets.active.weak_bg_fill = SELECTED_FILL;
        v.widgets.active.bg_stroke = Stroke::new(1.0, GOLD);
        v.widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.active.corner_radius = CornerRadius::ZERO;

        v.widgets.open = v.widgets.hovered;
        v
    }
}

// ---------------------------------------------------------------------------
// Tipografía
// ---------------------------------------------------------------------------

pub mod font {
    use super::*;

    pub const DISPLAY: &str = "Display";
    pub const BODY_BOLD: &str = "BodyBold";

    /// Cinzel semibold: **solo** DISPLAY (wordmark, welcome, título de modal).
    pub fn display() -> FontFamily {
        FontFamily::Name(Arc::from(DISPLAY))
    }

    /// Lato Bold para títulos, labels y micro.
    pub fn body_bold() -> FontFamily {
        FontFamily::Name(Arc::from(BODY_BOLD))
    }

    /// Definiciones con las 4 caras OFL embebidas. Lato va primero en
    /// Proportional (todo el texto de UI) y las builtin de egui quedan de
    /// fallback para glifos que Lato no cubra (flechas, símbolos, emoji).
    ///
    /// MONO usa la familia Monospace builtin: el repo no embebe Hack (TODO v1.5
    /// si se quiere el dato técnico con la métrica exacta del reporte).
    pub fn definitions() -> FontDefinitions {
        let mut fonts = FontDefinitions::default();

        for (key, bytes) in [
            (
                "cinzel-regular",
                &include_bytes!("../assets/fonts/cinzel-regular.ttf")[..],
            ),
            (
                "cinzel-semibold",
                &include_bytes!("../assets/fonts/cinzel-semibold.ttf")[..],
            ),
            (
                "lato-regular",
                &include_bytes!("../assets/fonts/lato-regular.ttf")[..],
            ),
            (
                "lato-bold",
                &include_bytes!("../assets/fonts/lato-bold.ttf")[..],
            ),
        ] {
            fonts
                .font_data
                .insert(key.to_owned(), Arc::new(FontData::from_static(bytes)));
        }

        fonts
            .families
            .entry(display())
            .or_default()
            .extend(["cinzel-semibold".to_owned(), "cinzel-regular".to_owned()]);

        fonts
            .families
            .entry(body_bold())
            .or_default()
            .extend(["lato-bold".to_owned(), "lato-regular".to_owned()]);

        if let Some(stack) = fonts.families.get_mut(&FontFamily::Proportional) {
            stack.insert(0, "lato-regular".to_owned());
        }

        // Las familias con nombre propio solo contienen las caras OFL: si un
        // glifo no existe (p. ej. "…" en Cinzel) el texto no se dibujaría.
        // Se les agrega al final el stack builtin de egui como fallback.
        let proportional_fallback = fonts
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or_default();
        let monospace_fallback = fonts
            .families
            .get(&FontFamily::Monospace)
            .cloned()
            .unwrap_or_default();
        for family in [display(), body_bold()] {
            if let Some(stack) = fonts.families.get_mut(&family) {
                stack.extend(proportional_fallback.iter().cloned());
                stack.extend(monospace_fallback.iter().cloned());
            }
        }
        fonts
    }
}

// ---------------------------------------------------------------------------
// Escala tipográfica — 11 tokens de V14-SPEC §1.3
// ---------------------------------------------------------------------------

pub mod size {
    pub const DISPLAY: f32 = 24.0; // 30 px @125 %
    pub const TITLE: f32 = 22.4; // 28 px
    pub const HEADING: f32 = 16.8; // 21 px
    pub const LABEL: f32 = 14.4; // 18 px
    pub const BODY: f32 = 13.6; // 17 px
    pub const SMALL: f32 = 12.0; // 15 px
    pub const COMPACT: f32 = 12.8; // 16 px
    pub const CAPTION: f32 = 11.2; // 14 px
    pub const MICRO: f32 = 11.2; // 14 px
    pub const CHIP: f32 = 12.0; // 15 px
    pub const MONO: f32 = 12.8; // 16 px

    // Interlineado explícito (múltiplo de 0.8 pt → px entero a 125 %).
    pub const DISPLAY_LH: f32 = 28.8; // 36 px
    pub const TITLE_LH: f32 = 28.0; // 35 px
    /// LH de HEADING (§1.3; sin theme::text::heading en v1.4).
    #[allow(dead_code)] // Token congelado §1.3, verificado por test_text_scale_px_entero.
    pub const HEADING_LH: f32 = 22.4; // 28 px
    pub const LABEL_LH: f32 = 19.2; // 24 px
    pub const BODY_LH: f32 = 19.2; // 24 px
    /// LH de SMALL (§1.3; sin theme::text::small en v1.4).
    #[allow(dead_code)] // Token congelado §1.3, verificado por test_text_scale_px_entero.
    pub const SMALL_LH: f32 = 16.8; // 21 px
    pub const COMPACT_LH: f32 = 16.8; // 21 px
    pub const CAPTION_LH: f32 = 14.4; // 18 px
    pub const MICRO_LH: f32 = 14.4; // 18 px
    /// LH de CHIP (§1.3; los chips usan text::compact).
    #[allow(dead_code)] // Token congelado §1.3, verificado por test_text_scale_px_entero.
    pub const CHIP_LH: f32 = 14.4; // 18 px
    /// LH de MONO (§1.3; text::mono no fija LH, ver nota de migración).
    #[allow(dead_code)] // Token congelado §1.3, verificado por test_text_scale_px_entero.
    pub const MONO_LH: f32 = 16.8; // 21 px

    /// Tracking de micro (MAYÚSCULAS): 0.6 pt = 0.75 px @125 %.
    pub const MICRO_TRACK: f32 = 0.6;
    /// Cinzel va sin tracking (la minúscula ya es versalita).
    pub const DISPLAY_TRACK: f32 = 0.0;
}

// ---------------------------------------------------------------------------
// Métricas de layout — V14-SPEC §4 (y compat de las viejas)
// ---------------------------------------------------------------------------

pub mod metrics {
    // --- Contrato §4 ---
    pub const HEADER_H: f32 = 64.0;
    pub const FOOTER_H: f32 = 58.0;
    /// Footer partido en dos filas para anchos compactos (<1120 pt).
    pub const FOOTER_H_TWO_ROWS: f32 = 90.0;
    pub const RAIL_W: f32 = 360.0;
    pub const RAIL_W_COMPACT: f32 = 300.0;
    pub const DETAIL_W: f32 = 352.0;
    pub const DETAIL_W_COMPACT: f32 = 312.0;
    pub const CARD_H: f32 = 132.0;
    pub const CARD_ART_H: f32 = 84.0;
    pub const SHELF_MIN_W: f32 = 132.0;
    pub const SHELF_MAX_W: f32 = 196.0;
    pub const TARGET_MIN: f32 = 28.0;
    /// Chaflán 45° del octógono, en pt (3.75 px @125 % ≈ 4 px).
    pub const CHAMFER: f32 = 3.0;
    /// Grosor del marco de las cajas (§4).
    #[allow(dead_code)] // Métrica congelada §4; el marco se pinta con textura.
    pub const FRAME_W: f32 = 2.0;
    pub const INSET: f32 = 8.0;
    pub const STATUS_H: f32 = 32.0;
    pub const GUTTER: f32 = 12.0;
    pub const SCROLLBAR_W: f32 = 8.0;

    /// Alto del CTA (§5: 40 pt).
    pub const CTA_H: f32 = 40.0;
}

// ---------------------------------------------------------------------------
// Helpers de texto
// ---------------------------------------------------------------------------

pub mod text {
    use super::color as c;
    use super::font as f;
    use super::size as s;
    use super::*;

    fn base(text: impl Into<String>, size: f32, family: FontFamily) -> RichText {
        RichText::new(text).font(FontId::new(size, family))
    }

    /// Wordmark / welcome / título de modal: Cinzel semibold 24, dorado.
    ///
    /// Cinzel nunca < 13 px reales y nunca en minúsculas: el string va tal cual.
    pub fn display(text: impl Into<String>) -> RichText {
        base(text, s::DISPLAY, f::display())
            .color(c::GOLD)
            .line_height(Some(s::DISPLAY_LH))
            .extra_letter_spacing(s::DISPLAY_TRACK)
    }

    /// Título de pantalla o diálogo: Lato Bold 22.4, TEXT.
    pub fn title(text: impl Into<String>) -> RichText {
        base(text, s::TITLE, f::body_bold())
            .color(c::TEXT)
            .line_height(Some(s::TITLE_LH))
    }

    /// Nombre de rol, label de control, texto de botón: Lato Bold 14.4, TEXT.
    pub fn label(text: impl Into<String>) -> RichText {
        base(text, s::LABEL, f::body_bold())
            .color(c::TEXT)
            .line_height(Some(s::LABEL_LH))
    }

    /// Párrafo y descripción: Lato 13.6, TEXT_2.
    pub fn body(text: impl Into<String>) -> RichText {
        base(text, s::BODY, FontFamily::Proportional)
            .color(c::TEXT_2)
            .line_height(Some(s::BODY_LH))
    }

    /// Cuerpo atenuado.
    pub fn body_dim(text: impl Into<String>) -> RichText {
        base(text, s::BODY, FontFamily::Proportional)
            .color(c::MUTED)
            .line_height(Some(s::BODY_LH))
    }

    /// Botón secundario, checkbox, search, footer: Lato 12.8, TEXT.
    pub fn compact(text: impl Into<String>) -> RichText {
        base(text, s::COMPACT, FontFamily::Proportional)
            .color(c::TEXT)
            .line_height(Some(s::COMPACT_LH))
    }

    /// Metadato pequeño / tooltip: Lato 11.2, MUTED.
    pub fn caption(text: impl Into<String>) -> RichText {
        base(text, s::CAPTION, FontFamily::Proportional)
            .color(c::MUTED)
            .line_height(Some(s::CAPTION_LH))
    }

    /// Etiqueta de sección en versalitas: Lato Bold 11.2, MUTED, tracking 0.6.
    /// Hace el uppercase acá (no en los call sites).
    pub fn micro(text: impl Into<String>) -> RichText {
        base(text.into().to_uppercase(), s::MICRO, f::body_bold())
            .color(c::MUTED)
            .line_height(Some(s::MICRO_LH))
            .extra_letter_spacing(s::MICRO_TRACK)
    }

    /// Ruta, tecla, coordenada o cifra técnica: mono 12.8, MUTED.
    pub fn mono(text: impl Into<String>) -> RichText {
        RichText::new(text)
            .font(FontId::new(s::MONO, FontFamily::Monospace))
            .color(c::MUTED)
    }
}

// ---------------------------------------------------------------------------
// Tipos de pintado — V14-SPEC §2.2
// ---------------------------------------------------------------------------

/// Estado visual de un control. N/H/P/S/F/D.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum State {
    Normal,
    Hover,
    Pressed,
    Selected,
    Focus,
    Disabled,
}

/// Qué caja se está pintando. Elige textura/tinte o el fallback procedural.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Card,
    CardSel,
    Band,
    Well,
    Field,
    Button,
    ButtonPrimary,
    TabOn,
    TabOff,
    Row,
    RowSel,
    Chip,
    Plate,
    Divider,
    /// Pista de scrollbar (el scrollbar real es de egui; §2.2 congela la variante).
    #[allow(dead_code)]
    ScrollTrack,
    /// Pulgar de scrollbar (ídem).
    #[allow(dead_code)]
    ScrollThumb,
    /// Shell de modal (lo pinta modals::modal_bg; variante congelada §2.2).
    #[allow(dead_code)]
    Modal,
}

/// Tinte de textura por estado (§2.1): normal WHITE, disabled (210,210,210,150), focus (255,247,217).
fn state_tint(st: State) -> Color32 {
    match st {
        State::Focus => Color32::from_rgb(255, 247, 217),
        State::Disabled => Color32::from_rgba_unmultiplied(210, 210, 210, 150),
        _ => Color32::WHITE,
    }
}

fn uv_full() -> Rect {
    Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0))
}

/// Pinta la textura ya resuelta: 1 mesh 9-slice, o image estirado si el rect no entra.
fn paint_nine_slice(p: &Painter, t: Tex, rect: Rect, tint: Color32, id: egui::TextureId) {
    let ppp = p.pixels_per_point();
    if let Some(mesh) = textures::nine_slice_mesh(t, rect, ppp, id, tint) {
        p.add(egui::Shape::Mesh(mesh.into()));
    } else {
        p.image(id, rect, uv_full(), tint);
    }
}

/// 9-slice público (§2.2): pinta la textura en el rect con tinte, sin fallback
/// visible (no pinta nada si el set no está instalado).
pub fn nine_slice(p: &Painter, tex: Tex, rect: Rect, tint: Color32) {
    let Some(h) = textures::try_handle(tex) else {
        return;
    };
    let rect = snap_rect(rect, p.pixels_per_point());
    if rect.width() > 0.0 && rect.height() > 0.0 {
        paint_nine_slice(p, tex, rect, tint, h.id());
    }
}

/// Igual que nine_slice pero informa si el set está instalado, para que el
/// llamador elija el fallback procedural. El rect ya viene snapeado por panel().
fn draw_tex(p: &Painter, t: Tex, rect: Rect, tint: Color32) -> bool {
    if textures::try_handle(t).is_none() {
        return false;
    }
    nine_slice(p, t, rect, tint);
    true
}

/// Fondo procedural con octógono chaflanado + bisel: el fallback si no hay texturas.
fn fallback_box(
    p: &Painter,
    rect: Rect,
    fill: Color32,
    border: Color32,
    st: State,
    bevel_it: bool,
) {
    let pts = chamfer(rect);
    let stroke = if border == Color32::TRANSPARENT {
        Stroke::NONE
    } else {
        Stroke::new(1.0, border)
    };
    p.add(egui::Shape::convex_polygon(pts.to_vec(), fill, stroke));
    if bevel_it {
        bevel(p, rect, st);
    }
}

/// Banda de piedra (header/footer): \`stone_tile\` repetida + velo WELL 92 %.
fn band(p: &Painter, rect: Rect) -> bool {
    let Some(h) = textures::try_handle(Tex::StoneTile) else {
        p.rect_filled(rect, CornerRadius::ZERO, color::WELL);
        return false;
    };
    let tile = Tex::StoneTile.size_pt();
    if tile.x <= 0.0 || tile.y <= 0.0 {
        p.rect_filled(rect, CornerRadius::ZERO, color::WELL);
        return false;
    }
    let clipped = p.with_clip_rect(rect.intersect(p.clip_rect()));
    let cols = (rect.width() / tile.x).ceil() as i32;
    let rows = (rect.height() / tile.y).ceil() as i32;
    for row in 0..rows {
        for col in 0..cols {
            let min = rect.min + egui::vec2(col as f32 * tile.x, row as f32 * tile.y);
            clipped.image(
                h.id(),
                Rect::from_min_size(min, tile),
                uv_full(),
                Color32::WHITE,
            );
        }
    }
    // Velo: el stone queda de textura, el texto se lee sobre WELL.
    p.rect_filled(
        rect,
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(color::WELL.r(), color::WELL.g(), color::WELL.b(), 235),
    );
    true
}

/// Pinta una caja del sistema (§2.2). Sin texturas cae a procedural
/// (radio 0, chaflán 45°, bisel) sin paniquear.
pub fn panel(p: &Painter, rect: Rect, kind: Kind, st: State) {
    let rect = snap_rect(rect, p.pixels_per_point());
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let tint = state_tint(st);
    let mut bevel_it = true;

    match kind {
        Kind::Card | Kind::CardSel => {
            let ok = draw_tex(p, Tex::PanelStone, rect, tint);
            if !ok {
                let fill = if kind == Kind::CardSel {
                    color::SELECTED_FILL
                } else {
                    color::RAISED
                };
                fallback_box(p, rect, fill, color::LINE_CONTROL, st, false);
            }
            let frame =
                matches!(kind, Kind::CardSel) || matches!(st, State::Selected | State::Focus);
            if frame {
                let _ = draw_tex(p, Tex::FrameGold, rect, state_tint(st));
            }
        }
        Kind::Modal => {
            shadow(p, rect);
            let ok = draw_tex(p, Tex::PanelStone, rect, tint);
            let framed = draw_tex(p, Tex::FrameGold, rect, state_tint(st));
            if !ok {
                fallback_box(p, rect, color::SURFACE, color::GOLD_MID, st, false);
            }
            if !framed && matches!(st, State::Focus) {
                ring(p, rect);
            }
        }
        Kind::Band => {
            bevel_it = false;
            let _ = band(p, rect);
        }
        Kind::Well | Kind::Field => {
            let ok = draw_tex(p, Tex::FieldInset, rect, tint);
            if !ok {
                let border = if matches!(st, State::Focus) {
                    color::GOLD
                } else {
                    color::LINE_CONTROL
                };
                fallback_box(p, rect, color::WELL, border, st, false);
            }
        }
        Kind::Button => {
            let (t, fill) = match st {
                State::Hover | State::Focus => (Tex::ButtonHover, color::HOVER),
                State::Pressed | State::Selected => (Tex::ButtonPressed, color::SELECTED_FILL),
                State::Disabled => (Tex::ButtonDisabled, color::SURFACE),
                State::Normal => (Tex::ButtonNormal, color::RAISED),
            };
            let ok = draw_tex(p, t, rect, tint);
            if !ok {
                fallback_box(p, rect, fill, color::LINE_CONTROL, st, false);
            }
        }
        Kind::ButtonPrimary => {
            let (t, fill) = match st {
                State::Hover | State::Focus => (Tex::ButtonPrimaryHover, color::GOLD_HI),
                State::Pressed | State::Selected => (Tex::ButtonPrimary, color::GOLD_MID),
                State::Disabled => (Tex::ButtonPrimary, color::SURFACE),
                State::Normal => (Tex::ButtonPrimary, color::GOLD),
            };
            let ok = draw_tex(p, t, rect, tint);
            if !ok {
                fallback_box(p, rect, fill, color::GOLD_DEEP, st, false);
            }
        }
        Kind::TabOn => {
            let ok = draw_tex(p, Tex::TabActive, rect, tint);
            if !ok {
                fallback_box(p, rect, color::RAISED, color::GOLD_MID, st, false);
            }
        }
        Kind::TabOff => {
            let ok = draw_tex(p, Tex::TabInactive, rect, tint);
            if !ok {
                fallback_box(p, rect, color::SURFACE, color::LINE_CONTROL, st, false);
            }
            if matches!(st, State::Hover) {
                p.rect_filled(rect, CornerRadius::ZERO, Color32::from_white_alpha(8));
            }
        }
        Kind::Row | Kind::RowSel => {
            bevel_it = false;
            let selected =
                matches!(kind, Kind::RowSel) || matches!(st, State::Selected | State::Focus);
            if selected {
                let _ = draw_tex(p, Tex::RowSelected, rect, state_tint(st));
            } else if matches!(st, State::Hover | State::Pressed) {
                let _ = draw_tex(p, Tex::RowHover, rect, state_tint(st));
            }
        }
        Kind::Chip => {
            let fill = match st {
                State::Hover => color::HOVER,
                State::Pressed => color::SELECTED_FILL,
                State::Selected | State::Focus => color::GOLD_SOFT,
                State::Disabled => color::SURFACE,
                State::Normal => color::RAISED,
            };
            let border = match st {
                State::Selected | State::Focus => color::GOLD_MID,
                State::Disabled => color::LINE,
                _ => color::LINE_CONTROL,
            };
            fallback_box(p, rect, fill, border, st, false);
        }
        Kind::Plate => {
            let ok = draw_tex(p, Tex::TitlePlate, rect, tint);
            if !ok {
                fallback_box(p, rect, color::SURFACE, color::GOLD_MID, st, false);
            }
        }
        Kind::Divider => {
            bevel_it = false;
            let ok = draw_tex(p, Tex::DividerOrnate, rect, tint);
            if !ok {
                hairline(p, rect, color::LINE);
            }
        }
        Kind::ScrollTrack => {
            bevel_it = false;
            let _ = draw_tex(p, Tex::ScrollbarTrack, rect, tint);
        }
        Kind::ScrollThumb => {
            bevel_it = false;
            let t = if matches!(st, State::Hover | State::Pressed | State::Focus) {
                Color32::from_rgb(255, 247, 217)
            } else {
                tint
            };
            let _ = draw_tex(p, Tex::ScrollbarThumb, rect, t);
        }
    }

    if bevel_it {
        bevel(p, rect, st);
    }
}

/// Octógono con las esquinas cortadas a 45° (§1.2). Orden: arriba-izq → sentido horario.
pub fn chamfer(rect: Rect) -> [Pos2; 8] {
    let c = metrics::CHAMFER
        .min(rect.width() * 0.5)
        .min(rect.height() * 0.5)
        .max(0.0);
    let (l, r, t, b) = (rect.left(), rect.right(), rect.top(), rect.bottom());
    [
        egui::pos2(l + c, t),
        egui::pos2(r - c, t),
        egui::pos2(r, t + c),
        egui::pos2(r, b - c),
        egui::pos2(r - c, b),
        egui::pos2(l + c, b),
        egui::pos2(l, b - c),
        egui::pos2(l, t + c),
    ]
}

/// Bisel de 1 px físico; invertido en Pressed (§2.2). Luz arriba-izquierda.
pub fn bevel(p: &Painter, rect: Rect, st: State) {
    let w = 1.0 / p.pixels_per_point().max(0.1);
    let (light, dark) = match st {
        State::Pressed => (color::BEV_DARK, color::BEV_LIGHT),
        State::Disabled => (color::LINE, color::BEV_DARK),
        _ => (color::BEV_LIGHT, color::BEV_DARK),
    };
    let r = rect.shrink(w * 0.5);
    if r.width() <= 0.0 || r.height() <= 0.0 {
        return;
    }
    let sw = Stroke::new(w, light);
    p.line_segment([r.left_top(), r.right_top()], sw);
    p.line_segment([r.left_top(), r.left_bottom()], sw);
    let sw = Stroke::new(w, dark);
    p.line_segment([r.left_bottom(), r.right_bottom()], sw);
    p.line_segment([r.right_top(), r.right_bottom()], sw);
}

/// Focus ring: 2 px físicos GOLD_HI, separado 2 pt del rect (§2.2).
pub fn ring(p: &Painter, rect: Rect) {
    let w = 2.0 / p.pixels_per_point().max(0.1);
    p.rect_stroke(
        snap_rect(rect.expand(2.0), p.pixels_per_point()),
        CornerRadius::ZERO,
        Stroke::new(w, color::GOLD_HI),
        StrokeKind::Outside,
    );
}

/// Sombra de tarjeta/modal: contacto (0,1) α140 + ambiental (0,4) blur 8 α60.
pub fn shadow(p: &Painter, rect: Rect) {
    let contacto = Shadow {
        offset: [0, 1],
        blur: 0,
        spread: 0,
        color: Color32::from_black_alpha(140),
    };
    let ambiental = Shadow {
        offset: [0, 4],
        blur: 8,
        spread: 0,
        color: Color32::from_black_alpha(60),
    };
    p.add(egui::Shape::Rect(
        contacto.as_shape(rect, CornerRadius::ZERO),
    ));
    p.add(egui::Shape::Rect(
        ambiental.as_shape(rect, CornerRadius::ZERO),
    ));
}

/// Hairline horizontal de 1 px físico.
pub fn hairline(p: &Painter, rect: Rect, col: Color32) {
    let w = 1.0 / p.pixels_per_point().max(0.1);
    let y = snap(rect.center().y, p.pixels_per_point());
    p.line_segment(
        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
        Stroke::new(w, col),
    );
}

/// Estrella de 8 puntas rellena: fan de 16 triángulos desde el centro (fix H7;
/// \`convex_polygon\` no sirve para polígonos cóncavos).
#[allow(dead_code)] // API congelada §2.2; v1.4 pinta el sparkle con star4 (§4.6).
pub fn star(p: &Painter, center: Pos2, r: f32, fill: Color32) {
    const PUNTAS: usize = 8;
    const VALLE: f32 = 0.32;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, fill);
    for i in 0..(PUNTAS * 2) {
        let ang = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / PUNTAS as f32;
        let radio = if i % 2 == 0 { r } else { r * VALLE };
        mesh.colored_vertex(center + radio * egui::Vec2::angled(ang), fill);
    }
    for i in 0..(PUNTAS * 2) as u32 {
        let a = 1 + i;
        let b = 1 + (i + 1) % (PUNTAS * 2) as u32;
        mesh.add_triangle(0, a, b);
    }
    p.add(egui::Shape::Mesh(mesh.into()));
}

/// Destello de 4 puntas (Sparkle §4.6): fan de 8 triángulos desde el centro,
/// valle cerrado (0.22 r) para que se lea como brillo y no como rombo.
pub fn star4(p: &Painter, center: Pos2, r: f32, fill: Color32) {
    const PUNTAS: usize = 4;
    /// §4.6: valle = 2.4 pt con puntas de 7.5 pt (ratio 0.32).
    const VALLE: f32 = 0.32;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, fill);
    for i in 0..(PUNTAS * 2) {
        let ang = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / PUNTAS as f32;
        let radio = if i % 2 == 0 { r } else { r * VALLE };
        mesh.colored_vertex(center + radio * egui::Vec2::angled(ang), fill);
    }
    for i in 0..(PUNTAS * 2) as u32 {
        let a = 1 + i;
        let b = 1 + (i + 1) % (PUNTAS * 2) as u32;
        mesh.add_triangle(0, a, b);
    }
    p.add(egui::Shape::Mesh(mesh.into()));
}

/// Snap de una coordenada a píxel físico: \`round(v*ppp)/ppp\`.
pub fn snap(v: f32, ppp: f32) -> f32 {
    if ppp > 0.0 {
        (v * ppp).round() / ppp
    } else {
        v
    }
}

/// Snap de los 4 bordes del rect a píxel físico.
pub fn snap_rect(r: Rect, ppp: f32) -> Rect {
    Rect::from_min_max(
        egui::pos2(snap(r.left(), ppp), snap(r.top(), ppp)),
        egui::pos2(snap(r.right(), ppp), snap(r.bottom(), ppp)),
    )
}

/// Convierte px físicos a pt para este frame (\`n_px / ppp\`).
pub fn px(ui: &Ui, n_px: f32) -> f32 {
    n_px / ui.ctx().pixels_per_point().max(0.1)
}

/// Separación vertical exacta de \`n\` pt: egui suma \`item_spacing.y\` después de
/// cada widget (bug D10), así que se descuenta.
pub fn space(ui: &mut Ui, n: f32) {
    ui.add_space((n - ui.spacing().item_spacing.y).max(0.0));
}

// ---------------------------------------------------------------------------
// Helpers de pintado varios
// ---------------------------------------------------------------------------

/// Rombo relleno viejo (badge de recomendado, viñetas de marca).
pub fn diamond(painter: &Painter, center: Pos2, radius: f32, fill: Color32) {
    let pts = vec![
        center + egui::vec2(0.0, -radius),
        center + egui::vec2(radius, 0.0),
        center + egui::vec2(0.0, radius),
        center + egui::vec2(-radius, 0.0),
    ];
    painter.add(egui::Shape::convex_polygon(pts, fill, Stroke::NONE));
}

// ---------------------------------------------------------------------------
// Instalación
// ---------------------------------------------------------------------------

/// Instala fuentes, Visuals dark, escala tipográfica y estilo global.
/// Llamar una sola vez, en \`App::new\`, antes del primer frame.
pub fn install(ctx: &Context) {
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.set_fonts(font::definitions());

    ctx.all_styles_mut(|style| {
        style.visuals = color::visuals();
        style.animation_time = 0.14;
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.spacing.interact_size = egui::vec2(32.0, 28.0);
        style.spacing.menu_margin = Margin::same(6);
        style.spacing.scroll = egui::style::ScrollStyle::solid();

        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(size::CAPTION, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Body,
            FontId::new(size::BODY, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(size::LABEL, font::body_bold()),
        );
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(size::HEADING, font::body_bold()),
        );
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(size::MONO, FontFamily::Monospace),
        );
    });
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn lum(c: Color32) -> f32 {
        let f = |v: u8| {
            let s = v as f32 / 255.0;
            if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }

    fn ratio(a: Color32, b: Color32) -> f32 {
        let (la, lb) = (lum(a), lum(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    /// V14-SPEC §1.4: cada par texto/fondo permitido ≥ 4.5; los ✗ quedan < 4.5.
    #[test]
    fn test_tokens_contraste() {
        use color::*;
        let fondos = [
            ("WELL", WELL),
            ("RAISED", RAISED),
            ("HOVER", HOVER),
            ("STONE", LINE),
        ];
        // Pares permitidos (fuente de verdad: contraste medido del set congelado).
        // `None` = combinación prohibida por uso, su contraste se chequea aparte.
        let tabla: &[(&str, Color32, [Option<f32>; 4])] = &[
            (
                "TEXT",
                TEXT,
                [Some(15.31), Some(13.83), Some(12.68), Some(9.53)],
            ),
            (
                "TEXT_2",
                TEXT_2,
                [Some(10.72), Some(9.68), Some(8.87), Some(6.67)],
            ),
            // MUTED nunca sobre STONE (4.3:1).
            ("MUTED", MUTED, [Some(6.93), Some(6.25), Some(5.73), None]),
            // FAINT sólo sobre BG/WELL (≈6.0 / 5.8): ✗ sobre RAISED/HOVER/STONE.
            ("FAINT", FAINT, [Some(5.83), None, None, None]),
            (
                "GOLD",
                GOLD,
                [Some(10.72), Some(9.68), Some(8.87), Some(6.67)],
            ),
            (
                "GOLD_MID",
                GOLD_MID,
                [Some(7.33), Some(6.62), Some(6.07), Some(4.56)],
            ),
            (
                "GOLD_TEXT",
                GOLD_TEXT,
                [Some(9.30), Some(8.40), Some(7.70), Some(5.79)],
            ),
            // ERR sólo sobre WELL/RAISED/HOVER (✗ sobre STONE = 3.6:1).
            ("ERR", ERR, [Some(5.82), Some(5.25), Some(4.81), None]),
            ("OK", OK, [Some(9.06), Some(8.18), Some(7.50), Some(5.64)]),
        ];
        for (nombre, fg, esperado) in tabla {
            for (i, (fondo, bg)) in fondos.iter().enumerate() {
                let r = ratio(*fg, *bg);
                if let Some(v) = esperado[i] {
                    assert!(
                        (r - v).abs() < 0.05,
                        "{nombre} sobre {fondo}: {r:.2} vs tabla {v}"
                    );
                    assert!(r >= 4.5, "{nombre} sobre {fondo}: {r:.2} < 4.5");
                }
            }
        }
        // Combinaciones prohibidas por contraste (✗ del reporte).
        for (fg, bg) in [
            (MUTED, LINE),
            (FAINT, LINE),
            (ERR, LINE),
            (GOLD_LO, WELL),
            (GOLD_LO, RAISED),
            (GOLD_DEEP, WELL),
            (GOLD_DEEP, RAISED),
        ] {
            assert!(
                ratio(fg, bg) < 4.5,
                "combinación prohibida con {:.2}",
                ratio(fg, bg)
            );
        }
        // Controles: borde ≥ 3:1 sobre el pozo.
        assert!(ratio(LINE_CONTROL, WELL) >= 3.0, "borde de control < 3:1");
        // ON_GOLD sobre GOLD = 10.8:1.
        assert!((ratio(ON_GOLD, GOLD) - 10.82).abs() < 0.05);
    }

    #[test]
    fn test_tokens_alias() {
        use color::*;
        assert_eq!(GOLD_HOVER, GOLD_HI);
        assert_eq!(GOLD_PRESSED, GOLD_MID);
        assert_eq!(GOLD_DIM, GOLD_LO);
        assert_eq!(TEXT_OK, OK);
        assert_eq!(TEXT_WARN, WARN);
        assert_eq!(TEXT_ERR, ERR);
        assert_eq!(BEV_LIGHT, LINE_CONTROL);
    }

    /// Los 11 tokens de §1.3 y sus LH dan px enteros a 125 % (1.25 px/pt).
    #[test]
    fn test_text_scale_px_entero() {
        use size::*;
        for (nombre, pt, lh) in [
            ("DISPLAY", DISPLAY, DISPLAY_LH),
            ("TITLE", TITLE, TITLE_LH),
            ("HEADING", HEADING, HEADING_LH),
            ("LABEL", LABEL, LABEL_LH),
            ("BODY", BODY, BODY_LH),
            ("SMALL", SMALL, SMALL_LH),
            ("COMPACT", COMPACT, COMPACT_LH),
            ("CAPTION", CAPTION, CAPTION_LH),
            ("MICRO", MICRO, MICRO_LH),
            ("CHIP", CHIP, CHIP_LH),
            ("MONO", MONO, MONO_LH),
        ] {
            let px = pt * 1.25;
            assert!(
                (px - px.round()).abs() < 0.001,
                "{nombre}: {pt} pt = {px} px no entero"
            );
            let lh_px = lh * 1.25;
            assert!(
                (lh_px - lh_px.round()).abs() < 0.001,
                "{nombre}: LH {lh} pt = {lh_px} px no entero"
            );
            assert!(lh >= pt, "{nombre}: LH < tamaño");
        }
        assert_eq!(MICRO, CAPTION);
        assert_eq!(CHIP, SMALL);
    }

    /// Métricas del contrato §4.
    #[test]
    fn test_metrics_contrato() {
        use metrics::*;
        assert_eq!(HEADER_H, 64.0);
        assert_eq!(FOOTER_H, 58.0);
        assert_eq!(FOOTER_H_TWO_ROWS, 90.0);
        assert_eq!((RAIL_W, RAIL_W_COMPACT), (360.0, 300.0));
        assert_eq!((DETAIL_W, DETAIL_W_COMPACT), (352.0, 312.0));
        assert_eq!((CARD_H, CARD_ART_H), (132.0, 84.0));
        assert_eq!((SHELF_MIN_W, SHELF_MAX_W), (132.0, 196.0));
        assert_eq!(TARGET_MIN, 28.0);
        assert_eq!(CHAMFER, 3.0);
        assert_eq!(FRAME_W, 2.0);
        assert_eq!(INSET, 8.0);
        assert_eq!(STATUS_H, 32.0);
        assert_eq!(GUTTER, 12.0);
        assert_eq!(SCROLLBAR_W, 8.0);
    }

    #[test]
    fn test_chamfer_octogono() {
        let r = Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(100.0, 60.0));
        let p = chamfer(r);
        assert_eq!(p.len(), 8);
        // El chaflán recorta las esquinas 3 pt.
        assert_eq!(p[0], egui::pos2(13.0, 20.0));
        assert_eq!(p[2], egui::pos2(110.0, 23.0));
        assert_eq!(p[4], egui::pos2(107.0, 80.0));
        assert_eq!(p[6], egui::pos2(10.0, 77.0));
        // En un rect más chico que 2*CHAMFER el corte se clampea.
        let chico = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(4.0, 4.0));
        for pt in chamfer(chico) {
            assert!(chico.contains(pt));
        }
    }

    #[test]
    fn test_snap() {
        assert_eq!(snap(10.3, 1.25), 10.4);
        assert_eq!(snap(10.0, 1.25), 10.4);
        assert_eq!(snap(10.3, 0.0), 10.3);
        let r = snap_rect(
            Rect::from_min_size(egui::pos2(10.3, 9.9), egui::vec2(5.3, 5.3)),
            1.25,
        );
        // Cada borde se snapea por separado: el derecho crece al píxel físico.
        assert_eq!((r.left(), r.top()), (10.4, 9.6));
        assert_eq!((r.right(), r.bottom()), (16.0, 15.2));
    }

    /// Sin texturas instaladas, todos los paneles caen al procedural sin paniquear.
    #[test]
    fn test_panel_fallback_sin_texturas() {
        // Painter suelto: no hace falta frame ni aplicar deltas de texturas.
        let ctx = egui::Context::default();
        let p = Painter::new(
            ctx,
            egui::LayerId::debug(),
            Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(400.0, 400.0)),
        );
        let kinds = [
            Kind::Card,
            Kind::CardSel,
            Kind::Band,
            Kind::Well,
            Kind::Field,
            Kind::Button,
            Kind::ButtonPrimary,
            Kind::TabOn,
            Kind::TabOff,
            Kind::Row,
            Kind::RowSel,
            Kind::Chip,
            Kind::Plate,
            Kind::Divider,
            Kind::ScrollTrack,
            Kind::ScrollThumb,
            Kind::Modal,
        ];
        let states = [
            State::Normal,
            State::Hover,
            State::Pressed,
            State::Selected,
            State::Focus,
            State::Disabled,
        ];
        let mut vistos = 0;
        for (i, k) in kinds.iter().enumerate() {
            for st in states {
                let rect = Rect::from_min_size(
                    egui::pos2(8.0, 8.0 + i as f32 * 4.0),
                    egui::vec2(120.0, 24.0),
                );
                panel(&p, rect, *k, st);
                vistos += 1;
            }
        }
        // Rect degenerado: no debe paniquear ni pintar.
        panel(&p, Rect::ZERO, Kind::Card, State::Normal);
        assert_eq!(vistos, 17 * 6);
    }
}
