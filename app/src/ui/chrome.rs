//! Header de la ventana (V14-SPEC §3 H1-H5 / F5; fixes D1, D2 y D4).
//!
//! Contrato v1.4.0:
//! - banda de piedra de 64 pt con hairline inferior (§3 H1);
//! - lockup (wordmark Cinzel 24 + tagline Lato caption) en una fila de 45 pt
//!   centrada verticalmente: antes el ui.vertical heredaba todo el alto del
//!   header y el bloque quedaba pegado arriba (D1);
//! - chips de preset inline, gap 8, sin entrar al orden de Tab (H3);
//! - aviso de update: completo (Plate, fila 32) sólo si hay >=1030 pt; debajo se
//!   compacta a Icon::Info con tooltip y nunca se superpone con los chips (H4/D4);
//! - Ayuda = botón secundario 96x32 con Icon::Help (H5);
//! - menú ... = Icon::Dots en un trigger propio de 38,4x32 con el mismo popup de
//!   acciones (D2: el glifo de puntos suspensivos quedaba 6,5 px bajo el centro).
//!
//! Los tamaños son pt lógicos; los iconos usan canvas en px físicos
//! (theme::px / icon_at), como el resto de widgets.

use super::*;
use eframe::egui::{Popup, RectAlign, UiBuilder};

// ---------------------------------------------------------------------------
// Medidas del header (todas en pt)
// ---------------------------------------------------------------------------

/// Alto de la fila de contenido dentro del panel de 64 pt (spec §3 H1).
const ROW_H: f32 = 45.0;
/// Padding horizontal del panel (spec §3 H1).
const PAD_X: f32 = 16.0;
/// Canvas físico del sparkle del lockup (spec §3: Sparkle 20).
const SPARKLE_PX: f32 = 20.0;
/// Aire entre sparkle y wordmark.
const GAP_SPARKLE: f32 = 10.0;
/// Aire entre el lockup y la caption PRESETS.
const GAP_LOCKUP: f32 = 28.0;
/// Aire entre la caption PRESETS y los chips.
const GAP_LABEL: f32 = 10.0;
/// Gap entre chips (spec §3 H3).
const CHIP_GAP: f32 = 8.0;
/// Gap entre los botones del grupo derecho.
const GROUP_GAP: f32 = 8.0;
/// Aire mínimo entre el grupo izquierdo (chips) y el derecho: nunca se tocan.
const GROUP_MIN_GUTTER: f32 = 16.0;
/// Botón Ayuda (spec §3 H4: 96x32).
const HELP_W: f32 = 96.0;
const HELP_H: f32 = 32.0;
/// Trigger del menú de tres puntos. Spec §3 F5 dice 28x28; el Lead fijó 38,4x32
/// (divergencia documentada en el reporte: se sigue al Lead).
const DOTS_W: f32 = 38.4;
const DOTS_H: f32 = 32.0;
/// Aviso de update: Plate de 32 pt de alto (spec §3 H5).
const NOTICE_H: f32 = 32.0;
/// Ancho del aviso compacto: icono Info 20 px dentro de un target de 28
/// (spec §3 H5 "sólo Icon::Info 20" + TARGET_MIN).
const NOTICE_COMPACT_W: f32 = 28.0;
/// Debajo de este ancho de header el aviso se compacta (D4 medido: 1030 pt).
const NOTICE_FULL_MIN_W: f32 = 1030.0;
/// Ancho del popup del menú ⋯ (P1 de la auditoría de copy): con 232 pt el
/// checkbox "Avisarme cuando haya una versión nueva" pedía 260 pt contra 224
/// útiles y el texto se salía del popup. 300 pt dejan 292 pt útiles.
const MENU_W: f32 = 300.0;
/// Margen interior del frame del popup (el ancho útil es MENU_W - 2*MENU_MARGIN).
const MENU_MARGIN: f32 = 4.0;
/// Label del checkbox de updates (§5: "Avisarme cuando haya una versión nueva").
const MENU_CHECK_LABEL: &str = "Avisarme cuando haya una versión nueva";

/// Alto del lockup: línea de display + línea de caption, sin item_spacing.
const LOCKUP_H: f32 = theme::size::DISPLAY_LH + theme::size::CAPTION_LH;

/// Centro de tinta del wordmark Cinzel relativo a su ancla (medido con PIL en
/// la captura real: la tinta cae 1,2 pt por encima del centro del galley). El
/// wordmark es el ancla vertical del panel: su tinta queda en el centro de los
/// 64 pt (D1), +-1 px.
const WORDMARK_INK_DY: f32 = 1.2;
/// Centro de tinta de la tagline relativo al centro de la fila: 63 px físicos
/// (50,4 pt) con ppp 1,25; menos el sesgo de tinta de Lato (1,2 pt) => 17,2 pt
/// desde el centro de la fila. Así la fila de 45 pt la contiene entera (H2).
const TAGLINE_INK_DY: f32 = 17.2;

