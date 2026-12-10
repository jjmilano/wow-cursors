//! Selector de cursores — V14-SPEC §3 (P1–P7), §4 (layout) y §5 (copy).
//!
//! Una sola anatomía de tarjeta: "tile" la comparten grilla y estante. Los
//! anchos salen de las fórmulas del §4 y no de un modelo de columnas por
//! componente (esa era la causa raíz de los bordes derechos negativos, D01).

use super::*;

use egui::scroll_area::{DragScroll, ScrollBarVisibility, ScrollSource};

// ---------------------------------------------------------------------------
// Números del picker (§4)
// ---------------------------------------------------------------------------

/// Altos y gaps del stack fijo P1–P3: única fuente en `layout` (§4 + D2).
const HEAD_H: f32 = layout::PICKER_TITLE_H;
const GAP_S: f32 = layout::PICKER_GAP_S;
const GAP_M: f32 = layout::PICKER_GAP_M;
const GAP_L: f32 = layout::PICKER_GAP_L;
/// Alto de la placa de estado vacío.
const EMPTY_H: f32 = 148.0;

impl App {
    // -----------------------------------------------------------------------
    // Picker
    // -----------------------------------------------------------------------

    pub(super) fn picker(&mut self, ui: &mut Ui) {
        // Los gaps verticales se manejan con theme::space, que descuenta
        // el item_spacing del layout.
        ui.spacing_mut().item_spacing.y = 0.0;

        // Alto real del panel (mod.rs: total - 64 - footer - 2*8). El
        // presupuesto vertical del cuerpo sale de layout.rs (D2).
        let panel_h = ui.available_height();

        let role = match self.lib.roles.get(self.sel_role) {
            Some(r) => r.clone(),
            None => {
                let inner = ui.available_width().max(160.0);
                empty_plate(
                    ui,
                    inner,
                    "La biblioteca está vacía",
                    "Importá un pack de cursores para empezar.",
                    None,
                );
                return;
            }
        };

        let role_label = role_name(&role).to_owned();
        let total = self.lib.entries.len();
        let anim = self.lib.entries.iter().filter(|e| e.animated).count();
        let wow = self.lib.entries.iter().filter(|e| e.group == "wow").count();
        let own = self
            .lib
            .entries
            .iter()
            .filter(|e| e.group == "custom")
            .count();
        let current = self.cfg.assign.get(&role.id).cloned().unwrap_or_default();
        let rec_entries: Vec<Entry> = role
            .recs
            .iter()
            .filter_map(|id| assets::find(&self.lib, id).cloned())
            .collect();
        let rec_ids: Vec<String> = rec_entries.iter().map(|e| e.id.clone()).collect();

        let disp = ui.available_width();
        // inner = W - rail - detalle - 24 (márgenes) - 10 (gutter de barra).
        let inner = (disp - layout::PICKER_SCROLL_GUTTER).max(160.0);

        // --- P1 · cabecera -------------------------------------------------
        picker_header(ui, inner, disp, total, &role_label);
        theme::space(ui, GAP_S);

        // --- P2 · búsqueda -------------------------------------------------
        // §3 P2: ancho = min(360, disp).
        let search_resp = field(ui, &mut self.search, "Buscar cursores", inner.min(360.0));
        let search_focus = search_resp.has_focus();
        theme::space(ui, GAP_M);

        // --- P3 · filtros --------------------------------------------------
        let compact_tabs = inner < 620.0;
        let tabs = [
            (Filter::All, "Todos", total),
            (Filter::Animated, "Animados", anim),
            (Filter::Recommended, "Recomendados", rec_entries.len()),
            (Filter::Wow, "WoW", wow),
            // §5: el filtro de propios se llama "Propios" (antes "Dibujados").
            (Filter::Drawn, "Propios", own),
        ];
        let new_filter = picker_tabs(ui, inner, compact_tabs, &tabs, self.filter);
        let filter_changed = new_filter != self.filter;
        if filter_changed {
            self.filter = new_filter;
        }
        theme::space(ui, GAP_M);

        // El scroll vuelve arriba al cambiar de rol, de filtro o de búsqueda.
        let prev_role = ui.memory(|m| m.data.get_temp::<usize>(Id::unique("wowc-picker-role")));
        let role_changed = prev_role != Some(self.sel_role);
        ui.memory_mut(|m| {
            m.data
                .insert_temp(Id::unique("wowc-picker-role"), self.sel_role)
        });
        let prev_q = ui.memory(|m| m.data.get_temp::<String>(Id::unique("wowc-picker-q")));
        let q_changed = prev_q.as_deref() != Some(self.search.as_str());
        ui.memory_mut(|m| {
            m.data
                .insert_temp(Id::unique("wowc-picker-q"), self.search.clone())
        });
        let reset_scroll = role_changed || filter_changed || q_changed;

        // Entradas visibles: filtro + búsqueda sobre una copia barata.
        let filter = self.filter;
        let q = self.search.trim().to_lowercase();
        let visible: Vec<Entry> = self
            .lib
            .entries
            .iter()
            .filter(|e| match filter {
                Filter::All => true,
                Filter::Animated => e.animated,
                Filter::Recommended => rec_ids.contains(&e.id),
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

        // --- P4/P5 · cuerpo con scroll vertical ---------------------------
        let shelf_visible = filter == Filter::All && !rec_entries.is_empty();
        // D2: presupuesto del cuerpo (panel - stack fijo P1–P3). Si no entra
        // el estante completo + una fila (cuerpo < 334, sólo a 860x540) el
        // estante se colapsa en un header accionable; 960/1280 conservan la
        // ruta exacta del §4 sin tocar ninguna medida.
        let body_h = layout::picker_body_h_from_panel(panel_h, compact_tabs);
        let shelf_collapsed = shelf_visible && layout::picker_collapse_shelf(body_h);
        let library_empty = self.lib.entries.is_empty();
        let show_empty = visible.is_empty();
        let q_display = self.search.trim().to_owned();
        let mut picked: Option<String> = None;
        let mut clear_all = false;

        ui.spacing_mut().scroll = solid_scroll_style(ui);
        let mut body = egui::ScrollArea::vertical()
            .id_salt("wowc-picker-scroll")
            .auto_shrink([false, false])
            .max_height(ui.available_height().max(60.0))
            .scroll_bar_visibility(ScrollBarVisibility::VisibleWhenNeeded);
        if reset_scroll {
            body = body.vertical_scroll_offset(0.0);
        }
        body.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.spacing_mut().scroll = solid_scroll_style(ui);

            if shelf_visible {
                if shelf_collapsed {
                    // Cuerpo corto (860x540: 258 pt). Colapsado por default:
                    // header accionable 28 + 8 + header de grilla 20 + 8 +
                    // fila 132 = 196 <= 258, así que la primera fila entra
                    // completa y el resto va por scroll (D2).
                    let open = self.shelf_toggle(ui, rec_entries.len());
                    theme::space(ui, GAP_S);
                    if open {
                        if let Some(id) = self.shelf_cards(ui, &rec_entries, &current, inner) {
                            picked = Some(id);
                        }
                        theme::space(ui, GAP_S);
                    }
                } else {
                    // Ruta exacta del §4 (960/1280): medidas sin cambios.
                    if let Some(id) = self.shelf(ui, &rec_entries, &current, inner) {
                        picked = Some(id);
                    }
                    theme::space(ui, GAP_L);
                }
            }

            if show_empty {
                if library_empty {
                    empty_plate(
                        ui,
                        inner,
                        "La biblioteca está vacía",
                        "Importá un pack de cursores para empezar.",
                        None,
                    );
                } else if !q_display.is_empty() {
                    let title = format!("Sin resultados para «{q_display}»");
                    let clicked = empty_plate(
                        ui,
                        inner,
                        &title,
                        "Probá con otro nombre o mirá todos los cursores.",
                        Some("Ver todos"),
                    );
                    clear_all = clicked;
                } else {
                    let clicked = empty_plate(
                        ui,
                        inner,
                        "No hay cursores con ese filtro.",
                        "Probá con otro filtro o mirá todos los cursores.",
                        Some("Ver todos"),
                    );
                    clear_all = clicked;
                }
            } else if let Some(id) = self.grid(ui, filter_title(filter), &visible, &current, inner)
            {
                picked = Some(id);
            }

            theme::space(ui, 12.0);
        });

        if clear_all {
            self.search.clear();
            self.filter = Filter::All;
        }

        // --- Asignación ----------------------------------------------------
        if let Some(id) = picked {
            let label = assets::find(&self.lib, &id)
                .map(|e| e.label.clone())
                .unwrap_or_else(|| id.clone());
            self.assign_entry(&role.id, &id);
            let msg = if self.status.is_empty() {
                format!("{label} asignado.")
            } else {
                self.status.clone()
            };
            live_status(ui, &msg);
            // Se conserva el foco de la búsqueda si lo tenía (requisito a11y).
            if search_focus {
                ui.memory_mut(|m| m.request_focus(search_resp.id));
            }
        }
    }

