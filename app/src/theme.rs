//! Sistema de diseño de WoW Cursors: color, tipografía (Cinzel + Lato embebidas),
//! escala, superficies, sombras y helpers de pintado.
//!
//! Regla: ningún otro archivo debería tener un hex suelto ni un FontId a mano;
//! se pide por rol (theme::text::title(...), theme::color::GOLD, ...).

use eframe::egui;
use egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame, Margin,
    Pos2, Rect, Response, RichText, Shadow, Stroke, StrokeKind, TextStyle, Ui, Visuals,
};
use std::sync::Arc;

// ---------------------------------------------------------------------------
// Color
// ---------------------------------------------------------------------------

pub mod color {
    use super::*;

    // Superficies, de la más hundida a la más elevada.
    /// Fondo profundo: pozos, inputs, código.
    pub const BG_DEEP: Color32 = Color32::from_rgb(0x0D, 0x0C, 0x0A);
    /// Fondo de la ventana (canvas).
    pub const BG: Color32 = Color32::from_rgb(0x12, 0x11, 0x10);
    /// Pozo de preview animado y de frames.
    pub const WELL: Color32 = Color32::from_rgb(0x1A, 0x17, 0x13);
    /// Tarjetas, header, footer, panel de detalle.
    pub const SURFACE: Color32 = Color32::from_rgb(0x20, 0x1C, 0x16);
    /// Fila seleccionada, chip neutro, botón secundario en reposo.
    pub const RAISED: Color32 = Color32::from_rgb(0x33, 0x2C, 0x22);
    /// Hover de filas, tiles y botones.
    pub const HOVER: Color32 = Color32::from_rgb(0x2B, 0x25, 0x1D);
    /// Presionado.
    pub const ACTIVE: Color32 = Color32::from_rgb(0x3A, 0x33, 0x28);
    /// Pozo donde se dibuja el cursor dentro de un tile.
    pub const ART: Color32 = Color32::from_rgb(0x49, 0x42, 0x38);
    /// Fondo de tile seleccionado (surface teñido de dorado).
    pub const SELECTED_FILL: Color32 = Color32::from_rgb(0x30, 0x27, 0x19);

    // Bordes.
    /// Separadores decorativos: nunca delimitan un control.
    pub const LINE: Color32 = Color32::from_rgb(0x3A, 0x34, 0x2B);
    /// Bordes decorativos de tarjeta y separadores fuertes (>=3:1 sobre BG).
    /// Para delimitar un control usá LINE_CONTROL.
    pub const LINE_STRONG: Color32 = Color32::from_rgb(0x75, 0x6D, 0x5E);
    /// Único borde con 3:1 sobre todas las superficies: límites funcionales.
    pub const LINE_CONTROL: Color32 = Color32::from_rgb(0x82, 0x7B, 0x6E);
    /// Fondo de selección de texto.
    pub const SELECTION: Color32 = Color32::from_rgb(0x3A, 0x32, 0x1E);

    // Texto.
    /// Texto principal y títulos.
    pub const TEXT: Color32 = Color32::from_rgb(0xED, 0xE8, 0xDF);
    /// Cuerpo de texto y valores secundarios.
    pub const TEXT_2: Color32 = Color32::from_rgb(0xC9, 0xC2, 0xB5);
    /// Metadatos, ayudas, texto débil.
    pub const MUTED: Color32 = Color32::from_rgb(0xA3, 0x9B, 0x8E);
    /// Aún más débil: placeholders y leyendas (>=6:1 sobre SURFACE).
    pub const FAINT: Color32 = Color32::from_rgb(0xA8, 0x9F, 0x92);

