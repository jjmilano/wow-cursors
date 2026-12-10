//! Modelo de layout unico y verificado de la UI (v1.4.0).
//!
//! Fuente de verdad de la reticula: breakpoints de paneles, alto del chrome,
//! ancho interno del picker y columnas de grilla y estante. Congelado por
//! `preview/ui/design/V14-SPEC.md` §4. `ui/mod.rs` lo usa para rail, detalle
//! y footer; picker/rail/detalle/footer consumen [`grid`], [`recs`],
//! [`grid_cell_x`], [`grid_cell_w`], [`snap`], [`stroke`] y [`space`].
//!
//! Reglas (§4):
//! - inner del picker = `W - rail - detalle - 2*12` (margenes del panel
//!   central) `- 10` (los que reserva `ScrollStyle::solid`) = `W - rail -
//!   detalle - 34`;
//! - grilla: `cols = clamp(floor((inner+8)/112), 1, 4)` y
//!   `tile_w = (inner - 8*(cols-1)) / cols`, sin redondear (la tabla §4 pide
//!   127,5 a 1280); si `tile_w > 196` y `cols < 4` se suma una columna solo
//!   si la nueva celda queda `>= 104` (a 860 no sube: 103 < 104);
//! - estante: `n = clamp(floor((inner-4)/140), 1, 3)` y
//!   `cw = clamp((inner - 12 - 8*(n-1)) / n, 132, 196)`: 12 pt de gutter
//!   siempre reservados (scroll horizontal) y al menos una tarjeta entera;
//! - breakpoints: rail/detalle compactos si `W < 1180`; footer de dos filas
//!   si `W < 1120` (58 -> 90); ventana minima 860x540;
//! - presupuesto vertical (D2): al alto del panel (§4 lo deja en
//!   `total_h - 64 - footer - 2*8`) se le descuenta el stack fijo P1-P3 para
//!   obtener el cuerpo scrolleable; si ese cuerpo no alcanza para el estante
//!   completo + una fila de grilla (`< 334`) el estante se colapsa en un
//!   header accionable y si no se toma la ruta exacta del §4;
//! - bordes de celda (D3): la grilla snapea cada borde una sola vez
//!   ([`grid_cell_bounds`]); con el resto exacto de `grid_cell_w` la ultima
//!   celda cierra en el borde del inner sin el corte de 1,5/2,5 px del doble
//!   snap.
//!
//! Los valores se snapean a pixel fisico al pintar ([`snap`] o
//! `theme::snap`); aca se devuelven las medidas exactas de la formula.
#![allow(dead_code)] // API que consumen picker/rail/detalle/footer (ola 2)

use crate::theme::{self, metrics as M};
use eframe::egui;

// ---------------------------------------------------------------------------
// Breakpoints (§4)
// ---------------------------------------------------------------------------

/// Debajo de este ancho el rail y el detalle usan sus medidas compactas.
pub const BP_COMPACT: f32 = 1180.0;
/// Debajo de este ancho el footer pasa a dos filas (58 -> 90).
pub const BP_FOOTER_2ROW: f32 = 1120.0;
/// Debajo de este ancho de picker las tabs de categoria se compactan (§4).
pub const BP_TABS_COMPACT: f32 = 620.0;
/// Debajo de este ancho de picker se oculta el sufijo "para {rol}" (§4).
pub const BP_ROLE_SUFFIX: f32 = 240.0;

// ---------------------------------------------------------------------------
// Picker (§4): margenes del panel central + reserva del scrollbar solid
// ---------------------------------------------------------------------------

/// Margen lateral de cada lado del panel central (2*12 en el inner).
pub const PICKER_MARGIN_X: f32 = M::GUTTER;
/// Ancho que reserva `ScrollStyle::solid` dentro del picker (§4: 10).
pub const PICKER_SCROLL_GUTTER: f32 = 10.0;
/// Lo que se descuenta de `W - rail - detalle` para obtener el inner: 34.
pub const PICKER_INSET: f32 = 2.0 * PICKER_MARGIN_X + PICKER_SCROLL_GUTTER;

// ---------------------------------------------------------------------------
// Grilla y estante (§4)
// ---------------------------------------------------------------------------

/// Gap entre celdas (reticula base 4/8/12/16/24).
pub const GAP: f32 = 8.0;
/// Ancho base de la grilla: `cols = floor((inner+8)/112)`.
pub const GRID_BASE_W: f32 = 112.0;
/// Ancho minimo de celda: por debajo no se suma la columna extra.
pub const GRID_MIN_W: f32 = 104.0;