    // -----------------------------------------------------------------------
    // P4 · estante horizontal de recomendados
    // -----------------------------------------------------------------------

    fn shelf(
        &mut self,
        ui: &mut Ui,
        entries: &[Entry],
        current: &str,
        inner: f32,
    ) -> Option<String> {
        let count = entries.len().to_string();
        section_header(ui, "Recomendados para este rol", Some(&count));
        theme::space(ui, GAP_S);
        self.shelf_cards(ui, entries, current, inner)
    }

    /// Header accionable que reemplaza al estante cuando el cuerpo no entra
    /// completo (D2). Devuelve el estado abierto y lo guarda en memoria: es
    /// elección del usuario y sobrevive al frame.
    fn shelf_toggle(&mut self, ui: &mut Ui, count: usize) -> bool {
        let open = ui
            .memory(|m| m.data.get_temp::<bool>(Id::unique("wowc-shelf-open")))
            .unwrap_or(false);
        // Etiqueta corta: a 860 (inner 214) el "· N" + "Mostrar" no dejan
        // lugar para "para este rol" y el header quedaria elidido.
        let label = format!("Recomendados · {count}");
        let action = if open { "Ocultar" } else { "Mostrar" };
        if section_header_action(ui, &label, action).clicked() {
            let next = !open;
            ui.memory_mut(|m| m.data.insert_temp(Id::unique("wowc-shelf-open"), next));
            return next;
        }
        open
    }

