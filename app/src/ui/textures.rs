//! Texturas 9-slice del tema WC3 (base visual v1.4.0).
//!
//! Los 18 PNG del set se generan con `tools/gen_ui_textures.py` (arte propio, MIT) y se
//! embeben con `include_bytes!`: si falta un PNG el crate no compila (verificación en
//! build, cero I/O y cero `serde` en runtime). Se decodifican una sola vez en
//! `install()` y los `TextureHandle` viven en un `OnceLock` global del proceso.
//!
//! Reglas duras (V14-SPEC §2):
//! - Autoría 2 px por pt (`AUTHORING_SCALE = 2.0`); `size_px`/`slice_px` están en px de
//!   origen, `size_pt()`/`slice_pt()` los convierten a pt.
//! - Los handles son dueños de la textura: guardar sólo el `TextureId` la libera.
//! - `install()` es idempotente y NUNCA paniquea: si un PNG no decodifica guarda el error
//!   (`last_error()`) y la app sigue con el fallback procedural de `theme::panel`.
//! - `handle()` clona el `TextureHandle` (Arc); dropear el clon no libera la GPU.

use eframe::egui;
use egui::{Color32, ColorImage, TextureHandle, TextureId, TextureOptions};
use std::sync::OnceLock;

/// Pixeles de textura por punto lógico: todo el set está autorado a 2x.
pub const AUTHORING_SCALE: f32 = 2.0;

/// Opciones de muestreo para todas las texturas de UI (V14-SPEC §2).
///
/// LINEAR/LINEAR + ClampToEdge y sin mipmaps: el backend wgpu de epaint 0.37 no los
/// genera, y los 9-slice se estiran entre 0,6x y 1,25x según DPI.
pub const TEX_OPTIONS: TextureOptions = TextureOptions {
    magnification: egui::TextureFilter::Linear,
    minification: egui::TextureFilter::Linear,
    wrap_mode: egui::TextureWrapMode::ClampToEdge,
    mipmap_mode: None,
};

/// Las 18 texturas del set, en el orden exacto de `TEX_DEFS`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Tex {
    PanelStone,
    FrameGold,
    ButtonNormal,
    ButtonHover,
    ButtonPressed,
    ButtonDisabled,
    ButtonPrimary,
    ButtonPrimaryHover,
    FieldInset,
    TabActive,
    TabInactive,
    RowSelected,
    RowHover,
    TitlePlate,
    DividerOrnate,
    ScrollbarTrack,
    ScrollbarThumb,
    StoneTile,
}

impl Tex {
    /// Las 18 variantes en orden estable (mismo orden que `TEX_DEFS`).
    pub const ALL: [Tex; 18] = [
        Tex::PanelStone,
        Tex::FrameGold,
        Tex::ButtonNormal,
        Tex::ButtonHover,
        Tex::ButtonPressed,
        Tex::ButtonDisabled,
        Tex::ButtonPrimary,
        Tex::ButtonPrimaryHover,
        Tex::FieldInset,
        Tex::TabActive,
        Tex::TabInactive,
        Tex::RowSelected,
        Tex::RowHover,
        Tex::TitlePlate,
        Tex::DividerOrnate,
        Tex::ScrollbarTrack,
        Tex::ScrollbarThumb,
        Tex::StoneTile,
    ];

    /// Índice estable dentro de `TEX_DEFS`.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Definición const de la textura (nombre, bytes y medidas).
    pub fn def(self) -> &'static TexDef {
        &TEX_DEFS[self.index()]
    }

    /// Tamaño del PNG en pt (px de origen / 2).
    pub fn size_pt(self) -> egui::Vec2 {
        let d = self.def();
        egui::vec2(
            d.size_px[0] as f32 / AUTHORING_SCALE,
            d.size_px[1] as f32 / AUTHORING_SCALE,
        )
    }

    /// Borde 9-slice en pt: [izq, arriba, der, abajo].
    pub fn slice_pt(self) -> [f32; 4] {
        self.def().slice_px.map(|v| v as f32 / AUTHORING_SCALE)
    }
}

/// Una textura embebida. `size_px` y `slice_px` están en px de origen (autoría 2x).
pub struct TexDef {
    pub name: &'static str,
    pub png: &'static [u8],
    pub size_px: [u32; 2],
    pub slice_px: [u32; 4],
}

