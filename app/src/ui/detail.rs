//! Detalle del rol (V14 §3 D1-D9): tarjeta de piedra, preview con hotspot,
//! controles del visor, tira de cuadros, meta y acceso a la ayuda.
//!
//! El panel no recorta: el lado de la preview sale del alto del panel (§4) y
//! el resto del contenido vive en un scroll vertical con barra flotante de 8 pt
//! (fix D06/D07 del ui-pixel-audit).

use super::*;

use super::widgets::{
    badge, button, checkbox, divider, elide, icon_button, measure, paint_label, pointer_cursor,
    section_header, Btn, Icon, StatusKind,
};
use crate::theme::{self, color as C, metrics as M, size as S, text as T};
use eframe::egui;
use egui::{
    Align, Align2, Color32, CornerRadius, FontFamily, FontId, Id, Key, Layout, Pos2, Rect, Role,
    Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
};

// ---------------------------------------------------------------------------
// Ritmo vertical del detalle (§3/§4). Todo el alto del panel se reparte entre
// estos bloques: a 1280×800 entran sin scroll; debajo, el ScrollArea los lleva.
// ---------------------------------------------------------------------------

/// D8: alto de la fila del cursor asignado.
const ROW_ASSIGNED: f32 = 36.0;
/// D6/D9: alto de los controles (target mínimo 28).
const ROW_CONTROLS: f32 = 28.0;
/// D6: alto de la tira de cuadros.
const ROW_SCRUB: f32 = 24.0;
/// D7: alto de la grilla de meta.
const ROW_META: f32 = 48.0;
/// Fila del link de ayuda.
const ROW_HELP: f32 = 20.0;
/// §4: lado de la preview = clamp(alto_panel − 214, 120, 236).
const PREVIEW_OFFSET: f32 = 214.0;
const PREVIEW_MIN: f32 = 120.0;
const PREVIEW_MAX: f32 = 236.0;
/// §3 D3: la descripción se corta a 3 líneas (el resto va en tooltip).
const DESC_MAX_LINES: usize = 3;
/// §5: la confirmación de Restablecer vence a los 8 s (Escape cancela).
const RESET_ARM_SECS: f64 = 8.0;
/// Ancho mínimo del botón Restablecer con el texto armado "¿Restablecer?".
const RESET_MIN_W: f32 = 112.0;

impl App {
    // -----------------------------------------------------------------------
    // Detalle del rol
    // -----------------------------------------------------------------------