    /// Fila de tarjetas del estante, sin header: la comparten la ruta exacta
    /// del §4 (960/1280) y el estante expandido en modo corto (D2).
    fn shelf_cards(
        &mut self,
        ui: &mut Ui,
        entries: &[Entry],
        current: &str,
        inner: f32,
    ) -> Option<String> {
        let ppp = ui.ctx().pixels_per_point();

        // Modelo único de layout (§4): n tarjetas enteras y ancho, con el gutter
        // de 12 ya reservado para que la última no toque el borde.
        let (_, cw) = layout::recs(inner);
        let cw = theme::snap(cw, ppp);

        let ids: Vec<&str> = entries.iter().map(|e| e.id.as_str()).collect();
        let roving = ensure_roving(ui, "wowc-shelf-roving", &ids, current);
        ui.memory_mut(|m| m.data.insert_temp(Id::unique("wowc-tile-roving"), roving));

        // Gutter de 12 a la derecha: la última tarjeta nunca toca el borde.
        let view_w = (inner - M::GUTTER).max(cw + GAP_S);
        let style = floating_scroll_style(ui);
        let mut pick: Option<String> = None;
        let mut tiles: Vec<(String, Response)> = Vec::new();
        ui.scope(|ui| {
            ui.set_max_width(view_w);
            ui.spacing_mut().scroll = style;
            egui::ScrollArea::horizontal()
                .id_salt("wowc-shelf-scroll")
                .auto_shrink([false, true])
                .max_height(M::CARD_H)
                .scroll_bar_visibility(ScrollBarVisibility::VisibleWhenNeeded)
                .scroll_source(ScrollSource {
                    mouse_wheel: true,
                    drag: DragScroll::Always,
                    ..ScrollSource::ALL
                })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = GAP_S;
                        for e in entries {
                            let resp = self.tile(ui, e, e.id == current, cw);
                            if resp.clicked() {
                                pick = Some(e.id.clone());
                                ui.memory_mut(|m| m.request_focus(resp.id));
                            }
                            tiles.push((e.id.clone(), resp));
                        }
                    });
                });
        });

        if pick.is_none() {
            pick = tile_keys(ui, &tiles, None, "wowc-shelf-roving");
        }
        if let Some(id) = &pick {
            ui.memory_mut(|m| {
                m.data
                    .insert_temp(Id::unique("wowc-shelf-roving"), id.clone());
                m.data
                    .insert_temp(Id::unique("wowc-tile-scrollto"), id.clone());
            });
        }
        pick
    }

    // -----------------------------------------------------------------------
    // P5 · grilla
    // -----------------------------------------------------------------------

    fn grid(
        &mut self,
        ui: &mut Ui,
        title: &str,
        visible: &[Entry],
        current: &str,
        inner: f32,
    ) -> Option<String> {
        let ppp = ui.ctx().pixels_per_point();
        let count = visible.len().to_string();
        section_header(ui, title, Some(&count));
        theme::space(ui, GAP_S);

        // Modelo único de layout (§4) con los bordes de celda de layout.rs:
        // cada borde X se snapea una sola vez (D3), así la última celda cierra
        // exacta en el borde del inner (antes el doble snap la dejaba 1,5 px
        // corta a 1280 y 2,5 px a 960). El gap de 8 y el pitch de fila 140
        // (CARD_H + GAP_S) no cambian.
        let (cols, _) = layout::grid(inner);
        let ids: Vec<&str> = visible.iter().map(|e| e.id.as_str()).collect();
        let roving = ensure_roving(ui, "wowc-grid-roving", &ids, current);
        ui.memory_mut(|m| m.data.insert_temp(Id::unique("wowc-tile-roving"), roving));

        let mut pick: Option<String> = None;
        let mut tiles: Vec<(String, Response)> = Vec::new();
        let rows = visible.len().div_ceil(cols);
        for (r, chunk) in visible.chunks(cols).enumerate() {
            // La fila ocupa (inner, CARD_H): el cursor avanza lo mismo que con
            // ui.horizontal, así que el pitch vertical sigue en 140.
            let (row, _) = ui.allocate_exact_size(Vec2::new(inner, M::CARD_H), Sense::hover());
            let top = layout::snap(ppp, row.top());
            let bottom = layout::snap(ppp, top + M::CARD_H);
            for (i, e) in chunk.iter().enumerate() {
                let (left, right) = layout::grid_cell_bounds(ppp, row.left(), inner, i);
                let rect = Rect::from_min_max(egui::pos2(left, top), egui::pos2(right, bottom));
                let resp = self.tile_at(ui, e, e.id == current, rect);
                if resp.clicked() {
                    pick = Some(e.id.clone());
                    ui.memory_mut(|m| m.request_focus(resp.id));
                }
                tiles.push((e.id.clone(), resp));
            }
            if r + 1 < rows {
                theme::space(ui, GAP_S);
            }
        }

        if pick.is_none() {
            pick = tile_keys(ui, &tiles, Some(cols), "wowc-grid-roving");
        }
        if let Some(id) = &pick {
            ui.memory_mut(|m| {
                m.data
                    .insert_temp(Id::unique("wowc-grid-roving"), id.clone());
                m.data
                    .insert_temp(Id::unique("wowc-tile-scrollto"), id.clone());
            });
        }
        pick
    }

    // -----------------------------------------------------------------------
    // P6 · tarjeta única (grilla y estante)
    // -----------------------------------------------------------------------

    fn tile(&mut self, ui: &mut Ui, e: &Entry, selected: bool, w: f32) -> Response {
        let ppp = ui.ctx().pixels_per_point();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, M::CARD_H), Sense::hover());
        self.tile_at(ui, e, selected, theme::snap_rect(rect, ppp))
    }

    /// Tarjeta en un `rect` ya snapeado: lo usan el estante (ancho fijo) y la
    /// grilla (bordes de layout.rs, un solo snap por borde — D3).
    fn tile_at(&mut self, ui: &mut Ui, e: &Entry, selected: bool, rect: Rect) -> Response {
        // Sólo la tarjeta "roving" es tab-stop; el resto sigue siendo
        // clickeable pero no foco de teclado (orden de foco previsible).
        let roving: Option<String> = ui.memory(|m| m.data.get_temp(Id::unique("wowc-tile-roving")));
        let focusable = roving.as_deref() == Some(e.id.as_str());
        let sense = if focusable {
            Sense::click()
        } else {
            Sense::CLICK
        };
        let id = ui.scope_id().with(("wowc-tile", e.id.as_str()));
        let resp = ui.interact(rect, id, sense);

        let hovered = resp.hovered();
        let pressed = resp.is_pointer_button_down_on();
        let st = if pressed {
            theme::State::Pressed
        } else if hovered {
            theme::State::Hover
        } else {
            theme::State::Normal
        };
        let kind = if selected {
            theme::Kind::CardSel
        } else {
            theme::Kind::Card
        };
        theme::panel(ui.painter(), rect, kind, st);

        // Pozo del arte (well invertido, §3 P6).
        let art = Rect::from_min_max(
            egui::pos2(rect.left() + M::INSET, rect.top() + M::INSET),
            egui::pos2(
                rect.right() - M::INSET,
                rect.top() + M::INSET + M::CARD_ART_H,
            ),
        );
        theme::panel(ui.painter(), art, theme::Kind::Well, theme::State::Normal);

        // Arte del cursor con la textura ya cacheada: escala entera y recorte
        // al pozo. No se crean texturas por frame.
        let ctx = ui.ctx().clone();
        if let Some(h) = self.tex_at(&ctx, &e.id, 0) {
            let max_dim = e.width.max(e.height).max(1) as f32;
            let k = (art.height() / max_dim)
                .floor()
                .max(1.0)
                .min((art.width() / max_dim).floor().max(1.0));
            let size = Vec2::new(e.width.max(1) as f32 * k, e.height.max(1) as f32 * k);
            let img = Rect::from_center_size(art.center(), size);
            let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter()
                .with_clip_rect(art.intersect(ui.clip_rect()))
                .image(h.id(), img, uv, Color32::WHITE);
        }

        let name_col = if selected {
            C::GOLD_HI
        } else if hovered {
            C::TEXT
        } else {
            C::TEXT_2
        };
        let max_text_w = (rect.width() - M::INSET * 2.0).max(24.0);
        let name = elide(ui, &e.label, S::SMALL, true, max_text_w);
        let meta = meta_text(e);
        let is_rec = self.is_rec(&e.id);
        {
            let p = ui.painter();
            paint_label(
                p,
                egui::pos2(rect.center().x, rect.bottom() - 32.0),
                Align2::CENTER_CENTER,
                &name,
                S::SMALL,
                true,
                name_col,
            );
            paint_label(
                p,
                egui::pos2(rect.center().x, rect.bottom() - 13.0),
                Align2::CENTER_CENTER,
                &meta,
                S::CAPTION,
                false,
                C::MUTED,
            );
            if is_rec {
                theme::diamond(
                    p,
                    egui::pos2(rect.left() + 14.0, rect.top() + 14.0),
                    4.0,
                    C::GOLD,
                );
            }
            if selected {
                let c = egui::pos2(rect.right() - 14.0, rect.top() + 14.0);
                p.circle_filled(c, 8.0, C::GOLD);
                icon(
                    p,
                    Rect::from_center_size(c, Vec2::splat(10.0)),
                    Icon::Check,
                    C::ON_GOLD,
                    2.0,
                );
            }
        }

        // Foco visible de 2 px GOLD_HI (§7).
        if resp.has_focus() {
            theme::ring(ui.painter(), rect);
        }
        pointer_cursor(ui, &resp);

        let nframes = frame_count(e);
        let acc = format!(
            "{}, {}",
            e.label,
            if nframes == 1 {
                "1 cuadro".to_string()
            } else {
                format!("{nframes} cuadros")
            }
        );
        resp.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, acc.clone()));

        // Si el teclado movió el foco, se trae la tarjeta a la vista.
        let scroll_to: Option<String> =
            ui.memory(|m| m.data.get_temp(Id::unique("wowc-tile-scrollto")));
        if scroll_to.as_deref() == Some(e.id.as_str()) {
            ui.memory_mut(|m| {
                m.data.remove::<String>(Id::unique("wowc-tile-scrollto"));
            });
            resp.scroll_to_me(Some(Align::Center));
        }

        resp.on_hover_text(tooltip(e))
    }

    fn is_rec(&self, entry_id: &str) -> bool {
        self.lib
            .roles
            .get(self.sel_role)
            .is_some_and(|r| r.recs.iter().any(|id| id == entry_id))
    }

    pub(super) fn assign_entry(&mut self, role_id: &str, entry_id: &str) {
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
}

