//! Componentes pintados y pantallas de la app.
//!
//! Todo el look sale de theme.rs. Los widgets son propios para que las
//! microinteracciones (hover, foco, seleccion, scrub) sean las del mockup.

pub mod a11y;
mod chrome;
mod detail;
mod footer;
pub mod layout;
mod modals;
mod picker;
mod rail;
pub mod textures;
mod widgets;

use crate::model::{Entry, Status};
use crate::theme::{self, color as C, metrics as M, size as S, text as T};
use crate::{assets, shot, winsys, App, REPO};
use eframe::egui;
use egui::{
    Align, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Id, Key, Label, Layout,
    Modifiers, Pos2, Rect, Response, RichText, Role, Sense, Stroke, StrokeKind, TextureHandle, Ui,
    Vec2, ViewportCommand, WidgetInfo,
};

use self::rail::*;
use self::widgets::*;

pub(crate) use self::widgets::Filter;

// ---------------------------------------------------------------------------
// Pantalla principal
// ---------------------------------------------------------------------------

impl App {
    pub(crate) fn ui_root(&mut self, ui: &mut Ui) {
        // Modo QA: pide el screenshot cuando la UI se asentó y cierra la app.
        shot::pump(ui.ctx());
        let ctx = ui.ctx().clone();
        self.saw_anim = false;
        self.poll_update();
        self.handle_dropped(&ctx);

        // Cerrar con cambios sin aplicar: frenamos el cierre y preguntamos.
        let close_confirmed = ctx.memory(|m| {
            m.data
                .get_temp::<bool>(Id::unique("wowc-close-confirmed"))
                .unwrap_or(false)
        });
        if ctx.input(|i| i.viewport().close_requested())
            && !close_confirmed
            && self.pending_count() > 0
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.memory_mut(|m| {
                m.data.insert_temp(Id::unique("wowc-close-modal"), true);
                m.data.insert_temp(Id::unique("wowc-close-focus"), true);
            });
        }

        // F1 abre la ayuda (tooltip y modales lo prometen). No pisa un modal
        // abierto y no dispara dentro de un campo de texto.
        if !ctx.text_edit_focused()
            && !self.show_help
            && !self.confirm_restore
            && !self.first_run
            && !ctx.memory(|m| {
                m.data
                    .get_temp::<bool>(Id::unique("wowc-close-modal"))
                    .unwrap_or(false)
            })
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F1))
        {
            self.open_help(&ctx);
        }

        self.keyboard_nav(&ctx);

        let screen = ctx.content_rect();
        // Un solo modelo de layout para rail, detalle y footer (V14-SPEC §4).
        let lay = layout::layout(screen.width(), screen.height());

        egui::Panel::top("wowc-header")
            .exact_size(M::HEADER_H)
            .frame(Frame::NONE.fill(C::SURFACE))
            .show(ui, |ui| self.header(ui));
        // Debajo de 1120 pt el estado y las acciones no entran en una fila: el
        // footer pasa a dos filas (58 -> 90) y la ventana le reserva el alto.
        // Reservamos la franja del footer acá (los paneles tienen que crearse
        // antes del CentralPanel) pero pintamos su contenido al final, después
        // del picker: así el orden de Tab queda header -> rail -> detalle ->
        // picker -> footer, como pide V14-SPEC §7 (egui ordena por registro de
        // widgets, no por posición en pantalla).
        egui::Panel::bottom("wowc-footer")
            .exact_size(lay.footer_h)
            .frame(Frame::NONE.fill(C::SURFACE))
            .show(ui, |_ui| {});
        egui::Panel::left("wowc-rail")
            .exact_size(lay.rail_w)
            .resizable(false)
            .frame(
                Frame::NONE
                    .fill(C::BG)
                    .inner_margin(egui::Margin::symmetric(10, 8)),
            )
            .show(ui, |ui| self.rail(ui));
        egui::Panel::left("wowc-detail")
            .exact_size(lay.detail_w)
            .resizable(false)
            .frame(
                Frame::NONE
                    .fill(C::BG)
                    .inner_margin(egui::Margin::symmetric(8, 8)),
            )
            .show(ui, |ui| self.detail(ui));
        egui::CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(C::BG)
                    .inner_margin(egui::Margin::symmetric(12, 8)),
            )
            .show(ui, |ui| self.picker(ui));

        // Contenido del footer, registrado último para que Tab lo visite al
        // final. La franja ya quedó reservada por el panel vacío de arriba.
        let footer_rect = Rect::from_min_max(
            egui::pos2(screen.left(), screen.bottom() - lay.footer_h),
            screen.max,
        );
        ui.painter()
            .rect_filled(footer_rect, CornerRadius::ZERO, C::SURFACE);
        let mut footer_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(footer_rect)
                .layout(Layout::top_down(Align::Min)),
        );
        self.footer(&mut footer_ui);

        self.help_modal(&ctx);
        self.restore_modal(&ctx);
        self.welcome_modal(&ctx);
        self.close_modal(&ctx);

        // Animar sólo el cursor del preview: al ritmo real de la animación y no
        // pidiendo repintados si la ventana no tiene foco (ahí queda congelado).
        if self.saw_anim && ctx.input(|i| i.focused) {
            let delay = ctx.memory(|m| {
                m.data
                    .get_temp::<u32>(Id::unique("wowc-anim-delay"))
                    .unwrap_or(16)
            });
            ctx.request_repaint_after(std::time::Duration::from_millis(delay.max(16) as u64));
        }
    }

    pub(super) fn keyboard_nav(&mut self, ctx: &egui::Context) {
        if ctx.text_edit_focused() || self.show_help || self.confirm_restore || self.first_run {
            return;
        }
        if self.lib.roles.is_empty() {
            return;
        }
        // No robar foco: la navegación global sólo actúa si el foco está en el
        // rail (una fila de rol) o en ningún widget. Si hay foco en otro
        // control, las flechas son de ese control (slider, texto, scroll).
        let rail_focused = match ctx.memory(|m| m.focused()) {
            None => true,
            Some(id) => self.lib.roles.iter().any(|r| role_row_id(&r.id) == id),
        };
        if !rail_focused {
            return;
        }
        let n = self.lib.roles.len();
        let (left, right, up, down, home, end, page_up, page_down) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowLeft),
                i.consume_key(Modifiers::NONE, Key::ArrowRight),
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::Home),
                i.consume_key(Modifiers::NONE, Key::End),
                i.consume_key(Modifiers::NONE, Key::PageUp),
                i.consume_key(Modifiers::NONE, Key::PageDown),
            )
        });
        let step = n.min(5);
        let mut next = self.sel_role;
        let mut moved = false;
        if left || up {
            next = (next + n - 1) % n;
            moved = true;
        }
        if right || down {
            next = (next + 1) % n;
            moved = true;
        }
        if home {
            next = 0;
            moved = true;
        }
        if end {
            next = n - 1;
            moved = true;
        }
        if page_up {
            next = (next + n - step) % n;
            moved = true;
        }
        if page_down {
            next = (next + step) % n;
            moved = true;
        }
        if moved {
            self.sel_role = next;
            self.scrub = None;
            // Que la fila elegida quede a la vista aunque haya quedado fuera.
            ctx.memory_mut(|m| {
                m.data.insert_temp(Id::unique("wowc-rail-scroll"), true);
            });
        }
    }
}

// ---------------------------------------------------------------------------
// eframe
// ---------------------------------------------------------------------------

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.ui_root(ui);
    }
}
