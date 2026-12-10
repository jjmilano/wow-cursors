//! Footer (V14 §3 F1–F5): estado vivo de los cambios, CTA y acciones del sistema.
//!
//! El estado se deriva de lo pendiente y del último resultado: nunca dice
//! "Todo aplicado" si queda algo sin aplicar (P0 M3). Es una live region que
//! sólo se anuncia cuando cambia el texto (P0 M5).

use super::*;

/// Relleno horizontal del footer: el rombo de estado no queda pegado al borde (D3).
const PAD_X: f32 = 14.0;
/// Ancho reservado a las acciones en una fila (CTA + Restaurar + Autoarranque).
const ACTIONS_W: f32 = 420.0;
/// Fase de "Aplicando…" en memoria de egui: 0 reposo, 1 pintando, 2 aplicar.
const APPLY_KEY: &str = "wowc-apply-phase";
const STATUS_KEY: &str = "wowc-footer-status";

/// Estados del footer (§5 + los matices que el status real distingue).
///
/// Además de los 6 estados §5, v1.4.0 necesita tres matices que antes caían en
/// "Todo aplicado" mintiendo:
/// - `AppliedPartial`: el registro se escribió pero Windows no recargó;
/// - `RestoreFailed`: el restore no se hizo ("No restauré nada…");
/// - `Error`: cualquier error sin copy de footer propio: nunca "Todo aplicado".
///
/// `Restoring` queda listo para cuando main.rs publique "Restaurando…" (hoy el
/// restore es sincrónico y sólo tiene estado final: main.rs no lo emite).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum FootState {
    NothingInstalled,
    Pending,
    Applying,
    Restoring,
    Applied,
    AppliedPartial,
    ApplyFailed,
    Restored,
    RestoreFailed,
    ImportOk,
    ImportErr,
    Error,
}

/// Texto, color y semántica del estado resuelto.
struct FootInfo {
    state: FootState,
    title: String,
    sub: String,
    color: Color32,
    assertive: bool,
}

fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

fn info(state: FootState, title: String, sub: String, color: Color32, assertive: bool) -> FootInfo {
    FootInfo {
        state,
        title,
        sub,
        color,
        assertive,
    }
}