// ---------------------------------------------------------------------------
// Helpers libres
// ---------------------------------------------------------------------------

/// P1 · "Cursores" + contador total + "para {rol}" (oculto si disp < 240).
fn picker_header(ui: &mut Ui, inner: f32, disp: f32, total: usize, role_label: &str) {
    let ppp = ui.ctx().pixels_per_point();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(inner, HEAD_H), Sense::hover());
    let rect = theme::snap_rect(rect, ppp);
    let title_w = measure(ui, "Cursores", S::HEADING, true);
    // §3 P1: se oculta cuando el ancho disponible baja de 240.
    let show_role = disp >= 240.0;
    let count_txt = count_label(total);
    {
        let p = ui.painter();
        paint_label(
            p,
            egui::pos2(rect.left(), rect.center().y),
            Align2::LEFT_CENTER,
            "Cursores",
            S::HEADING,
            true,
            C::TEXT,
        );
        paint_label(
            p,
            egui::pos2(rect.left() + title_w + GAP_S, rect.center().y),
            Align2::LEFT_CENTER,
            &count_txt,
            S::MICRO,
            false,
            C::GOLD_TEXT,
        );
        if show_role {
            paint_label(
                p,
                egui::pos2(rect.right(), rect.center().y),
                Align2::RIGHT_CENTER,
                &format!("para {role_label}"),
                S::SMALL,
                false,
                C::MUTED,
            );
        }
    }
    let acc = if show_role {
        format!("Cursores, {count_txt}, para {role_label}")
    } else {
        format!("Cursores, {count_txt}")
    };
    a11y::label(ui, rect, &acc, Role::Heading);
}