/// Aire entre el borde izquierdo del Plate del aviso y el icono Info (H5).
const NOTICE_PAD_L: f32 = 10.0;
/// Aire icono -> texto dentro del Plate del aviso.
const NOTICE_GAP: f32 = 6.0;
/// Aire texto -> borde derecho del Plate: el cap 9-slice de title_plate ocupa
/// ~15,5 pt desde el borde, así que 16 pt deja el texto fuera del ornamento.
const NOTICE_PAD_R: f32 = 16.0;
/// Canvas físico del icono Info del aviso (H5).
const NOTICE_ICON_PX: f32 = 16.0;

// ---------------------------------------------------------------------------
// Layout puro (testeable sin GPU): el aviso nunca se superpone con los chips
// ---------------------------------------------------------------------------

/// Anchos naturales (pt) que consume cada bloque del header.
#[derive(Clone, Copy, Debug)]
struct HeaderWidths {
    lockup: f32,
    presets_label: f32,
    chips: f32,
    notice_full: f32,
}

/// Modo del aviso de actualización según el ancho disponible (H4/D4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NoticeMode {
    /// Plate con icono + texto "Actualización vX".
    Full,
    /// Sólo icono con tooltip (target 28).
    Compact,
    /// No hay update (o no entra ni el icono): no se reserva espacio.
    Hidden,
}

/// Rectángulos ya resueltos del header.
#[derive(Clone, Copy, Debug)]
struct HeaderLayout {
    /// Caja útil: panel recortado por PAD_X y alto ROW_H, centrada.
    row: Rect,
    sparkle: Rect,
    lockup: Rect,
    presets_label: Rect,
    chips: Rect,
    notice: Rect,
    help: Rect,
    dots: Rect,
    notice_mode: NoticeMode,
    show_presets_label: bool,
    /// Los chips que no entran se recortan con el clip del header (no se pintan
    /// fuera de la caja); sólo pasa con anchos menores al mínimo de ventana.
    #[allow(dead_code)]
    chips_clipped: bool,
}

