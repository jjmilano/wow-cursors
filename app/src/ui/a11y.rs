//! Accesibilidad (AccessKit) compartida por los módulos de UI.
//!
//! Contrato v1.4.0 (preview/ui/design/V14-SPEC.md §2.2/§3):
//! - los bloques pintados a mano entran al árbol con un `Response` real y un rol;
//! - el estado (activo / pendiente / sin instalar / incompleto) viaja en el nombre
//!   accesible, nunca sólo en color o forma;
//! - los modales publican `Role::Dialog` / `Role::AlertDialog` con su título;
//! - al cerrar un modal el foco vuelve al invocador;
//! - Aplicar / Restaurar / Importar se anuncian una sola vez por cambio de texto
//!   mediante una live region (`Role::Status` / `Role::Alert` + `Live`).
//!
//! Regla de uso: `live()` se llama **después** de pintar el widget que aporta el
//! nodo `id` (el nodo tiene que existir en este frame para poder marcarlo como
//! live region). `dialog()` se llama después de mostrar el modal, con el `Id`
//! del área del modal.
//!
//! API congelada por el spec: `label`, `dialog`, `remember`, `restore`, `live`.
//! Extras documentados al final (`focus`, `state_name`).

use eframe::egui;
use egui::accesskit::Live;
use egui::{Context, Id, Rect, Role, Sense, Ui, WidgetInfo};

// ---------------------------------------------------------------------------
// Bloques pintados a mano
// ---------------------------------------------------------------------------

/// Publica un bloque pintado a mano en el árbol AccessKit.
///
/// No pinta nada: el módulo que dibuja llama a esto con el rect que ya pintó y el
/// nombre accesible completo (incluido el estado, p. ej. "Selección normal, activo").
/// El `Id` se deriva del rect para que el nodo seja estable entre frames aunque
/// cambie el estado.
pub fn label(ui: &mut Ui, rect: Rect, text: &str, role: Role) {
    let id = label_id(rect);
    let resp = ui.interact(rect, id, Sense::hover());
    resp.widget_info(|| WidgetInfo::labeled(role, true, text));
}

fn label_id(rect: Rect) -> Id {
    // Cuantizado a 0,1 pt para no generar un nodo nuevo por un subpíxel de animación.
    Id::unique((
        "wowc-a11y-label",
        (rect.min.x * 10.0).round() as i64,
        (rect.min.y * 10.0).round() as i64,
        (rect.width() * 10.0).round() as i64,
        (rect.height() * 10.0).round() as i64,
    ))
}

// ---------------------------------------------------------------------------
// Diálogos
// ---------------------------------------------------------------------------

/// Marca el área `id` de un modal como `Dialog` o `AlertDialog` y le pone título.
///
/// Llamar **después** de mostrar el modal, con el mismo `Id` con el que se creó el
/// `Area` del modal. Un `AlertDialog` (restaurar, salir con pendientes) se anuncia
/// de forma asertiva por los lectores.
pub fn dialog(ctx: &Context, id: Id, title: &str, alert: bool) {
    let role = dialog_role(alert);
    ctx.accesskit_node_builder(id, |n| {
        n.set_role(role);
        n.set_label(title.to_owned());
    });
}

fn dialog_role(alert: bool) -> Role {
    if alert {
        Role::AlertDialog
    } else {
        Role::Dialog
    }
}

// ---------------------------------------------------------------------------
// Foco inicial y retorno
// ---------------------------------------------------------------------------

/// Guarda el foco actual para devolverlo al cerrar un modal.
///
/// Llamar al abrir el modal (antes de pedir foco a la acción segura), con una clave
/// estable por modal (`Id::unique("wowc-focus-help")`, ...).
pub fn remember(ctx: &Context, key: Id) {
    let prev = ctx.memory(|m| m.focused());
    ctx.memory_mut(|m| m.data.insert_temp(key, prev));
}

/// Devuelve el foco al widget que lo tenía cuando se llamó a `remember`.
///
/// Llamar una sola vez, al cerrar el modal. Si no había foco previo no hace nada.
pub fn restore(ctx: &Context, key: Id) {
    let prev: Option<Id> = ctx.memory(|m| m.data.get_temp::<Option<Id>>(key)).flatten();
    ctx.memory_mut(|m| {
        m.data.remove_temp::<Option<Id>>(key);
        if let Some(id) = prev {
            m.request_focus(id);
        }
    });
}

/// Pide foco a un widget concreto (foco inicial de un modal).
///
/// API para los modales (footmod/chrome). Hoy el árbol todavía no la llama.
#[allow(dead_code)]
pub fn focus(ctx: &Context, id: Id) {
    ctx.memory_mut(|m| m.request_focus(id));
}