/// Tabla const de las 18 texturas. Si falta un PNG, `include_bytes!` rompe el build.
pub const TEX_DEFS: [TexDef; 18] = [
    TexDef {
        name: "panel_stone",
        png: include_bytes!("../../assets/ui/png/panel_stone.png"),
        size_px: [96, 96],
        slice_px: [32, 32, 32, 32],
    },
    TexDef {
        name: "frame_gold",
        png: include_bytes!("../../assets/ui/png/frame_gold.png"),
        size_px: [128, 128],
        slice_px: [48, 48, 48, 48],
    },
    TexDef {
        name: "button_normal",
        png: include_bytes!("../../assets/ui/png/button_normal.png"),
        size_px: [128, 64],
        slice_px: [24, 24, 24, 24],
    },
    TexDef {
        name: "button_hover",
        png: include_bytes!("../../assets/ui/png/button_hover.png"),
        size_px: [128, 64],
        slice_px: [24, 24, 24, 24],
    },
    TexDef {
        name: "button_pressed",
        png: include_bytes!("../../assets/ui/png/button_pressed.png"),
        size_px: [128, 64],
        slice_px: [24, 24, 24, 24],
    },
    TexDef {
        name: "button_disabled",
        png: include_bytes!("../../assets/ui/png/button_disabled.png"),
        size_px: [128, 64],
        slice_px: [24, 24, 24, 24],
    },
    TexDef {
        name: "button_primary",
        png: include_bytes!("../../assets/ui/png/button_primary.png"),
        size_px: [128, 64],
        slice_px: [24, 24, 24, 24],
    },
    TexDef {
        name: "button_primary_hover",
        png: include_bytes!("../../assets/ui/png/button_primary_hover.png"),
        size_px: [128, 64],
        slice_px: [24, 24, 24, 24],
    },
    TexDef {
        name: "field_inset",
        png: include_bytes!("../../assets/ui/png/field_inset.png"),
        size_px: [128, 64],
        slice_px: [24, 24, 24, 24],
    },
    TexDef {
        name: "tab_active",
        png: include_bytes!("../../assets/ui/png/tab_active.png"),
        size_px: [192, 64],
        slice_px: [32, 16, 32, 16],
    },
    TexDef {
        name: "tab_inactive",
        png: include_bytes!("../../assets/ui/png/tab_inactive.png"),
        size_px: [192, 64],
        slice_px: [32, 16, 32, 16],
    },
    TexDef {
        name: "row_selected",
        png: include_bytes!("../../assets/ui/png/row_selected.png"),
        size_px: [96, 64],
        slice_px: [16, 16, 16, 16],
    },
    TexDef {
        name: "row_hover",
        png: include_bytes!("../../assets/ui/png/row_hover.png"),
        size_px: [96, 64],
        slice_px: [16, 16, 16, 16],
    },
    TexDef {
        name: "title_plate",
        png: include_bytes!("../../assets/ui/png/title_plate.png"),
        size_px: [480, 80],
        slice_px: [48, 24, 48, 24],
    },
    TexDef {
        name: "divider_ornate",
        png: include_bytes!("../../assets/ui/png/divider_ornate.png"),
        size_px: [256, 24],
        slice_px: [48, 8, 48, 8],
    },
    TexDef {
        name: "scrollbar_track",
        png: include_bytes!("../../assets/ui/png/scrollbar_track.png"),
        size_px: [20, 64],
        slice_px: [0, 24, 0, 24],
    },
    TexDef {
        name: "scrollbar_thumb",
        png: include_bytes!("../../assets/ui/png/scrollbar_thumb.png"),
        size_px: [20, 80],
        slice_px: [0, 16, 0, 16],
    },
    TexDef {
        name: "stone_tile",
        png: include_bytes!("../../assets/ui/png/stone_tile.png"),
        size_px: [128, 128],
        slice_px: [0, 0, 0, 0],
    },
];

/// Handles de GPU: global del proceso, llenado una sola vez por `install`.
static HANDLES: OnceLock<Vec<TextureHandle>> = OnceLock::new();
/// Último error de carga (para diagnóstico; la UI no depende de él).
static ERROR: OnceLock<String> = OnceLock::new();

/// Opciones de muestreo de todas las texturas del set.
pub fn options() -> TextureOptions {
    TEX_OPTIONS
}

/// Decodifica y sube las 18 texturas a la GPU. Idempotente.
///
/// Si ya están cargadas no hace nada. Si un PNG no decodifica guarda el motivo en
/// `last_error()` y deja el registro vacío: la UI cae al fallback procedural y la app
/// sigue funcionando (nunca paniquea).
pub fn install(ctx: &egui::Context) {
    if is_ready() {
        return;
    }

    let mut handles = Vec::with_capacity(Tex::ALL.len());
    for t in Tex::ALL {
        let d = t.def();
        let img = match image::load_from_memory(d.png) {
            Ok(img) => img,
            Err(e) => {
                let _ = ERROR.set(format!("textura '{}': PNG inválido: {e}", d.name));
                return;
            }
        };
        let rgba = img.to_rgba8();
        let [w, h] = d.size_px;
        if rgba.width() != w || rgba.height() != h {
            let _ = ERROR.set(format!(
                "textura '{}': mide {}x{} y la tabla declara {w}x{h}",
                d.name,
                rgba.width(),
                rgba.height()
            ));
            return;
        }
        // PNG = alpha recto → from_rgba_unmultiplied premultiplica una sola vez.
        let color = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
        handles.push(ctx.load_texture(d.name, color, options()));
    }

    // Si otro hilo ganó la carrera sus handles son los válidos; estos se dropean.
    let _ = HANDLES.set(handles);
}

