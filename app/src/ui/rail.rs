//! Rail de roles: lista lateral, fila de rol y navegación por teclado.
//!
//! V14-SPEC §3 R1-R2, §4 (D07/D15) y §7 E6: filas con las texturas del set,
//! estado con forma + palabra (nunca sólo color), barra de selección de 2 px
//! físicos DENTRO del contorno de la fila, thumbnail del cursor a escala entera
//! (1:1 físico) y scrollbar floating con gutter reservado.

use super::*;

/// Nombre visible de un rol (español si el set lo trae).
pub(super) fn role_name(role: &crate::model::RoleDef) -> &str {
    role.label_es.as_deref().unwrap_or(&role.label)
}

/// Plural de "cambio" para los contadores del footer y los modales.
pub(super) fn plural(n: usize) -> &'static str {
    if n == 1 {
        "cambio"
    } else {
        "cambios"
    }
}

// ---------------------------------------------------------------------------
// Medidas (pt). Brief v1.4.0: filas >= 44 pt, padding 16, thumb 32, gutter 12.
// ---------------------------------------------------------------------------

/// Alto de fila: el brief exige >= 44 pt (V14-SPEC §3 R2 pedía 36; gana el brief).
const ROW_H: f32 = 44.0;
/// Padding horizontal de la fila.
const ROW_PAD_X: f32 = 16.0;
/// Lado del well del thumbnail.
const THUMB_BOX: f32 = 32.0;
/// Separación entre el thumbnail y el bloque de texto.
const THUMB_GAP: f32 = 12.0;
/// Barra de selección: 2 px físicos exactos (V14-SPEC §1.2, D15).
const SELECT_BAR_PX: f32 = 2.0;
/// Inset de la barra respecto del borde de la fila, en pt (radio 0).
const SELECT_BAR_INSET: f32 = 2.0;
/// Diámetro del rombo de estado.
const STATUS_DIAMOND: f32 = 8.0;
/// Separación entre la palabra de estado y su rombo.
const STATUS_GAP: f32 = 6.0;
/// Nombre accesible del contenedor de filas (reporte a11y P2-8): hoy cada fila
/// es un `ListBoxOption` suelto, sin `ListBox` que las agrupe.
const RAIL_LISTBOX_LABEL: &str = "Roles de Windows";

/// Estado canónico del rol a partir del texto de App::role_status (main.rs).
///
/// role_status sigue devolviendo el léxico v1.3 ("activo" / "pendiente" /
/// "no instalado") con Color32 viejos que no son tokens: se mapea por string a
/// StatusKind y se usa la palabra canónica del set ("sin instalar", V14-SPEC §5).
/// TODO(handoff v14-rail -> Lead): cuando App::role_status devuelva StatusKind
/// directamente, borrar este mapeo.
fn status_of(label: &str) -> StatusKind {
    match label {
        "activo" => StatusKind::Active,
        "pendiente" => StatusKind::Pending,
        "incompleto" => StatusKind::Incomplete,
        _ => StatusKind::Missing,
    }
}

/// Barra de selección: 2 px físicos exactos (theme::px(ui, 2.0)), inset de 2 pt,
/// DENTRO de la fila (D15). Es pura para poder verificar la geometría en tests;
/// el ancho en pt sale de ppp y no de ui, con el mismo resultado que theme::px.
fn bar_rect(row: Rect, ppp: f32) -> Rect {
    let ppp = ppp.max(0.1);
    // El borde izquierdo se lleva al primer píxel físico que NO invada el inset
    // (ceil, no round): la barra nunca queda más cerca del borde que el inset
    // ni se monta sobre el borde de la textura. El ancho se fija después en
    // píxeles físicos exactos, así ambos bordes caen en límites de píxel
    // (sin antialias y sin depender del redondeo del ppp).
    let x0 = ((row.left() + SELECT_BAR_INSET) * ppp).ceil() / ppp;
    let x1 = x0 + SELECT_BAR_PX / ppp;
    Rect::from_min_max(Pos2::new(x0, row.top()), Pos2::new(x1, row.bottom()))
}

/// Well del thumbnail: 32 x 32 pt, alineado a la izquierda con padding 16.
fn thumb_rect(row: Rect, ppp: f32) -> Rect {
    let min = Pos2::new(row.left() + ROW_PAD_X, row.center().y - THUMB_BOX * 0.5);
    theme::snap_rect(Rect::from_min_size(min, Vec2::splat(THUMB_BOX)), ppp)
}