    pub(super) fn detail(&mut self, ui: &mut Ui) {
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

        // D1: tarjeta de piedra del panel completo, con marco dorado si el rol
        // está activo. Se pinta a mano para que el scroll no se lleve el fondo.
        let card = ui.available_rect_before_wrap();
        let card_state = if self.detail_status(&role.id) == StatusKind::Active {
            theme::State::Selected
        } else {
            theme::State::Normal
        };
        theme::panel(ui.painter(), card, theme::Kind::Card, card_state);
        // §4: el lado de la preview se calcula con el alto del panel, no con el
        // alto que sobra (así deja de comerse los controles: D06).
        ctx.memory_mut(|m| {
            m.data
                .insert_temp(Id::unique("wowc-detail-h"), card.height());
        });

        let inner = card.shrink(M::INSET);
        let mut scroll = egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .id_salt("wowc-detail-scroll");
        if role_changed {
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
            ui.set_clip_rect(inner.intersect(ui.clip_rect()));
            // D07: barra flotante de 8 pt con margen simétrico de 10 pt: el
            // contenido queda centrado (nada de gutter a un solo lado) y la
            // barra se apoya en ese margen, nunca encima del texto.
            let sc = &mut ui.spacing_mut().scroll;
            sc.floating = true;
            sc.bar_width = M::SCROLLBAR_W;
            sc.floating_width = M::SCROLLBAR_W;
            sc.handle_min_length = 24.0;
            sc.bar_inner_margin = 2.0;
            sc.content_margin = egui::Margin {
                left: 10,
                right: 10,
                top: 0,
                bottom: 0,
            };
            sc.bar_outer_margin = 0.0;
            // D07: sin pista visible en reposo (el track del theme es casi el
            // mismo tono que la piedra) y con foreground_color el handle usa
            // el fg_stroke del estado, que abajo teñimos de piedra y oro.
            sc.foreground_color = true;
            sc.dormant_background_opacity = 0.0;
            sc.dormant_handle_opacity = 0.55;
            let v = &mut ui.visuals_mut().widgets;
            v.inactive.fg_stroke = egui::Stroke::new(1.0, C::LINE_CONTROL);
            v.hovered.fg_stroke = egui::Stroke::new(1.0, C::GOLD_TEXT);
            v.active.fg_stroke = egui::Stroke::new(1.0, C::GOLD);
            scroll.show(ui, |ui| {
                self.detail_body(ui, &ctx, &role);
            });
        });
    }

    pub(super) fn detail_body(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        role: &crate::model::RoleDef,
    ) {
        // El ritmo lo marcan los theme::space de cada bloque, no el spacing global.
        ui.spacing_mut().item_spacing.y = 0.0;
        let total = self.lib.roles.len();
        let name = role_title(role);
        let entry = self.entry_of(&role.id);
        let status = self.detail_status(&role.id);

        // D2: eyebrow micro + badge de estado (forma + palabra, nunca sólo color).
        ui.horizontal(|ui| {
            ui.label(T::micro(format!("ROL {} DE {}", self.sel_role + 1, total)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                badge(ui, status_label(status), status);
            });
        });

        // D3: título del rol (Lato 700 22.4) con elipsis y tooltip si no entra.
        theme::space(ui, 4.0);
        let title = elide(ui, &name, S::TITLE, true, ui.available_width());
        let title_resp = ui.label(T::title(title.clone()));
        if title != name {
            title_resp.on_hover_text(&name);
        }

        // Descripción a 3 líneas como máximo; el texto completo va al tooltip.
        theme::space(ui, 4.0);
        let desc_font = FontId::new(S::BODY, FontFamily::Proportional);
        let (desc, desc_trimmed) = elide_lines(
            ui,
            &role.why,
            desc_font,
            DESC_MAX_LINES,
            ui.available_width(),
        );
        let desc_resp = ui.label(T::body(desc));
        if desc_trimmed {
            desc_resp.on_hover_text(&role.why);
        }

        divider(ui);
        section_header(ui, "Asignado a este rol", None);
        theme::space(ui, 4.0);

        // D8: fila del cursor asignado (pozo de campo + thumb 32 + nombre + estilo).
        let (row, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), ROW_ASSIGNED),
            Sense::hover(),
        );
        theme::panel(ui.painter(), row, theme::Kind::Field, theme::State::Normal);
        let p = ui.painter().clone();
        let thumb_rect = Rect::from_min_size(
            Pos2::new(row.left() + 2.0, row.center().y - 16.0),
            Vec2::splat(32.0),
        );
        theme::panel(&p, thumb_rect, theme::Kind::Well, theme::State::Normal);
        // Escala "fit" para no deformar cursores que no son cuadrados.
        if let Some(e) = &entry {
            let fit = 28.0 / e.width.max(e.height).max(1) as f32;
            self.draw_cursor(ctx, &p, thumb_rect.center(), e, fit, 0);
        }
        let (assigned_name, assigned_meta) = match &entry {
            Some(e) => (e.label.clone(), format!("{} / {}", role.label, role.id)),
            None => (
                "Sin asignar".to_string(),
                "Elegí un cursor en la biblioteca".to_string(),
            ),
        };
        let text_left = thumb_rect.right() + 10.0;
        let text_w = (row.right() - 8.0 - text_left).max(0.0);
        let assigned_name = elide(ui, &assigned_name, S::LABEL, true, text_w);
        paint_label(
            &p,
            Pos2::new(text_left, row.center().y - 8.5),
            Align2::LEFT_CENTER,
            &assigned_name,
            S::LABEL,
            true,
            C::TEXT,
        );
        let assigned_meta = elide(ui, &assigned_meta, S::CAPTION, false, text_w);
        paint_label(
            &p,
            Pos2::new(text_left, row.center().y + 9.0),
            Align2::LEFT_CENTER,
            &assigned_meta,
            S::CAPTION,
            false,
            C::MUTED,
        );
        a11y::label(
            ui,
            row,
            &format!(
                "Asignado a este rol: {}, {} / {}, {}",
                assigned_name,
                role.label,
                role.id,
                status_label(status)
            ),
            Role::Label,
        );

        // D9: zoom −/valor/+, Hotspot y Restablecer (con confirmación de 8 s).
        theme::space(ui, 8.0);
        let mut reset = false;
        let mut reset_inline = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if icon_button(ui, Icon::Minus, ROW_CONTROLS, "Menos zoom").clicked() {
                self.zoom = self.zoom.saturating_sub(1).max(2);
            }
            let (zoom_rect, zoom_resp) =
                ui.allocate_exact_size(Vec2::new(40.0, ROW_CONTROLS), Sense::hover());
            theme::panel(
                ui.painter(),
                zoom_rect,
                theme::Kind::Field,
                theme::State::Normal,
            );
            paint_label(
                ui.painter(),
                zoom_rect.center(),
                Align2::CENTER_CENTER,
                &format!("{}×", self.zoom),
                S::SMALL + 0.5,
                true,
                C::TEXT,
            );
            zoom_resp.widget_info(|| {
                WidgetInfo::labeled(Role::Label, true, format!("Aumento {}x", self.zoom))
            });
            zoom_resp.on_hover_text("Aumento del cursor en el visor");
            if icon_button(ui, Icon::Plus, ROW_CONTROLS, "Más zoom").clicked() {
                self.zoom = (self.zoom + 1).min(8);
            }
            ui.add_space(4.0);
            checkbox(ui, &mut self.show_hotspot, "Hotspot");
            // El botón comparte fila sólo si entra entero con el texto armado.
            if ui.available_width() >= RESET_MIN_W {
                reset_inline = true;
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.reset_button(ui, &role.id) {
                        reset = true;
                    }
                });
            }
        });
        if !reset_inline {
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

        // D4: preview grande en pozo field_inset, con el cursor animado sobre un
        // checkerboard oscuro. El lado sale del alto del panel (§4), no del alto
        // que sobra, y el cursor se escala para entrar siempre.
        theme::space(ui, 8.0);
        let panel_h = ctx
            .memory(|m| m.data.get_temp::<f32>(Id::unique("wowc-detail-h")))
            .unwrap_or_else(|| {
                let screen = ctx.content_rect();
                let lay = layout::layout(screen.width(), screen.height());
                (screen.height() - M::HEADER_H - lay.footer_h - 16.0).max(0.0)
            });
        let avail_w = ui.available_width();
        let side = ((panel_h - PREVIEW_OFFSET).clamp(PREVIEW_MIN, PREVIEW_MAX)).min(avail_w);
        let (area, _) = ui.allocate_exact_size(Vec2::new(avail_w, side), Sense::hover());
        let well = Rect::from_center_size(area.center(), Vec2::splat(side));
        let p = ui.painter().clone();
        theme::panel(&p, well, theme::Kind::Well, theme::State::Normal);
        let art_area = well.shrink(8.0);
        checkerboard(&p, art_area);

        let (idx, nframes) = match &entry {
            Some(e) => (self.preview_index(ctx, e), e.frames.len().max(1)),
            None => (0, 0),
        };
        let zoom = self.zoom as f32;
        let max_dim = entry
            .as_ref()
            .map(|e| e.width.max(e.height).max(1) as f32)
            .unwrap_or(1.0);
        let fit = (art_area.width().min(art_area.height()) / max_dim).max(0.5);
        let scale = zoom.min(fit);
        let clipped = p.with_clip_rect(art_area);
        let art = entry
            .as_ref()
            .and_then(|e| self.draw_cursor(ctx, &clipped, well.center(), e, scale, idx));

        // D5/D19: hotspot clavado al arte (no al borde del well), sin inset, con
        // tramo pleno dentro del cursor y extensión tenue al resto del pozo.
        let hair = theme::px(ui, 1.0);
        if let (Some(e), Some(img)) = (entry.as_ref(), art) {
            if self.show_hotspot {
                let hx = (img.left() + e.hotspot[0] as f32 * scale).clamp(img.left(), img.right());
                let hy = (img.top() + e.hotspot[1] as f32 * scale).clamp(img.top(), img.bottom());
                let faint = with_alpha(C::HOTSPOT, 90);
                let halo = with_alpha(C::HOTSPOT, 40);
                p.line_segment(
                    [Pos2::new(hx, img.top()), Pos2::new(hx, img.bottom())],
                    Stroke::new(hair, C::HOTSPOT),
                );
                p.line_segment(
                    [Pos2::new(img.left(), hy), Pos2::new(img.right(), hy)],
                    Stroke::new(hair, C::HOTSPOT),
                );
                p.line_segment(
                    [Pos2::new(hx, well.top() + 4.0), Pos2::new(hx, img.top())],
                    Stroke::new(hair, faint),
                );
                p.line_segment(
                    [
                        Pos2::new(hx, img.bottom()),
                        Pos2::new(hx, well.bottom() - 4.0),
                    ],
                    Stroke::new(hair, faint),
                );
                p.line_segment(
                    [Pos2::new(well.left() + 4.0, hy), Pos2::new(img.left(), hy)],
                    Stroke::new(hair, faint),
                );
                p.line_segment(
                    [
                        Pos2::new(img.right(), hy),
                        Pos2::new(well.right() - 4.0, hy),
                    ],
                    Stroke::new(hair, faint),
                );
                p.circle_filled(Pos2::new(hx, hy), 8.0, halo);
                p.circle_filled(Pos2::new(hx, hy), 3.0, C::HOTSPOT);
            }
        }
        if entry.is_none() {
            p.text(
                well.center(),
                Align2::CENTER_CENTER,
                "Sin cursor asignado",
                FontId::new(S::SMALL, FontFamily::Proportional),
                C::FAINT,
            );
        }
        // La preview no es interactiva, pero su contenido va en una label accesible.
        let preview_acc = match &entry {
            Some(e) => format!(
                "{}, {}, Hotspot ({}, {})",
                e.label,
                frames_word(nframes),
                hotspot_pct(e.hotspot[0], e.width),
                hotspot_pct(e.hotspot[1], e.height)
            ),
            None => "Sin cursor asignado".to_string(),
        };
        a11y::label(ui, well, &preview_acc, Role::Label);

        // D5: coordenadas del hotspot y cuadro actual de la animación.
        theme::space(ui, 4.0);
        ui.horizontal(|ui| {
            let hs = entry
                .as_ref()
                .map(|e| format!("hotspot {}, {}", e.hotspot[0], e.hotspot[1]))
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

        // D6: tira de cuadros (24 pt, gap 4) con borde de control, cuadro activo en
        // oro y flechas ←/→ cuando una celda tiene foco. Si no entran, se achican
        // antes que recortarse (nada clipado a 860×540).
        if nframes > 1 {
            theme::space(ui, 4.0);
            let gap = 4.0;
            let strip_w = ui.available_width();
            let cell_w = (((strip_w - gap * (nframes as f32 - 1.0)) / nframes as f32).floor())
                .clamp(14.0, ROW_SCRUB);
            let (strip, _) = ui.allocate_exact_size(Vec2::new(strip_w, ROW_SCRUB), Sense::hover());
            let p = ui.painter().clone();
            let mut click_pick: Option<usize> = None;
            let mut focused: Option<usize> = None;
            let mut x = strip.left();
            for i in 0..nframes {
                let cell =
                    Rect::from_min_size(Pos2::new(x, strip.top()), Vec2::new(cell_w, ROW_SCRUB));
                x += cell_w + gap;
                let resp = ui.interact(
                    cell,
                    Id::unique(("wowc-scrub", role.id.clone(), i)),
                    Sense::click(),
                );
                let selected = self.scrub == Some(i);
                p.rect_filled(cell, CornerRadius::ZERO, C::WELL);
                if let Some(e) = &entry {
                    if let Some(h) = self.tex_at(ctx, &e.id, i) {
                        p.image(h.id(), cell.shrink(2.0), uv_full(), Color32::WHITE);
                    }
                }
                let border = if selected { C::GOLD } else { C::LINE_CONTROL };
                p.rect_stroke(
                    cell,
                    CornerRadius::ZERO,
                    Stroke::new(theme::px(ui, 1.0), border),
                    StrokeKind::Inside,
                );
                if selected {
                    p.rect_stroke(
                        cell.shrink(theme::px(ui, 1.0)),
                        CornerRadius::ZERO,
                        Stroke::new(theme::px(ui, 2.0), C::GOLD),
                        StrokeKind::Inside,
                    );
                }
                if resp.has_focus() {
                    theme::ring(&p, cell);
                    focused = Some(i);
                }
                pointer_cursor(ui, &resp);
                resp.widget_info(|| {
                    WidgetInfo::selected(
                        Role::Button,
                        true,
                        selected,
                        format!("Cuadro {} de {}", i + 1, nframes),
                    )
                });
                if resp.clicked() {
                    click_pick = Some(i);
                }
            }
            // Flechas ←/→ dentro de la tira: mueven el cuadro mostrado.
            let mut key_pick: Option<usize> = None;
            if let Some(f) = focused {
                let left = ctx.input(|i| i.key_pressed(Key::ArrowLeft));
                let right = ctx.input(|i| i.key_pressed(Key::ArrowRight));
                if left || right {
                    let target = match self.scrub {
                        Some(cur) => {
                            if left {
                                cur.saturating_sub(1)
                            } else {
                                (cur + 1).min(nframes - 1)
                            }
                        }
                        None => f,
                    };
                    if Some(target) != self.scrub {
                        key_pick = Some(target);
                    }
                }
            }
            if let Some(i) = key_pick {
                self.scrub = Some(i);
            } else if let Some(i) = click_pick {
                self.scrub = if self.scrub == Some(i) { None } else { Some(i) };
            }
        }

        // Sin divider acá: a 1280 la tira de cuadros + 3 líneas de descripción
        // dejaban el bloque 10 pt fuera del alto útil (el meta se cortaba).
        theme::space(ui, 4.0);

        // D7: grilla de meta en 3 columnas, siempre visible (fix D06).
        let (tamano, formato, cuadros) = match &entry {
            Some(e) => (
                format!("{}×{} px", e.width, e.height),
                if e.animated {
                    ".ani".to_string()
                } else {
                    ".cur".to_string()
                },
                e.frames.len().max(1).to_string(),
            ),
            None => ("—".to_string(), "—".to_string(), "—".to_string()),
        };
        let grid_w = ui.available_width();
        let (grid, _) = ui.allocate_exact_size(Vec2::new(grid_w, ROW_META), Sense::hover());
        let p = ui.painter().clone();
        let col_w = grid_w / 3.0;
        let cells = [
            ("TAMAÑO", tamano),
            ("FORMATO", formato),
            ("CUADROS", cuadros),
        ];
        for (i, (key, value)) in cells.iter().enumerate() {
            let col = Rect::from_min_size(
                Pos2::new(grid.left() + col_w * i as f32, grid.top() + 8.0),
                Vec2::new(col_w, 32.0),
            );
            p.text(
                Pos2::new(col.left(), col.top()),
                Align2::LEFT_TOP,
                key,
                FontId::new(S::MICRO, theme::font::body_bold()),
                C::MUTED,
            );
            p.text(
                Pos2::new(col.left(), col.top() + 18.0),
                Align2::LEFT_TOP,
                value,
                FontId::new(S::MONO, FontFamily::Monospace),
                C::TEXT,
            );
            a11y::label(ui, col, &format!("{}: {}", key, value), Role::Label);
        }

        divider(ui);

        // Fila final: ayuda del rol + recordatorio de navegación por teclado.
        let (help_row, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_HELP), Sense::hover());
        let p = ui.painter().clone();
        let link_text = "¿Qué es este rol?";
        let link_w = measure(ui, link_text, S::COMPACT, false);
        let link_rect = Rect::from_min_size(
            Pos2::new(help_row.left(), help_row.top()),
            Vec2::new(link_w + 4.0, ROW_HELP),
        );
        let link = ui.interact(link_rect, Id::unique("wowc-detail-help"), Sense::click());
        paint_label(
            &p,
            Pos2::new(link_rect.left(), link_rect.center().y),
            Align2::LEFT_CENTER,
            link_text,
            S::COMPACT,
            false,
            C::GOLD_TEXT,
        );
        if link.hovered() {
            let y = link_rect.center().y + 8.0;
            p.line_segment(
                [
                    Pos2::new(link_rect.left(), y),
                    Pos2::new(link_rect.left() + link_w, y),
                ],
                Stroke::new(theme::px(ui, 1.0), C::GOLD_TEXT),
            );
        }
        if link.has_focus() {
            theme::ring(&p, link_rect);
        }
        pointer_cursor(ui, &link);
        link.widget_info(|| WidgetInfo::labeled(Role::Link, true, link_text));
        if link.clicked() {
            self.open_help(ctx);
        }
        p.text(
            Pos2::new(help_row.right(), help_row.center().y),
            Align2::RIGHT_CENTER,
            "← → ↑ ↓ cambian de rol",
            FontId::new(S::CAPTION, FontFamily::Proportional),
            C::MUTED,
        );
    }

    // -----------------------------------------------------------------------
    // Estado y animación
    // -----------------------------------------------------------------------

    /// Estado semántico del rol a partir de la config y de lo instalado.
    fn detail_status(&self, role_id: &str) -> StatusKind {
        let assigned = self.cfg.assign.get(role_id);
        let installed = self.installed.by_role.get(role_id);
        match (assigned, installed) {
            (Some(a), Some(i)) if a == i => StatusKind::Active,
            (_, Some(_)) => StatusKind::Pending,
            _ => StatusKind::Missing,
        }
    }

    pub(super) fn preview_index(&mut self, ctx: &egui::Context, e: &Entry) -> usize {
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

    // -----------------------------------------------------------------------
    // Acciones
    // -----------------------------------------------------------------------

    /// Restablecer en dos pasos, sin modal: el primer clic arma el botón
    /// ("¿Restablecer?"), el segundo dentro de 8 s lo ejecuta y Escape cancela.
    pub(super) fn reset_button(&mut self, ui: &mut Ui, role_id: &str) -> bool {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let arm_id = Id::unique(("wowc-reset-arm", role_id));
        let armed_at = ctx.memory(|m| m.data.get_temp::<f64>(arm_id));
        let mut armed = armed_at.map(|t| now - t < RESET_ARM_SECS).unwrap_or(false);
        if armed_at.is_some() && !armed {
            ctx.memory_mut(|m| m.data.remove_temp::<f64>(arm_id));
        }
        // §5: Escape cancela la confirmación pendiente.
        if armed && ctx.input(|i| i.key_pressed(Key::Escape)) {
            ctx.memory_mut(|m| m.data.remove_temp::<f64>(arm_id));
            armed = false;
        }
        let label = if armed {
            "¿Restablecer?"
        } else {
            "Restablecer"
        };
        let tooltip = if armed {
            "Apretá de nuevo para confirmar. Escape cancela."
        } else {
            "Vuelve al cursor recomendado del pack para este rol."
        };
        let resp =
            button(ui, Btn::ghost(label).h(ROW_CONTROLS).min_w(RESET_MIN_W)).on_hover_text(tooltip);
        if !resp.clicked() {
            return false;
        }
        if armed {
            ctx.memory_mut(|m| m.data.remove_temp::<f64>(arm_id));
            // §5: confirmación anunciada por live region (polite).
            let mut msg = format!("{} volvió al cursor del pack.", self.role_title_of(role_id));
            if self.pending_count() > 0 {
                msg.push_str(" Apretá Aplicar.");
            }
            a11y::live(&ctx, resp.id, &msg, false);
            return true;
        }
        ctx.memory_mut(|m| m.data.insert_temp(arm_id, now));
        a11y::live(
            &ctx,
            resp.id,
            "Restablecer: apretá de nuevo para confirmar. Escape cancela.",
            false,
        );
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(RESET_ARM_SECS));
        false
    }

    /// Abre la ayuda y pide que el modal scrollee al rol seleccionado y que
    /// arranque con foco (para poder cerrarlo con Enter/Escape).
    pub(super) fn open_help(&mut self, ctx: &egui::Context) {
        self.show_help = true;
        ctx.memory_mut(|m| {
            m.data.insert_temp(Id::unique("wowc-help-scroll"), true);
            m.data.insert_temp(Id::unique("wowc-help-focus"), true);
        });
    }

    /// Nombre visible del rol (label_es si existe).
    fn role_title_of(&self, role_id: &str) -> String {
        self.lib
            .roles
            .iter()
            .find(|r| r.id == role_id)
            .map(role_title)
            .unwrap_or_else(|| role_id.to_string())
    }

    // -----------------------------------------------------------------------
    // Pintado del cursor
    // -----------------------------------------------------------------------

    pub(super) fn draw_cursor(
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
        p.image(handle.id(), rect, uv_full(), Color32::WHITE);
        Some(rect)
    }

    pub(super) fn tex_at(
        &mut self,
        ctx: &egui::Context,
        id: &str,
        idx: usize,
    ) -> Option<TextureHandle> {
        let tex = self.textures(ctx, id)?;
        if tex.frames.is_empty() {
            return None;
        }
        let i = idx.min(tex.frames.len() - 1);
        tex.frames.get(i).cloned()
    }
}