    // Acento.
    /// Marca, acción primaria, foco, selección, rombo de recomendado.
    pub const GOLD: Color32 = Color32::from_rgb(0xE0, 0xB8, 0x57);
    pub const GOLD_HOVER: Color32 = Color32::from_rgb(0xF0, 0xCD, 0x75);
    pub const GOLD_PRESSED: Color32 = Color32::from_rgb(0xB4, 0x90, 0x2F);
    /// Dorado apagado para bordes, subrayados y detalles gráficos (>=3:1).
    /// Para texto chico usá GOLD_TEXT.
    pub const GOLD_DIM: Color32 = Color32::from_rgb(0x8C, 0x73, 0x38);
    /// Dorado legible como texto chico sobre cualquier superficie (>=8:1).
    pub const GOLD_TEXT: Color32 = Color32::from_rgb(0xD9, 0xB4, 0x5F);
    /// Fondo tenue dorado (chip seleccionado, fila destacada).
    pub const GOLD_SOFT: Color32 = Color32::from_rgb(0x3A, 0x30, 0x1C);
    /// Texto sobre dorado.
    pub const ON_GOLD: Color32 = Color32::from_rgb(0x1A, 0x13, 0x05);

    // Semántica.
    pub const OK: Color32 = Color32::from_rgb(0x7D, 0xBB, 0x8E);
    pub const WARN: Color32 = Color32::from_rgb(0xE0, 0x8A, 0x3C);
    pub const ERR: Color32 = Color32::from_rgb(0xDD, 0x7B, 0x70);
    pub const INFO: Color32 = Color32::from_rgb(0x6C, 0x9F, 0xBB);
    /// Texto de estado "activo" (>=4.5:1 sobre BG, SURFACE y RAISED).
    pub const TEXT_OK: Color32 = Color32::from_rgb(0x7D, 0xBB, 0x8E);
    /// Texto de estado "pendiente" / aviso (>=5:1 sobre todas las superficies).
    pub const TEXT_WARN: Color32 = Color32::from_rgb(0xE0, 0x8A, 0x3C);
    /// Texto de estado de error (>=4.5:1 sobre todas las superficies).
    pub const TEXT_ERR: Color32 = Color32::from_rgb(0xDD, 0x7B, 0x70);
    /// Cruz del hotspot en el preview.
    pub const HOTSPOT: Color32 = Color32::from_rgb(0xE2, 0x59, 0x4E);

    /// Color del texto de estado según el chip que devuelve `App::role_status`.
    /// main.rs sigue devolviendo el texto; la traducción a token vive en el tema.
    pub fn status_color(label: &str) -> Color32 {
        match label {
            "activo" => TEXT_OK,
            "pendiente" => TEXT_WARN,
            "no instalado" | "no está instalado" | "sin usar" => MUTED,
            _ => MUTED,
        }
    }

    /// Sombra suave para cards y modales.
    pub fn soft_shadow() -> Shadow {
        Shadow {
            offset: [0, 4],
            blur: 14,
            spread: 0,
            color: Color32::from_black_alpha(110),
        }
    }

    /// Visuals dark de la app. Sin override_text_color: el color de texto viene
    /// de noninteractive.fg_stroke y weak() de weak_text_color.
    pub fn visuals() -> Visuals {
        let mut v = Visuals::dark();
        v.dark_mode = true;
        v.override_text_color = None;
        v.weak_text_color = Some(color::MUTED);

        v.panel_fill = BG;
        v.window_fill = SURFACE;
        v.faint_bg_color = SURFACE;
        v.extreme_bg_color = BG_DEEP;
        v.text_edit_bg_color = Some(WELL);
        v.hyperlink_color = GOLD;
        v.warn_fg_color = WARN;
        v.error_fg_color = ERR;
        v.window_stroke = Stroke::new(1.0, LINE_STRONG);
        v.window_corner_radius = CornerRadius::same(12);
        v.window_shadow = soft_shadow();
        v.popup_shadow = soft_shadow();
        v.menu_corner_radius = CornerRadius::same(8);
        v.striped = false;
        // Sin cursor global: cada botón propio pide la manito y los TextEdit,
        // scrollbars y campos de texto conservan su cursor nativo.
        v.interact_cursor = None;

        v.selection = egui::style::Selection {
            bg_fill: color::SELECTION,
            stroke: Stroke::new(1.0, color::GOLD),
        };

        let radius = CornerRadius::same(8);

        v.widgets.noninteractive.bg_fill = Color32::TRANSPARENT;
        v.widgets.noninteractive.weak_bg_fill = Color32::TRANSPARENT;
        v.widgets.noninteractive.bg_stroke = Stroke::new(0.0, Color32::TRANSPARENT);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.noninteractive.corner_radius = radius;

        v.widgets.inactive.bg_fill = RAISED;
        v.widgets.inactive.weak_bg_fill = SURFACE;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, LINE_CONTROL);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.inactive.corner_radius = radius;