/// Ancho base del estante: `n = floor((inner-4)/140)`.
pub const SHELF_BASE_W: f32 = 140.0;
/// Corrimiento de la formula de columnas del estante (§4: `inner - 4`).
pub const SHELF_LEAD: f32 = 4.0;

/// Stroke normal: 1 px fisico (0,8 pt).
pub const STROKE_NORMAL_PT: f32 = 0.8;
/// Stroke de seleccion/underline/focus: 2 px fisicos (1,6 pt).
pub const STROKE_SELECTED_PT: f32 = 1.6;

// ---------------------------------------------------------------------------
// Presupuesto vertical del picker (D2)
// ---------------------------------------------------------------------------
//
// §4 fija el alto del panel del picker (`total_h - 64 - footer - 16`) pero no
// descuenta el stack fijo P1-P3. A 860x540 el cuerpo queda en 258 pt y el
// estante completo mas una fila de grilla exigen 334: la primera fila se
// cortaba a 63,6 pt de 132. Estas constantes y funciones son el presupuesto
// unico; el picker las consume en lugar de repetir literales. El stack P1-P3
// conserva sus medidas en todas las ventanas: lo unico que cambia en la rama
// corta es que el estante se colapsa.

/// Margen vertical del panel central (8 arriba + 8 abajo, `ui/mod.rs`).
pub const PICKER_PAD_Y: f32 = 8.0;
/// Alto del header del picker (P1).
pub const PICKER_TITLE_H: f32 = 20.0;
/// Alto del campo de busqueda (P2).
pub const PICKER_SEARCH_H: f32 = 36.0;
/// Alto de las tabs de categoria (P3) en modo normal.
pub const PICKER_TABS_H: f32 = 32.0;
/// Alto de las tabs de categoria (P3) en modo compacto (inner < 620).
pub const PICKER_TABS_H_COMPACT: f32 = 28.0;
/// Gaps del stack fijo: header->busqueda (8), busqueda->tabs (10) y
/// tabs->cuerpo (10).
pub const PICKER_GAP_S: f32 = GAP;
pub const PICKER_GAP_M: f32 = 10.0;
/// Gap entre bloques del cuerpo: estante->grilla (14).
pub const PICKER_GAP_L: f32 = 14.0;
/// Alto de un header de seccion del cuerpo (P4 estante / P5 grilla).
pub const SECTION_HEAD_H: f32 = 20.0;
/// Alto del header accionable que resume el estante colapsado (D2).
pub const SECTION_ACTION_HEAD_H: f32 = 28.0;

/// Alto del stack fijo P1-P3 (titulo + busqueda + tabs + gaps).
///
/// 112 con tabs compactas (860) y 116 con tabs normales (960/1280).
pub fn picker_stack_h(tabs_compact: bool) -> f32 {
    let tabs = if tabs_compact {
        PICKER_TABS_H_COMPACT
    } else {
        PICKER_TABS_H
    };
    PICKER_TITLE_H + PICKER_GAP_S + PICKER_SEARCH_H + PICKER_GAP_M + tabs + PICKER_GAP_M
}

/// Alto del panel del picker: `total_h - header 64 - footer - 2*8` (§4).
pub fn picker_panel_h(total_h: f32, footer_h: f32) -> f32 {
    (total_h - M::HEADER_H - footer_h - 2.0 * PICKER_PAD_Y).max(0.0)
}

/// Alto del cuerpo scrolleable a partir del alto de panel real
/// (`Ui::available_height` al entrar al picker): panel menos stack fijo.
pub fn picker_body_h_from_panel(panel_h: f32, tabs_compact: bool) -> f32 {
    (panel_h - picker_stack_h(tabs_compact)).max(0.0)
}

/// Alto del cuerpo scrolleable: panel menos stack fijo.
pub fn picker_body_h(total_h: f32, footer_h: f32, tabs_compact: bool) -> f32 {
    picker_body_h_from_panel(picker_panel_h(total_h, footer_h), tabs_compact)
}

/// Alto minimo del cuerpo para ver el estante completo mas una fila de grilla.
///
/// header estante 20 + 8 + tarjeta 132 + 14 + header grilla 20 + 8 + fila 132.
pub fn picker_shelf_budget_h() -> f32 {
    2.0 * SECTION_HEAD_H + 2.0 * GAP + PICKER_GAP_L + 2.0 * M::CARD_H
}

/// Si el cuerpo es tan corto que el estante debe colapsarse (D2).
///
/// A 860x540: cuerpo 258 < 334 -> colapsado. A 960x640 (358) y 1280x800
/// (550) el estante entra completo y se usa la ruta exacta del §4.
pub fn picker_collapse_shelf(body_h: f32) -> bool {
    body_h < picker_shelf_budget_h()
}

