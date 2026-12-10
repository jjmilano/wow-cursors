//! Modales V14 (§3 M1–M3): ayuda (F1), restaurar, bienvenida y cierre con
//! cambios sin aplicar. Todos con backdrop total, panel de piedra centrado,
//! ancho fijo, cuerpo con scroll propio y foco inicial en la acción segura.

use super::*;

/// Hook de QA (solo debug): abre un modal por env var para poder capturarlo.
#[cfg(debug_assertions)]
fn qa_modal(name: &str) -> bool {
    std::env::var("WOWC_QA_MODAL")
        .map(|v| v == name)
        .unwrap_or(false)
}

/// Backdrop total: rgba(0,0,0,0.67) (§4 M1).
const BACKDROP: u8 = 171;
const PAD: f32 = 20.0;
const PAD_WELCOME: f32 = 22.0;
const W_HELP: f32 = 560.0;
const W_WELCOME: f32 = 520.0;
const W_RESTORE: f32 = 470.0;
const W_CLOSE: f32 = 430.0;

const WELCOME_STEPS: [(&str, &str); 3] = [
    (
        "1",
        "Elegí un rol|En la lista de la izquierda están los 17 roles de Windows y para qué se usa cada uno.",
    ),
    (
        "2",
        "Elegí su cursor|En el selector ves animados, recomendados y los dibujados. Un clic en un cursor de la derecha lo asigna.",
    ),
    (
        "3",
        "Aplicá los cambios|Al final, el botón dorado copia los archivos y registra el esquema en Windows.",
    ),
];

fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

fn modal_frame(pad: f32) -> Frame {
    Frame::NONE
        .fill(C::SURFACE)
        .stroke(Stroke::new(1.0, C::GOLD_MID))
        .shadow(theme::color::soft_shadow())
        .inner_margin(pad)
}

fn backdrop() -> Color32 {
    Color32::from_black_alpha(BACKDROP)
}

/// Piedra + marco dorado por debajo del contenido (el Frame del Modal se pinta
/// antes de que exista el rect final, así que va con un placeholder).
fn modal_bg(ui: &Ui, idx: egui::layers::ShapeIdx, pad: f32) {
    let ppp = ui.ctx().pixels_per_point().max(0.01);
    let rect = theme::snap_rect(ui.min_rect().expand(pad), ppp);
    let mut shapes: Vec<egui::Shape> = Vec::new();
    for tex in [textures::Tex::PanelStone, textures::Tex::FrameGold] {
        if let Some(id) = textures::texture_id(tex) {
            if let Some(mesh) = textures::nine_slice_mesh(tex, rect, ppp, id, Color32::WHITE) {
                shapes.push(egui::Shape::Mesh(mesh.into()));
            }
        }
    }
    ui.painter().set(idx, egui::Shape::Vec(shapes));
}

/// Cabecera común: icono 24 + título display + subtítulo caption (M2).
pub(super) fn modal_head(ui: &mut Ui, kind: Icon, title: &str, sub: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
        icon_at(ui.painter(), rect.center(), kind, C::GOLD, 24.0);
        ui.add_space(10.0);
        ui.vertical(|ui| {
            ui.label(T::display(title));
            ui.label(T::caption(sub));
        });
    });
}

/// "2026-12-09T21:00:00Z" → "09/12/2026 a las 21:00" (fallback: el ISO crudo).
pub(super) fn stamp_legible(iso: &str) -> String {
    let (Some(date), Some(time)) = (iso.get(0..10), iso.get(11..16)) else {
        return iso.to_string();
    };
    let mut parts = date.split('-');
    let parsed = (parts.next(), parts.next(), parts.next());
    if let (Some(y), Some(m), Some(d)) = parsed {
        if let (Ok(y), Ok(m), Ok(d)) = (y.parse::<u16>(), m.parse::<u16>(), d.parse::<u16>()) {
            return format!("{d:02}/{m:02}/{y} a las {time}");
        }
    }
    iso.to_string()
}