/// Decide el estado visible del footer sin tocar la UI (testeable).
///
/// Reglas del contrato: "Aplicando…"/"Restaurando…" ganan a todo; un error de
/// aplicación se anuncia como "No se aplicó nada"; un restore recién hecho se
/// muestra aunque queden pendientes (restaurar no limpia `cfg.assign`); un
/// restore fallido ("No restauré nada…") nunca cae en Applied; y "Todo
/// aplicado" sólo aparece si `pending == 0` (P0 M3) y Windows recargó de
/// verdad: el caso "aplicado sin recarga" es un WARN con copy propio.
fn resolve_foot_state(
    status: &str,
    kind: Status,
    pending: usize,
    installed_empty: bool,
    applied_empty: bool,
    applying: bool,
) -> FootState {
    if applying {
        return FootState::Applying;
    }
    let starts = |p: &str| status.starts_with(p);
    // "Aplicando…" es una fase de la UI (egui), no un status de main.rs, pero
    // si el texto lo dice el footer muestra la fase en curso igual.
    if starts("Aplicando") {
        return FootState::Applying;
    }
    // Windows escribió el registro pero SPI_SETCURSORS falló: el apply/restore
    // se hizo, pero no se puede afirmar "Windows ya usa estos cursores".
    let recarga_fallida = status.contains("no recargó");
    // Resultado del import: tiene estado propio y se muestra antes que el
    // conteo de pendientes (importar no aplica nada). El OK nunca es
    // "Todo aplicado" si hay pendientes; el error nunca cae en Pending.
    // Ojo: además de "Ese archivo es .png…" existe "Ese archivo no tiene
    // extensión…", por eso el prefijo es "Ese archivo".
    if kind == Status::Ok && starts("Importado:") {
        return FootState::ImportOk;
    }
    if kind == Status::Err
        && (starts("No se importó:") || starts("No importé") || starts("Ese archivo"))
    {
        return FootState::ImportErr;
    }
    // Un error de aplicar nunca se pinta como pendiente ni como aplicado. Se
    // aceptan el prefijo real de main.rs ("No apliqué nada") y la variante §5
    // impersonal ("No se aplicó nada"), más los prefijos viejos que aún existen.
    let apply_failed = kind == Status::Err
        && (starts("No apliqué nada")
            || starts("No se aplicó nada")
            || starts("Aplicación cancelada")
            || starts("Error al aplicar")
            || starts("Error: Windows no aceptó")
            || starts("No pude crear"));
    if apply_failed {
        return FootState::ApplyFailed;
    }
    // Restore fallido (§5 "No restauré nada: …"): con `pending == 0` caía en el
    // default Applied y el footer mentía "Todo aplicado" (P0 reportado por
    // be-main2: un restore incompleto se veía como éxito total).
    let restore_failed = kind == Status::Err
        && (starts("No restauré nada")
            || starts("No se restauró nada")
            || starts("No se pudo restaurar")
            || starts("El backup está incompleto"));
    if restore_failed {
        return FootState::RestoreFailed;
    }
    // Restaurar no limpia cfg.assign, así que después de restaurar suele haber
    // "cambios sin aplicar": mostramos el resultado de la acción recién hecha
    // antes que el conteo de pendientes (el CTA igual dice cuántos quedan). Un
    // restore con aviso ("no recargó", "no pude guardar") también es Restored,
    // pero con copy/color WARN (ver `restored_copy`).
    if starts("Windows volvió") || starts("Restaurado") || starts("Limpieza hecha") {
        return FootState::Restored;
    }
    // "Restaurando…" todavía no lo emite main.rs (restore sincrónico), pero si
    // aparece debe ganarle al conteo de pendientes como "Aplicando…".
    if starts("Restaurando") {
        return FootState::Restoring;
    }
    if pending > 0 {
        return FootState::Pending;
    }
    // "Aplicado" sólo si Windows recargó; el caso sin recarga es un parcial.
    if kind == Status::Ok && starts("Aplicado:") {
        return if recarga_fallida {
            FootState::AppliedPartial
        } else {
            FootState::Applied
        };
    }
    // Copy previo a v1.4.0 ("Registro escrito, pero Windows no recargó…"): ya
    // no lo produce main.rs, pero si apareciera es exactamente un parcial.
    if kind == Status::Ok && starts("Registro escrito") {
        return FootState::AppliedPartial;
    }
    if installed_empty && applied_empty {
        return FootState::NothingInstalled;
    }
    // Último recurso honesto: un error sin estado propio (inicio automático,
    // GitHub, reparar, preset, config…) nunca se pinta como "Todo aplicado".
    // El mensaje completo sigue en el tooltip del estado (arriba).
    if kind == Status::Err {
        return FootState::Error;
    }
    FootState::Applied
}

/// Copy del estado "Restaurado": el §5 literal sólo si Windows recargó de
/// verdad. Un restore sin recarga (WARN), con roles sin tocar o con la config
/// sin guardar no puede afirmar que Windows ya volvió a los punteros previos.
fn restored_copy(status: &str) -> (String, Color32) {
    if status.contains("no recargó") {
        (
            "Windows no recargó los cursores; cerrá y abrí una app para verlos.".to_string(),
            C::WARN,
        )
    } else if status.contains("no pude guardar") {
        (
            "No pude guardar la configuración; revisá el aviso.".to_string(),
            C::WARN,
        )
    } else if status.contains("quedaron sin tocar") {
        (
            "Volvieron los roles con archivo; el resto sigue como estaba.".to_string(),
            C::WARN,
        )
    } else {
        (
            "Windows volvió a tus punteros anteriores.".to_string(),
            C::OK,
        )
    }
}