/// Alto del cuerpo corto con el estante colapsado: header accionable mas
/// header de grilla mas una fila de tarjeta.
///
/// 28 + 8 + 20 + 8 + 132 = 196 <= 258 (860): la primera fila de la grilla
/// entra completa y el resto queda para el scroll.
pub fn picker_collapsed_content_h() -> f32 {
    SECTION_ACTION_HEAD_H + GAP + SECTION_HEAD_H + GAP + M::CARD_H
}

// ---------------------------------------------------------------------------
// Layout resuelto
// ---------------------------------------------------------------------------

/// Layout resuelto para el tamano de ventana, en puntos logicos.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// `W < BP_COMPACT`: rail 300 / detalle 312.
    pub compact: bool,
    /// `W < BP_FOOTER_2ROW`: footer de dos filas.
    pub footer_2row: bool,
    /// Ancho del rail.
    pub rail_w: f32,
    /// Ancho del panel de detalle.
    pub detail_w: f32,
    /// Alto del footer.
    pub footer_h: f32,
    /// Ancho del panel central (ventana menos rail y detalle).
    pub picker_w: f32,
    /// Inner del picker: `picker_w - PICKER_INSET`. Es la columna "inner" de
    /// la tabla §4 y el valor que esperan [`grid`] y [`recs`].
    pub picker_inner: f32,
}

/// Resuelve el layout de una ventana de `total_w` x `total_h` puntos.
///
/// `total_h` no interviene: §4 no define reglas verticales (el alto lo
/// reparten los paneles y el contenido scrollea). Se acepta por simetria y
/// para futuras reglas verticales.
pub fn layout(total_w: f32, total_h: f32) -> Layout {
    let _ = total_h;
    let compact = total_w < BP_COMPACT;
    let footer_2row = total_w < BP_FOOTER_2ROW;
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
    let picker_w = (total_w - rail_w - detail_w).max(0.0);
    Layout {
        compact,
        footer_2row,
        rail_w,
        detail_w,
        footer_h: if footer_2row {
            M::FOOTER_H_TWO_ROWS
        } else {
            M::FOOTER_H
        },
        picker_w,
        picker_inner: (picker_w - PICKER_INSET).max(0.0),
    }
}

// ---------------------------------------------------------------------------
// Grilla
// ---------------------------------------------------------------------------

fn grid_tile_w(inner_w: f32, cols: usize) -> f32 {
    (inner_w - GAP * (cols as f32 - 1.0)) / cols as f32
}

/// Columnas y ancho exacto de celda para un inner de picker (§4).
///
/// Devuelve el ancho crudo de la formula (sin redondear): la tabla §4 exige
/// 127,5 pt a 1280. El snap a pixel fisico lo hace el picker al pintar.
pub fn grid(inner_w: f32) -> (usize, f32) {
    let base = ((inner_w + GAP) / GRID_BASE_W).floor();
    let mut cols = (base as i32).clamp(1, 4) as usize;
    let mut tile_w = grid_tile_w(inner_w, cols);
    // Bonus de §4: si la celda queda demasiado ancha, probar una columna mas.
    // Solo vale si la candidata sigue siendo usable (>= 104); si no, se deja
    // la grilla ancha (a 860: 214 pasa a 103 y no se sube).
    if tile_w > M::SHELF_MAX_W && cols < 4 {
        let next = grid_tile_w(inner_w, cols + 1);
        if next >= GRID_MIN_W {
            cols += 1;
            tile_w = next;
        }
    }
    (cols, tile_w.max(1.0))
}

/// X (relativa al inicio del inner) de la celda `i` de la grilla.
///
/// `i` se limita a la ultima columna. La ultima celda de [`grid_cell_w`]
/// toma el resto exacto para que el borde derecho caiga en `inner_w`.
pub fn grid_cell_x(inner_w: f32, i: usize) -> f32 {
    let (cols, cell) = grid(inner_w);
    i.min(cols.saturating_sub(1)) as f32 * (cell + GAP)
}

/// Ancho de la celda `i`: la ultima toma el resto exacto hasta el borde.
pub fn grid_cell_w(inner_w: f32, i: usize) -> f32 {
    let (cols, cell) = grid(inner_w);
    if i + 1 >= cols {
        (inner_w - grid_cell_x(inner_w, i)).max(0.0)
    } else {
        cell
    }
}