// ---------------------------------------------------------------------------
// Helpers de pintado y texto
// ---------------------------------------------------------------------------

/// UV completa de una textura (egui 0.37 ya no exporta una const global).
fn uv_full() -> Rect {
    Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0))
}

/// Color del token con otro alfa (para halos y extensiones tenues).
fn with_alpha(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

/// Nombre visible del rol: label_es si existe, si no el label del library.
fn role_title(role: &crate::model::RoleDef) -> String {
    role.label_es.clone().unwrap_or_else(|| role.label.clone())
}

/// Palabra del estado para el badge y el nombre accesible.
fn status_label(st: StatusKind) -> &'static str {
    match st {
        StatusKind::Active => "Activo",
        StatusKind::Pending => "Pendiente",
        StatusKind::Missing => "Sin instalar",
        StatusKind::Incomplete => "Incompleto",
    }
}

/// "1 cuadro" / "N cuadros".
fn frames_word(n: usize) -> String {
    if n == 1 {
        "1 cuadro".to_string()
    } else {
        format!("{} cuadros", n)
    }
}

/// Porcentaje del hotspot dentro del arte (redondeado, como en el nombre §D5).
fn hotspot_pct(coord: i32, dim: u32) -> String {
    let d = dim.max(1) as f32;
    format!("{} %", ((coord.max(0) as f32 / d) * 100.0).round() as i32)
}