/// Alto máximo disponible para el cuerpo de un modal: content_h − 32 (§4).
/// Live region para los mensajes de estado que sólo viven en `App::status`.
///
/// El footer no pinta `Status::Idle` (P2-6 del reporte a11y), así que "Listo,
/// no toqué nada." y "Seguís acá" no aparecían ni se anunciaban. Se publica una
/// región `Status`/polite de un solo frame en la esquina del contenido, fuera de
/// la vista (1x1 pt), igual que el aviso de importación de main.rs; no pinta nada.
fn announce_modal_status(ctx: &egui::Context, text: &str) {
    // Sin widget propio: `a11y::live` publica un nodo `Status`/polite en la raíz
    // del árbol en cuanto el texto cambia (es el caso "nodo no-widget" de
    // `is_accesskit_visible`), así que no hace falta un `Area` invisible ni un
    // target de 1x1 que además quedaría fuera del foco.
    a11y::live(ctx, Id::unique("wowc-modal-live"), text, false);
}
fn body_budget(ctx: &egui::Context, chrome_h: f32) -> f32 {
    (ctx.content_rect().height() - 32.0 - chrome_h).max(140.0)
}

fn step_row(ui: &mut Ui, n: &str, title: &str, text: &str) {
    ui.horizontal_top(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::new(22.0, 22.0), Sense::hover());
        theme::diamond(ui.painter(), r.center(), 11.0, C::GOLD_SOFT);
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
            ui.label(T::caption(text.to_string()));
            ui.add_space(10.0);
        });
    });
}

impl App {
    // -----------------------------------------------------------------------
    // Ayuda (F1)
    // -----------------------------------------------------------------------

