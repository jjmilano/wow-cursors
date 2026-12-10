//! Modo captura para QA visual.
//!
//! Levanta la app en una ventana fuera de pantalla, sin foco ni mouse, pide el
//! screenshot al backend de egui y sale. Sirve para capturas deterministas
//! (tamaño exacto en puntos lógicos) sin robarle el mouse al usuario.
//!
//! Uso: wow-cursors.exe --screenshot <png> [--size 1280x800]

use eframe::egui;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use std::sync::OnceLock;

/// Frames a dejar correr antes de pedir la captura: alcanzan para que el atlas
/// de fuentes y todas las texturas estén subidas a la GPU.
const WARMUP_FRAMES: u32 = 8;

static CONFIG: OnceLock<ShotConfig> = OnceLock::new();
static FRAME: AtomicU32 = AtomicU32::new(0);
/// 0 = esperando warmup, 1 = captura pedida, 2 = archivo escrito.
static PHASE: AtomicU8 = AtomicU8::new(0);

#[derive(Clone, Debug)]
pub struct ShotConfig {
    pub path: PathBuf,
    pub size: egui::Vec2,
}

impl ShotConfig {
    /// Ventana fuera de la pantalla y sin foco: el usuario puede seguir usando
    /// la máquina mientras se captura.
    pub const OFFSCREEN_POS: [f32; 2] = [-4000.0, -4000.0];
}

/// Piso del tamaño lógico de la ventana (V14-SPEC §4: nunca menos de 860×540).
/// Pedir menos hacía que winit agrandara la ventana: el PNG salía con OTRO
/// tamaño que el pedido y el mensaje "captura WxH" confundía (bug 640x480).
pub const MIN_W: f32 = 860.0;
pub const MIN_H: f32 = 540.0;
/// Techo para no reservar un framebuffer absurdo.
pub const MAX_LADO: f32 = 4096.0;

/// Lee `--screenshot <png> [--size WxH]` de la línea de comandos.
/// Devuelve `Err(mensaje)` si la sintaxis es inválida.
pub fn parse(args: &[String]) -> Result<Option<ShotConfig>, String> {
    if !args.iter().any(|a| a == "--screenshot") {
        return Ok(None);
    }
    let mut path: Option<PathBuf> = None;
    let mut size = egui::vec2(1280.0, 800.0);
    let mut k = 0usize;
    while k < args.len() {
        match args[k].as_str() {
            "--screenshot" => {
                let Some(p) = args.get(k + 1).filter(|p| !p.starts_with("--")) else {
                    return Err("falta la ruta de salida de --screenshot".to_string());
                };
                if path.is_some() {
                    return Err("--screenshot repetido".to_string());
                }
                path = Some(PathBuf::from(p));
                k += 2;
            }
            "--size" => {
                let raw = args
                    .get(k + 1)
                    .ok_or_else(|| "falta el tamaño de --size (ej. 1280x800)".to_string())?;
                size = parse_size(raw)?;
                k += 2;
            }
            otro => return Err(format!("argumento desconocido: {otro}")),
        }
    }
    let path = path.ok_or_else(|| "falta la ruta de salida de --screenshot".to_string())?;
    Ok(Some(ShotConfig { path, size }))
}

/// Parsea el `--size WxH` lógico. Mínimo 860x540, máximo 4096x4096.
fn parse_size(raw: &str) -> Result<egui::Vec2, String> {
    let (w, h) = raw
        .split_once(['x', 'X'])
        .ok_or_else(|| format!("tamaño inválido: {raw} (usá WxH, ej. 1280x800)"))?;
    let ancho = w
        .parse::<f32>()
        .map_err(|_| format!("ancho inválido: {w}"))?;
    let alto = h
        .parse::<f32>()
        .map_err(|_| format!("alto inválido: {h}"))?;
    if !(MIN_W..=MAX_LADO).contains(&ancho) || !(MIN_H..=MAX_LADO).contains(&alto) {
        return Err(format!(
            "tamaño fuera de rango: {raw} (mínimo 860x540, máximo 4096x4096)"
        ));
    }
    Ok(egui::vec2(ancho, alto))
}

pub fn init(cfg: ShotConfig) {
    let _ = CONFIG.set(cfg);
}

/// ¿Estamos en modo captura? (pensado para ramas de QA).
#[allow(dead_code)]
pub fn active() -> bool {
    CONFIG.get().is_some()
}