/// Checkerboard oscuro del pozo de la preview (8 pt, derivado de tokens).
fn checkerboard(p: &egui::Painter, rect: Rect) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let p = p.with_clip_rect(rect);
    let cell = 8.0;
    let cols = (rect.width() / cell).ceil() as i32;
    let rows = (rect.height() / cell).ceil() as i32;
    let dark = with_alpha(C::RAISED, 90);
    for row in 0..rows {
        for col in 0..cols {
            if (row + col) % 2 == 0 {
                continue;
            }
            let min = rect.min + Vec2::new(col as f32 * cell, row as f32 * cell);
            p.rect_filled(
                Rect::from_min_size(min, Vec2::splat(cell)),
                CornerRadius::ZERO,
                dark,
            );
        }
    }
}

/// Recorta `text` a `max_lines` líneas de `font_id` a `max_w` de ancho.
/// Devuelve el texto recortado con "…" y si hubo recorte (para el tooltip).
fn elide_lines(
    ui: &Ui,
    text: &str,
    font_id: FontId,
    max_lines: usize,
    max_w: f32,
) -> (String, bool) {
    if text.is_empty() || max_w <= 0.0 || max_lines == 0 {
        return (String::new(), false);
    }
    // Painter::layout memoiza y es la vía pública para medir texto con wrap.
    let fits = |s: &str| {
        ui.painter()
            .layout(s.to_owned(), font_id.clone(), Color32::WHITE, max_w)
            .rows
            .len()
            <= max_lines
    };
    if fits(text) {
        return (text.to_owned(), false);
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let mut candidate: String = chars[..mid].iter().collect();
        candidate.push('…');
        if fits(&candidate) {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let mut out: String = chars[..lo].iter().collect();
    out.push('…');
    (out, true)
}