/// Arte del cursor a escala entera: 1 texel = 1 px físico (E6), centrado en el
/// well y con snap a píxel físico. Se recorta al well si el DPI es < 1.
fn art_rect(thumb: Rect, native_w: f32, native_h: f32, ppp: f32) -> Rect {
    let ppp = ppp.max(0.1);
    let size = Vec2::new(
        (native_w / ppp).min(thumb.width()),
        (native_h / ppp).min(thumb.height()),
    );
    theme::snap_rect(Rect::from_center_size(thumb.center(), size), ppp)
}

/// Scrollbar floating del rail (V14-SPEC §4, D07): no reserva ancho (el gutter
/// de 12 pt se descuenta del ancho de fila), handle mínimo 24 pt y opacidades
/// que dejan ver el contenido cuando está dormida.
fn scroll_style() -> egui::style::ScrollStyle {
    egui::style::ScrollStyle {
        floating: true,
        bar_width: M::SCROLLBAR_W,
        floating_width: M::SCROLLBAR_W,
        floating_allocated_width: 0.0,
        handle_min_length: 24.0,
        bar_inner_margin: 2.0,
        foreground_color: true,
        dormant_handle_opacity: 0.55,
        active_handle_opacity: 0.8,
        interact_handle_opacity: 1.0,
        dormant_background_opacity: 0.0,
        active_background_opacity: 0.25,
        interact_background_opacity: 0.45,
        ..Default::default()
    }
}

// ---------------------------------------------------------------------------
// Rail
// ---------------------------------------------------------------------------

/// Publica el contenedor de filas como `Role::ListBox` (reporte a11y P2-8).
///
/// Las filas ya publican `Role::ListBoxOption`, pero sin este nodo quedaban
/// sueltas en el nivel raíz. El `Id` es el del `Ui` del contenido del scroll
/// (estable por el `id_salt` del `ScrollArea`) y es el mismo padre que egui les
/// registra a las filas en `Ui::interact`, así que hay que publicarlo ANTES de
/// pintar la primera fila. No toca foco, orden de Tab ni el
/// `set_focus_lock_filter` de `role_row`.
fn publish_rail_listbox(ui: &Ui) {
    let rect = ui.max_rect();
    let bounds = egui::accesskit::Rect {
        x0: rect.min.x.into(),
        y0: rect.min.y.into(),
        x1: rect.max.x.into(),
        y1: rect.max.y.into(),
    };
    ui.ctx().accesskit_node_builder(ui.unique_id(), |n| {
        n.set_role(Role::ListBox);
        n.set_label(RAIL_LISTBOX_LABEL.to_owned());
        n.set_bounds(bounds);
    });
}