/// Bordes X snapeados (coordenadas absolutas) de la celda `i` de la grilla.
///
/// Snapea cada borde una sola vez. Las celdas intermedias conservan la
/// geometria §4 ya snapeada (ancho ajustado a pixel y gap de 8 pt:
/// `snap(origin + i * (cell + GAP))`), asi que 1280/960 no mueven ni un pixel
/// fuera de la ultima celda; la ultima cierra en `snap(origin_x + inner_w)`
/// absorbiendo el resto exacto del inner. Antes se snapeaban posicion y ancho
/// por separado y la grilla quedaba corta 1,5 px a 1280 y 2,5 px a 960 (D3).
pub fn grid_cell_bounds(ppp: f32, origin_x: f32, inner_w: f32, i: usize) -> (f32, f32) {
    let (cols, cell) = grid(inner_w);
    let cell = snap(ppp, cell);
    let i = i.min(cols.saturating_sub(1));
    let left = snap(ppp, origin_x + i as f32 * (cell + GAP));
    let right = if i + 1 >= cols {
        snap(ppp, origin_x + inner_w)
    } else {
        snap(ppp, left + cell)
    };
    (left, right)
}

// ---------------------------------------------------------------------------
// Estante
// ---------------------------------------------------------------------------

/// Tarjetas enteras y ancho de tarjeta del estante para un inner de picker.
///
/// `n` no depende de la cantidad de recientes: el picker dibuja
/// `min(items, n)`. Siempre reserva 12 pt de gutter a la derecha.
#[allow(clippy::manual_clamp)] // max/min deja el piso con NaN; clamp propaga NaN
pub fn recs(inner_w: f32) -> (usize, f32) {
    let n = (((inner_w - SHELF_LEAD) / SHELF_BASE_W).floor() as i32).clamp(1, 3) as usize;
    let raw = (inner_w - M::GUTTER - GAP * (n as f32 - 1.0)) / n as f32;
    // max/min en vez de clamp: NaN cae en el minimo en lugar de propagarse.
    (n, raw.max(M::SHELF_MIN_W).min(M::SHELF_MAX_W))
}

// ---------------------------------------------------------------------------
// Detalle (§4)
// ---------------------------------------------------------------------------

/// Lo que se resta al alto interno para el bloque lateral del detalle.
pub const DETAIL_SIDE_SUB: f32 = 214.0;
/// Piso del bloque lateral del detalle.
pub const DETAIL_SIDE_MIN: f32 = 120.0;
/// Techo del bloque lateral del detalle.
pub const DETAIL_SIDE_MAX: f32 = 236.0;

/// Alto del bloque lateral del detalle: `clamp(inner_h - 214, 120, 236)` (§4).
///
/// Da 236 a 1280/960 (para que el preview no crezca sin limite) y 156 a 860,
/// que es el alto interno de 540 - header 64 - footer 90 - margenes 16 - 214.
#[allow(clippy::manual_clamp)] // max/min deja el piso con NaN; clamp propaga NaN
pub fn detail_side(inner_h: f32) -> f32 {
    (inner_h - DETAIL_SIDE_SUB)
        .max(DETAIL_SIDE_MIN)
        .min(DETAIL_SIDE_MAX)
}

// ---------------------------------------------------------------------------
// Pixeles fisicos y espaciado
// ---------------------------------------------------------------------------

/// Snapea `v` a pixel fisico: `round(v*ppp)/ppp`.
///
/// `ppp` <= 0 o NaN devuelve `v` sin tocar. Delega en `theme::snap(v, ppp)`
/// (ojo: el orden de argumentos es al reves); se mantiene aca para que el
/// modelo de layout sea puro y no dependa del `Ui`.
pub fn snap(ppp: f32, v: f32) -> f32 {
    theme::snap(v, ppp)
}

/// Stroke en puntos para que mida `max(1, round(pts*ppp))` pixeles fisicos.
///
/// `pts` 0,8 -> 1 px normal; 1,6 -> 2 px en seleccion/underline/focus.
pub fn stroke(ppp: f32, pts: f32) -> f32 {
    if !ppp.is_finite() || ppp <= 0.0 {
        return pts;
    }
    let px = (pts * ppp).round().max(1.0);
    px / ppp
}