/// P3 · tabs con contadores y scroll horizontal visible cuando no entran.
fn picker_tabs(
    ui: &mut Ui,
    inner: f32,
    compact: bool,
    tabs: &[(Filter, &str, usize)],
    current: Filter,
) -> Filter {
    let style = floating_scroll_style(ui);
    let row_h = if compact { TAB_H_COMPACT } else { TAB_H };
    let mut meta: Vec<(Id, Filter)> = Vec::new();
    let mut chosen = current;
    let out = ui
        .scope(|ui| {
            ui.set_max_width(inner);
            ui.spacing_mut().scroll = style;
            egui::ScrollArea::horizontal()
                .id_salt("wowc-tabs-scroll")
                .auto_shrink([false, true])
                .max_height(row_h)
                .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
                .scroll_source(ScrollSource {
                    mouse_wheel: true,
                    drag: DragScroll::Always,
                    ..ScrollSource::ALL
                })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = GAP_S;
                        for (f, label, count) in tabs {
                            let r = tab(ui, label, *count, *f == current, compact);
                            if r.clicked() {
                                chosen = *f;
                            }
                            meta.push((r.id, *f));
                        }
                    });
                })
        })
        .inner;

    // Roving de teclado entre tabs (←/→).
    if let Some(pos) = meta
        .iter()
        .position(|(id, _)| ui.memory(|m| m.has_focus(*id)))
    {
        let (left, right) = ui.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowLeft),
                i.consume_key(Modifiers::NONE, Key::ArrowRight),
            )
        });
        if left || right {
            let next = if right {
                (pos + 1).min(meta.len() - 1)
            } else {
                pos.saturating_sub(1)
            };
            let target = meta[next].0;
            ui.memory_mut(|m| m.request_focus(target));
        }
    }

    // Affordance de scroll: degradado al color del panel + flechita del lado que
    // oculta tabs. Se consulta el offset real para no tapar el primer tab en 0.
    let off = out.state.clamped_offset().x;
    let hidden = (out.content_size.x - out.inner_rect.width()).max(0.0);
    let show_left = off > 0.5;
    let show_right = off < hidden - 0.5;
    if show_left || show_right {
        let p = ui.painter();
        let y = out.inner_rect.center().y;
        let fade = 22.0;
        let strips = 6;
        let step = fade / strips as f32;
        for i in 0..strips {
            let a = (((strips - i) as f32 / strips as f32) * 255.0) as u8;
            let col = Color32::from_rgba_unmultiplied(C::BG.r(), C::BG.g(), C::BG.b(), a);
            let size = Vec2::new(step + 0.5, row_h);
            if show_left {
                let x = out.inner_rect.left() + i as f32 * step;
                p.rect_filled(
                    Rect::from_min_size(egui::pos2(x, out.inner_rect.top()), size),
                    CornerRadius::same(0),
                    col,
                );
            }
            if show_right {
                let x = out.inner_rect.right() - (i as f32 + 1.0) * step;
                p.rect_filled(
                    Rect::from_min_size(egui::pos2(x, out.inner_rect.top()), size),
                    CornerRadius::same(0),
                    col,
                );
            }
        }
        let mk = |x: f32| Rect::from_center_size(egui::pos2(x, y), Vec2::new(12.0, row_h));
        if show_left {
            chevron(p, mk(out.inner_rect.left() + 7.0), -1.0, C::GOLD_TEXT);
        }
        if show_right {
            chevron(p, mk(out.inner_rect.right() - 7.0), 1.0, C::GOLD_TEXT);
        }
    }

    chosen
}