        v.widgets.hovered.bg_fill = HOVER;
        v.widgets.hovered.weak_bg_fill = HOVER;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, GOLD_DIM);
        v.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.hovered.corner_radius = radius;

        v.widgets.active.bg_fill = ACTIVE;
        v.widgets.active.weak_bg_fill = ACTIVE;
        v.widgets.active.bg_stroke = Stroke::new(1.0, GOLD);
        v.widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.active.corner_radius = radius;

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

    pub fn display() -> FontFamily {
        FontFamily::Name(Arc::from(DISPLAY))
    }

    pub fn body_bold() -> FontFamily {
        FontFamily::Name(Arc::from(BODY_BOLD))
    }

    /// Definiciones con las 4 caras OFL embebidas. Lato va primero en
    /// Proportional (todo el texto de UI) y las builtin de egui quedan de
    /// fallback para glifos que Lato no cubra (flechas, símbolos, emoji).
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
// Escala tipográfica
// ---------------------------------------------------------------------------

pub mod size {
    pub const DISPLAY: f32 = 24.0;
    pub const TITLE: f32 = 22.0;
    pub const HEADING: f32 = 17.0;
    pub const LABEL: f32 = 14.0;
    pub const BODY: f32 = 13.0;
    pub const SMALL: f32 = 12.0;
    pub const CAPTION: f32 = 11.0;
    pub const MICRO: f32 = 11.0;
    pub const MONO: f32 = 12.0;

    pub const DISPLAY_LH: f32 = 30.0;
    pub const TITLE_LH: f32 = 28.0;
    pub const LABEL_LH: f32 = 20.0;
    pub const BODY_LH: f32 = 19.0;
    pub const SMALL_LH: f32 = 17.0;
    pub const CAPTION_LH: f32 = 15.0;

    pub const DISPLAY_TRACK: f32 = 0.4;
    pub const MICRO_TRACK: f32 = 0.6;
}

// ---------------------------------------------------------------------------
// Métricas de layout
// ---------------------------------------------------------------------------

pub mod metrics {
    pub const RADIUS_S: u8 = 6;
    pub const RADIUS_M: u8 = 8;
    pub const RADIUS_L: u8 = 12;

    pub const HEADER_H: f32 = 64.0;
    pub const FOOTER_H: f32 = 58.0;
    /// Footer partido en dos filas para anchos compactos (<1120 pt).
    pub const FOOTER_H_TWO_ROWS: f32 = 90.0;
    pub const RAIL_W: f32 = 360.0;
    pub const RAIL_W_COMPACT: f32 = 300.0;
    pub const DETAIL_W: f32 = 352.0;
    pub const DETAIL_W_COMPACT: f32 = 312.0;

    pub const ROW_H: f32 = 34.0;
    /// Alto clickeable mínimo de un checkbox (>=24 px por accesibilidad).
    pub const CHECK_H: f32 = 24.0;
    pub const TILE_W: f32 = 126.0;
    pub const TILE_H: f32 = 132.0;
    pub const TILE_ART: f32 = 84.0;
    pub const REC_H: f32 = 148.0;
    pub const BUTTON_H: f32 = 32.0;
    pub const CTA_H: f32 = 38.0;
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

    /// Wordmark de la app: Cinzel semibold, dorado, tracking positivo.
    pub fn display(text: impl Into<String>) -> RichText {
        base(text, s::DISPLAY, f::display())
            .color(c::GOLD)
            .line_height(Some(s::DISPLAY_LH))
            .extra_letter_spacing(s::DISPLAY_TRACK)
    }