impl App {
    pub(super) fn rail(&mut self, ui: &mut Ui) {
        // Header: "ROLES DE WINDOWS" + total con el section_header del theme
        // (MICRO uppercase, contador a la derecha, sin caja — §3 R1).
        let total = self.lib.roles.len().to_string();
        section_header(ui, "ROLES DE WINDOWS", Some(&total));
        theme::space(ui, 8.0);

        let rows = self.lib.roles.clone();
        let scroll_to_sel = ui.ctx().memory(|m| {
            m.data
                .get_temp::<bool>(Id::unique("wowc-rail-scroll"))
                .unwrap_or(false)
        });

        let mut pick: Option<usize> = None;
        ui.scope(|ui| {
            // Filas pegadas (sin spacing de egui: cada fila pinta su textura).
            ui.style_mut().spacing.item_spacing = Vec2::ZERO;
            ui.style_mut().spacing.scroll = scroll_style();
            // Handle del scrollbar en oro (el theme pinta el resto del sistema).
            {
                let vis = &mut ui.style_mut().visuals.widgets;
                vis.inactive.fg_stroke.color = C::GOLD_TEXT;
                vis.hovered.fg_stroke.color = C::GOLD_HI;
                vis.active.fg_stroke.color = C::GOLD;
            }
            egui::ScrollArea::vertical()
                .id_salt("wowc-rail-scroll")
                .auto_shrink([false, false])
                .scroll_bar_visibility(
                    egui::containers::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                )
                .show(ui, |ui| {
                    // ListBox padre ANTES de pintar filas: las filas cuelgan de
                    // este nodo vía register_accesskit_parent (P2-8).
                    publish_rail_listbox(ui);
                    for (i, role) in rows.iter().enumerate() {
                        if self.role_row(ui, i, role, scroll_to_sel) {
                            pick = Some(i);
                        }
                    }
                    // Aire al final: el último item no queda pegado al borde ni
                    // tapado por el handle del scrollbar (D07).
                    theme::space(ui, 8.0);
                });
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

    pub(super) fn role_row(
        &mut self,
        ui: &mut Ui,
        idx: usize,
        role: &crate::model::RoleDef,
        scroll_to_me: bool,
    ) -> bool {
        let ctx = ui.ctx().clone();
        let ppp = ctx.pixels_per_point();
        // Gutter de 12 pt reservado a la derecha: el scrollbar floating no come
        // contenido y ninguna fila queda debajo del handle (§4).
        let w = (ui.available_width() - M::GUTTER).max(M::TARGET_MIN * 3.0);
        let (row_rect, _) = ui.allocate_exact_size(Vec2::new(w, ROW_H), Sense::hover());
        let rect = theme::snap_rect(row_rect, ppp);
        // Id estable por rol: la navegación por teclado distingue el foco del
        // rail del resto de los widgets de la app.
        let resp = ui.interact(rect, role_row_id(&role.id), Sense::click());
        let selected = idx == self.sel_role;
        let p = ui.painter().clone();

        // Fondo: textura del set según estado (§3 R2). Hover sólo si no está
        // seleccionada; la selección conserva su cara aunque el mouse encima.
        if selected {
            theme::panel(&p, rect, theme::Kind::RowSel, theme::State::Selected);
        } else if resp.hovered() {
            theme::panel(&p, rect, theme::Kind::Row, theme::State::Hover);
        }

        if selected {
            // D15: la barra de 2 px va DENTRO del contorno (inset 2 pt, radio 0).
            // La textura row_selected del set ya trae una barra dorada horneada
            // en el borde izquierdo: se tapa la franja hasta la barra para no
            // duplicarla (0.75..4 px @125 %). TODO(handoff ui-theme): si la
            // textura deja de traer la barra horneada, borrar este tapado.
            let bar = bar_rect(rect, ppp);
            let cover = Rect::from_min_max(rect.min, Pos2::new(bar.left(), rect.bottom()));
            let cover = theme::snap_rect(cover, ppp);
            if cover.width() > 0.0 {
                p.rect_filled(cover, CornerRadius::ZERO, C::GOLD_SOFT);
            }
            p.rect_filled(bar, CornerRadius::ZERO, C::GOLD);
        }

        // Thumbnail del cursor: well del set + arte 1:1 físico (E6: nada de
        // 0.86x; el cursor se ve pixel-perfect como en el preview).
        let thumb = thumb_rect(rect, ppp);
        theme::panel(&p, thumb, theme::Kind::Well, theme::State::Normal);
        let eid = self.cfg.assign.get(&role.id).cloned().unwrap_or_default();
        let found = assets::find(&self.lib, &eid).map(|e| {
            (
                e.label.clone(),
                e.width.max(8) as f32,
                e.height.max(8) as f32,
            )
        });
        let (entry_label, native_w, native_h) = match found {
            Some((label, w, h)) => (label, w, h),
            None => ("sin asignar".to_string(), 0.0, 0.0),
        };
        if native_w > 0.0 {
            if let Some(h) = self.tex_at(&ctx, &eid, 0) {
                let art = art_rect(thumb, native_w, native_h, ppp);
                let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                p.with_clip_rect(thumb.intersect(p.clip_rect())).image(
                    h.id(),
                    art,
                    uv,
                    Color32::WHITE,
                );
            }
        }

        // Estado por rol: palabra + forma (nunca sólo color, §1.4/§5). El color
        // sale de los tokens de estado (MUTED/WARN/OK: >= 4.5:1 sobre las caras).
        let (chip, _col) = self.role_status(&role.id);
        let st = status_of(chip);
        let word = st.word();
        // En la fila seleccionada la cara es cálida y clara: ahí el subtítulo
        // sube a TEXT_2 (7.1:1 medido) porque MUTED queda al borde del mínimo
        // de 4.5:1 (§1.4). El estado conserva su token (5.5:1 sobre la cara,
        // con forma + palabra para no depender del color).
        let sub_col = if selected { C::TEXT_2 } else { C::MUTED };
        let status_col = st.color();

        // Bloque de texto: nombre (LABEL bold) + subtítulo (CAPTION muted).
        let pad_r = rect.right() - ROW_PAD_X;
        let text_left = rect.left() + ROW_PAD_X + THUMB_BOX + THUMB_GAP;
        let content_top = rect.center().y - (S::LABEL_LH + S::CAPTION_LH) * 0.5;
        let name_y = content_top + S::LABEL_LH * 0.5;
        let sub_y = content_top + S::LABEL_LH + S::CAPTION_LH * 0.5;
        let word_w = measure(ui, word, S::CAPTION, false);
        let diamond_cx = pad_r - word_w - STATUS_GAP - STATUS_DIAMOND * 0.5;
        let sub_right = diamond_cx - STATUS_DIAMOND * 0.5 - STATUS_GAP;
        let name = elide(ui, role_name(role), S::LABEL, true, pad_r - text_left);
        p.text(
            Pos2::new(text_left, name_y),
            Align2::LEFT_CENTER,
            &name,
            font(S::LABEL, true),
            if selected { C::TEXT } else { C::TEXT_2 },
        );
        let sub = elide(ui, &entry_label, S::CAPTION, false, sub_right - text_left);
        paint_label(
            &p,
            Pos2::new(text_left, sub_y),
            Align2::LEFT_CENTER,
            &sub,
            S::CAPTION,
            false,
            sub_col,
        );
        paint_label(
            &p,
            Pos2::new(pad_r, sub_y),
            Align2::RIGHT_CENTER,
            word,
            S::CAPTION,
            false,
            status_col,
        );
        diamond(&p, Pos2::new(diamond_cx, sub_y), STATUS_DIAMOND, st);

        // Foco: anillo del theme (2 px GOLD_HI fuera del rect).
        if resp.has_focus() {
            theme::ring(&p, rect);
        }
        pointer_cursor(ui, &resp);
        // Con la fila enfocada las flechas son de la app: flechas / Home / End /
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
        // El estado va en el nombre accesible, no sólo en el rombo/círculo.
        let accessible = a11y::state_name(role_name(role), word);
        resp.widget_info(|| {
            WidgetInfo::selected(Role::ListBoxOption, true, selected, accessible.clone())
        });
        if scroll_to_me && selected {
            resp.scroll_to_me(Some(Align::Center));
        }
        let tooltip = format!("{} · {} · {}", role_name(role), entry_label, word);
        resp.on_hover_text(tooltip).clicked()
    }
}

// ---------------------------------------------------------------------------
// Tests de geometría (sin Ui: sólo helpers puros)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn row(l: f32, t: f32) -> Rect {
        Rect::from_min_size(Pos2::new(l, t), Vec2::new(328.0, ROW_H))
    }

    #[test]
    fn barra_dentro_de_la_fila_y_2px_fisicos() {
        for ppp in [1.0, 1.1, 1.25, 1.5, 1.75, 2.0] {
            let r = row(10.0, 20.0);
            let bar = bar_rect(r, ppp);
            assert!(
                bar.left() >= r.left() + SELECT_BAR_INSET,
                "ppp {ppp}: la barra se sale a la izquierda ({bar:?})"
            );
            assert!(
                bar.right() < r.left() + SELECT_BAR_INSET + 0.5 * SELECT_BAR_PX + 2.0 / ppp,
                "ppp {ppp}: la barra se sale del contorno ({bar:?})"
            );
            assert!(bar.right() < r.right(), "ppp {ppp}: barra fuera de la fila");
            assert!(
                bar.top() >= r.top() && bar.bottom() <= r.bottom(),
                "ppp {ppp}: barra fuera de alto"
            );
            let px = (bar.width() * ppp).round();
            assert_eq!(
                px, SELECT_BAR_PX,
                "ppp {ppp}: la barra no tiene 2 px exactos"
            );
        }
    }

    #[test]
    fn thumb_32pt_y_arte_entero_1a1() {
        for ppp in [1.0, 1.25, 1.5, 2.0] {
            let r = row(10.0, 20.0);
            let thumb = thumb_rect(r, ppp);
            assert!(
                (thumb.width() - THUMB_BOX).abs() <= 1.0 / ppp,
                "ppp {ppp}: well de {} pt",
                thumb.width()
            );
            assert!(thumb.height() <= ROW_H);
            assert!(thumb.left() >= r.left() + ROW_PAD_X - 1.0 / ppp);
            assert!(thumb.right() < r.right());
            assert!(r.contains_rect(thumb));

            let art = art_rect(thumb, 32.0, 32.0, ppp);
            let px = (art.width() * ppp).round();
            assert!(
                (px - 32.0).abs() <= 1.0,
                "ppp {ppp}: el arte no mide 32 px físicos ({px})"
            );
            assert!(
                (art.center() - thumb.center()).length() < 1.0,
                "ppp {ppp}: el arte no está centrado"
            );
            assert!(
                thumb.contains_rect(art),
                "ppp {ppp}: el arte se sale del well"
            );
        }
    }

    #[test]
    fn estado_por_string_del_role_status() {
        assert_eq!(status_of("activo"), StatusKind::Active);
        assert_eq!(status_of("pendiente"), StatusKind::Pending);
        assert_eq!(status_of("incompleto"), StatusKind::Incomplete);
        assert_eq!(status_of("no instalado"), StatusKind::Missing);
        assert_eq!(status_of(""), StatusKind::Missing);
        // La palabra visible es la canónica del set (§5).
        assert_eq!(status_of("no instalado").word(), "sin instalar");
    }

    #[test]
    fn scrollbar_floating_sin_ancho_reservado() {
        let s = scroll_style();
        assert!(s.floating, "el scrollbar debe ser floating (D07)");
        assert_eq!(s.floating_allocated_width, 0.0, "no debe comer contenido");
        assert_eq!(s.bar_width, M::SCROLLBAR_W);
        assert!(s.handle_min_length >= 24.0);
    }

    // ------------------------------------------------------------------
    // A11y: el contenedor de filas es un ListBox con nombre (P2-8)
    // ------------------------------------------------------------------

    /// Corre un frame con accesskit y devuelve el nodo pedido, si existe.
    fn listbox_frame(ctx: &egui::Context) -> Vec<(egui::accesskit::NodeId, egui::accesskit::Node)> {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0))),
                ..Default::default()
            },
            |ui| publish_rail_listbox(ui),
        );
        let nodes = out
            .platform_output
            .accesskit_update
            .take()
            .expect("accesskit habilitado")
            .nodes;
        out.drop_without_applying_deltas();
        nodes
    }

    #[test]
    fn el_rail_publica_listbox_con_nombre_y_filas_adentro() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let fila = Id::unique("wowc-fila-de-prueba");
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0))),
                ..Default::default()
            },
            |ui| {
                publish_rail_listbox(ui);
                // Misma forma que role_row: interact + widget_info ListBoxOption.
                let resp = ui.interact(
                    Rect::from_min_size(ui.max_rect().min, Vec2::splat(10.0)),
                    fila,
                    Sense::click(),
                );
                resp.widget_info(|| WidgetInfo::labeled(Role::ListBoxOption, true, "Fila"));
            },
        );
        let nodes = out
            .platform_output
            .accesskit_update
            .take()
            .expect("accesskit habilitado")
            .nodes;
        out.drop_without_applying_deltas();
        let (_, n) = nodes
            .iter()
            .find(|(_, n)| n.role() == Role::ListBox)
            .expect("el rail no publica Role::ListBox");
        assert_eq!(n.label(), Some(RAIL_LISTBOX_LABEL));
        let b = n.bounds().expect("el ListBox publica bounds");
        assert!(b.x1 > b.x0 && b.y1 > b.y0, "bounds vacíos: {b:?}");
        assert!(
            n.children().contains(&fila.accesskit_id()),
            "la fila no cuelga del ListBox: {:?}",
            n.children()
        );
    }

    #[test]
    fn el_id_del_listbox_es_estable_entre_frames() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let a = listbox_frame(&ctx);
        let b = listbox_frame(&ctx);
        let id_de = |nodes: &[(egui::accesskit::NodeId, egui::accesskit::Node)]| {
            nodes
                .iter()
                .find(|(_, n)| n.role() == Role::ListBox)
                .map(|(id, _)| *id)
                .expect("falta el ListBox")
        };
        assert_eq!(id_de(&a), id_de(&b), "el ListBox cambia de id por frame");
    }
}