/// Tamaño de ventana pedido, si estamos en modo captura.
pub fn size() -> Option<egui::Vec2> {
    CONFIG.get().map(|c| c.size)
}

/// Llamar una vez por frame, al principio. En modo captura pide el screenshot
/// cuando la UI ya se asentó y escribe el PNG.
pub fn pump(ctx: &egui::Context) {
    let Some(cfg) = CONFIG.get() else {
        return;
    };
    let phase = PHASE.load(Ordering::SeqCst);
    if phase == 2 {
        return;
    }
    if phase == 0 {
        let n = FRAME.fetch_add(1, Ordering::SeqCst);
        if n < WARMUP_FRAMES {
            ctx.request_repaint();
            return;
        }
        PHASE.store(1, Ordering::SeqCst);
        let path = cfg.path.clone();
        let ctx2 = ctx.clone();
        ctx.request_screenshot(move |image| {
            let (w, h) = (image.size[0] as u32, image.size[1] as u32);
            let mut bytes = Vec::with_capacity(image.pixels.len() * 4);
            for px in &image.pixels {
                bytes.extend_from_slice(&px.to_array());
            }
            match image::save_buffer(&path, &bytes, w, h, image::ExtendedColorType::Rgba8) {
                Ok(()) => eprintln!(
                    "captura {w}x{h} px (pedido {:.0}x{:.0} pt) -> {}",
                    cfg.size.x,
                    cfg.size.y,
                    path.display()
                ),
                Err(e) => eprintln!("ERROR: no se pudo guardar {}: {e}", path.display()),
            }
            PHASE.store(2, Ordering::SeqCst);
            ctx2.send_viewport_cmd(egui::ViewportCommand::Close);
        });
        return;
    }
    // Fase 1: la captura ya está pedida; mantener el event loop despierto
    // hasta que el callback escriba el archivo y cierre la ventana.
    ctx.request_repaint();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn sin_flag_no_es_captura() {
        assert!(parse(&args(&["--list"])).unwrap().is_none());
        assert!(parse(&[]).unwrap().is_none());
    }

    #[test]
    fn parsea_ruta_y_tamano() {
        let cfg = parse(&args(&["--screenshot", "out.png", "--size", "960x640"]))
            .unwrap()
            .unwrap();
        assert_eq!(cfg.path, PathBuf::from("out.png"));
        assert_eq!(cfg.size, egui::vec2(960.0, 640.0));
    }

    #[test]
    fn tamano_por_defecto_y_errores() {
        let cfg = parse(&args(&["--screenshot", "a.png"])).unwrap().unwrap();
        assert_eq!(cfg.size, egui::vec2(1280.0, 800.0));
        assert!(parse(&args(&["--screenshot"])).is_err());
        assert!(parse(&args(&["--screenshot", "a.png", "--size", "nope"])).is_err());
        assert!(parse(&args(&["--screenshot", "a.png", "--size", "10x10"])).is_err());
    }

    #[test]
    fn tamano_minimo_aceptado_y_menor_rechazado_con_el_pedido() {
        // Piso 860x540 (V14-SPEC §4): por debajo, winit agrandaba la ventana y
        // el PNG salia con otro tamano que el pedido (bug --size 640x480).
        let cfg = parse(&args(&["--screenshot", "a.png", "--size", "860x540"]))
            .unwrap()
            .unwrap();
        assert_eq!(cfg.size, egui::vec2(860.0, 540.0));
        let cfg = parse(&args(&["--screenshot", "a.png", "--size", "2000x1200"]))
            .unwrap()
            .unwrap();
        assert_eq!(cfg.size, egui::vec2(2000.0, 1200.0));
        let err = parse(&args(&["--screenshot", "a.png", "--size", "640x480"])).unwrap_err();
        assert!(err.contains("tamaño fuera de rango"), "{err}");
        assert!(
            err.contains("640x480"),
            "el mensaje tiene que decir el pedido: {err}"
        );
    }

    #[test]
    fn argumento_de_mas_es_error_de_uso() {
        // BE-14: un token ajeno no se ignora en silencio.
        let err = parse(&args(&["--screenshot", "a.png", "basura"])).unwrap_err();
        assert_eq!(err, "argumento desconocido: basura");
        let err = parse(&args(&[
            "--screenshot",
            "a.png",
            "--size",
            "1280x800",
            "--list",
        ]))
        .unwrap_err();
        assert_eq!(err, "argumento desconocido: --list");
    }
}