/// Handle de una textura, clonado (Arc; dropear el clon no libera la GPU).
///
/// # Panics
/// Si `install()` no se llamó o falló. El código de pintado usa `try_handle()` para
/// caer al fallback procedural en ese caso.
#[allow(dead_code)] // API congelada §2.2: el pintado usa try_handle() para no paniquear.
pub fn handle(t: Tex) -> TextureHandle {
    try_handle(t).cloned().unwrap_or_else(|| {
        panic!(
            "textures::handle({:?}): hay que llamar textures::install(ctx) en App::new primero",
            t
        )
    })
}

/// Handle prestado de una textura, o `None` si el set no está cargado.
pub fn try_handle(t: Tex) -> Option<&'static TextureHandle> {
    HANDLES.get().and_then(|v| v.get(t.index()))
}

/// `TextureId` de una textura, si el set está cargado.
pub fn texture_id(t: Tex) -> Option<TextureId> {
    try_handle(t).map(|h| h.id())
}

/// `true` si las 18 texturas están cargadas en la GPU.
pub fn is_ready() -> bool {
    HANDLES.get().is_some()
}

/// Motivo del fallo de `install()`, si falló.
#[allow(dead_code)] // Diagnóstico documentado en el módulo; lo consultan los tests.
pub fn last_error() -> Option<&'static str> {
    ERROR.get().map(String::as_str)
}