/// Flechita de 2 líneas para la affordance de scroll.
fn chevron(p: &egui::Painter, r: Rect, dir: f32, color: Color32) {
    let c = r.center();
    let tip = egui::pos2(c.x + dir * 3.0, c.y);
    let a = egui::pos2(c.x - dir * 2.0, c.y - 4.0);
    let b = egui::pos2(c.x - dir * 2.0, c.y + 4.0);
    p.add(egui::Shape::convex_polygon(
        vec![tip, a, b],
        color,
        Stroke::NONE,
    ));
}

/// Placa de estado vacío centrada. Devuelve true si se clickeó la acción.
fn empty_plate(ui: &mut Ui, inner: f32, title: &str, body: &str, action: Option<&str>) -> bool {
    let w = (inner - GAP_S * 2.0).clamp(150.0, 360.0);
    let (outer, _) = ui.allocate_exact_size(Vec2::new(inner, EMPTY_H), Sense::hover());
    let plate = Rect::from_center_size(outer.center(), Vec2::new(w, M::CARD_H));
    theme::panel(
        ui.painter(),
        plate,
        theme::Kind::Plate,
        theme::State::Normal,
    );
    let mut clicked = false;
    let mut child =
        ui.new_child(egui::UiBuilder::new().max_rect(plate.shrink2(Vec2::new(12.0, 10.0))));
    child.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        theme::space(ui, 14.0);
        ui.add(Label::new(
            RichText::new(title)
                .size(S::COMPACT)
                .strong()
                .color(C::TEXT),
        ));
        theme::space(ui, 4.0);
        ui.add(Label::new(
            RichText::new(body).size(S::SMALL).color(C::MUTED),
        ));
        if let Some(action) = action {
            theme::space(ui, GAP_M);
            if button(ui, Btn::new(action).h(28.0)).clicked() {
                clicked = true;
            }
        }
    });
    clicked
}