/// Arma el texto, color y semántica que el footer muestra para el estado actual.
fn build_foot_info(
    status: &str,
    kind: Status,
    pending: usize,
    installed_empty: bool,
    applied_empty: bool,
    applying: bool,
) -> FootInfo {
    match resolve_foot_state(
        status,
        kind,
        pending,
        installed_empty,
        applied_empty,
        applying,
    ) {
        FootState::Applying => info(
            FootState::Applying,
            "Aplicando…".to_string(),
            format!(
                "Copiando {} cursores y escribiendo el registro. No cierres la app.",
                pending
            ),
            C::INFO,
            false,
        ),
        FootState::ApplyFailed => info(
            FootState::ApplyFailed,
            "No se aplicó nada".to_string(),
            "Tus cursores anteriores siguen intactos.".to_string(),
            C::ERR,
            true,
        ),
        // El resultado del import se anuncia desde main.rs (live region propia):
        // acá sólo se muestra, con `assertive` en false y sin volver a anunciarlo.
        FootState::ImportOk => info(
            FootState::ImportOk,
            "Cursor importado".to_string(),
            status
                .strip_prefix("Importado: ")
                .unwrap_or(status)
                .to_string(),
            C::OK,
            false,
        ),
        FootState::ImportErr => info(
            FootState::ImportErr,
            "No se importó".to_string(),
            status
                .strip_prefix("No se importó: ")
                .unwrap_or(status)
                .to_string(),
            C::ERR,
            false,
        ),
        FootState::Restored => {
            let (sub, color) = restored_copy(status);
            info(
                FootState::Restored,
                "Restaurado".to_string(),
                sub,
                color,
                false,
            )
        }
        // No se restauró nada: error propio de restore. El status real trae el
        // detalle ("al backup le faltan N archivos"); el sub queda corto y el
        // detalle completo está en el tooltip del estado.
        FootState::RestoreFailed => info(
            FootState::RestoreFailed,
            "No se restauró nada".to_string(),
            if status.contains("backup") {
                "Al backup le faltan archivos. Windows sigue como estaba.".to_string()
            } else {
                "Windows sigue con los cursores que tenía. Probá de nuevo.".to_string()
            },
            C::ERR,
            true,
        ),
        FootState::Restoring => info(
            FootState::Restoring,
            "Restaurando…".to_string(),
            "Volviendo a tus punteros anteriores. No cierres la app.".to_string(),
            C::INFO,
            false,
        ),
        FootState::Pending => info(
            FootState::Pending,
            format!("{} cambios sin aplicar", pending),
            "Windows sigue con lo que tenía hasta que apliques.".to_string(),
            C::WARN,
            false,
        ),
        FootState::Applied => info(
            FootState::Applied,
            "Todo aplicado".to_string(),
            format!("Windows ya usa estos cursores · v{}", version()),
            C::OK,
            false,
        ),
        // Aplicado sin recarga (§5 «Aplicar, sin recarga», WARN): el registro se
        // escribió, pero Windows no recargó. Nunca dice "Todo aplicado" ni
        // "Windows ya usa estos cursores" (P0 de significado).
        FootState::AppliedPartial => info(
            FootState::AppliedPartial,
            "Aplicado sin recarga".to_string(),
            "Windows no recargó los cursores; cerrá y abrí una app para verlos.".to_string(),
            C::WARN,
            false,
        ),
        // Error sin copy de footer propio: honesto por defecto, nunca "Todo
        // aplicado". El texto exacto del status queda en el tooltip.
        FootState::Error => info(
            FootState::Error,
            "Hubo un problema".to_string(),
            "Mirá el detalle en el tooltip del estado.".to_string(),
            C::ERR,
            true,
        ),
        FootState::NothingInstalled => info(
            FootState::NothingInstalled,
            "Nada instalado".to_string(),
            "Elegí un rol a la izquierda y un cursor de la derecha.".to_string(),
            C::GOLD_TEXT,
            false,
        ),
    }
}

/// El footer anuncia sus propios estados (aplicar, restaurar, errores de esas
/// acciones); el import lo anuncia main.rs, así que acá no se repite.
fn footer_announces(state: FootState) -> bool {
    !matches!(state, FootState::ImportOk | FootState::ImportErr)
}