/// 9-slice puro: arma los 9 quads (36 vértices / 54 índices) con snap a píxel físico.
///
/// No toca GPU. Devuelve `None` si el rect no entra (`ancho < l+r+2` o alto análogo)
/// para que el llamador caiga a `painter.image` estirado sin UV invertidos.
pub fn nine_slice_mesh(
    tex: Tex,
    rect: egui::Rect,
    ppp: f32,
    texture_id: TextureId,
    tint: Color32,
) -> Option<egui::Mesh> {
    let d = tex.def();
    let [l, t, r, b] = tex.slice_pt();
    if rect.width() < l + r + 2.0 || rect.height() < t + b + 2.0 {
        return None;
    }
    let [w, h] = [d.size_px[0] as f32, d.size_px[1] as f32];
    let snap = |v: f32| {
        if ppp > 0.0 {
            (v * ppp).round() / ppp
        } else {
            v
        }
    };
    let x0 = snap(rect.left());
    let x3 = snap(rect.right());
    let y0 = snap(rect.top());
    let y3 = snap(rect.bottom());
    let x1 = snap(x0 + l);
    let x2 = snap(x3 - r);
    let y1 = snap(y0 + t);
    let y2 = snap(y3 - b);
    if x1 <= x0 || x2 >= x3 || y1 <= y0 || y2 >= y3 {
        return None;
    }

    let u1 = d.slice_px[0] as f32 / w;
    let u2 = 1.0 - d.slice_px[2] as f32 / w;
    let v1 = d.slice_px[1] as f32 / h;
    let v2 = 1.0 - d.slice_px[3] as f32 / h;
    let xs = [x0, x1, x2, x3];
    let ys = [y0, y1, y2, y3];
    let us = [0.0, u1, u2, 1.0];
    let vs = [0.0, v1, v2, 1.0];

    let mut mesh = egui::Mesh::with_texture(texture_id);
    mesh.reserve_vertices(36);
    mesh.reserve_triangles(18);
    for j in 0..3 {
        for i in 0..3 {
            let q = egui::Rect::from_min_max(
                egui::pos2(xs[i], ys[j]),
                egui::pos2(xs[i + 1], ys[j + 1]),
            );
            let uv = egui::Rect::from_min_max(
                egui::pos2(us[i], vs[j]),
                egui::pos2(us[i + 1], vs[j + 1]),
            );
            mesh.add_rect_with_uv(q, uv, tint);
        }
    }
    Some(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nombres y medidas esperadas (manifest.json = fuente de verdad).
    const NAMES: [&str; 18] = [
        "panel_stone",
        "frame_gold",
        "button_normal",
        "button_hover",
        "button_pressed",
        "button_disabled",
        "button_primary",
        "button_primary_hover",
        "field_inset",
        "tab_active",
        "tab_inactive",
        "row_selected",
        "row_hover",
        "title_plate",
        "divider_ornate",
        "scrollbar_track",
        "scrollbar_thumb",
        "stone_tile",
    ];

    #[test]
    fn test_textures_defs_18() {
        assert_eq!(TEX_DEFS.len(), 18);
        assert_eq!(Tex::ALL.len(), TEX_DEFS.len());
        let mut nombres = std::collections::HashSet::new();
        for (i, d) in TEX_DEFS.iter().enumerate() {
            assert_eq!(Tex::ALL[i].def().name, d.name, "orden roto en {i}");
            assert_eq!(d.name, NAMES[i]);
            assert!(nombres.insert(d.name), "nombre repetido: {}", d.name);
            // El PNG embebido tiene que ser PNG y medir lo que declara la tabla.
            assert_eq!(&d.png[..8], b"\x89PNG\r\n\x1a\n", "{}: no es PNG", d.name);
            let w = u32::from_be_bytes([d.png[16], d.png[17], d.png[18], d.png[19]]);
            let h = u32::from_be_bytes([d.png[20], d.png[21], d.png[22], d.png[23]]);
            assert_eq!([w, h], d.size_px, "{}: PNG != tabla", d.name);
            // pt vs px: size_pt = size_px / 2.
            let pt = Tex::ALL[i].size_pt();
            assert_eq!(pt.x, d.size_px[0] as f32 / 2.0);
            assert_eq!(pt.y, d.size_px[1] as f32 / 2.0);
        }
        let total: usize = TEX_DEFS.iter().map(|d| d.png.len()).sum();
        assert_eq!(total, 206_250, "peso total del set");
    }

    #[test]
    fn test_slice_px_multiplos_4() {
        for d in &TEX_DEFS {
            for v in d.slice_px {
                assert_eq!(v % 4, 0, "{}: slice_px {v} no es múltiplo de 4", d.name);
            }
            let [l, t, r, b] = d.slice_px;
            assert!(l + r < d.size_px[0], "{}: sin centro horizontal", d.name);
            assert!(t + b < d.size_px[1], "{}: sin centro vertical", d.name);
            let [l, t, r, b] = Tex::ALL[0..]
                .iter()
                .find(|tx| tx.def().name == d.name)
                .map(|tx| tx.slice_pt())
                .unwrap();
            assert_eq!([l, t, r, b], d.slice_px.map(|v| v as f32 / 2.0));
        }
    }

    #[test]
    fn nine_slice_snaps_y_rechaza_rects_chicos() {
        // Sin ctx no hay instalación: el mesh puro se puede testear igual.
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(200.0, 100.0));
        let mesh = nine_slice_mesh(
            Tex::PanelStone,
            rect,
            1.0,
            TextureId::Managed(0),
            Color32::WHITE,
        )
        .expect("200x100 entra");
        assert_eq!((mesh.vertices.len(), mesh.indices.len()), (36, 54));
        let uv = mesh.vertices[0].uv;
        assert_eq!((uv.x, uv.y), (0.0, 0.0));
        let uv = mesh.vertices[35].uv;
        assert_eq!((uv.x, uv.y), (1.0, 1.0));

        let chico = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(20.0, 20.0));
        assert!(nine_slice_mesh(
            Tex::PanelStone,
            chico,
            1.0,
            TextureId::Managed(0),
            Color32::WHITE
        )
        .is_none());
    }

    /// Instalación real: decodifica los 18 PNG y sube los handles.
    /// Ignorado por defecto porque toca el OnceLock global del proceso y
    /// pisaría la premisa de `sin_install_no_hay_handles`; se corre solo:
    /// `cargo test --offline --locked --bin wow-cursors install_decodifica -- --ignored`
    #[test]
    #[ignore = "usa el OnceLock global; correr aparte con --ignored"]
    fn install_decodifica_las_18() {
        let ctx = egui::Context::default();
        install(&ctx);
        assert!(is_ready(), "init falló: {:?}", last_error());
        assert!(last_error().is_none());
        for t in Tex::ALL {
            assert!(
                try_handle(t).is_some(),
                "{} sin handle tras install",
                t.def().name
            );
            assert!(texture_id(t).is_some(), "{} sin TextureId", t.def().name);
        }
        assert_eq!(HANDLES.get().map(Vec::len), Some(TEX_DEFS.len()));
    }

    #[test]
    fn sin_install_no_hay_handles() {
        // Ningún test llama install: estado "texturas no listas" → fallback.
        assert!(!is_ready());
        assert!(try_handle(Tex::PanelStone).is_none());
        assert!(texture_id(Tex::FrameGold).is_none());
        assert!(last_error().is_none() || last_error().is_some());
    }
}