/// Nodo mínimo para anunciar el resultado de la asignación (a11y live region).
fn live_status(ui: &mut Ui, text: &str) {
    let id = Id::unique("wowc-picker-live");
    let rect = Rect::from_min_size(
        ui.clip_rect().left_bottom() + Vec2::new(2.0, -2.0),
        Vec2::splat(1.0),
    );
    let resp = ui.interact(rect, id, Sense::hover());
    resp.widget_info(|| WidgetInfo::labeled(Role::Status, true, text));
    a11y::live(ui.ctx(), id, text, false);
}

/// Mantiene un id "roving" válido para un grupo de tarjetas.
fn ensure_roving(ui: &Ui, key: &str, ids: &[&str], prefer: &str) -> String {
    if let Some(cur) = ui.memory(|m| m.data.get_temp::<String>(Id::unique(key))) {
        if ids.iter().any(|id| *id == cur) {
            return cur;
        }
    }
    let next = if ids.contains(&prefer) {
        prefer
    } else {
        ids.first().copied().unwrap_or("")
    };
    ui.memory_mut(|m| m.data.insert_temp(Id::unique(key), next.to_string()));
    next.to_string()
}

/// Teclado de tarjetas: Enter/Espacio asignan y las flechas mueven el foco.
fn tile_keys(
    ui: &mut Ui,
    tiles: &[(String, Response)],
    cols: Option<usize>,
    key: &str,
) -> Option<String> {
    let pos = tiles.iter().position(|(_, r)| r.has_focus())?;
    let (left, right, up, down, enter, space) = ui.input_mut(|i| {
        (
            i.consume_key(Modifiers::NONE, Key::ArrowLeft),
            i.consume_key(Modifiers::NONE, Key::ArrowRight),
            cols.is_some() && i.consume_key(Modifiers::NONE, Key::ArrowUp),
            cols.is_some() && i.consume_key(Modifiers::NONE, Key::ArrowDown),
            i.consume_key(Modifiers::NONE, Key::Enter),
            i.consume_key(Modifiers::NONE, Key::Space),
        )
    });
    if enter || space {
        return Some(tiles[pos].0.clone());
    }
    let n = tiles.len();
    let mut next = pos;
    if left {
        next = pos.saturating_sub(1);
    }
    if right {
        next = (pos + 1).min(n.saturating_sub(1));
    }
    if let Some(c) = cols {
        if up && pos >= c {
            next = pos - c;
        }
        if down && pos + c < n {
            next = pos + c;
        }
    }
    if next == pos {
        return None;
    }
    let (id, resp) = &tiles[next];
    ui.memory_mut(|m| {
        m.data.insert_temp(Id::unique(key), id.clone());
        m.data
            .insert_temp(Id::unique("wowc-tile-scrollto"), id.clone());
    });
    ui.memory_mut(|m| m.request_focus(resp.id));
    None
}

fn frame_count(e: &Entry) -> usize {
    if e.nframes > 0 {
        e.nframes
    } else {
        e.frames.len().max(1)
    }
}

fn meta_text(e: &Entry) -> String {
    let n = frame_count(e);
    let base = if n == 1 {
        "1 cuadro".to_string()
    } else {
        format!("{n} cuadros")
    };
    if e.group == "custom" {
        format!("{base} · Propio")
    } else {
        base
    }
}

fn tooltip(e: &Entry) -> String {
    let grupo = if e.group == "custom" {
        "Propio"
    } else if e.group == "wow" {
        "WoW"
    } else {
        e.group.as_str()
    };
    if e.desc.is_empty() {
        format!("{}\n{}", e.label, grupo)
    } else {
        format!("{}\n{}\n{}", e.label, e.desc, grupo)
    }
}

/// Contador del P1: singular/plural correcto (§5). A 1 cursor nunca dice
/// "1 cursores".
fn count_label(n: usize) -> String {
    if n == 1 {
        "1 cursor".to_string()
    } else {
        format!("{n} cursores")
    }
}

fn filter_title(f: Filter) -> &'static str {
    match f {
        Filter::All => "Todos los cursores",
        Filter::Animated => "Cursores animados",
        Filter::Recommended => "Recomendados para este rol",
        Filter::Wow => "Cursores de WoW",
        Filter::Drawn => "Cursores propios",
    }
}