/// Espacio vertical aditivo exacto: deja `pts` de hueco real.
///
/// `ui.add_space(n)` avanza el cursor `n` pero egui ya suma
/// `item_spacing.y` despues de cada widget, asi que el hueco visible queda en
/// `n + item_spacing.y`. Delega en `theme::space(ui, pts)`, que descuenta ese
/// extra con guard >= 0.
pub fn space(ui: &mut egui::Ui, pts: f32) {
    theme::space(ui, pts);
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// (W, rail, detalle, inner, cols, tile_w, n_estante, cw_estante).
    type CasoSpec = (f32, f32, f32, f32, usize, f32, usize, f32);

    /// Tabla §4 congelada. 168,7 y 148,7 de la tabla son 506/3 y 446/3 exactos.
    const TABLA_SPEC: [CasoSpec; 4] = [
        (1280.0, 360.0, 352.0, 534.0, 4, 127.5, 3, 506.0 / 3.0),
        (1120.0, 300.0, 312.0, 474.0, 4, 112.5, 3, 446.0 / 3.0),
        (960.0, 300.0, 312.0, 314.0, 2, 153.0, 2, 147.0),
        (860.0, 300.0, 312.0, 214.0, 1, 214.0, 1, 196.0),
    ];

    fn approx(a: f32, b: f32) {
        assert!((a - b).abs() < 0.01, "{a} != {b}");
    }

    #[test]
    fn layout_grid_cols_segun_spec() {
        for (w, rail, detail, inner, cols, tile_w, n_shelf, cw) in TABLA_SPEC {
            let l = layout(w, 800.0);
            assert_eq!(l.rail_w, rail, "rail a {w}");
            assert_eq!(l.detail_w, detail, "detalle a {w}");
            approx(l.picker_inner, inner);
            approx(l.picker_w, inner + PICKER_INSET);
            assert_eq!(grid(inner), (cols, tile_w), "grid a {w}");
            let (n, cell) = recs(inner);
            assert_eq!(n, n_shelf, "estante n a {w}");
            approx(cell, cw);
        }
    }

    #[test]
    fn layout_grid_cols_segun_spec_pasando_por_layout() {
        // Gate §7: de la ventana al inner (layout) y de ahi a las columnas.
        for (w, _rail, _detail, inner, cols, tile_w, _n, _cw) in TABLA_SPEC {
            let l = layout(w, 800.0);
            approx(l.picker_inner, inner);
            assert_eq!(grid(l.picker_inner), (cols, tile_w), "grid(layout({w}))");
        }
        // Footer de la tabla: 58 a 1280/1120 (1 fila), 90 a 960/860 (2 filas).
        let footer = [58.0, 58.0, 90.0, 90.0];
        for (caso, alto) in TABLA_SPEC.iter().zip(footer) {
            assert_eq!(layout(caso.0, caso.1).footer_h, alto, "footer a {}", caso.0);
        }
    }

    #[test]
    fn layout_breakpoints_compact() {
        for (w, compact) in [(1179.0, true), (1180.0, false), (1181.0, false)] {
            let l = layout(w, 800.0);
            assert_eq!(l.compact, compact, "compact a {w}");
            assert_eq!(l.rail_w, if compact { 300.0 } else { 360.0 }, "w {w}");
            assert_eq!(l.detail_w, if compact { 312.0 } else { 352.0 }, "w {w}");
        }
    }

    #[test]
    fn layout_breakpoints_footer() {
        for (w, dos_filas) in [(1119.0, true), (1120.0, false), (1121.0, false)] {
            let l = layout(w, 800.0);
            assert_eq!(l.footer_2row, dos_filas, "footer_2row a {w}");
            assert_eq!(l.footer_h, if dos_filas { 90.0 } else { 58.0 }, "w {w}");
        }
        // 1120 sigue siendo compacto (corte 1180) pero el footer ya es de una
        // fila (corte 1120): la tabla §4 lo confirma con rail 300 / det 312.
        let l = layout(1120.0, 640.0);
        assert!(l.compact);
        assert!(!l.footer_2row);
    }

    #[test]
    fn layout_paneles_suman_la_ventana() {
        for w in [860.0, 960.0, 1120.0, 1180.0, 1280.0, 1440.0, 1600.0] {
            let l = layout(w, 800.0);
            approx(l.rail_w + l.detail_w + l.picker_w, w);
            approx(l.picker_w - l.picker_inner, PICKER_INSET);
        }
    }

    #[test]
    fn layout_ventana_minima_860() {
        let l = layout(860.0, 540.0);
        assert!(l.compact);
        assert!(l.footer_2row);
        approx(l.picker_inner, 214.0);
        assert_eq!(l.footer_h, M::FOOTER_H_TWO_ROWS);
        assert_eq!(grid(214.0), (1, 214.0));
        assert_eq!(recs(214.0), (1, 196.0));
    }

    #[test]
    fn layout_no_depende_del_alto() {
        assert_eq!(layout(1280.0, 540.0), layout(1280.0, 2000.0));
    }

    #[test]
    fn grid_nunca_menos_de_una_columna() {
        for inner in [0.0, 1.0, 50.0, 100.0, 111.0, 112.0, 113.0, 214.0, 10_000.0] {
            let (cols, cell) = grid(inner);
            assert!((1..=4).contains(&cols), "inner {inner}: {cols} cols");
            assert!(cell >= 1.0, "inner {inner}: celda {cell}");
        }
        // Degenerado: ni NaN rompe el contrato.
        let (cols, cell) = grid(f32::NAN);
        assert_eq!(cols, 1);
        assert!(cell >= 1.0);
    }

    #[test]
    fn grid_una_columna_en_214_y_no_sube() {
        // §4 a 860: 1x214, no 2x103 (la columna extra no suma por quedar < 104).
        assert_eq!(grid(214.0), (1, 214.0));
        // Justo debajo del minimo: sigue en una columna ancha.
        assert_eq!(grid(215.0), (1, 215.0));
        // 216 ya entran 2 columnas por la base de 112: (216+8)/112 = 2.
        assert_eq!(grid(216.0), (2, 104.0));
    }

    #[test]
    fn grid_rellena_el_ancho_exacto() {
        for inner in [214.0, 314.0, 474.0, 534.0, 694.0, 854.0] {
            let (cols, cell) = grid(inner);
            approx(cols as f32 * cell + GAP * (cols as f32 - 1.0), inner);
            let last = cols - 1;
            approx(grid_cell_x(inner, last) + grid_cell_w(inner, last), inner);
            for i in 0..last {
                approx(
                    grid_cell_x(inner, i + 1),
                    grid_cell_x(inner, i) + cell + GAP,
                );
            }
        }
    }

    #[test]
    fn recs_estante_clampea_min_y_max() {
        // 860: la formula da 202 pero el maximo de tarjeta es 196.
        assert_eq!(recs(214.0), (1, 196.0));
        // Por debajo del minimo el estante igual garantiza una tarjeta entera.
        assert_eq!(recs(120.0), (1, M::SHELF_MIN_W));
        // A 1600 entran 3 columnas como maximo (no hay cuarta).
        let (n, cw) = recs(854.0);
        assert_eq!(n, 3);
        approx(cw, M::SHELF_MAX_W); // (854-12-16)/3 = 275,3 -> 196
                                    // Gutter de 12 siempre: con 3 tarjetas el ancho no toca el borde.
        let (n, cw) = recs(534.0);
        assert_eq!(n, 3);
        approx(n as f32 * cw + GAP * (n as f32 - 1.0) + M::GUTTER, 534.0);
    }

    #[test]
    fn snap_ppp() {
        approx(snap(1.0, 3.4), 3.0);
        approx(snap(1.0, 3.6), 4.0);
        approx(snap(1.25, 1.1), 0.8); // 1,375 px -> 1 px
        approx(snap(1.5, 1.0), 4.0 / 3.0); // 1,5 px -> 2 px
        approx(snap(2.0, 0.3), 0.5); // 0,6 px -> 1 px
        for ppp in [1.0, 1.25, 1.5, 2.0] {
            let v = snap(ppp, snap(ppp, 127.5));
            let px = v * ppp;
            approx(px, px.round());
            approx(v, snap(ppp, v));
        }
        // ppp invalido no toca el valor.
        assert_eq!(snap(0.0, 3.4), 3.4);
    }

    #[test]
    fn stroke_ppp() {
        for ppp in [1.0, 1.25, 1.5, 2.0] {
            for pts in [STROKE_NORMAL_PT, STROKE_SELECTED_PT] {
                let px = stroke(ppp, pts) * ppp;
                assert!(px >= 1.0 - 1e-3, "stroke {pts}pt @ {ppp}: {px} px");
                approx(px, px.round());
            }
        }
        // @125% (referencia): normal = 1 px, seleccion = 2 px exactos.
        approx(stroke(1.25, STROKE_NORMAL_PT) * 1.25, 1.0);
        approx(stroke(1.25, STROKE_SELECTED_PT) * 1.25, 2.0);
        // @100%: nunca menos de 1 px.
        approx(stroke(1.0, STROKE_NORMAL_PT), 1.0);
        approx(stroke(1.0, STROKE_SELECTED_PT), 2.0);
    }

    #[test]
    fn space_deja_el_hueco_exacto() {
        let ctx = egui::Context::default();
        let mut hueco = f32::NAN;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            ..Default::default()
        };
        ctx.run_ui(input, |ui| {
            let a = ui.label("a");
            space(ui, 8.0);
            let b = ui.label("b");
            hueco = b.rect.top() - a.rect.bottom();
        })
        .drop_without_applying_deltas();
        approx(hueco, 8.0);
    }

    #[test]
    fn detail_side_segun_spec() {
        // 1280x800: contenido 678, inner 662 -> 448, clampeado al techo.
        approx(detail_side(662.0), 236.0);
        // 960x640: contenido 486, inner 470 -> 256, tambien al techo.
        approx(detail_side(470.0), 236.0);
        // 860x540: contenido 386, inner 370 -> 156 (el valor de la spec).
        approx(detail_side(370.0), 156.0);
        // Extremos del clamp.
        approx(detail_side(0.0), DETAIL_SIDE_MIN);
        approx(detail_side(10_000.0), DETAIL_SIDE_MAX);
    }

    #[test]
    fn breakpoints_extra_segun_spec() {
        // Cortes congelados de §4 para tabs y sufijo de rol (los usan
        // picker y chrome); quedan aca para que no se dupliquen literales.
        assert_eq!(BP_TABS_COMPACT, 620.0);
        assert_eq!(BP_ROLE_SUFFIX, 240.0);
    }

    // -----------------------------------------------------------------------
    // D2 · presupuesto vertical del picker
    // -----------------------------------------------------------------------

    /// Tolerancia de medio pixel fisico: el snap puede mover cada borde hasta
    /// 1 px fisico, pero nunca debe acumularse en una celda.
    fn approx_px(a: f32, b: f32, ppp: f32) {
        let tol = 1.0 / ppp + 1e-3;
        assert!((a - b).abs() <= tol, "{a} !~ {b} (tol {tol})");
    }

    #[test]
    fn presupuesto_vertical_860() {
        // §7 / D2: a 860x540 el cuerpo debe mostrar al menos una fila completa
        // (132) y el resto va por scroll. Panel 370 - stack 112 = 258.
        let l = layout(860.0, 540.0);
        let panel = picker_panel_h(540.0, l.footer_h);
        approx(panel, 370.0);
        approx(picker_stack_h(true), 112.0);
        let body = picker_body_h(540.0, l.footer_h, true);
        approx(body, 258.0);
        assert!(picker_collapse_shelf(body), "a 860 el estante se colapsa");
        // Colapsado: header accionable 28 + 8 + header grilla 20 + 8 + fila 132.
        let collapsed = picker_collapsed_content_h();
        approx(collapsed, 196.0);
        assert!(
            collapsed <= body,
            "colapsado {collapsed} > cuerpo {body}: la fila no entra"
        );
        // Sobran 62 pt: se ve el arranque de la fila siguiente (senal de scroll).
        approx(body - collapsed, 62.0);
        // La ruta sin colapsar no entra: es la causa raiz de D2.
        approx(picker_shelf_budget_h(), 334.0);
        assert!(picker_shelf_budget_h() > body);
    }

    #[test]
    fn presupuesto_vertical_960_1280_sin_colapso() {
        // 960x640: panel 470 - stack 112 (inner 314 < 620) = cuerpo 358.
        let l960 = layout(960.0, 640.0);
        approx(picker_panel_h(640.0, l960.footer_h), 470.0);
        approx(picker_body_h(640.0, l960.footer_h, true), 358.0);
        // 1280x800: panel 662 - stack 112 (inner 534 < 620) = cuerpo 550.
        let l1280 = layout(1280.0, 800.0);
        approx(picker_panel_h(800.0, l1280.footer_h), 662.0);
        approx(picker_body_h(800.0, l1280.footer_h, true), 550.0);
        // Ambos conservan la ruta exacta del §4: estante completo + fila.
        for body in [358.0, 550.0] {
            assert!(!picker_collapse_shelf(body), "cuerpo {body} no colapsa");
            assert!(body >= picker_shelf_budget_h());
        }
        // Tabs normales (inner >= 620, p.ej. 1600): stack 116.
        approx(picker_stack_h(false), 116.0);
        // El cuerpo corto solo nace del alto, nunca del ancho: la tabla §4 de
        // rail/detalle/grilla/estante no cambia con el presupuesto vertical.
        approx(layout(1280.0, 540.0).picker_inner, 534.0);
    }

    #[test]
    fn presupuesto_vertical_usa_metricas_compartidas() {
        // Sin literales duplicados: el presupuesto espeja las metricas que
        // pintan los widgets y las tarjetas.
        use crate::ui::widgets::{SECTION_ACTION_H, SECTION_H, TAB_H, TAB_H_COMPACT};
        assert_eq!(SECTION_HEAD_H, SECTION_H);
        assert_eq!(SECTION_ACTION_HEAD_H, SECTION_ACTION_H);
        assert_eq!(PICKER_TABS_H, TAB_H);
        assert_eq!(PICKER_TABS_H_COMPACT, TAB_H_COMPACT);
        assert_eq!(M::HEADER_H, 64.0);
        // El gap tabs->cuerpo y el gap estante->grilla son los del §4.
        approx(PICKER_GAP_M, 10.0);
        approx(PICKER_GAP_L, 14.0);
    }

    // -----------------------------------------------------------------------
    // D3 · bordes exactos de celda
    // -----------------------------------------------------------------------

    #[test]
    fn grid_cell_bounds_cierra_en_el_inner() {
        // D3: cada borde se snapea una sola vez y la ultima celda cierra en el
        // borde del inner (antes quedaba 1,5 px corta a 1280 y 2,5 px a 960 por
        // snapear ancho y posicion por separado).
        for ppp in [1.0, 1.25, 1.5, 2.0] {
            for inner in [214.0, 314.0, 474.0, 534.0, 854.0] {
                // Origenes reales (margen del panel) y fraccionales (doble snap).
                for origin in [0.0, 12.0, 12.4, 300.0, 1234.6] {
                    let (cols, cell) = grid(inner);
                    let (first_l, _) = grid_cell_bounds(ppp, origin, inner, 0);
                    let (_, last_r) = grid_cell_bounds(ppp, origin, inner, cols - 1);
                    // Cierre exacto del inner y arranque exacto del origen.
                    approx(last_r, snap(ppp, origin + inner));
                    approx(first_l, snap(ppp, origin));
                    let mut prev_r = first_l;
                    for i in 0..cols {
                        let (l, r) = grid_cell_bounds(ppp, origin, inner, i);
                        // Cada borde es pixel-alineado tras un unico snap.
                        approx(l * ppp, (l * ppp).round());
                        approx(r * ppp, (r * ppp).round());
                        assert!(r > l, "celda {i} vacia (inner {inner})");
                        // El ancho no deriva: las celdas intermedias conservan
                        // el ancho §4 snapeado (+- 1 px) y la ultima absorbe el
                        // resto del inner (+- 2 px por los dos bordes snapeados).
                        if i + 1 == cols {
                            let rem = inner - grid_cell_x(inner, i);
                            assert!(
                                (r - l - rem).abs() <= 2.0 / ppp + 1e-3,
                                "ultima celda {i}: ancho {} vs resto {rem} (inner {inner})",
                                r - l
                            );
                        } else {
                            approx_px(r - l, cell, ppp);
                        }
                        if i > 0 {
                            // El gap de 8 se conserva (tolerancia de 1 px).
                            approx_px(l - prev_r, GAP, ppp);
                        }
                        prev_r = r;
                    }
                    // Sin drift: ultimo borde - primero == inner snapeado.
                    approx(
                        last_r - first_l,
                        snap(ppp, origin + inner) - snap(ppp, origin),
                    );
                }
            }
        }
    }

    #[test]
    fn grid_cell_bounds_no_mueve_las_celdas_intermedias() {
        // D3 solo toca la ultima celda: a 1280/960 las celdas intermedias
        // conservan exactamente la geometria §4 (ancho snapeado + gap de 8 pt),
        // asi que rail/detalle/inner/estante/grilla no cambian fuera de la
        // ultima celda.
        for (inner, origin, cols) in [(534.0, 736.0, 4usize), (474.0, 624.0, 4), (314.0, 624.0, 2)]
        {
            let (_, raw_cell) = grid(inner);
            let cell_w = snap(1.25, raw_cell);
            for i in 0..cols {
                let (l, r) = grid_cell_bounds(1.25, origin, inner, i);
                // Misma posicion que el layout §4 previo (allocate con ancho ya
                // snapeado + item_spacing de 8), sin corrimiento.
                approx(l, snap(1.25, origin + i as f32 * (cell_w + GAP)));
                if i + 1 < cols {
                    approx(r, snap(1.25, l + cell_w));
                } else {
                    approx(r, snap(1.25, origin + inner));
                }
            }
        }
        // 1280 (inner 534, origen 724): la ultima celda cierra en el px 1573,
        // el borde del inner esta en 1572,5 (antes quedaba en ~1570).
        approx(grid_cell_bounds(1.25, 724.0, 534.0, 3).1, 1573.0 / 1.25);
        // 960 (inner 314, origen 624): cierra en el px 1173 (borde 1172,5;
        // antes quedaba en ~1170).
        approx(grid_cell_bounds(1.25, 624.0, 314.0, 1).1, 1173.0 / 1.25);
    }

    #[test]
    fn grid_cell_bounds_clampea_a_la_ultima() {
        let ppp = 1.25;
        let (inner, origin) = (534.0, 12.4);
        let (_, last) = grid_cell_bounds(ppp, origin, inner, 3);
        for i in [4usize, 7, 99] {
            assert_eq!(grid_cell_bounds(ppp, origin, inner, i).1, last);
        }
        // El limite tambien vale con una sola columna (860).
        let (l, r) = grid_cell_bounds(ppp, 12.4, 214.0, 5);
        assert!(r > l);
        approx(r, snap(ppp, 12.4 + 214.0));
    }
}