    pub(super) fn help_modal(&mut self, ctx: &egui::Context) {
        #[cfg(debug_assertions)]
        if qa_modal("help") {
            self.show_help = true;
        }
        if !self.show_help {
            return;
        }
        let id = Id::unique("wowc-help-modal");
        let focus_key = Id::unique("wowc-focus-help");
        let focus_first = ctx.memory(|m| {
            m.data
                .get_temp::<bool>(Id::unique("wowc-help-focus"))
                .unwrap_or(false)
        });
        if focus_first {
            ctx.memory_mut(|m| {
                m.data.remove_temp::<bool>(Id::unique("wowc-help-focus"));
            });
            a11y::remember(ctx, focus_key);
        }
        let scroll_to = ctx
            .memory(|m| m.data.get_temp::<bool>(Id::unique("wowc-help-scroll")))
            .unwrap_or(false);
        if scroll_to {
            ctx.memory_mut(|m| {
                m.data.remove_temp::<bool>(Id::unique("wowc-help-scroll"));
            });
        }

        let sel = self.sel_role;
        let roles: Vec<(String, String, bool)> = self
            .lib
            .roles
            .iter()
            .enumerate()
            .map(|(i, r)| (role_name(r).to_string(), r.why.clone(), i == sel))
            .collect();
        let entries = self.lib.entries.len();
        // Cuerpo con scroll: media pantalla, con techo y piso, y nunca más alto
        // de lo que deja content_h - 32 (§4). 252 = cabeza + intro + pie medidos.
        let tope = body_budget(ctx, 252.0);
        let scroll_h = (ctx.content_rect().height() * 0.5)
            .clamp(180.0, 340.0)
            .min(tope);
        let mut close = false;

        let resp = egui::Modal::new(id)
            .frame(modal_frame(PAD))
            .backdrop_color(backdrop())
            .show(ctx, |ui| {
                ui.set_width(W_HELP - 2.0 * PAD);
                let bg = ui.painter().add(egui::Shape::Noop);
                modal_head(
                    ui,
                    Icon::Help,
                    "Cómo funciona",
                    "Un cursor de World of Warcraft para cada rol de Windows",
                );
                ui.add_space(10.0);
                ui.label(T::body_dim(
                    "Windows pide un cursor distinto según lo que estás haciendo: una manito para los enlaces, un reloj mientras carga, una I para escribir, una flecha para cambiar el tamaño. Esta app le da a cada uno de esos 17 roles el cursor de WoW que le corresponde.",
                ));
                ui.add_space(12.0);
                egui::ScrollArea::vertical()
                    .id_salt("wowc-help-body")
                    .max_height(scroll_h)
                    .show(ui, |ui| {
                        section_header(ui, "LOS 17 ROLES", Some("y cuándo aparece cada uno"));
                        ui.add_space(4.0);
                        for (i, (name, why, selected)) in roles.iter().enumerate() {
                            let (rect, row) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 38.0),
                                Sense::hover(),
                            );
                            if *selected {
                                ui.painter().rect_filled(rect, CornerRadius::ZERO, C::SELECTED_FILL);
                            }
                            paint_label(
                                ui.painter(),
                                Pos2::new(rect.left() + 2.0, rect.top() + 7.0),
                                Align2::LEFT_TOP,
                                &format!("{:02}", i + 1),
                                S::MICRO,
                                true,
                                if *selected { C::GOLD_TEXT } else { C::MUTED },
                            );
                            paint_label(
                                ui.painter(),
                                Pos2::new(rect.left() + 28.0, rect.top() + 6.0),
                                Align2::LEFT_TOP,
                                name,
                                S::LABEL,
                                *selected,
                                if *selected { C::TEXT } else { C::TEXT_2 },
                            );
                            let why_txt =
                                elide(ui, why, S::CAPTION, false, (rect.width() - 30.0).max(60.0));
                            paint_label(
                                ui.painter(),
                                Pos2::new(rect.left() + 28.0, rect.top() + 23.0),
                                Align2::LEFT_TOP,
                                &why_txt,
                                S::CAPTION,
                                false,
                                C::MUTED,
                            );
                            if *selected && scroll_to {
                                row.scroll_to_me(Some(Align::Center));
                            }
                            // P2-7: `a11y::label` deriva el Id del rect y las
                            // filas viven en un ScrollArea, así que al scrollear el
                            // nodo cambiaba de identidad. El Response ya trae un Id
                            // estable: se publica sobre él, mismo rol y etiqueta.
                            row.widget_info(|| WidgetInfo::labeled(Role::Label, true, name));
                        }
                        ui.add_space(10.0);
                        divider(ui);
                        section_header(ui, "SUMAR TUS CURSORES", None);
                        ui.add_space(4.0);
                        ui.label(T::body(
                            "Arrastrá un .cur o .ani a la ventana. Se suman a la biblioteca y los podés asignar como cualquier otro.",
                        ));
                        ui.add_space(10.0);
                        divider(ui);
                        section_header(ui, "SI ALGO SALE MAL", None);
                        ui.add_space(4.0);
                        ui.label(T::body(
                            "Restaurar vuelve a tus punteros anteriores. Reparar archivos reescribe los que falten. Antes de aplicar se guarda un backup.",
                        ));
                    });

                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.label(T::caption(format!(
                        "{} roles · {} cursores en la biblioteca · v{}",
                        roles_count(&roles),
                        entries,
                        version()
                    )));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let ok = button(ui, Btn::primary("Entendido"));
                        if focus_first {
                            ok.request_focus();
                        }
                        if ok.clicked() {
                            close = true;
                        }
                    });
                });
                modal_bg(ui, bg, PAD);
            });

        a11y::dialog(ctx, id, "Cómo funciona", false);
        if close || resp.should_close() {
            self.show_help = false;
            a11y::restore(ctx, focus_key);
        }
    }

    // -----------------------------------------------------------------------
    // Restaurar Windows
    // -----------------------------------------------------------------------

    pub(super) fn restore_modal(&mut self, ctx: &egui::Context) {
        #[cfg(debug_assertions)]
        {
            let qa_stale = qa_modal("restore-stale");
            let qa_incompleto = qa_modal("restore-incomplete");
            if qa_modal("restore") || qa_stale || qa_incompleto {
                self.confirm_restore = true;
                if qa_incompleto {
                    let mut values = std::collections::BTreeMap::new();
                    for r in &self.lib.roles {
                        values.insert(r.id.clone(), "no-existe-en-disco.cur".to_string());
                    }
                    self.cfg.backup = Some(crate::model::Backup {
                        default_name: "Windows Default".to_string(),
                        values,
                        captured_at: Some("2026-10-20T18:05:00Z".to_string()),
                        ..Default::default()
                    });
                } else if qa_stale || self.cfg.backup.is_none() {
                    let fecha = Some("2026-10-20T18:05:00Z".to_string());
                    match &mut self.cfg.backup {
                        Some(b) => b.captured_at = fecha,
                        None => {
                            self.cfg.backup = Some(crate::model::Backup {
                                default_name: "Windows Default".to_string(),
                                values: Default::default(),
                                captured_at: fecha,
                                ..Default::default()
                            })
                        }
                    }
                }
            }
        }
        if !self.confirm_restore {
            ctx.memory_mut(|m| {
                m.data.remove_temp::<bool>(Id::unique("wowc-restore-seen"));
            });
            return;
        }
        let id = Id::unique("wowc-restore-modal");
        let focus_key = Id::unique("wowc-focus-restore");
        let seen = ctx
            .memory(|m| m.data.get_temp::<bool>(Id::unique("wowc-restore-seen")))
            .unwrap_or(false);
        ctx.memory_mut(|m| {
            m.data.insert_temp(Id::unique("wowc-restore-seen"), true);
        });
        if !seen {
            a11y::remember(ctx, focus_key);
        }

        let plan = crate::restore_plan(self.cfg.backup.as_ref(), false);
        let missing = match &plan {
            crate::RestorePlan::Incompleto(miss) => miss.len(),
            _ => 0,
        };
        let has_backup = self.cfg.backup.is_some();
        let stale = self
            .cfg
            .backup
            .as_ref()
            .map(|b| winsys::backup_is_stale(b, crate::BACKUP_MAX_AGE_DAYS))
            .unwrap_or(false);
        let when = self
            .cfg
            .backup
            .as_ref()
            .and_then(|b| b.captured_at.as_deref().map(stamp_legible))
            .unwrap_or_else(|| "al instalar la app".to_string());

        let mut cancel = false;
        let mut confirm = false;
        let mut force = false;

        let resp = egui::Modal::new(id)
            .frame(modal_frame(PAD))
            .backdrop_color(backdrop())
            .show(ctx, |ui| {
                ui.set_width(W_RESTORE - 2.0 * PAD);
                let bg = ui.painter().add(egui::Shape::Noop);
                modal_head(ui, Icon::Reset, "Restaurar Windows", "Volver a los punteros originales");
                ui.add_space(12.0);

                if missing > 0 {
                    ui.label(T::body(format!(
                        "No restauré nada: al backup le faltan {missing} archivos. Windows sigue como estaba."
                    )));
                    ui.add_space(6.0);
                    ui.label(T::caption(
                        "Podés volver sólo los roles que tienen archivo; el resto queda como está.",
                    ));
                } else if has_backup {
                    ui.label(T::body(format!(
                        "Vas a volver a tu esquema anterior (capturado el {when}). También se apaga Reaplicar al iniciar sesión."
                    )));
                    if stale {
                        ui.add_space(6.0);
                        ui.label(T::caption(
                            "Es un backup de hace más de 30 días: puede no reflejar tu configuración actual.",
                        ).color(C::WARN));
                    }
                } else {
                    ui.label(T::body(
                        "No hay un backup guardado: vas a volver a los punteros por defecto de Windows.",
                    ));
                }

                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let danger_label = if missing > 0 {
                            "Restaurar lo que se pueda"
                        } else if has_backup {
                            "Restaurar mi esquema anterior"
                        } else {
                            "Usar los punteros por defecto"
                        };
                        let run = button(ui, Btn::danger(danger_label));
                        if run.clicked() {
                            if missing > 0 {
                                force = true;
                            } else {
                                confirm = true;
                            }
                        }
                        ui.add_space(8.0);
                        let no = button(ui, Btn::primary("Cancelar"));
                        if !seen {
                            no.request_focus();
                        }
                        if no.clicked() {
                            cancel = true;
                        }
                    });
                });
                modal_bg(ui, bg, PAD);
            });

        a11y::dialog(ctx, id, "Restaurar Windows", true);
        if cancel || resp.should_close() {
            self.confirm_restore = false;
            self.status = "Listo, no toqué nada.".to_string();
            self.status_kind = Status::Idle;
            announce_modal_status(ctx, &self.status);
            a11y::restore(ctx, focus_key);
        } else if force {
            self.confirm_restore = false;
            a11y::restore(ctx, focus_key);
            self.do_restore_with(true);
        } else if confirm {
            self.confirm_restore = false;
            a11y::restore(ctx, focus_key);
            self.do_restore_now();
        }
        if !self.confirm_restore {
            ctx.memory_mut(|m| {
                m.data.remove_temp::<bool>(Id::unique("wowc-restore-seen"));
            });
        }
    }

    // -----------------------------------------------------------------------
    // Bienvenida (primer arranque)
    // -----------------------------------------------------------------------

    pub(super) fn welcome_modal(&mut self, ctx: &egui::Context) {
        if !self.first_run {
            return;
        }
        let id = Id::unique("wowc-welcome-modal");
        let focus_key = Id::unique("wowc-focus-welcome");
        let seen = ctx
            .memory(|m| m.data.get_temp::<bool>(Id::unique("wowc-welcome-seen")))
            .unwrap_or(false);
        ctx.memory_mut(|m| {
            m.data.insert_temp(Id::unique("wowc-welcome-seen"), true);
        });
        if !seen {
            a11y::remember(ctx, focus_key);
        }
        let failed = ctx
            .memory(|m| m.data.get_temp::<bool>(Id::unique("wowc-welcome-failed")))
            .unwrap_or(false);
        let focus_pending = !seen
            || ctx
                .memory(|m| m.data.get_temp::<bool>(Id::unique("wowc-welcome-focus")))
                .unwrap_or(false);
        if focus_pending {
            ctx.memory_mut(|m| {
                m.data.remove_temp::<bool>(Id::unique("wowc-welcome-focus"));
            });
        }

        let cta = if failed {
            "Reintentar"
        } else {
            "Instalar los 17 cursores"
        };
        let mut start = false;
        let mut review = false;

        let resp = egui::Modal::new(id)
            .frame(modal_frame(PAD_WELCOME))
            .backdrop_color(backdrop())
            .show(ctx, |ui| {
                ui.set_width(W_WELCOME - 2.0 * PAD_WELCOME);
                let bg = ui.painter().add(egui::Shape::Noop);
                modal_head(
                    ui,
                    Icon::Sparkle,
                    "WoW Cursors",
                    "Cursores de World of Warcraft para Windows",
                );
                ui.add_space(10.0);
                ui.label(T::body_dim(
                    "Tres pasos y tenés los 17 roles con cursores inspirados en Warcraft, cada uno donde corresponde.",
                ));
                ui.add_space(4.0);
                ui.label(T::caption(
                    "Si algo no te gusta, Restaurar te devuelve los punteros que tenías.",
                ));
                ui.add_space(16.0);
                for (n, step) in WELCOME_STEPS {
                    let (title, text) = step.split_once('|').unwrap_or((step, ""));
                    step_row(ui, n, title, text);
                }
                ui.label(T::caption(format!(
                    "Todo queda en %LOCALAPPDATA%\\Microsoft\\Windows\\Cursors\\{}",
                    winsys::FOLDER
                )));
                if failed {
                    ui.add_space(10.0);
                    ui.label(T::compact("No se aplicó nada").color(C::ERR));
                    ui.label(T::caption(
                        "Tus cursores anteriores siguen intactos.",
                    ));
                }
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let go = button(ui, Btn::primary(cta));
                        if focus_pending {
                            go.request_focus();
                        }
                        if go.clicked() {
                            start = true;
                        }
                        ui.add_space(8.0);
                        if button(ui, Btn::ghost("Revisar primero")).clicked() {
                            review = true;
                        }
                    });
                });
                modal_bg(ui, bg, PAD_WELCOME);
            });

        a11y::dialog(ctx, id, "WoW Cursors", false);
        if start {
            // El apply es sincrónico: si falla, el modal queda abierto con
            // "Reintentar" y el error (§5 welcome).
            self.do_apply();
            if self.status_kind == Status::Err {
                ctx.memory_mut(|m| {
                    m.data.insert_temp(Id::unique("wowc-welcome-failed"), true);
                    m.data.insert_temp(Id::unique("wowc-welcome-focus"), true);
                });
                ctx.request_repaint();
            } else {
                self.first_run = false;
                a11y::restore(ctx, focus_key);
                ctx.memory_mut(|m| {
                    m.data
                        .remove_temp::<bool>(Id::unique("wowc-welcome-failed"));
                });
            }
        } else if review || resp.should_close() {
            self.first_run = false;
            let _ = assets::try_save_config(&self.cfg);
            self.status = "Listo. Elegí un rol de la izquierda para empezar.".to_string();
            self.status_kind = Status::Idle;
            a11y::restore(ctx, focus_key);
        }
        if !self.first_run {
            ctx.memory_mut(|m| {
                m.data.remove_temp::<bool>(Id::unique("wowc-welcome-seen"));
                m.data
                    .remove_temp::<bool>(Id::unique("wowc-welcome-failed"));
            });
        }
    }

    // -----------------------------------------------------------------------
    // Cerrar con cambios sin aplicar
    // -----------------------------------------------------------------------

    pub(super) fn close_modal(&mut self, ctx: &egui::Context) {
        #[cfg(debug_assertions)]
        if qa_modal("close") {
            ctx.memory_mut(|m| {
                m.data.insert_temp(Id::unique("wowc-close-modal"), true);
                m.data.insert_temp(Id::unique("wowc-close-focus"), true);
            });
        }
        let open = ctx
            .memory(|m| m.data.get_temp::<bool>(Id::unique("wowc-close-modal")))
            .unwrap_or(false);
        if !open {
            return;
        }
        let pending = self.pending_count();
        #[cfg(debug_assertions)]
        let pending = if qa_modal("close") {
            pending.max(5)
        } else {
            pending
        };
        if pending == 0 {
            ctx.memory_mut(|m| {
                m.data.remove_temp::<bool>(Id::unique("wowc-close-modal"));
                m.data.remove_temp::<bool>(Id::unique("wowc-close-focus"));
            });
            return;
        }

        let id = Id::unique("wowc-close-modal-panel");
        let focus_key = Id::unique("wowc-focus-close");
        let focus_first = ctx
            .memory(|m| m.data.get_temp::<bool>(Id::unique("wowc-close-focus")))
            .unwrap_or(false);
        if focus_first {
            ctx.memory_mut(|m| {
                m.data.remove_temp::<bool>(Id::unique("wowc-close-focus"));
            });
            a11y::remember(ctx, focus_key);
        }

        let mut stay = false;
        let mut leave = false;
        let resp = egui::Modal::new(id)
            .frame(modal_frame(PAD))
            .backdrop_color(backdrop())
            .show(ctx, |ui| {
                ui.set_width(W_CLOSE - 2.0 * PAD);
                let bg = ui.painter().add(egui::Shape::Noop);
                modal_head(
                    ui,
                    Icon::Info,
                    "Cambios sin aplicar",
                    "Todavía no se aplicaron al sistema",
                );
                ui.add_space(12.0);
                ui.label(T::body(format!(
                    "Tenés {pending} {} sin aplicar. Si salís ahora, Windows sigue con lo que tenía; tus cambios quedan guardados para la próxima.",
                    plural(pending)
                )));
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, Btn::danger("Salir sin aplicar")).clicked() {
                            leave = true;
                        }
                        ui.add_space(8.0);
                        let here = button(ui, Btn::primary("Seguir acá"));
                        if focus_first {
                            here.request_focus();
                        }
                        if here.clicked() {
                            stay = true;
                        }
                    });
                });
                modal_bg(ui, bg, PAD);
            });

        a11y::dialog(ctx, id, "Cambios sin aplicar", true);
        if leave {
            ctx.memory_mut(|m| {
                m.data.insert_temp(Id::unique("wowc-close-confirmed"), true);
                m.data.remove_temp::<bool>(Id::unique("wowc-close-modal"));
            });
            a11y::restore(ctx, focus_key);
            ctx.send_viewport_cmd(ViewportCommand::Close);
        } else if stay || resp.should_close() {
            ctx.memory_mut(|m| {
                m.data.remove_temp::<bool>(Id::unique("wowc-close-modal"));
            });
            self.status = "Seguís acá: los cambios siguen sin aplicar.".to_string();
            self.status_kind = Status::Idle;
            announce_modal_status(ctx, &self.status);
            a11y::restore(ctx, focus_key);
        }
    }
}