/// Estado de import de prueba para las capturas (sólo build debug).
#[cfg(debug_assertions)]
fn qa_foot_status() -> Option<(String, Status)> {
    let v = std::env::var("WOWC_QA_FOOTER").ok()?;
    match v.as_str() {
        "import-ok" => Some((
            "Importado: guante.cur (6 cuadros). Ya aparece en la lista: elegí el rol y aplicalo."
                .to_string(),
            Status::Ok,
        )),
        "import-err" => Some((
            "No se importó: guante.ani tiene 300 cuadros; el máximo es 240.".to_string(),
            Status::Err,
        )),
        "import-ext" => Some((
            "Ese archivo es .png. Solo puedo importar cursores .cur o .ani.".to_string(),
            Status::Err,
        )),
        // Estados nuevos v1.4.0 (P0): el footer tiene que verse honesto en captura.
        "applied" => Some((
            "Aplicado: 17 cursores. Windows ya los está usando.".to_string(),
            Status::Ok,
        )),
        "applied-partial" => Some((
            "Aplicado: 17 cursores. Windows no recargó los cursores; cerrá y abrí una app para verlos."
                .to_string(),
            Status::Ok,
        )),
        "restore-failed" => Some((
            "No restauré nada: al backup le faltan 2 archivos. Windows sigue como estaba."
                .to_string(),
            Status::Err,
        )),
        "error" => Some((
            "No pude consultar GitHub. Revisá la conexión y volvé a probar desde el menú …"
                .to_string(),
            Status::Err,
        )),
        _ => None,
    }
}

#[cfg(not(debug_assertions))]
fn qa_foot_status() -> Option<(String, Status)> {
    None
}

impl App {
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