// ---------------------------------------------------------------------------
// Live regions
// ---------------------------------------------------------------------------

/// Actualiza una live region estable sólo cuando el texto cambia.
///
/// `id` tiene que ser el `Id` de un widget que ya está en el árbol este frame.
/// Texto informativo (Aplicar/Restaurar/Importar OK): assertive = false → `Role::Status`
/// + `Live::Polite`. Errores: assertive = true → `Role::Alert` + `Live::Assertive`.
pub fn live(ctx: &Context, id: Id, text: &str, assertive: bool) {
    let key = live_key(id);
    let prev: Option<String> = ctx.memory(|m| m.data.get_temp(key));
    let changed = prev.as_deref() != Some(text);
    if changed {
        ctx.memory_mut(|m| m.data.insert_temp(key, text.to_owned()));
    }
    let has_node = ctx.has_accesskit_node(id);
    if !changed && has_node {
        // El nodo ya está bien: no reescribir el label evita que algunos lectores
        // repitan el anuncio cada frame.
        return;
    }
    let role = live_role(assertive);
    let priority = live_priority(assertive);
    ctx.accesskit_node_builder(id, |n| {
        n.set_role(role);
        n.set_live(priority);
        n.set_label(text.to_owned());
    });
}

fn live_key(id: Id) -> Id {
    id.with("wowc-live-text")
}

fn live_role(assertive: bool) -> Role {
    if assertive {
        Role::Alert
    } else {
        Role::Status
    }
}

fn live_priority(assertive: bool) -> Live {
    if assertive {
        Live::Assertive
    } else {
        Live::Polite
    }
}

// ---------------------------------------------------------------------------
// Texto accesible compuesto
// ---------------------------------------------------------------------------

/// Arma un nombre accesible "Nombre, estado" (regla: el estado nunca sólo por color).
pub fn state_name(name: &str, state: &str) -> String {
    if state.is_empty() {
        name.to_owned()
    } else {
        format!("{name}, {state}")
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_roles_y_prioridad() {
        assert_eq!(live_role(false), Role::Status);
        assert_eq!(live_role(true), Role::Alert);
        assert_eq!(live_priority(false), Live::Polite);
        assert_eq!(live_priority(true), Live::Assertive);
    }

    #[test]
    fn dialogos_alerta_vs_informativo() {
        assert_eq!(dialog_role(false), Role::Dialog);
        assert_eq!(dialog_role(true), Role::AlertDialog);
    }

    #[test]
    fn remember_y_restore_devuelven_el_foco() {
        let ctx = Context::default();
        let invocador = Id::unique("wowc-invocador");
        let seguro = Id::unique("wowc-accion-segura");
        let key = Id::unique("wowc-focus-test");

        ctx.memory_mut(|m| m.request_focus(invocador));
        remember(&ctx, key);
        ctx.memory_mut(|m| m.request_focus(seguro));
        assert_eq!(ctx.memory(|m| m.focused()), Some(seguro));

        restore(&ctx, key);
        assert_eq!(ctx.memory(|m| m.focused()), Some(invocador));
        // La clave se consume: un segundo restore no re-roba el foco.
        ctx.memory_mut(|m| m.request_focus(seguro));
        restore(&ctx, key);
        assert_eq!(ctx.memory(|m| m.focused()), Some(seguro));
    }

    #[test]
    fn remember_sin_foco_previo_no_devuelve_nada() {
        let ctx = Context::default();
        let key = Id::unique("wowc-focus-vacio");
        remember(&ctx, key);
        restore(&ctx, key);
        assert_eq!(ctx.memory(|m| m.focused()), None);
    }

    #[test]
    fn state_name_incluye_el_estado_solo_si_hay() {
        assert_eq!(
            state_name("Selección normal", "activo"),
            "Selección normal, activo"
        );
        assert_eq!(state_name("Selección normal", ""), "Selección normal");
    }

    #[test]
    fn label_id_es_estable_por_rect_y_cambia_por_posicion() {
        let r = Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(100.0, 18.0));
        assert_eq!(label_id(r), label_id(r));
        let otro = r.translate(egui::vec2(4.0, 0.0));
        assert_ne!(label_id(r), label_id(otro));
        // Un subpíxel de 0,02 pt no crea nodo nuevo.
        let subpixel = r.translate(egui::vec2(0.02, 0.0));
        assert_eq!(label_id(r), label_id(subpixel));
    }

    #[test]
    fn live_key_es_distinta_por_nodo() {
        assert_eq!(live_key(Id::unique("a")), live_key(Id::unique("a")));
        assert_ne!(live_key(Id::unique("a")), live_key(Id::unique("b")));
    }
}