/// Resuelve el layout del header para un ancho dado.
///
/// Reglas:
/// 1. aviso completo sólo con row.width() >= NOTICE_FULL_MIN_W y si entra;
/// 2. si no entra el completo, aviso compacto (icono);
/// 3. si aún no entra, se oculta la caption PRESETS (misma info en los chips);
/// 4. último recurso (ya por debajo de la ventana mínima 860): se recortan chips.
fn header_layout(row: Rect, w: HeaderWidths, sparkle_pt: f32, has_update: bool) -> HeaderLayout {
    let left = |show_label: bool| -> f32 {
        sparkle_pt
            + GAP_SPARKLE
            + w.lockup
            + GAP_LOCKUP
            + if show_label {
                w.presets_label + GAP_LABEL
            } else {
                0.0
            }
            + w.chips
    };
    let right_no_notice = HELP_W + GROUP_GAP + DOTS_W;
    let right_full = w.notice_full + GROUP_GAP + right_no_notice;
    let right_compact = NOTICE_COMPACT_W + GROUP_GAP + right_no_notice;
    let avail = row.width();

    let mut show_presets_label = true;
    let mut chips_clipped = false;
    // El umbral de D4 está medido en ancho de VENTANA (1280/960/860), no en el
    // ancho útil (ventana - 2*PAD_X): se compara con el ancho de la fila más los
    // dos paddings para que "a <1030 se compacta" valga literalmente.
    let window_w = avail + 2.0 * PAD_X;
    let notice_mode = if !has_update {
        NoticeMode::Hidden
    } else if window_w >= NOTICE_FULL_MIN_W && left(true) + right_full + GROUP_MIN_GUTTER <= avail {
        NoticeMode::Full
    } else if left(true) + right_compact + GROUP_MIN_GUTTER <= avail {
        NoticeMode::Compact
    } else if left(false) + right_compact + GROUP_MIN_GUTTER <= avail {
        show_presets_label = false;
        NoticeMode::Compact
    } else {
        show_presets_label = false;
        if left(false) + right_no_notice + GROUP_MIN_GUTTER <= avail {
            NoticeMode::Hidden
        } else {
            chips_clipped = true;
            NoticeMode::Hidden
        }
    };

    let cy = row.center().y;
    let sparkle = Rect::from_min_size(
        Pos2::new(row.left(), cy - sparkle_pt * 0.5),
        Vec2::splat(sparkle_pt),
    );
    let lockup = Rect::from_min_size(
        Pos2::new(sparkle.right() + GAP_SPARKLE, cy - LOCKUP_H * 0.5),
        Vec2::new(w.lockup, LOCKUP_H),
    );
    let mut x = lockup.right() + GAP_LOCKUP;
    let label_w = if show_presets_label {
        w.presets_label
    } else {
        0.0
    };
    let presets_label = Rect::from_min_size(
        Pos2::new(x, cy - theme::size::MICRO_LH * 0.5),
        Vec2::new(label_w, theme::size::MICRO_LH),
    );
    if show_presets_label {
        x += label_w + GAP_LABEL;
    }

    let notice_w = match notice_mode {
        NoticeMode::Full => w.notice_full,
        NoticeMode::Compact => NOTICE_COMPACT_W,
        NoticeMode::Hidden => 0.0,
    };
    let dots = Rect::from_min_size(
        Pos2::new(row.right() - DOTS_W, cy - DOTS_H * 0.5),
        Vec2::new(DOTS_W, DOTS_H),
    );
    let help = Rect::from_min_size(
        Pos2::new(dots.left() - GROUP_GAP - HELP_W, cy - HELP_H * 0.5),
        Vec2::new(HELP_W, HELP_H),
    );
    let notice = Rect::from_min_size(
        Pos2::new(help.left() - GROUP_GAP - notice_w, cy - NOTICE_H * 0.5),
        Vec2::new(notice_w, NOTICE_H),
    );

    // Los chips ocupan lo que queda hasta el gutter del grupo derecho; si no
    // entran (presets de un pack enorme) se recortan en vez de tapar botones.
    let chips_limit = notice.left() - GROUP_MIN_GUTTER - x;
    let chips_w = if chips_clipped {
        chips_limit.max(0.0)
    } else {
        w.chips
    };
    let chips = Rect::from_min_size(Pos2::new(x, cy - CHIP_H * 0.5), Vec2::new(chips_w, CHIP_H));

    HeaderLayout {
        row,
        sparkle,
        lockup,
        presets_label,
        chips,
        notice,
        help,
        dots,
        notice_mode,
        show_presets_label,
        // Mismo sistema de coordenadas: los chips se salen si su borde derecho
        // pasa del gutter del aviso (antes se comparaba contra un ancho relativo).
        chips_clipped: chips_clipped || chips.right() > notice.left() - GROUP_MIN_GUTTER + 0.5,
    }
}

// ---------------------------------------------------------------------------
// Medición de textos con una fuente concreta (el display no es Lato)
// ---------------------------------------------------------------------------

fn measure_font(ui: &Ui, text: &str, font: FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), font, Color32::WHITE)
        .size()
        .x
}

fn display_font() -> FontId {
    FontId::new(theme::size::DISPLAY, theme::font::display())
}

/// Texto del aviso, ya formateado ("Actualización v1.4.0").
fn notice_text(tag: &str) -> String {
    format!("Actualización {tag}")
}

/// Hook de QA: fuerza el menú ⋯ abierto para poder capturarlo en modo
/// --screenshot (no hay inyección de clicks en la captura offscreen). Debug
/// only, igual que `qa_update_tag`.
#[cfg_attr(not(debug_assertions), allow(dead_code))]
fn qa_menu_open() -> bool {
    #[cfg(debug_assertions)]
    {
        return std::env::var("WOWC_QA_MENU").is_ok_and(|v| !v.trim().is_empty());
    }
    #[allow(unreachable_code)]
    false
}

/// Hook de QA: permite capturar el aviso de update (que en modo captura no
/// llega por red) en builds debug. No existe en release.
fn qa_update_tag() -> Option<String> {
    #[cfg(debug_assertions)]
    {
        if let Ok(tag) = std::env::var("WOWC_QA_UPDATE") {
            let tag = tag.trim().to_owned();
            if !tag.is_empty() {
                return Some(tag);
            }
        }
    }
    None
}

fn state_of(resp: &Response) -> theme::State {
    if !resp.enabled() {
        theme::State::Disabled
    } else if resp.is_pointer_button_down_on() {
        theme::State::Pressed
    } else if resp.has_focus() {
        theme::State::Focus
    } else if resp.hovered() {
        theme::State::Hover
    } else {
        theme::State::Normal
    }
}

// ---------------------------------------------------------------------------
// Header
// ---------------------------------------------------------------------------