/// Barra vertical sólida de 8 pt con gutter de 2 pt (total 10): nunca tapa
/// el contenido (§4, D07/D23).
fn solid_scroll_style(ui: &Ui) -> egui::style::ScrollStyle {
    let mut s = egui::style::ScrollStyle::solid();
    s.bar_width = M::SCROLLBAR_W;
    s.bar_inner_margin = theme::px(ui, 2.0);
    s.bar_outer_margin = 0.0;
    s.handle_min_length = 24.0;
    s.content_margin = egui::Margin::ZERO;
    s
}

/// Barra flotante fina para scroll horizontal (tabs y estante).
fn floating_scroll_style(ui: &Ui) -> egui::style::ScrollStyle {
    let mut s = egui::style::ScrollStyle::floating();
    s.bar_width = M::SCROLLBAR_W;
    s.floating_width = theme::px(ui, 3.0);
    s.handle_min_length = 24.0;
    s.content_margin = egui::Margin::ZERO;
    // Dormido invisible: la barra flotante aparece solo al hover/drag, así no
    // cruza el contenido de las tarjetas en reposo (D07).
    s.dormant_handle_opacity = 0.0;
    s.dormant_background_opacity = 0.0;
    s
}

// ---------------------------------------------------------------------------
// Tests del picker (D2 y copy §5)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32) {
        assert!((a - b).abs() <= 0.01, "{a} !~ {b}");
    }

    /// §5: el header de grilla nunca puede salir "TODO LOS CURSORES" (reporte
    /// de fix-a11y). La cadena se deriva de `filter_title` + `to_uppercase`.
    #[test]
    fn filter_title_siempre_plural_y_con_todos() {
        assert_eq!(filter_title(Filter::All), "Todos los cursores");
        assert_eq!(
            filter_title(Filter::All).to_uppercase(),
            "TODOS LOS CURSORES"
        );
        assert_eq!(filter_title(Filter::Animated), "Cursores animados");
        assert_eq!(
            filter_title(Filter::Recommended),
            "Recomendados para este rol"
        );
        assert_eq!(filter_title(Filter::Wow), "Cursores de WoW");
        assert_eq!(filter_title(Filter::Drawn), "Cursores propios");
        for f in [
            Filter::All,
            Filter::Animated,
            Filter::Recommended,
            Filter::Wow,
            Filter::Drawn,
        ] {
            let up = filter_title(f).to_uppercase();
            assert!(!up.starts_with("TODO "), "titulo singular: {up}");
            assert_ne!(up, "TODO LOS CURSORES");
        }
    }

    #[test]
    fn count_label_singular_y_plural() {
        assert_eq!(count_label(0), "0 cursores");
        assert_eq!(count_label(1), "1 cursor");
        assert_eq!(count_label(2), "2 cursores");
        assert_eq!(count_label(48), "48 cursores");
    }

    /// D2: a 860x540 el cuerpo del picker entra una fila COMPLETA de grilla
    /// (132 pt) con el estante colapsado; el resto va por scroll. A 960 y 1280
    /// se conserva la ruta exacta del §4 (estante completo + fila).
    #[test]
    fn d2_860_entra_una_fila_y_960_1280_conservan_el_layout() {
        // 860x540: panel 370, stack 112 (tabs compactas), cuerpo 258.
        let l = layout::layout(860.0, 540.0);
        let panel = layout::picker_panel_h(540.0, l.footer_h);
        approx(panel, 370.0);
        let body = layout::picker_body_h_from_panel(panel, true);
        approx(body, 258.0);
        assert!(
            layout::picker_collapse_shelf(body),
            "860: el estante debe colapsarse"
        );
        let collapsed = layout::picker_collapsed_content_h();
        approx(collapsed, 196.0);
        assert!(
            collapsed <= body,
            "colapsado {collapsed} no entra en el cuerpo {body}"
        );
        // Sobra para asomar la fila 2: pista visible de que hay scroll.
        let leftover = body - collapsed;
        approx(leftover, 62.0);
        assert!(leftover > 0.0);

        // 960x640 y 1280x800: sin colapso, ruta §4 intacta.
        for (w, h, panel_esperado) in [(960.0, 640.0, 470.0), (1280.0, 800.0, 662.0)] {
            let l = layout::layout(w, h);
            let panel = layout::picker_panel_h(h, l.footer_h);
            approx(panel, panel_esperado);
            let body = layout::picker_body_h_from_panel(panel, true);
            assert!(
                !layout::picker_collapse_shelf(body),
                "{w}x{h}: no debe colapsar el estante"
            );
            assert!(
                body >= layout::picker_shelf_budget_h(),
                "{w}x{h}: estante completo + fila deben entrar"
            );
        }
    }
}