    pub(super) fn footer(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let phase = ctx
            .memory(|m| m.data.get_temp::<u8>(Id::unique(APPLY_KEY)))
            .unwrap_or(0);
        let mut applying = phase == 1;
        if phase == 2 {
            ctx.memory_mut(|m| {
                m.data.remove_temp::<u8>(Id::unique(APPLY_KEY));
            });
            // Aplicar acá deja el frame "Aplicando…" ya presentado en pantalla,
            // porque el apply es sincrónico y bloquea el hilo (P0 M7).
            self.do_apply();
            applying = false;
        }

        // En modo QA (--screenshot) se puede forzar el status para revisar el
        // copy sin arrastrar un archivo real; con un estado forzado también se
        // fuerzan 0 pendientes, si no todo cae en Pending y no se puede capturar
        // el estado aplicado (el CTA muestra "Reaplicar": sólo afecta QA).
        let qa_status = qa_foot_status();
        let pending = if qa_status.is_some() {
            0
        } else {
            self.pending_count()
        };
        let total = self.lib.roles.len();
        let (status, status_kind) =
            qa_status.unwrap_or_else(|| (self.status.clone(), self.status_kind));
        let state = build_foot_info(
            &status,
            status_kind,
            pending,
            self.installed.by_role.is_empty(),
            self.cfg.last_applied.is_empty(),
            applying,
        );
        let first_install = total > 0 && pending == total && self.installed.by_role.is_empty();

        // Banda de piedra + hairline superior (F1).
        let full = ui.max_rect();
        theme::panel(ui.painter(), full, theme::Kind::Band, theme::State::Normal);
        theme::hairline(
            ui.painter(),
            Rect::from_min_size(full.min, Vec2::new(full.width(), 0.0)),
            C::LINE,
        );

        ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);
        let two_rows = full.height() >= 88.0;
        if two_rows {
            // 90 = 6 + 32 (estado) + 6 + 40 (acciones) + 6.
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(PAD_X);
                self.footer_status(ui, &state, M::STATUS_H);
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(PAD_X);
                    self.footer_actions(ui, pending, first_install, total, applying);
                });
            });
        } else {
            // 58 = 9 + 40: una sola fila con el estado a la izquierda.
            ui.add_space(9.0);
            ui.horizontal(|ui| {
                ui.add_space(PAD_X);
                let status_w = (ui.available_width() - ACTIONS_W).max(180.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(status_w, M::CTA_H),
                    Layout::left_to_right(Align::Center),
                    |ui| self.footer_status(ui, &state, M::CTA_H),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(PAD_X);
                    self.footer_actions(ui, pending, first_install, total, applying);
                });
            });
        }

        if phase == 1 {
            // El próximo frame aplica; el que se acaba de pintar queda visible
            // mientras el apply bloquea (P0 M7).
            ctx.memory_mut(|m| m.data.insert_temp(Id::unique(APPLY_KEY), 2u8));
            ctx.request_repaint();
        }
    }

    /// Rombo de estado + título + subtítulo. La ruta técnica vive sólo acá, en
    /// el tooltip (§5, M8).
    fn footer_status(&mut self, ui: &mut Ui, state: &FootInfo, row_h: f32) {
        let w = ui.available_width().max(120.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, row_h), Sense::hover());
        let rect = theme::snap_rect(rect, ui.ctx().pixels_per_point());
        let cy = rect.center().y;
        let cx = rect.left() + 4.0;
        theme::diamond(ui.painter(), Pos2::new(cx, cy), 3.0, state.color);
        if state.state == FootState::Applying {
            // Indicador sobrio: un anillo alrededor del rombo.
            ui.painter()
                .circle_stroke(Pos2::new(cx, cy), 8.0, Stroke::new(1.0, C::INFO));
        }
        let x = rect.left() + 16.0;
        let max_w = (rect.right() - x).max(60.0);
        paint_label(
            ui.painter(),
            Pos2::new(x, cy - 8.0),
            Align2::LEFT_CENTER,
            &state.title,
            S::COMPACT,
            true,
            state.color,
        );
        let sub = elide(ui, &state.sub, S::CAPTION, false, max_w);
        paint_label(
            ui.painter(),
            Pos2::new(x, cy + 8.5),
            Align2::LEFT_CENTER,
            &sub,
            S::CAPTION,
            false,
            C::TEXT_2,
        );

        // Live region: rol Status y anuncio sólo cuando cambia el texto. El
        // resultado del import NO se anuncia desde acá: main.rs ya tiene su
        // propia live region (paint_import_live) y sonaría dos veces.
        let live_id = Id::unique(STATUS_KEY);
        let resp = ui.interact(rect, live_id, Sense::hover());
        let full = format!("{}. {}", state.title, state.sub);
        resp.widget_info(|| WidgetInfo::labeled(Role::Status, true, full.clone()));
        if footer_announces(state.state) {
            a11y::live(ui.ctx(), live_id, &full, state.assertive);
        }
        resp.on_hover_text(format!(
            "%LOCALAPPDATA%\\Microsoft\\Windows\\Cursors\\{}\nv{}\n{}",
            winsys::FOLDER,
            version(),
            self.status
        ));
    }

    /// CTA primario + Restaurar + Autoarranque, alineados a la derecha.
    fn footer_actions(
        &mut self,
        ui: &mut Ui,
        pending: usize,
        first_install: bool,
        total: usize,
        applying: bool,
    ) {
        let ctx = ui.ctx().clone();
        let cta = if applying {
            "Aplicando…".to_string()
        } else if first_install {
            format!("Instalar los {} cursores", total)
        } else if pending > 0 {
            format!("Aplicar {} {}", pending, plural(pending))
        } else {
            "Reaplicar".to_string()
        };

        let go = button(ui, Btn::primary(&cta).enabled(!applying));
        let go = if applying {
            go.on_hover_text(
                "No cierres la app: está copiando los cursores y escribiendo el registro.",
            )
        } else if pending == 0 && !first_install {
            go.on_hover_text(
                "Vuelve a copiar los archivos y a escribir el registro, por si algo se rompió.",
            )
        } else {
            go
        };
        if go.clicked() && !applying {
            ctx.memory_mut(|m| {
                m.data.insert_temp(Id::unique(APPLY_KEY), 1u8);
            });
            ctx.request_repaint();
        }

        ui.add_space(8.0);
        let restore = button(ui, Btn::new("Restaurar").h(M::CTA_H).enabled(!applying));
        if restore.clicked() && !applying {
            self.request_restore();
        }

        ui.add_space(8.0);
        let mut auto = self.cfg.autostart;
        let cb = checkbox(ui, &mut auto, "Autoarranque")
            .on_hover_text("Vuelve a aplicar el esquema cada vez que iniciás sesión.");
        if cb.changed() && auto != self.cfg.autostart {
            self.set_autostart(auto);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn st(status: &str, kind: Status, pending: usize) -> FootState {
        resolve_foot_state(status, kind, pending, false, false, false)
    }

    /// Tabla status real de main.rs -> FootState esperado.
    ///
    /// Cubre los prefijos que produce main.rs v1.4.0 ("Aplicado:", "No apliqué
    /// nada", "No restauré nada", "Importado:", "No se importó:") y los errores
    /// sin copy de footer propio, que antes caían en un "Todo aplicado" falso.
    #[test]
    fn tabla_status_a_estado_del_footer() {
        use FootState::*;
        let casos: &[(&str, Status, usize, FootState)] = &[
            // --- Aplicar ---
            (
                "Aplicado: 17 cursores. Windows ya los está usando.",
                Status::Ok,
                0,
                Applied,
            ),
            (
                "Aplicado: 17 cursores. Windows ya los está usando. Borré 3 archivos que ya no se usaban.",
                Status::Ok,
                0,
                Applied,
            ),
            (
                "Aplicado: 17 cursores. Windows no recargó los cursores; cerrá y abrí una app para verlos.",
                Status::Ok,
                0,
                AppliedPartial,
            ),
            (
                "No apliqué nada: Windows rechazó el cambio en el registro. Tus cursores anteriores siguen intactos.",
                Status::Err,
                0,
                ApplyFailed,
            ),
            (
                "No apliqué nada: el cursor de Selección normal no es válido (a.cur): x.",
                Status::Err,
                0,
                ApplyFailed,
            ),
            (
                "Aplicación cancelada: no pude escribir a.cur. No quedó nada a medias.",
                Status::Err,
                0,
                ApplyFailed,
            ),
            (
                "Error al aplicar: no pude escribir a.cur.",
                Status::Err,
                0,
                ApplyFailed,
            ),
            (
                "No pude crear C:\\x: acceso denegado",
                Status::Err,
                0,
                ApplyFailed,
            ),
            // --- Restaurar ---
            (
                "Windows volvió a tus cursores anteriores.",
                Status::Ok,
                12,
                Restored,
            ),
            (
                "Windows volvió a los punteros por defecto.",
                Status::Ok,
                0,
                Restored,
            ),
            (
                "Restaurado en el registro: 2 roles volvieron a tu esquema anterior; 1 quedaron sin tocar porque falta su archivo.",
                Status::Ok,
                0,
                Restored,
            ),
            (
                "Restaurado en el registro, pero Windows no recargó los cursores. Cerrá y abrí una app para verlos.",
                Status::Ok,
                0,
                Restored,
            ),
            (
                "Restaurado, pero no pude guardar la config: x",
                Status::Err,
                0,
                Restored,
            ),
            (
                "No restauré nada: al backup le faltan 2 archivos. Windows sigue como estaba.",
                Status::Err,
                0,
                RestoreFailed,
            ),
            (
                "No restauré nada: no pude leer el registro de cursores actual (x).",
                Status::Err,
                0,
                RestoreFailed,
            ),
            ("No se pudo restaurar: x", Status::Err, 0, RestoreFailed),
            (
                "El backup está incompleto: faltan 2 archivo(s) (a.cur, b.cur). No toqué nada.",
                Status::Err,
                0,
                RestoreFailed,
            ),
            // --- Import ---
            (
                "Importado: guante.cur (6 cuadros). Ya aparece en la lista: elegí el rol y aplicalo.",
                Status::Ok,
                7,
                ImportOk,
            ),
            (
                "No se importó: guante.ani tiene 300 cuadros; el máximo es 240.",
                Status::Err,
                5,
                ImportErr,
            ),
            (
                "Ese archivo es .png. Solo puedo importar cursores .cur o .ani.",
                Status::Err,
                3,
                ImportErr,
            ),
            (
                "Ese archivo no tiene extensión. Solo puedo importar cursores .cur o .ani.",
                Status::Err,
                0,
                ImportErr,
            ),
            // --- Pendientes ---
            (
                "Aplicado: 17 cursores. Windows ya los está usando.",
                Status::Ok,
                3,
                Pending,
            ),
            ("", Status::Idle, 1, Pending),
            // --- Errores sin copy de footer propio: nunca "Todo aplicado" ---
            (
                "No pude cambiar el inicio automático: x",
                Status::Err,
                0,
                Error,
            ),
            (
                "No pude consultar GitHub. Revisá la conexión y volvé a probar desde el menú …",
                Status::Err,
                0,
                Error,
            ),
            (
                "No reparé nada: la librería no es válida (x).",
                Status::Err,
                0,
                Error,
            ),
            (
                "El preset 'WoW completo' no se pudo cargar: no hay cursores válidos.",
                Status::Err,
                0,
                Error,
            ),
        ];
        for (status, kind, pending, want) in casos {
            assert_eq!(st(status, *kind, *pending), *want, "status = {status:?}");
        }
    }

    #[test]
    fn aplicando_y_restaurando_ganan_a_cualquier_otro_estado() {
        assert_eq!(
            resolve_foot_state("No apliqué nada: x", Status::Err, 3, false, false, true),
            FootState::Applying
        );
        // "Aplicando…" también se reconoce por texto (hoy lo dispara la fase en
        // memoria de egui, no un status de main.rs).
        assert_eq!(st("Aplicando…", Status::Idle, 0), FootState::Applying);
        // "Restaurando…" todavía no lo emite main.rs, pero si aparece gana.
        assert_eq!(st("Restaurando…", Status::Idle, 4), FootState::Restoring);
    }

    #[test]
    fn nunca_dice_todo_aplicado_con_pendientes() {
        assert_eq!(
            st(
                "Aplicado: 17 cursores. Windows ya los está usando.",
                Status::Ok,
                3
            ),
            FootState::Pending
        );
        assert_eq!(st("", Status::Idle, 1), FootState::Pending);
    }

    #[test]
    fn aplicado_sin_recarga_nunca_promete_todo_aplicado() {
        let msj = "Aplicado: 17 cursores. Windows no recargó los cursores; cerrá y abrí una app para verlos.";
        let i = build_foot_info(msj, Status::Ok, 0, false, false, false);
        assert_eq!(i.state, FootState::AppliedPartial);
        assert_ne!(i.title, "Todo aplicado");
        assert!(!i.sub.contains("ya usa"));
        assert_eq!(i.color, C::WARN);
        // El copy viejo "Registro escrito…" describía el mismo caso parcial.
        assert_eq!(
            st(
                "Registro escrito, pero Windows no recargó los cursores.",
                Status::Ok,
                0
            ),
            FootState::AppliedPartial
        );
    }

    #[test]
    fn restore_incompleto_se_pinta_como_no_se_restauro_nada() {
        let msj = "No restauré nada: al backup le faltan 2 archivos. Windows sigue como estaba.";
        let i = build_foot_info(msj, Status::Err, 0, false, false, false);
        assert_eq!(i.state, FootState::RestoreFailed);
        assert_eq!(i.title, "No se restauró nada");
        assert_eq!(i.color, C::ERR);
        assert!(i.assertive);
        // Con pendientes tampoco cae en Pending: el restore falló de verdad.
        assert_eq!(st(msj, Status::Err, 4), FootState::RestoreFailed);
    }

    #[test]
    fn errores_sin_estado_propio_no_caen_en_aplicado() {
        for msj in [
            "No pude consultar GitHub. Revisá la conexión y volvé a probar desde el menú …",
            "No reparé nada: la librería no es válida (x).",
            "No pude cambiar el inicio automático: x",
        ] {
            let i = build_foot_info(msj, Status::Err, 0, false, false, false);
            assert_eq!(i.state, FootState::Error, "status = {msj:?}");
            assert_ne!(i.title, "Todo aplicado");
            assert!(!i.sub.contains("ya usa"));
            assert_eq!(i.color, C::ERR);
        }
    }

    #[test]
    fn restaurar_se_muestra_aunque_queden_pendientes() {
        assert_eq!(
            st("Windows volvió a tus cursores anteriores.", Status::Ok, 12),
            FootState::Restored
        );
        assert_eq!(
            st(
                "Restaurado en el registro: 2 roles volvieron a tu esquema anterior; 1 quedaron sin tocar porque falta su archivo.",
                Status::Ok,
                5
            ),
            FootState::Restored
        );
        assert_eq!(
            st(
                "Limpieza hecha, pero Windows no recargó los cursores.",
                Status::Ok,
                0
            ),
            FootState::Restored
        );
    }

    #[test]
    fn restaurado_ok_usa_el_literal_y_sin_recarga_avisa_en_warn() {
        let ok = build_foot_info(
            "Windows volvió a tus cursores anteriores.",
            Status::Ok,
            0,
            false,
            false,
            false,
        );
        assert_eq!(ok.sub, "Windows volvió a tus punteros anteriores.");
        assert_eq!(ok.color, C::OK);

        let warn = build_foot_info(
            "Restaurado en el registro, pero Windows no recargó los cursores. Cerrá y abrí una app para verlos.",
            Status::Ok,
            0,
            false,
            false,
            false,
        );
        assert_eq!(warn.state, FootState::Restored);
        assert_eq!(warn.color, C::WARN);
        assert!(warn.sub.contains("no recargó"));

        // Un restore parcial (roles sin tocar) tampoco afirma que volvió todo.
        let parcial = build_foot_info(
            "Restaurado en el registro: 2 roles volvieron a tu esquema anterior; 1 quedaron sin tocar porque falta su archivo.",
            Status::Ok,
            0,
            false,
            false,
            false,
        );
        assert_eq!(parcial.color, C::WARN);
        assert!(parcial.sub.contains("el resto sigue como estaba"));
    }

    #[test]
    fn aplicado_y_nada_instalado_tienen_su_estado() {
        assert_eq!(
            st(
                "Aplicado: 17 cursores. Windows ya los está usando.",
                Status::Ok,
                0
            ),
            FootState::Applied
        );
        assert_eq!(
            resolve_foot_state("", Status::Idle, 0, true, true, false),
            FootState::NothingInstalled
        );
        assert_eq!(
            resolve_foot_state("", Status::Idle, 0, false, false, false),
            FootState::Applied
        );
    }

    #[test]
    fn import_ok_gana_al_conteo_de_pendientes() {
        let ok =
            "Importado: guante.cur (6 cuadros). Ya aparece en la lista: elegí el rol y aplicalo.";
        // Importar no aplica: aunque queden pendientes, no es "Todo aplicado".
        assert_eq!(st(ok, Status::Ok, 7), FootState::ImportOk);
        assert_eq!(st(ok, Status::Ok, 0), FootState::ImportOk);
        let i = build_foot_info(ok, Status::Ok, 7, true, true, false);
        assert_eq!(i.state, FootState::ImportOk);
        assert_eq!(i.title, "Cursor importado");
        // El detalle va sin el prefijo de la status bar.
        assert_eq!(
            i.sub,
            "guante.cur (6 cuadros). Ya aparece en la lista: elegí el rol y aplicalo."
        );
    }

    #[test]
    fn import_err_no_cae_en_pendiente_ni_aplicado() {
        let err = "No se importó: guante.ani tiene 300 cuadros; el máximo es 240.";
        assert_eq!(st(err, Status::Err, 5), FootState::ImportErr);
        assert_eq!(st(err, Status::Err, 0), FootState::ImportErr);
        // El error de extensión no usa el prefijo "No se importó:", pero es import.
        assert_eq!(
            st(
                "Ese archivo es .png. Solo puedo importar cursores .cur o .ani.",
                Status::Err,
                3
            ),
            FootState::ImportErr
        );
        assert_eq!(
            st(
                "Ese archivo no tiene extensión. Solo puedo importar cursores .cur o .ani.",
                Status::Err,
                0
            ),
            FootState::ImportErr
        );
        let i = build_foot_info(err, Status::Err, 5, false, false, false);
        assert_eq!(i.title, "No se importó");
        assert_eq!(i.color, C::ERR);
    }

    #[test]
    fn el_footer_no_anuncia_el_import_por_su_cuenta() {
        // main.rs ya publica el import en su propia live region: repetirlo acá sonaría dos veces.
        assert!(!footer_announces(FootState::ImportOk));
        assert!(!footer_announces(FootState::ImportErr));
        // Los estados de las acciones del footer sí se anuncian.
        assert!(footer_announces(FootState::Applying));
        assert!(footer_announces(FootState::ApplyFailed));
        assert!(footer_announces(FootState::Restored));
        assert!(footer_announces(FootState::RestoreFailed));
        assert!(footer_announces(FootState::AppliedPartial));
        assert!(footer_announces(FootState::Error));
    }
}