/// Cantidad de roles de la biblioteca (el listado de ayuda los muestra a todos).
fn roles_count(roles: &[(String, String, bool)]) -> usize {
    roles.len()
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn raw_input() -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0))),
            ..Default::default()
        }
    }

    /// Corre un frame con accesskit habilitado y devuelve los nodos del árbol.
    fn frame_nodes(
        ctx: &egui::Context,
        mut f: impl FnMut(&egui::Context),
    ) -> Vec<(egui::accesskit::NodeId, egui::accesskit::Node)> {
        let mut out = ctx.run_ui(raw_input(), |_ui| f(ctx));
        let nodes = out
            .platform_output
            .accesskit_update
            .take()
            .expect("accesskit habilitado")
            .nodes;
        out.drop_without_applying_deltas();
        nodes
    }

    fn status_nodes(
        nodes: &[(egui::accesskit::NodeId, egui::accesskit::Node)],
    ) -> Vec<(egui::accesskit::NodeId, egui::accesskit::Node)> {
        nodes
            .iter()
            .filter(|(_, n)| n.role() == Role::Status)
            .cloned()
            .collect()
    }

    #[test]
    fn announce_modal_status_publica_status_polite() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let nodes = frame_nodes(&ctx, |ctx| {
            announce_modal_status(ctx, "Listo, no toqué nada.");
        });
        let status = status_nodes(&nodes);
        assert_eq!(
            status.len(),
            1,
            "una sola live region de estado por frame; nodos: {:?}",
            nodes
                .iter()
                .map(|(_, n)| (n.role(), n.label().map(str::to_owned)))
                .collect::<Vec<_>>()
        );
        let n = &status[0].1;
        assert_eq!(n.label(), Some("Listo, no toqué nada."));
        assert_eq!(n.live(), Some(egui::accesskit::Live::Polite));
    }

    #[test]
    fn announce_modal_status_reusa_el_mismo_nodo() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let a = frame_nodes(&ctx, |ctx| {
            announce_modal_status(ctx, "Listo, no toqué nada.");
        });
        let b = frame_nodes(&ctx, |ctx| {
            announce_modal_status(ctx, "Seguís acá: los cambios siguen sin aplicar.");
        });
        let sa = status_nodes(&a);
        let sb = status_nodes(&b);
        assert_eq!(sa.len(), 1);
        assert_eq!(sb.len(), 1);
        // Misma live region: sólo cambia el texto, no la identidad del nodo.
        assert_eq!(sa[0].0, sb[0].0);
        assert_eq!(
            sb[0].1.label(),
            Some("Seguís acá: los cambios siguen sin aplicar.")
        );
    }
}