/// Hairline inferior del header: 1 px físico DENTRO del panel, pegado al borde
/// inferior. En el borde exacto la línea queda en el límite compartido con el
/// panel de contenido (que se pinta después) y desaparece (D1).
fn header_hairline(full: Rect, ppp: f32) -> Rect {
    let px = 1.0 / ppp.max(0.1);
    Rect::from_min_max(
        Pos2::new(full.left(), full.bottom() - px),
        Pos2::new(full.right(), full.bottom()),
    )
}

impl App {
    pub(super) fn header(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        let ppp = ui.ctx().pixels_per_point();

        // Banda de piedra + hairline inferior (spec §3 H1). La línea se pinta
        // DENTRO del panel: en el borde exacto el panel de contenido (que se
        // pinta después) la tapaba (D1 de ui-pixel-verify). Mismo criterio que
        // el footer, que sí la muestra.
        theme::panel(ui.painter(), full, theme::Kind::Band, theme::State::Normal);
        ui.painter()
            .rect_filled(header_hairline(full, ppp), CornerRadius::ZERO, C::LINE);

        // --- medición de todo lo que entra en el layout ---------------------
        let wordmark = "WOW CURSORS";
        let tagline = "Cursores clásicos, un rol a la vez";
        let word_w = measure_font(ui, wordmark, display_font());
        let caption_font = font(theme::size::CAPTION, false);
        let caption_w = measure_font(ui, tagline, caption_font.clone());
        let lockup_w = word_w.max(caption_w);

        let active = self.active_preset();
        let presets = self.lib.presets.clone();
        let presets_label_w = measure_font(ui, "PRESETS", font(theme::size::MICRO, true)) + 4.0;
        let mut chips_w = 0.0f32;
        for p in &presets {
            let text_w = measure(ui, &p.label, theme::size::CHIP, true);
            let chip_w = (text_w + 24.0).max(CHIP_MIN_W).max(TARGET_MIN);
            chips_w += chip_w + CHIP_GAP;
        }
        if !presets.is_empty() {
            chips_w -= CHIP_GAP;
        }

        let tag = self.update_available.clone().or_else(qa_update_tag);
        let notice_full_w = tag
            .as_deref()
            .map(|t| {
                let text_w = measure(ui, &notice_text(t), theme::size::SMALL, false);
                NOTICE_PAD_L + theme::px(ui, NOTICE_ICON_PX) + NOTICE_GAP + text_w + NOTICE_PAD_R
            })
            .unwrap_or(0.0);

        // --- layout ---------------------------------------------------------
        let row = Rect::from_min_max(
            Pos2::new(full.left() + PAD_X, full.center().y - ROW_H * 0.5),
            Pos2::new(full.right() - PAD_X, full.center().y + ROW_H * 0.5),
        );
        let widths = HeaderWidths {
            lockup: lockup_w,
            presets_label: presets_label_w,
            chips: chips_w,
            notice_full: notice_full_w,
        };
        let lay = header_layout(row, widths, theme::px(ui, SPARKLE_PX), tag.is_some());

        // --- lockup (H1 + H2) ----------------------------------------------
        icon_at(
            ui.painter(),
            lay.sparkle.center(),
            Icon::Sparkle,
            C::GOLD,
            SPARKLE_PX,
        );
        self.paint_lockup(ui, &lay, wordmark, tagline, caption_font, lockup_w);
        a11y::label(
            ui,
            lay.lockup,
            "WoW Cursors: cursores clásicos, un rol a la vez",
            Role::Label,
        );

        // --- presets (H3): caption + chips inline, fuera del orden de Tab ---
        if lay.show_presets_label {
            let mut label_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(lay.presets_label)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            label_ui.add(Label::new(T::micro("Presets")).selectable(false));
        }
        let mut chips_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(lay.chips.expand2(Vec2::new(0.5, 0.0)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        chips_ui.spacing_mut().item_spacing.x = CHIP_GAP;
        chips_ui.set_clip_rect(lay.chips.intersect(ui.clip_rect()));
        for p in &presets {
            let selected = active.as_deref() == Some(p.id.as_str());
            if chip(&mut chips_ui, &p.label, selected, true).clicked() {
                self.apply_preset(p);
            }
        }

        // --- grupo derecho: aviso, Ayuda, menú (H4/H5/D2) -------------------
        self.paint_update_notice(ui, &lay, tag.as_deref());
        if self.paint_help(ui, &lay) {
            self.open_help(ui.ctx());
        }
        self.paint_dots_menu(ui, &lay);
    }

    /// Wordmark + tagline. El wordmark ancla vertical del panel (su tinta queda
    /// en el centro de los 64 pt, D1) y la tagline cuelga debajo dentro de la
    /// fila de 45 pt, elidida al ancho del wordmark para no desbordar (H2).
    fn paint_lockup(
        &self,
        ui: &Ui,
        lay: &HeaderLayout,
        wordmark: &str,
        tagline: &str,
        caption_font: FontId,
        lockup_w: f32,
    ) {
        let painter = ui.painter();
        let cy = lay.row.center().y;
        let word_y = cy + WORDMARK_INK_DY;
        let tag_y = cy + TAGLINE_INK_DY;

        painter.text(
            Pos2::new(lay.lockup.left(), word_y),
            Align2::LEFT_CENTER,
            wordmark,
            display_font(),
            C::GOLD,
        );
        let shown = elide(ui, tagline, theme::size::CAPTION, false, lockup_w);
        painter.text(
            Pos2::new(lay.lockup.left(), tag_y),
            Align2::LEFT_CENTER,
            &shown,
            caption_font,
            C::INFO,
        );
    }

    /// Aviso de update: Plate completo o icono + tooltip (H4/D4).
    fn paint_update_notice(&mut self, ui: &mut Ui, lay: &HeaderLayout, tag: Option<&str>) {
        let Some(tag) = tag else { return };
        match lay.notice_mode {
            NoticeMode::Hidden => {}
            NoticeMode::Compact => {
                let resp = ui.interact(
                    lay.notice,
                    ui.scope_id().with("wowc-update-notice"),
                    Sense::click(),
                );
                let st = state_of(&resp);
                theme::panel(ui.painter(), lay.notice, theme::Kind::Button, st);
                icon_at(
                    ui.painter(),
                    lay.notice.center(),
                    Icon::Info,
                    if resp.hovered() { C::TEXT } else { C::INFO },
                    20.0,
                );
                if resp.has_focus() {
                    theme::ring(ui.painter(), resp.rect);
                }
                pointer_cursor(ui, &resp);
                resp.widget_info(|| {
                    WidgetInfo::labeled(Role::Button, true, "Actualización disponible")
                });
                // §5: el aviso dice qué versión hay y cuál tenés.
                let aviso = update_notice_text(tag);
                let hint = format!("{aviso} Abrir la página de descargas");
                let resp = resp.on_hover_text(&hint);
                a11y::live(ui.ctx(), resp.id, &aviso, false);
                if resp.clicked() {
                    open_releases();
                }
            }
            NoticeMode::Full => {
                let resp = ui.interact(
                    lay.notice,
                    ui.scope_id().with("wowc-update-notice"),
                    Sense::click(),
                );
                let st = state_of(&resp);
                theme::panel(ui.painter(), lay.notice, theme::Kind::Plate, st);
                let icon_pt = theme::px(ui, 16.0);
                icon_at(
                    ui.painter(),
                    Pos2::new(
                        lay.notice.left() + 10.0 + icon_pt * 0.5,
                        lay.notice.center().y,
                    ),
                    Icon::Info,
                    C::INFO,
                    16.0,
                );
                paint_label(
                    ui.painter(),
                    Pos2::new(
                        lay.notice.left() + 10.0 + icon_pt + 6.0,
                        lay.notice.center().y,
                    ),
                    Align2::LEFT_CENTER,
                    &notice_text(tag),
                    theme::size::SMALL,
                    false,
                    C::INFO,
                );
                if resp.has_focus() {
                    theme::ring(ui.painter(), resp.rect);
                }
                pointer_cursor(ui, &resp);
                let aviso = update_notice_text(tag);
                resp.widget_info(|| WidgetInfo::labeled(Role::Link, true, aviso.clone()));
                let resp = resp.on_hover_text("Abrir la página de descargas");
                a11y::live(ui.ctx(), resp.id, &aviso, false);
                if resp.clicked() {
                    open_releases();
                }
            }
        }
    }

    /// Botón "Ayuda" (H5): secundario 96x32 con Icon::Help 20 px.
    fn paint_help(&self, ui: &mut Ui, lay: &HeaderLayout) -> bool {
        let mut help_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(lay.help)
                .layout(Layout::left_to_right(Align::Center)),
        );
        let resp = button(
            &mut help_ui,
            Btn::new("Ayuda").icon(Icon::Help).h(HELP_H).min_w(HELP_W),
        );
        let resp = resp.on_hover_text("Ayuda (F1)");
        resp.clicked()
    }

    /// Trigger del menú de tres puntos (D2): 38,4x32, icono Dots, mismo popup.
    fn paint_dots_menu(&mut self, ui: &mut Ui, lay: &HeaderLayout) {
        let rect = theme::snap_rect(lay.dots, ui.ctx().pixels_per_point());
        let resp = ui.interact(rect, ui.scope_id().with("wowc-dots"), Sense::click());
        let st = state_of(&resp);
        theme::panel(ui.painter(), rect, theme::Kind::Button, st);
        icon_at(
            ui.painter(),
            rect.center(),
            Icon::Dots,
            if resp.hovered() || resp.has_focus() {
                C::TEXT
            } else {
                C::MUTED
            },
            20.0,
        );
        if resp.has_focus() {
            theme::ring(ui.painter(), resp.rect);
        }
        pointer_cursor(ui, &resp);
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Más opciones"));
        let resp = resp.on_hover_text("Más opciones");

        let popup = Popup::menu(&resp)
            .align(RectAlign::BOTTOM_END)
            .gap(4.0)
            .width(MENU_W)
            .frame(
                Frame::NONE
                    .fill(C::SURFACE)
                    .stroke(Stroke::new(1.0, C::LINE_CONTROL))
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(MENU_MARGIN)
                    .shadow(C::soft_shadow()),
            );
        // En QA (debug) el menú puede forzarse abierto; en uso normal lo abre el click.
        #[cfg(debug_assertions)]
        let popup = if qa_menu_open() {
            popup.open(true)
        } else {
            popup
        };
        popup.show(|ui| self.more_menu(ui));
    }

    /// Items del menú (mismo popup y acciones que la v1.3.0, más releases).
    fn more_menu(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 0.0;
        if menu_row(ui, "Importar…").clicked() {
            // v14-import: abre el diálogo nativo (open_import_dialog) y, si el
            // usuario elige un cursor, lo importa; cancelar no cambia el status.
            self.open_import_dialog(ui.ctx());
            ui.close();
        }
        if menu_row(ui, "Abrir carpeta de cursores").clicked() {
            open_cursors_folder();
            ui.close();
        }
        if menu_row(ui, "Descargar la última versión").clicked() {
            open_releases();
            ui.close();
        }
        menu_separator(ui);
        if menu_row(ui, "Reparar archivos").clicked() {
            self.do_repair();
            ui.close();
        }
        if menu_row(ui, "Buscar actualizaciones ahora").clicked() {
            self.start_update_check();
            ui.close();
        }
        menu_separator(ui);
        let mut check = self.cfg.check_updates;
        if checkbox(ui, &mut check, MENU_CHECK_LABEL).clicked() {
            let prev = self.cfg.check_updates;
            self.cfg.check_updates = check;
            if let Err(e) = assets::try_save_config(&self.cfg) {
                self.cfg.check_updates = prev;
                self.status =
                    format!("No pude guardar la preferencia: {e}. El tilde volvió a como estaba.");
                self.status_kind = Status::Err;
            } else {
                self.status_kind = Status::Idle;
            }
        }
    }
}

/// Fila del popup: alto 28, hover RAISED, tick dorado de 2 px a la izquierda.
fn menu_row(ui: &mut Ui, label: &str) -> Response {
    let h = 28.0;
    let w = ui.available_width().max(TARGET_MIN);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let rect = theme::snap_rect(rect, ui.ctx().pixels_per_point());
    let hovered = resp.hovered() || resp.has_focus();
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, C::RAISED);
    }
    if hovered {
        let tick = Rect::from_min_size(
            Pos2::new(rect.left() + 2.0, rect.top() + 6.0),
            Vec2::new(2.0, rect.height() - 12.0),
        );
        ui.painter().rect_filled(tick, CornerRadius::ZERO, C::GOLD);
    }
    // El label se elide si no entra (antes se dibujaba fuera del popup): el
    // tooltip conserva el texto completo cuando pasa.
    let max_label_w = (rect.width() - 12.0 - 8.0).max(0.0);
    let painted = elide(ui, label, theme::size::SMALL, false, max_label_w);
    paint_label(
        ui.painter(),
        Pos2::new(rect.left() + 12.0, rect.center().y),
        Align2::LEFT_CENTER,
        &painted,
        theme::size::SMALL,
        false,
        if hovered { C::TEXT } else { C::TEXT_2 },
    );
    if resp.has_focus() {
        theme::ring(ui.painter(), rect);
    }
    pointer_cursor(ui, &resp);
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    if painted != label {
        resp.on_hover_text(label)
    } else {
        resp
    }
}