    /// Título de pantalla o diálogo: Lato Bold 22, TEXT.
    pub fn title(text: impl Into<String>) -> RichText {
        base(text, s::TITLE, f::body_bold())
            .color(c::TEXT)
            .line_height(Some(s::TITLE_LH))
    }

    /// Encabezado de sección: Lato Bold 17, TEXT.
    pub fn heading(text: impl Into<String>) -> RichText {
        base(text, s::HEADING, f::body_bold()).color(c::TEXT)
    }

    /// Nombre de rol, label de control, texto de botón: Lato Bold 14, TEXT.
    pub fn label(text: impl Into<String>) -> RichText {
        base(text, s::LABEL, f::body_bold())
            .color(c::TEXT)
            .line_height(Some(s::LABEL_LH))
    }

    /// Parrafo y descripcion: Lato 13, TEXT_2.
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

    /// Metadato corto: Lato 12, MUTED.
    pub fn small(text: impl Into<String>) -> RichText {
        base(text, s::SMALL, FontFamily::Proportional)
            .color(c::MUTED)
            .line_height(Some(s::SMALL_LH))
    }

    /// Metadato pequeño: Lato 11, MUTED.
    pub fn caption(text: impl Into<String>) -> RichText {
        base(text, s::CAPTION, FontFamily::Proportional)
            .color(c::MUTED)
            .line_height(Some(s::CAPTION_LH))
    }

    /// Etiqueta en versalitas: Lato Bold 11, MUTED, tracking amplio. El
    /// llamador pasa el texto ya en mayúsculas.
    pub fn micro(text: impl Into<String>) -> RichText {
        base(text, s::MICRO, f::body_bold())
            .color(c::MUTED)
            .extra_letter_spacing(s::MICRO_TRACK)
    }

    /// Ruta, tecla o coordenada: mono 12.
    pub fn mono(text: impl Into<String>) -> RichText {
        RichText::new(text)
            .font(FontId::new(s::MONO, FontFamily::Monospace))
            .color(c::MUTED)
    }
}

// ---------------------------------------------------------------------------
// Superficies
// ---------------------------------------------------------------------------

/// Tarjeta principal: surface + borde suave + radio L.
pub fn card() -> Frame {
    Frame::NONE
        .fill(color::SURFACE)
        .stroke(Stroke::new(1.0, color::LINE))
        .corner_radius(CornerRadius::same(metrics::RADIUS_L))
}

/// Tarjeta con sombra para modales y overlays.
pub fn raised_card() -> Frame {
    card().shadow(color::soft_shadow())
}

// ---------------------------------------------------------------------------
// Pintado
// ---------------------------------------------------------------------------

/// Anillo de foco de 2 px, dibujado fuera del rect para no alterar el layout.
pub fn focus_ring(ui: &Ui, resp: &Response, radius: u8) {
    if resp.has_focus() {
        ui.painter().rect_stroke(
            resp.rect.expand(2.0),
            CornerRadius::same(radius.saturating_add(2)),
            Stroke::new(2.0, color::GOLD),
            StrokeKind::Inside,
        );
    }
}

/// Rombo relleno (badge de recomendado, viñetas de marca).
pub fn diamond(painter: &egui::Painter, center: Pos2, radius: f32, fill: Color32) {
    let pts = vec![
        center + egui::vec2(0.0, -radius),
        center + egui::vec2(radius, 0.0),
        center + egui::vec2(0.0, radius),
        center + egui::vec2(-radius, 0.0),
    ];
    painter.add(egui::Shape::convex_polygon(pts, fill, Stroke::NONE));
}

/// Línea separadora horizontal de 1 px.
pub fn hairline(ui: &Ui, rect: Rect) {
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0, color::LINE),
    );
}

// ---------------------------------------------------------------------------
// Instalación
// ---------------------------------------------------------------------------

/// Instala fuentes, Visuals dark y estilo global. Llamar una sola vez, en
/// App::new, antes del primer frame.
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