/// Separador de 1 px con 4 pt de aire a cada lado.
fn menu_separator(ui: &mut Ui) {
    ui.add_space(4.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    theme::hairline(ui.painter(), rect, C::LINE);
    ui.add_space(4.0);
}

// ---------------------------------------------------------------------------
// Comandos externos (sin cambios de comportamiento de la v1.3.0)
// ---------------------------------------------------------------------------

pub(super) fn open_external(target: &str) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", target])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(target).spawn();
    }
}

pub(super) fn open_releases() {
    open_external(&format!("https://github.com/{}/releases/latest", REPO));
}

pub(super) fn open_cursors_folder() {
    open_external(&winsys::cursors_dir().display().to_string());
}

/// Versión actual de la app tal como se muestra en el copy ("v1.4.0").
fn current_version() -> String {
    format!("v{}", env!("CARGO_PKG_VERSION"))
}

/// Texto único del aviso de update (§5): dice qué versión hay y cuál tenés.
fn update_notice_text(tag: &str) -> String {
    format!(
        "Hay una versión nueva: {tag}. Tenés la {}.",
        current_version()
    )
}

impl App {
    /// Preset cuyos roles coinciden exactamente con la config actual.
    pub(super) fn active_preset(&self) -> Option<String> {
        self.lib
            .presets
            .iter()
            .find(|p| {
                !p.assign.is_empty()
                    && p.assign
                        .iter()
                        .all(|(role, cursor)| self.cfg.assign.get(role) == Some(cursor))
            })
            .map(|p| p.id.clone())
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn test_widths() -> HeaderWidths {
        HeaderWidths {
            lockup: 195.0,
            presets_label: 54.0,
            chips: 272.0,
            notice_full: 170.0,
        }
    }

    /// Caja útil para un ancho total de ventana (header de 64, fila de 45).
    fn row_for(width: f32) -> Rect {
        Rect::from_min_max(
            Pos2::new(PAD_X, 32.0 - ROW_H * 0.5),
            Pos2::new(width - PAD_X, 32.0 + ROW_H * 0.5),
        )
    }

    fn layout_at(width: f32) -> HeaderLayout {
        header_layout(row_for(width), test_widths(), 16.0, true)
    }

    #[test]
    fn el_aviso_se_compacta_debajo_de_1030() {
        assert_eq!(layout_at(1280.0).notice_mode, NoticeMode::Full);
        assert_eq!(layout_at(1030.0).notice_mode, NoticeMode::Full);
        assert_eq!(layout_at(1029.0).notice_mode, NoticeMode::Compact);
        assert_eq!(layout_at(960.0).notice_mode, NoticeMode::Compact);
        assert_eq!(layout_at(860.0).notice_mode, NoticeMode::Compact);
    }

    #[test]
    fn a_860_el_aviso_no_se_superpone_con_los_chips() {
        let lay = layout_at(860.0);
        assert!(lay.show_presets_label);
        assert!(!lay.chips_clipped);
        assert!(
            lay.chips.right() + GROUP_MIN_GUTTER <= lay.notice.left(),
            "chips {:?} vs aviso {:?}",
            lay.chips,
            lay.notice
        );
        assert!(lay.notice.right() + GROUP_GAP <= lay.help.left());
        assert!(lay.help.right() + GROUP_GAP <= lay.dots.left());
        assert!((lay.dots.right() - lay.row.right()).abs() < 0.01);
    }

    #[test]
    fn los_grupos_nunca_se_tocan_en_los_tamanos_objetivo() {
        for w in [860.0, 960.0, 1100.0, 1280.0, 1600.0] {
            let lay = layout_at(w);
            if lay.notice_mode != NoticeMode::Hidden {
                assert!(
                    lay.chips.right() + GROUP_MIN_GUTTER <= lay.notice.left(),
                    "solape a {w}"
                );
            }
            assert!(lay.notice.right() <= lay.help.left());
            assert!(lay.help.right() <= lay.dots.left());
            assert!(lay.row.contains_rect(lay.dots));
            assert!(lay.row.contains_rect(lay.help));
            assert!(lay.row.contains_rect(lay.chips));
        }
    }

    #[test]
    fn sin_update_no_se_reserva_espacio_del_aviso() {
        let lay = header_layout(row_for(860.0), test_widths(), 16.0, false);
        assert_eq!(lay.notice_mode, NoticeMode::Hidden);
        assert!(lay.notice.width() == 0.0);
        assert!(lay.chips.right() + GROUP_MIN_GUTTER <= lay.help.left());
    }

    #[test]
    fn el_lockup_queda_centrado_vertical_en_la_fila_de_45() {
        for w in [860.0, 960.0, 1280.0] {
            let lay = layout_at(w);
            assert!((lay.lockup.center().y - 32.0).abs() < 0.01, "lockup a {w}");
            assert!((lay.chips.center().y - 32.0).abs() < 0.01);
            assert!((lay.help.center().y - 32.0).abs() < 0.01);
            assert!((lay.dots.center().y - 32.0).abs() < 0.01);
        }
    }

    #[test]
    fn la_fila_de_45_esta_centrada_en_el_panel_de_64() {
        let full = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 64.0));
        let row = Rect::from_min_max(
            Pos2::new(full.left() + PAD_X, full.center().y - ROW_H * 0.5),
            Pos2::new(full.right() - PAD_X, full.center().y + ROW_H * 0.5),
        );
        assert!(((row.top() - full.top()) - (full.bottom() - row.bottom())).abs() < 0.01);
        assert!((row.center().y - 32.0).abs() < 0.01);
    }

    #[test]
    fn con_presets_gigantes_se_recortan_chips_en_vez_de_tapar_botones() {
        let widths = HeaderWidths {
            chips: 900.0,
            ..test_widths()
        };
        let lay = header_layout(row_for(860.0), widths, 16.0, true);
        assert!(lay.chips_clipped);
        assert!(lay.chips.right() <= lay.help.left());
        assert!(!lay.show_presets_label);
    }

    #[test]
    fn el_texto_del_aviso_incluye_la_version() {
        assert_eq!(notice_text("v1.4.0"), "Actualización v1.4.0");
    }

    #[test]
    fn el_texto_del_aviso_dice_que_version_tenes() {
        assert_eq!(
            update_notice_text("v1.4.0"),
            format!(
                "Hay una versión nueva: v1.4.0. Tenés la v{}.",
                env!("CARGO_PKG_VERSION")
            )
        );
    }

    /// D1: la hairline inferior tiene que quedar 1 px físico DENTRO del panel;
    /// en el borde exacto el panel de contenido la tapa al pintarse después.
    #[test]
    fn la_hairline_del_header_queda_dentro_del_panel() {
        let full = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 64.0));
        for ppp in [1.0, 1.25, 1.5, 2.0] {
            let hair = header_hairline(full, ppp);
            assert!((hair.height() - 1.0 / ppp).abs() < 1e-4, "alto a ppp {ppp}");
            assert!(
                (hair.bottom() - full.bottom()).abs() < 1e-4,
                "la línea no toca el borde inferior a ppp {ppp}"
            );
            assert!(
                hair.top() > full.top(),
                "la línea salió del panel a ppp {ppp}"
            );
            // Ocupa exactamente la última fila de píxeles físicos del panel: ni
            // media fila en el panel vecino, ni dos filas.
            let top_px = (hair.top() * ppp).round() as i32;
            let bottom_px = (hair.bottom() * ppp).round() as i32;
            assert_eq!(bottom_px - top_px, 1, "no es 1 px físico a ppp {ppp}");
            assert_eq!(
                bottom_px,
                (full.bottom() * ppp).round() as i32,
                "la fila no es la última del panel a ppp {ppp}"
            );
        }
    }

    /// P1: el popup de 300 pt tiene que entrar a 860 de ancho (el trigger ⋯ está
    /// pegado al borde derecho, así que el popup crece hacia la izquierda).
    #[test]
    fn el_popup_del_menu_entra_a_860() {
        const ANCHO_MIN: f32 = 860.0;
        let right = ANCHO_MIN - PAD_X;
        assert!(
            right - MENU_W >= 0.0,
            "el popup de {MENU_W} pt no entra desde x={right}"
        );
        // Verificado en tiempo de compilación: 300 pt caben en el contenido de 860.
        const { assert!(MENU_W <= ANCHO_MIN - 2.0 * PAD_X) };
        assert!(
            (MENU_W - 300.0).abs() < 0.01,
            "el ancho quedó fuera de spec"
        );
    }

    /// P1: con el popup de 232 pt el checkbox de updates medía ~260 pt contra
    /// 224 útiles (texto 231,2 pt medido con PIL + caja); con 300 pt entra.
    #[test]
    fn el_checkbox_de_updates_entra_en_el_popup_nuevo() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut requisito = 0.0f32;
        let mut util = 0.0f32;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let text_w = measure(ui, MENU_CHECK_LABEL, theme::size::COMPACT, false);
            let box_pt = theme::px(ui, 16.0);
            // Misma fórmula que widgets::checkbox: pad 4 + caja + gap 8 + texto + pad 4.
            requisito = 4.0 + box_pt + 8.0 + text_w + 4.0;
            util = MENU_W - 2.0 * MENU_MARGIN;
        });
        // Sin backend de texturas, egui paniquea si se dropea el delta sin aplicar.
        out.textures_delta.clear();
        assert!(
            requisito <= util,
            "el checkbox pide {requisito} pt y el popup deja {util} pt"
        );
        // Prueba de regresión: el ancho viejo de 232 no alcanzaba.
        assert!(
            requisito > 232.0 - 2.0 * MENU_MARGIN,
            "si el texto entraba en 232, este test ya no protege la regresión (pide {requisito})"
        );
    }
}
