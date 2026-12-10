//! Escritor de cursores .cur (ICONDIR) y .ani (RIFF ACON), y parser de .cur/.ani
//! importados por el usuario. Puerto directo de tools/curlib.py: mismos bytes,
//! mismos hotspots. El .cur lleva entradas de varios tamanos (16/24/32/48) para
//! que Windows elija segun CursorBaseSize en vez de escalar el de 32.
//!
//! BE-09: `validate_cur_bytes` / `validate_ani_bytes` validan en memoria (sin IO,
//! con aritmetica comprobada y slices acotados) antes de escribir o instalar un
//! cursor. Nunca panicean ni desbordan.
//!
//! BE-10: `build_cur` no deforma un frame no cuadrado: lo centra en un lienzo
//! cuadrado transparente conservando el aspect ratio (letterbox). Un frame
//! cuadrado produce exactamente los mismos bytes que antes.

use crate::model::Frame;

fn put_u16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn put_u32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn get_u16(b: &[u8], o: usize) -> Result<u16, String> {
    b.get(o..o + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .ok_or_else(|| "bytes truncados".to_string())
}
fn get_u32(b: &[u8], o: usize) -> Result<u32, String> {
    b.get(o..o + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| "bytes truncados".to_string())
}
fn get_i32(b: &[u8], o: usize) -> Result<i32, String> {
    Ok(get_u32(b, o)? as i32)
}

/// DIB (BITMAPINFOHEADER + XOR BGRA bottom-up + mascara AND 1bpp) de un frame.
fn frame_dib(f: &Frame) -> Vec<u8> {
    let mut img: Vec<u8> = Vec::new();
    put_u32(&mut img, 40);
    put_u32(&mut img, f.w);
    put_u32(&mut img, f.h * 2);
    put_u16(&mut img, 1);
    put_u16(&mut img, 32);
    put_u32(&mut img, 0);
    put_u32(&mut img, 0);
    put_u32(&mut img, 0);
    put_u32(&mut img, 0);
    put_u32(&mut img, 0);
    put_u32(&mut img, 0);
    let row = (f.w * 4) as usize;
    for y in (0..f.h as usize).rev() {
        let start = y * row;
        for x in 0..f.w as usize {
            let p = start + x * 4;
            img.extend_from_slice(&[f.px[p + 2], f.px[p + 1], f.px[p], f.px[p + 3]]);
        }
    }
    let stride = (f.w as usize).div_ceil(32) * 4;
    for y in (0..f.h as usize).rev() {
        let mut line = vec![0u8; stride];
        for x in 0..f.w as usize {
            let a = f.px[y * row + x * 4 + 3];
            if a == 0 {
                line[x / 8] |= 0x80 >> (x % 8);
            }
        }
        img.extend_from_slice(&line);
    }
    img
}

/// Escala nearest-neighbour (el arte es pixel-art: nada de bilineal).
fn scale_frame(f: &Frame, size: u32) -> Frame {
    if f.w == size && f.h == size {
        return Frame {
            w: f.w,
            h: f.h,
            px: f.px.clone(),
        };
    }
    let mut px = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        let sy = ((y as u64 * f.h as u64) / size.max(1) as u64).min((f.h.saturating_sub(1)) as u64)
            as usize;
        for x in 0..size {
            let sx = ((x as u64 * f.w as u64) / size.max(1) as u64)
                .min((f.w.saturating_sub(1)) as u64) as usize;
            let sp = (sy * f.w as usize + sx) * 4;
            let dp = ((y * size + x) * 4) as usize;
            px[dp..dp + 4].copy_from_slice(&f.px[sp..sp + 4]);
        }
    }
    Frame {
        w: size,
        h: size,
        px,
    }
}

fn scaled_hotspot(h: u16, from: u32, to: u32) -> u16 {
    if from == 0 || to == 0 {
        return h;
    }
    (((h as u32) * to) / from).min(to.saturating_sub(1)) as u16
}

// ---------------- BE-10: letterbox de frames no cuadrados ----------------

/// Lado del lienzo cuadrado en el que se encaja un frame no cuadrado. Se usa la
/// dimension mayor (asi el contenido entra 1:1 sin escalar cuando mide <= 256).
fn square_canvas(f: &Frame) -> u32 {
    f.w.max(f.h).clamp(1, 256)
}

/// Resultado de encajar un frame en un lienzo cuadrado.
struct Letterboxed {
    frame: Frame,
    /// Offset (x, y) del contenido dentro del lienzo.
    offset: (u16, u16),
    /// Tamano (ancho, alto) del contenido dentro del lienzo (puede ser menor que
    /// el frame original si habia que reducirlo para entrar en 256).
    content: (u32, u32),
}

/// Encaja `f` en un lienzo cuadrado `side` con fondo transparente, centrado y
/// sin deformar: el contenido se copia 1:1 si entra, o se reduce uniformemente
/// (mismo factor en x e y) si no. El resto del lienzo queda con alfa 0.
fn letterbox_square(f: &Frame, side: u32) -> Letterboxed {
    let side = side.clamp(1, 256);
    let w = f.w.max(1);
    let h = f.h.max(1);
    let max_dim = w.max(h);
    let (cw, ch) = if max_dim <= side {
        (w, h)
    } else {
        let side64 = side as u64;
        let cw = ((w as u64 * side64 + max_dim as u64 / 2) / max_dim as u64).clamp(1, side64);
        let ch = ((h as u64 * side64 + max_dim as u64 / 2) / max_dim as u64).clamp(1, side64);
        (cw as u32, ch as u32)
    };
    let ox = (side - cw) / 2;
    let oy = (side - ch) / 2;
    let mut px = vec![0u8; (side * side * 4) as usize];
    for y in 0..ch {
        let sy = if ch == h {
            y
        } else {
            ((y as u64 * h as u64) / ch as u64).min((h - 1) as u64) as u32
        };
        for x in 0..cw {
            let sx = if cw == w {
                x
            } else {
                ((x as u64 * w as u64) / cw as u64).min((w - 1) as u64) as u32
            };
            let sp = (sy as usize * w as usize + sx as usize) * 4;
            let dx = ox + x;
            let dy = oy + y;
            let dp = (dy as usize * side as usize + dx as usize) * 4;
            // Frame corrupto (px corto): no panic, se deja transparente.
            if sp + 4 > f.px.len() || dp + 4 > px.len() {
                continue;
            }
            px[dp..dp + 4].copy_from_slice(&f.px[sp..sp + 4]);
        }
    }
    Letterboxed {
        frame: Frame {
            w: side,
            h: side,
            px,
        },
        offset: (ox as u16, oy as u16),
        content: (cw, ch),
    }
}

/// Pasa un hotspot del frame original al contenido letterboxeado: se escala al
/// tamano del contenido y se le suma el offset de centrado.
fn letterbox_hotspot(h: u16, from: u32, content: u32, offset: u16) -> u16 {
    let from = from.max(1);
    let content = content.max(1);
    let scaled = ((h as u64 * content as u64) / from as u64).min(content as u64 - 1) as u16;
    scaled.saturating_add(offset)
}

/// Un .cur con entradas multi-tamano. La primera entrada es el tamano original
/// (es la que usan lectores simples); el resto 32/48/24/16 si difieren.
///
/// BE-10: si el frame no es cuadrado se centra en un lienzo cuadrado transparente
/// conservando el aspect ratio (letterbox); nunca se estira. El hotspot se
/// desplaza con el contenido y se reescala con cada tamano. El frame cuadrado
/// produce byte a byte el mismo resultado que la version anterior.
pub fn build_cur(f: &Frame, hx: u16, hy: u16) -> Vec<u8> {
    let letterboxed = if f.w > 0 && f.h > 0 && f.w != f.h {
        Some(letterbox_square(f, square_canvas(f)))
    } else {
        None
    };
    let (frame, hx, hy) = match &letterboxed {
        Some(lb) => (
            &lb.frame,
            letterbox_hotspot(hx, f.w, lb.content.0, lb.offset.0),
            letterbox_hotspot(hy, f.h, lb.content.1, lb.offset.1),
        ),
        None => (f, hx, hy),
    };
    let mut sizes: Vec<u32> = Vec::new();
    if frame.w == frame.h && (8..=256).contains(&frame.w) {
        for s in [frame.w, 32, 48, 24, 16] {
            if !sizes.contains(&s) {
                sizes.push(s);
            }
        }
    } else {
        sizes.push(frame.w.max(1));
    }
    let images: Vec<Vec<u8>> = sizes
        .iter()
        .map(|&s| {
            let scaled = scale_frame(frame, s);
            frame_dib(&scaled)
        })
        .collect();
    let n = sizes.len() as u16;
    let header = 6 + 16 * sizes.len();
    let mut out: Vec<u8> = Vec::new();
    put_u16(&mut out, 0);
    put_u16(&mut out, 2);
    put_u16(&mut out, n);
    let mut offset = header as u32;
    for (i, &s) in sizes.iter().enumerate() {
        let shx = scaled_hotspot(hx, frame.w, s);
        let shy = scaled_hotspot(hy, frame.h, s);
        out.push(if s >= 256 { 0 } else { s as u8 });
        out.push(if s >= 256 { 0 } else { s as u8 });
        out.push(0);
        out.push(0);
        put_u16(&mut out, shx);
        put_u16(&mut out, shy);
        put_u32(&mut out, images[i].len() as u32);
        put_u32(&mut out, offset);
        offset += images[i].len() as u32;
    }
    for im in &images {
        out.extend_from_slice(im);
    }
    out
}

fn chunk(name: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(8 + body.len() + 1);
    v.extend_from_slice(name);
    put_u32(&mut v, body.len() as u32);
    v.extend_from_slice(body);
    if body.len() % 2 == 1 {
        v.push(0);
    }
    v
}

fn list(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut inner = Vec::with_capacity(4 + body.len());
    inner.extend_from_slice(kind);
    inner.extend_from_slice(body);
    chunk(b"LIST", &inner)
}

/// Un .ani con n frames (cada uno un .cur completo) y delays en ms.
pub fn build_ani(frames: &[Frame], delays: &[u32], hx: u16, hy: u16, name: &str) -> Vec<u8> {
    let n = frames.len();
    let icon_bytes: Vec<Vec<u8>> = frames.iter().map(|f| build_cur(f, hx, hy)).collect();
    let mut inam: Vec<u8> = name.as_bytes().to_vec();
    inam.push(0);
    let info = list(b"INFO", &chunk(b"INAM", &inam));
    let mut anih: Vec<u8> = Vec::new();
    let avg = if delays.is_empty() {
        6.0f32
    } else {
        (delays.iter().sum::<u32>() as f32 / n as f32) * 60.0 / 1000.0
    };
    // BE-10: los iconos de un frame no cuadrado ahora son cuadrados (letterbox),
    // asi que el ANIH declara el lienzo real para no contradecir a los .cur.
    let anih_side = square_canvas(&frames[0]);
    put_u32(&mut anih, 36);
    put_u32(&mut anih, n as u32);
    put_u32(&mut anih, n as u32);
    put_u32(&mut anih, anih_side);
    put_u32(&mut anih, anih_side);
    put_u32(&mut anih, 32);
    put_u32(&mut anih, 1);
    put_u32(&mut anih, avg.max(1.0) as u32);
    put_u32(&mut anih, 1);
    let anih = chunk(b"anih", &anih);
    // El chunk rate (y el rate de anih) va en jiffies (1/60 s), no en ms.
    // Redondeamos al jiffy mas cercano: truncar hacia abajo hacia que toda la
    // animacion corriera 8-13% mas rapido que el .ani original.
    let jiffy = |ms: u32| -> u32 { ((ms as u64 * 60 + 500) / 1000).max(1) as u32 };
    let mut rate: Vec<u8> = Vec::new();
    for i in 0..n {
        let ms = if delays.is_empty() {
            100
        } else {
            delays[i.min(delays.len() - 1)]
        };
        put_u32(&mut rate, jiffy(ms));
    }
    let rate = chunk(b"rate", &rate);
    let mut seq: Vec<u8> = Vec::new();
    for i in 0..n {
        put_u32(&mut seq, i as u32);
    }
    let seq = chunk(b"seq ", &seq);
    let mut fram_body: Vec<u8> = Vec::new();
    for ib in &icon_bytes {
        fram_body.extend_from_slice(&chunk(b"icon", ib));
    }
    let fram = list(b"fram", &fram_body);
    let mut body: Vec<u8> = Vec::new();
    body.extend_from_slice(b"ACON");
    body.extend_from_slice(&info);
    body.extend_from_slice(&anih);
    body.extend_from_slice(&rate);
    body.extend_from_slice(&seq);
    body.extend_from_slice(&fram);
    let mut out: Vec<u8> = Vec::with_capacity(12 + body.len());
    out.extend_from_slice(b"RIFF");
    put_u32(&mut out, body.len() as u32);
    out.extend_from_slice(&body);
    out
}

// ---------------- parser (.cur / .ani importados) ----------------

#[derive(Debug, Clone)]
pub struct ParsedCursor {
    pub frames: Vec<Frame>,
    pub delays_ms: Vec<u32>,
    pub hotspot: (u16, u16),
}

fn parse_dib(img: &[u8]) -> Result<Frame, String> {
    let hdr = get_u32(img, 0)? as usize;
    if hdr < 40 {
        return Err("DIB con header no soportado".to_string());
    }
    let w = get_i32(img, 4)?;
    let h2 = get_i32(img, 8)?;
    let bpp = get_u16(img, 14)?;
    let compression = get_u32(img, 16)?;
    if compression != 0 {
        return Err("DIB comprimido no soportado".to_string());
    }
    if w <= 0 || h2 == 0 {
        return Err("tamano invalido en el DIB".to_string());
    }
    let h = (h2 / 2).abs();
    if !(1..=256).contains(&w) || !(1..=256).contains(&h) {
        return Err("tamano fuera de rango".to_string());
    }
    let (w, h) = (w as usize, h as usize);
    let bytes_pp = match bpp {
        32 => 4,
        24 => 3,
        _ => return Err(format!("{}bpp no soportado (solo 24/32)", bpp)),
    };
    // Cada fila del XOR se alinea a 4 bytes (DIB estandar); sin esto, un .cur
    // de 24bpp con ancho no multiple de 4 lee pixeles y mascara desfasados.
    let xor_row = (w * bytes_pp).div_ceil(4) * 4;
    let xor_size = xor_row * h;
    let xor = img
        .get(hdr..hdr + xor_size)
        .ok_or_else(|| "pixeles truncados".to_string())?;
    let and_stride = w.div_ceil(32) * 4;
    let and = img.get(hdr + xor_size..hdr + xor_size + and_stride * h);
    // Muchos .cur 32bpp viejos traen alfa=0 y la transparencia solo en la mascara
    // AND. Si todos los alfa son 0, derivamos el alfa de la mascara: si no, el
    // cursor importado queda 100% transparente (invisible).
    let legacy_alpha =
        bpp == 32 && and.is_some() && xor.as_chunks::<4>().0.iter().all(|c| c[3] == 0);
    let mut px = vec![0u8; w * h * 4];
    for row in 0..h {
        let y = h - 1 - row;
        for x in 0..w {
            let sp = row * xor_row + x * bytes_pp;
            let dp = (y * w + x) * 4;
            let (b, g, r) = (xor[sp], xor[sp + 1], xor[sp + 2]);
            let mask_clear = and
                .map(|m| (m[row * and_stride + x / 8] >> (7 - (x % 8))) & 1 == 1)
                .unwrap_or(false);
            let a = if bpp == 32 && !legacy_alpha {
                xor[sp + 3]
            } else if mask_clear {
                0
            } else {
                255
            };
            px[dp] = r;
            px[dp + 1] = g;
            px[dp + 2] = b;
            px[dp + 3] = a;
        }
    }
    Ok(Frame {
        w: w as u32,
        h: h as u32,
        px,
    })
}

fn parse_cur(bytes: &[u8]) -> Result<(Frame, (u16, u16)), String> {
    if get_u16(bytes, 2)? != 2 {
        return Err("no es un .cur (type != 2)".to_string());
    }
    let count = get_u16(bytes, 4)? as usize;
    if count == 0 {
        return Err("sin entradas".to_string());
    }
    // elegimos la entrada mas grande: mejor calidad al importar
    let mut best: Option<(u32, usize, usize, (u16, u16))> = None;
    for i in 0..count {
        let o = 6 + i * 16;
        let bw = *bytes.get(o).ok_or_else(|| "entrada truncada".to_string())?;
        let bh = *bytes
            .get(o + 1)
            .ok_or_else(|| "entrada truncada".to_string())?;
        let size = if bw == 0 { 256 } else { bw as u32 } * if bh == 0 { 256 } else { bh as u32 };
        let hs = (get_u16(bytes, o + 4)?, get_u16(bytes, o + 6)?);
        let len = get_u32(bytes, o + 8)? as usize;
        let off = get_u32(bytes, o + 12)? as usize;
        if best.as_ref().map(|(s, _, _, _)| size > *s).unwrap_or(true) {
            best = Some((size, off, len, hs));
        }
    }
    let (_, off, len, hs) = best.unwrap();
    let img = bytes
        .get(off..off + len)
        .ok_or_else(|| "imagen del cursor truncada".to_string())?;
    Ok((parse_dib(img)?, hs))
}

fn parse_ani(bytes: &[u8]) -> Result<ParsedCursor, String> {
    if bytes.get(8..12) != Some(b"ACON") {
        return Err("RIFF sin ACON".to_string());
    }
    let mut frames: Vec<Frame> = Vec::new();
    let mut hotspot: (u16, u16) = (0, 0);
    let mut rates: Vec<u32> = Vec::new();
    let mut seq: Vec<u32> = Vec::new();
    let mut default_rate: u32 = 6;
    fn chunks(b: &[u8], start: usize, end: usize) -> Vec<(&[u8], &[u8])> {
        let mut out = Vec::new();
        let mut p = start;
        while p + 8 <= end && p + 8 <= b.len() {
            let size = u32::from_le_bytes([b[p + 4], b[p + 5], b[p + 6], b[p + 7]]) as usize;
            let body_start = p + 8;
            let body_end = (body_start + size).min(b.len());
            out.push((&b[p..p + 4], &b[body_start..body_end]));
            p = body_start + size + (size % 2);
        }
        out
    }
    for (id, body) in chunks(bytes, 12, bytes.len()) {
        if id == b"anih" && body.len() >= 32 {
            // ANIH: cbSize,nFrames,nSteps,iWidth,iHeight,iBitCount,nPlanes,iDispRate,...
            // iDispRate esta en el offset 28 (en 24 esta nPlanes, que vale 1).
            default_rate = u32::from_le_bytes([body[28], body[29], body[30], body[31]]).max(1);
        } else if id == b"seq " {
            for c in body.as_chunks::<4>().0 {
                seq.push(u32::from_le_bytes(*c));
            }
        } else if id == b"rate" {
            for c in body.as_chunks::<4>().0 {
                rates.push(u32::from_le_bytes(*c));
            }
        } else if id == b"LIST" && body.len() >= 4 && &body[0..4] == b"fram" {
            for (sid, sbody) in chunks(body, 4, body.len()) {
                if sid == b"icon" {
                    let (f, hs) = parse_cur(sbody)?;
                    if frames.is_empty() {
                        hotspot = hs;
                    }
                    frames.push(f);
                }
            }
        }
    }
    if frames.is_empty() {
        return Err("el .ani no tiene frames".to_string());
    }
    // El chunk `seq ` define el orden de reproduccion: frames[seq[i]] es el paso i.
    // Si viene un orden valido y distinto del natural, lo aplicamos.
    let frames: Vec<Frame> = if !seq.is_empty() && seq.iter().all(|&i| (i as usize) < frames.len())
    {
        seq.iter().map(|&i| frames[i as usize].clone()).collect()
    } else {
        frames
    };
    let jiffy = |j: u32| -> u32 {
        (((if j == 0 { default_rate } else { j }) as u64 * 1000) / 60).max(16) as u32
    };
    let delays_ms: Vec<u32> = (0..frames.len())
        .map(|i| jiffy(rates.get(i).cloned().unwrap_or(default_rate)))
        .collect();
    Ok(ParsedCursor {
        frames,
        delays_ms,
        hotspot,
    })
}

/// Parser tolerante usado al importar: devuelve el frame mas grande.
/// Para validar integridad antes de escribir o instalar use
/// `validate_cur_bytes` / `validate_ani_bytes`, que son estrictos.
pub fn parse_cursor(bytes: &[u8]) -> Result<ParsedCursor, String> {
    if bytes.starts_with(b"RIFF") {
        parse_ani(bytes)
    } else {
        let (f, hs) = parse_cur(bytes)?;
        Ok(ParsedCursor {
            frames: vec![f],
            delays_ms: vec![120],
            hotspot: hs,
        })
    }
}

// ---------------- BE-09: validacion defensiva (sin IO) ----------------
//
// Los validadores no confian en nada del archivo: cada lectura pasa por
// `checked_slice` (aritmetica comprobada, slice acotado) y cada offset/tamano
// que viene del archivo se contrasta contra el largo real. No hay panic,
// unwrap ni indexado directo sobre datos del archivo.

/// Maximo de entradas de un .cur y de iconos de un .ani que aceptamos.
pub const MAX_FRAMES: usize = 256;
/// Maximo de pasos (`seq `) y de entradas `rate` que aceptamos en un .ani.
pub const MAX_ANI_STEPS: usize = 1024;
/// Jiffies maximos que aceptamos en un `rate` (60 s a 60 Hz).
const MAX_RATE_JIFFIES: u32 = 3600;

/// Error descriptivo de validacion de un `.cur`/`.ani`. `Display` explica que
/// fallo y donde; es estable para mostrar en la UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CurError {
    /// El archivo mide menos de lo que la estructura declara.
    Truncated {
        what: &'static str,
        offset: usize,
        needed: usize,
        available: usize,
    },
    /// El archivo no es del formato que se esperaba.
    WrongFormat {
        expected: &'static str,
        detail: String,
    },
    /// ICONDIR invalido (reservado != 0).
    BadHeader { reason: String },
    /// Sin entradas (ICONDIR count = 0) o sin frames (ANIH nFrames = 0).
    NoFrames,
    /// Mas entradas/frames que el limite.
    TooManyFrames { count: usize, max: usize },
    /// Una entrada del ICONDIR apunta fuera del archivo.
    EntryOutOfRange {
        index: usize,
        offset: usize,
        length: usize,
        file_len: usize,
    },
    /// Una entrada del ICONDIR empieza dentro de la cabecera/directorio.
    EntryOverlapsHeader {
        index: usize,
        offset: usize,
        header_len: usize,
    },
    /// El DIB de la entrada no es valido (header, planos, bpp, compresion).
    BadDib { index: usize, reason: String },
    /// Ancho/alto fuera de 1..=256.
    BadDimensions {
        index: usize,
        width: i32,
        height: i32,
        reason: &'static str,
    },
    /// El ICONDIR y el DIB declaran dimensiones distintas.
    DimensionMismatch {
        index: usize,
        directory: (u16, u16),
        dib: (u32, u32),
    },
    /// Hotspot fuera del frame.
    HotspotOutOfFrame {
        index: usize,
        hotspot: (u16, u16),
        frame: (u16, u16),
    },
    /// El DIB declara mas pixeles de los que entran en la entrada.
    PixelDataTruncated {
        index: usize,
        needed: usize,
        available: usize,
    },
    /// El .ani no tiene chunk `anih`.
    MissingAnih,
    /// Chunk `anih` malformado.
    BadAnih { reason: String },
    /// El .ani no tiene LIST `fram` con iconos.
    MissingFram,
    /// Un chunk declara un tamano que se sale del RIFF.
    ChunkOutOfRange {
        id: [u8; 4],
        offset: usize,
        size: usize,
        limit: usize,
    },
    /// Chunk `rate` malformado.
    BadRate { reason: String },
    /// Chunk `seq ` malformado o con un icono inexistente.
    BadSeq { reason: String },
    /// ANIH nFrames no coincide con la cantidad de iconos.
    AnihFramesMismatch { declared: u32, icons: usize },
    /// Un icono del LIST `fram` no es un .cur valido.
    BadIcon { index: usize, reason: String },
}

impl std::fmt::Display for CurError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CurError::Truncated {
                what,
                offset,
                needed,
                available,
            } => write!(
                f,
                "archivo truncado ({what}): en el offset {offset} hacia falta {needed} byte(s) y el archivo tiene {available}"
            ),
            CurError::WrongFormat { expected, detail } => {
                write!(f, "no es un {expected}: {detail}")
            }
            CurError::BadHeader { reason } => write!(f, "cabecera ICONDIR invalida: {reason}"),
            CurError::NoFrames => write!(f, "no tiene ninguna entrada/frame (count = 0)"),
            CurError::TooManyFrames { count, max } => {
                write!(f, "tiene {count} frames; el maximo es {max}")
            }
            CurError::EntryOutOfRange {
                index,
                offset,
                length,
                file_len,
            } => write!(
                f,
                "la entrada {index} apunta a {offset}+{length} bytes, fuera del archivo ({file_len} bytes)"
            ),
            CurError::EntryOverlapsHeader {
                index,
                offset,
                header_len,
            } => write!(
                f,
                "la entrada {index} empieza en {offset}, dentro de la cabecera ({header_len} bytes)"
            ),
            CurError::BadDib { index, reason } => {
                write!(f, "el DIB de la entrada {index} es invalido: {reason}")
            }
            CurError::BadDimensions {
                index,
                width,
                height,
                reason,
            } => write!(
                f,
                "la entrada {index} declara {width}x{height} (rango valido 1..=256): {reason}"
            ),
            CurError::DimensionMismatch {
                index,
                directory,
                dib,
            } => write!(
                f,
                "la entrada {index} declara {}x{} en el ICONDIR pero el DIB mide {}x{}",
                directory.0, directory.1, dib.0, dib.1
            ),
            CurError::HotspotOutOfFrame {
                index,
                hotspot,
                frame,
            } => write!(
                f,
                "la entrada {index} tiene hotspot ({},{}) fuera del frame {}x{}",
                hotspot.0, hotspot.1, frame.0, frame.1
            ),
            CurError::PixelDataTruncated {
                index,
                needed,
                available,
            } => write!(
                f,
                "la entrada {index} necesita {needed} bytes de pixeles y solo tiene {available}"
            ),
            CurError::MissingAnih => write!(f, "el .ani no tiene chunk 'anih'"),
            CurError::BadAnih { reason } => write!(f, "chunk 'anih' invalido: {reason}"),
            CurError::MissingFram => write!(f, "el .ani no tiene LIST 'fram' con iconos"),
            CurError::ChunkOutOfRange {
                id,
                offset,
                size,
                limit,
            } => write!(
                f,
                "chunk '{}' en el offset {offset} declara {size} bytes y se sale del RIFF ({limit} bytes)",
                String::from_utf8_lossy(id)
            ),
            CurError::BadRate { reason } => write!(f, "chunk 'rate' invalido: {reason}"),
            CurError::BadSeq { reason } => write!(f, "chunk 'seq ' invalido: {reason}"),
            CurError::AnihFramesMismatch { declared, icons } => write!(
                f,
                "'anih' declara {declared} frames pero hay {icons} iconos en 'fram'"
            ),
            CurError::BadIcon { index, reason } => write!(
                f,
                "el icono {index} de 'fram' no es un .cur valido: {reason}"
            ),
        }
    }
}

impl std::error::Error for CurError {}

/// Datos validados de una entrada (una variante de tamano) de un .cur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurEntryInfo {
    pub width: u16,
    pub height: u16,
    pub bit_count: u16,
    pub planes: u16,
    pub hotspot: (u16, u16),
    /// Offset de la imagen DIB dentro del archivo.
    pub offset: usize,
    /// Largo declarado de la imagen DIB.
    pub byte_len: usize,
}

/// Datos validados de un `.cur`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurInfo {
    pub entries: Vec<CurEntryInfo>,
}

/// Datos validados de un `.ani`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AniInfo {
    /// Iconos presentes en el LIST `fram`.
    pub frames: usize,
    /// nFrames que declara el chunk `anih`.
    pub declared_frames: usize,
    /// nSteps que declara el chunk `anih`.
    pub steps: usize,
    pub width: u32,
    pub height: u32,
    pub bit_count: u32,
    pub planes: u32,
    pub disp_rate: u32,
    /// Valores del chunk `rate` en jiffies (1/60 s); vacio si no hay chunk.
    pub rates: Vec<u32>,
    /// Orden de reproduccion del chunk `seq `; vacio si no hay chunk.
    pub seq: Vec<u32>,
    pub icons: Vec<CurInfo>,
}

/// Lee un slice acotado y con aritmetica comprobada. Es la unica via de acceso
/// a bytes del archivo en los validadores.
fn checked_slice<'a>(
    b: &'a [u8],
    off: usize,
    len: usize,
    what: &'static str,
) -> Result<&'a [u8], CurError> {
    let end = off.checked_add(len).ok_or(CurError::Truncated {
        what,
        offset: off,
        needed: len,
        available: b.len(),
    })?;
    b.get(off..end).ok_or(CurError::Truncated {
        what,
        offset: off,
        needed: len,
        available: b.len(),
    })
}

fn read_u16(b: &[u8], off: usize, what: &'static str) -> Result<u16, CurError> {
    let s = checked_slice(b, off, 2, what)?;
    Ok(u16::from_le_bytes([s[0], s[1]]))
}

fn read_u32(b: &[u8], off: usize, what: &'static str) -> Result<u32, CurError> {
    let s = checked_slice(b, off, 4, what)?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_i32(b: &[u8], off: usize, what: &'static str) -> Result<i32, CurError> {
    Ok(read_u32(b, off, what)? as i32)
}

/// Valida el DIB de una entrada de cursor y devuelve sus datos normalizados.
fn validate_dib(
    img: &[u8],
    index: usize,
    dir_w: u16,
    dir_h: u16,
    hx: u16,
    hy: u16,
) -> Result<CurEntryInfo, CurError> {
    let hdr = read_u32(img, 0, "BITMAPINFOHEADER")? as usize;
    if hdr < 40 {
        return Err(CurError::BadDib {
            index,
            reason: format!("biSize = {hdr} (minimo 40)"),
        });
    }
    if hdr > img.len() {
        return Err(CurError::BadDib {
            index,
            reason: format!("biSize = {hdr} excede la entrada ({} bytes)", img.len()),
        });
    }
    let w = read_i32(img, 4, "BITMAPINFOHEADER")?;
    let h2 = read_i32(img, 8, "BITMAPINFOHEADER")?;
    if w <= 0 || w > 256 {
        return Err(CurError::BadDimensions {
            index,
            width: w,
            height: h2 / 2,
            reason: "el ancho del DIB debe estar en 1..=256",
        });
    }
    if h2 == 0 || h2 % 2 != 0 {
        return Err(CurError::BadDimensions {
            index,
            width: w,
            height: h2 / 2,
            reason: "la altura del DIB debe ser el doble de la del frame (XOR+AND)",
        });
    }
    let h = (h2 / 2).abs();
    if h > 256 {
        return Err(CurError::BadDimensions {
            index,
            width: w,
            height: h,
            reason: "el alto del DIB debe estar en 1..=256",
        });
    }
    let h = h as usize;
    let planes = read_u16(img, 12, "BITMAPINFOHEADER")?;
    if planes != 1 {
        return Err(CurError::BadDib {
            index,
            reason: format!("biPlanes = {planes} (esperaba 1)"),
        });
    }
    // Formatos DIB que Windows acepta en un .cur: indexados con paleta (1/4/8),
    // RGB555 (16) y true-color (24/32). El importador de la app solo decodifica
    // 24/32 (parse_dib), pero la validacion es estructural: un cursor paletizado
    // es valido aunque despues el import no lo pueda convertir.
    let bpp = read_u16(img, 14, "BITMAPINFOHEADER")?;
    if !matches!(bpp, 1 | 4 | 8 | 16 | 24 | 32) {
        return Err(CurError::BadDib {
            index,
            reason: format!("biBitCount = {bpp} (esperaba 1/4/8/16/24/32)"),
        });
    }
    let compression = read_u32(img, 16, "BITMAPINFOHEADER")?;
    if compression != 0 {
        return Err(CurError::BadDib {
            index,
            reason: format!("biCompression = {compression} (solo BI_RGB = 0)"),
        });
    }
    if dir_w != w as u16 || dir_h != h as u16 {
        return Err(CurError::DimensionMismatch {
            index,
            directory: (dir_w, dir_h),
            dib: (w as u32, h as u32),
        });
    }
    // Paleta obligatoria en los DIB indexados: sigue al header y pesa 4 bytes
    // por color (biClrUsed, o 2^bpp si viene en 0).
    let mut palette_bytes = 0usize;
    if bpp <= 8 && hdr >= 40 {
        let clr_used = read_u32(img, 32, "BITMAPINFOHEADER")? as usize;
        let ncolors = if clr_used == 0 {
            1usize << bpp
        } else {
            clr_used.min(256)
        };
        palette_bytes = ncolors.checked_mul(4).ok_or_else(|| CurError::BadDib {
            index,
            reason: "tamano de la paleta desborda".to_string(),
        })?;
        let palette_end = hdr
            .checked_add(palette_bytes)
            .ok_or_else(|| CurError::BadDib {
                index,
                reason: "tamano de la paleta desborda".to_string(),
            })?;
        if palette_end > img.len() {
            return Err(CurError::PixelDataTruncated {
                index,
                needed: palette_end,
                available: img.len(),
            });
        }
    }
    // Fila del XOR alineada a 4 bytes: bits por fila = ancho * bpp.
    let xor_row = (w as usize)
        .checked_mul(bpp as usize)
        .and_then(|n| n.checked_add(31))
        .map(|n| (n / 32) * 4)
        .ok_or_else(|| CurError::BadDib {
            index,
            reason: "ancho del XOR desborda".to_string(),
        })?;
    let xor_size = xor_row.checked_mul(h).ok_or_else(|| CurError::BadDib {
        index,
        reason: "tamano del XOR desborda".to_string(),
    })?;
    let needed = hdr
        .checked_add(palette_bytes)
        .and_then(|n| n.checked_add(xor_size))
        .ok_or_else(|| CurError::BadDib {
            index,
            reason: "tamano del DIB desborda".to_string(),
        })?;
    if needed > img.len() {
        return Err(CurError::PixelDataTruncated {
            index,
            needed,
            available: img.len(),
        });
    }
    // La mascara AND es opcional (algunos .cur 32bpp la omiten; el import la
    // infiere). Si esta, no hace falta validarla aca: solo no debe desbordar.
    if hx as u32 >= w as u32 || hy as u32 >= h as u32 {
        return Err(CurError::HotspotOutOfFrame {
            index,
            hotspot: (hx, hy),
            frame: (w as u16, h as u16),
        });
    }
    Ok(CurEntryInfo {
        width: w as u16,
        height: h as u16,
        bit_count: bpp,
        planes,
        hotspot: (hx, hy),
        offset: 0,
        byte_len: 0,
    })
}

/// Valida un `.cur` completo (ICONDIR + una o mas imagenes DIB) sin tocar el
/// disco. Devuelve los datos normalizados o un error descriptivo; nunca
/// panicea. Es la funcion que la app deberia llamar antes de instalar o
/// escribir un .cur (BE-09).
pub fn validate_cur_bytes(bytes: &[u8]) -> Result<CurInfo, CurError> {
    if bytes.starts_with(b"RIFF") {
        return Err(CurError::WrongFormat {
            expected: "cursor .cur",
            detail: "empieza con RIFF (es un .ani); use validate_ani_bytes".to_string(),
        });
    }
    let reserved = read_u16(bytes, 0, "cabecera ICONDIR")?;
    let kind = read_u16(bytes, 2, "cabecera ICONDIR")?;
    if kind != 2 {
        return Err(CurError::WrongFormat {
            expected: "cursor .cur",
            detail: format!("type = {kind} (esperaba 2)"),
        });
    }
    if reserved != 0 {
        return Err(CurError::BadHeader {
            reason: format!("campo reservado = {reserved} (esperaba 0)"),
        });
    }
    let count = read_u16(bytes, 4, "cabecera ICONDIR")? as usize;
    if count == 0 {
        return Err(CurError::NoFrames);
    }
    if count > MAX_FRAMES {
        return Err(CurError::TooManyFrames {
            count,
            max: MAX_FRAMES,
        });
    }
    let header_len = 6 + 16 * count;
    checked_slice(bytes, 0, header_len, "directorio ICONDIR")?;
    let mut entries = Vec::with_capacity(count);
    for i in 0..count {
        let o = 6 + 16 * i;
        let bw = bytes[o];
        let bh = bytes[o + 1];
        let width = if bw == 0 { 256u16 } else { bw as u16 };
        let height = if bh == 0 { 256u16 } else { bh as u16 };
        let hx = read_u16(bytes, o + 4, "entrada ICONDIR")?;
        let hy = read_u16(bytes, o + 6, "entrada ICONDIR")?;
        let entry_len = read_u32(bytes, o + 8, "entrada ICONDIR")? as usize;
        let entry_off = read_u32(bytes, o + 12, "entrada ICONDIR")? as usize;
        if entry_off < header_len {
            return Err(CurError::EntryOverlapsHeader {
                index: i,
                offset: entry_off,
                header_len,
            });
        }
        if entry_len < 40 {
            return Err(CurError::BadDib {
                index: i,
                reason: format!(
                    "la entrada mide {entry_len} bytes, menos que un BITMAPINFOHEADER (40)"
                ),
            });
        }
        let img =
            checked_slice(bytes, entry_off, entry_len, "imagen del cursor").map_err(|_| {
                CurError::EntryOutOfRange {
                    index: i,
                    offset: entry_off,
                    length: entry_len,
                    file_len: bytes.len(),
                }
            })?;
        let mut info = validate_dib(img, i, width, height, hx, hy)?;
        info.offset = entry_off;
        info.byte_len = entry_len;
        entries.push(info);
    }
    Ok(CurInfo { entries })
}

struct AnihRaw {
    frames: u32,
    steps: u32,
    width: u32,
    height: u32,
    bit_count: u32,
    planes: u32,
    disp_rate: u32,
}

fn parse_anih(body: &[u8]) -> Result<AnihRaw, CurError> {
    if body.len() < 36 {
        return Err(CurError::BadAnih {
            reason: format!("mide {} bytes, el ANIH minimo es 36", body.len()),
        });
    }
    let cb = read_u32(body, 0, "chunk anih")? as usize;
    if cb < 36 {
        return Err(CurError::BadAnih {
            reason: format!("cbSize = {cb} (minimo 36)"),
        });
    }
    if cb > body.len() {
        return Err(CurError::BadAnih {
            reason: format!("cbSize = {cb} excede el chunk ({} bytes)", body.len()),
        });
    }
    let frames = read_u32(body, 4, "chunk anih")?;
    if frames == 0 {
        return Err(CurError::NoFrames);
    }
    if frames as usize > MAX_FRAMES {
        return Err(CurError::TooManyFrames {
            count: frames as usize,
            max: MAX_FRAMES,
        });
    }
    let steps = read_u32(body, 8, "chunk anih")?;
    if steps == 0 || steps as usize > MAX_ANI_STEPS {
        return Err(CurError::BadAnih {
            reason: format!("nSteps = {steps} fuera de 1..={MAX_ANI_STEPS}"),
        });
    }
    let width = read_u32(body, 12, "chunk anih")?;
    let height = read_u32(body, 16, "chunk anih")?;
    if width > 256 || height > 256 {
        return Err(CurError::BadAnih {
            reason: format!("iWidth x iHeight = {width}x{height} (maximo 256)"),
        });
    }
    let bit_count = read_u32(body, 20, "chunk anih")?;
    if !matches!(bit_count, 0 | 1 | 4 | 8 | 24 | 32) {
        return Err(CurError::BadAnih {
            reason: format!("iBitCount = {bit_count} (esperaba 0/1/4/8/24/32)"),
        });
    }
    let planes = read_u32(body, 24, "chunk anih")?;
    if planes > 1 {
        return Err(CurError::BadAnih {
            reason: format!("nPlanes = {planes} (esperaba 0 o 1)"),
        });
    }
    let disp_rate = read_u32(body, 28, "chunk anih")?;
    if disp_rate as usize > MAX_ANI_STEPS {
        return Err(CurError::BadAnih {
            reason: format!("iDispRate = {disp_rate} fuera de rango"),
        });
    }
    Ok(AnihRaw {
        frames,
        steps,
        width,
        height,
        bit_count,
        planes,
        disp_rate,
    })
}

fn parse_rates(body: &[u8]) -> Result<Vec<u32>, CurError> {
    if body.is_empty() {
        return Err(CurError::BadRate {
            reason: "el chunk esta vacio".to_string(),
        });
    }
    if !body.len().is_multiple_of(4) {
        return Err(CurError::BadRate {
            reason: format!("el tamano {} no es multiplo de 4", body.len()),
        });
    }
    let n = body.len() / 4;
    if n > MAX_ANI_STEPS {
        return Err(CurError::BadRate {
            reason: format!("{n} valores, maximo {MAX_ANI_STEPS}"),
        });
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let r = read_u32(body, i * 4, "chunk rate")?;
        if r == 0 || r > MAX_RATE_JIFFIES {
            return Err(CurError::BadRate {
                reason: format!("rate[{i}] = {r} jiffies (rango 1..={MAX_RATE_JIFFIES})"),
            });
        }
        out.push(r);
    }
    Ok(out)
}

fn parse_seq(body: &[u8]) -> Result<Vec<u32>, CurError> {
    if body.is_empty() {
        return Err(CurError::BadSeq {
            reason: "el chunk esta vacio".to_string(),
        });
    }
    if !body.len().is_multiple_of(4) {
        return Err(CurError::BadSeq {
            reason: format!("el tamano {} no es multiplo de 4", body.len()),
        });
    }
    let n = body.len() / 4;
    if n > MAX_ANI_STEPS {
        return Err(CurError::BadSeq {
            reason: format!("{n} pasos, maximo {MAX_ANI_STEPS}"),
        });
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        out.push(read_u32(body, i * 4, "chunk seq")?);
    }
    Ok(out)
}

/// Recorre los iconos del cuerpo de un LIST `fram` (despues de "fram").
fn validate_fram_icons(body: &[u8], icons: &mut Vec<CurInfo>) -> Result<(), CurError> {
    let mut p = 4usize; // despues de "fram"
    while p < body.len() {
        if body.len() - p < 8 {
            return Err(CurError::Truncated {
                what: "chunk dentro de LIST fram",
                offset: p,
                needed: 8,
                available: body.len() - p,
            });
        }
        let id = [body[p], body[p + 1], body[p + 2], body[p + 3]];
        let size = read_u32(body, p + 4, "chunk dentro de LIST fram")? as usize;
        let start = p + 8;
        let end = start.checked_add(size).ok_or(CurError::ChunkOutOfRange {
            id,
            offset: p,
            size,
            limit: body.len(),
        })?;
        if end > body.len() {
            return Err(CurError::ChunkOutOfRange {
                id,
                offset: p,
                size,
                limit: body.len(),
            });
        }
        if &id == b"icon" {
            if icons.len() >= MAX_FRAMES {
                return Err(CurError::TooManyFrames {
                    count: icons.len() + 1,
                    max: MAX_FRAMES,
                });
            }
            let info = validate_cur_bytes(&body[start..end]).map_err(|e| CurError::BadIcon {
                index: icons.len(),
                reason: e.to_string(),
            })?;
            icons.push(info);
        }
        let mut next = end;
        if size % 2 == 1 && next < body.len() {
            next += 1;
        }
        p = next;
    }
    Ok(())
}

/// Valida un `.ani` completo (RIFF ACON: anih + LIST fram, y rate/seq si estan)
/// sin tocar el disco. Requiere `anih` y `fram` (los chunks que Windows necesita
/// para saber cuantos frames hay); `rate` y `seq ` son opcionales pero se validan
/// a fondo si aparecen. Cada icono se valida como un .cur completo. Nunca
/// panicea (BE-09).
pub fn validate_ani_bytes(bytes: &[u8]) -> Result<AniInfo, CurError> {
    if !bytes.starts_with(b"RIFF") {
        return Err(CurError::WrongFormat {
            expected: "animacion .ani",
            detail: "no empieza con RIFF (parece un .cur); use validate_cur_bytes".to_string(),
        });
    }
    let riff = checked_slice(bytes, 0, 12, "cabecera RIFF")?;
    if &riff[8..12] != b"ACON" {
        return Err(CurError::WrongFormat {
            expected: "animacion .ani",
            detail: format!(
                "RIFF de tipo '{}' (esperaba ACON)",
                String::from_utf8_lossy(&riff[8..12])
            ),
        });
    }
    let riff_size = read_u32(bytes, 4, "cabecera RIFF")? as usize;
    let riff_end = 8usize.checked_add(riff_size).ok_or(CurError::Truncated {
        what: "cabecera RIFF",
        offset: 4,
        needed: riff_size,
        available: bytes.len(),
    })?;
    if riff_end > bytes.len() {
        return Err(CurError::Truncated {
            what: "contenido RIFF",
            offset: 8,
            needed: riff_size,
            available: bytes.len().saturating_sub(8),
        });
    }
    let limit = riff_end;
    let mut anih: Option<AnihRaw> = None;
    let mut rates: Option<Vec<u32>> = None;
    let mut seq: Option<Vec<u32>> = None;
    let mut icons: Vec<CurInfo> = Vec::new();
    let mut saw_fram = false;
    let mut p = 12usize;
    while p < limit {
        if limit - p < 8 {
            return Err(CurError::Truncated {
                what: "cabecera de chunk RIFF",
                offset: p,
                needed: 8,
                available: limit - p,
            });
        }
        let id = [bytes[p], bytes[p + 1], bytes[p + 2], bytes[p + 3]];
        let size = read_u32(bytes, p + 4, "cabecera de chunk RIFF")? as usize;
        let body_start = p + 8;
        let body_end = body_start
            .checked_add(size)
            .ok_or(CurError::ChunkOutOfRange {
                id,
                offset: p,
                size,
                limit,
            })?;
        if body_end > limit {
            return Err(CurError::ChunkOutOfRange {
                id,
                offset: p,
                size,
                limit,
            });
        }
        let body = &bytes[body_start..body_end];
        match &id {
            b"anih" => {
                if anih.is_none() {
                    anih = Some(parse_anih(body)?);
                }
            }
            b"rate" => {
                if rates.is_none() {
                    rates = Some(parse_rates(body)?);
                }
            }
            b"seq " => {
                if seq.is_none() {
                    seq = Some(parse_seq(body)?);
                }
            }
            b"LIST" if body.len() >= 4 && &body[0..4] == b"fram" => {
                saw_fram = true;
                validate_fram_icons(body, &mut icons)?;
            }
            _ => {}
        }
        let mut next = body_end;
        if size % 2 == 1 && next < limit {
            next += 1;
        }
        p = next;
    }
    let anih = anih.ok_or(CurError::MissingAnih)?;
    if !saw_fram || icons.is_empty() {
        return Err(CurError::MissingFram);
    }
    if anih.frames as usize != icons.len() {
        return Err(CurError::AnihFramesMismatch {
            declared: anih.frames,
            icons: icons.len(),
        });
    }
    let rates = rates.unwrap_or_default();
    let seq = seq.unwrap_or_default();
    if !seq.is_empty() {
        if seq.len() != anih.steps as usize {
            return Err(CurError::BadSeq {
                reason: format!(
                    "'seq ' tiene {} pasos y 'anih' declara {}",
                    seq.len(),
                    anih.steps
                ),
            });
        }
        if let Some((step, &idx)) = seq
            .iter()
            .enumerate()
            .find(|(_, &i)| i as usize >= icons.len())
        {
            return Err(CurError::BadSeq {
                reason: format!(
                    "el paso {step} referencia el icono {idx} y hay {} iconos",
                    icons.len()
                ),
            });
        }
    }
    Ok(AniInfo {
        frames: icons.len(),
        declared_frames: anih.frames as usize,
        steps: anih.steps as usize,
        width: anih.width,
        height: anih.height,
        bit_count: anih.bit_count,
        planes: anih.planes,
        disp_rate: anih.disp_rate,
        rates,
        seq,
        icons,
    })
}

/// Valida un cursor generado o importado: `.cur` o `.ani` segun los magic bytes.
/// Es el atajo para el chequeo previo a escribir/instalar (BE-09).
pub fn validate_cursor_bytes(bytes: &[u8]) -> Result<(), CurError> {
    if bytes.starts_with(b"RIFF") {
        validate_ani_bytes(bytes).map(|_| ())
    } else {
        validate_cur_bytes(bytes).map(|_| ())
    }
}

/// Pasos (`nSteps` del chunk `anih`) de un `.ani`, leídos sin validar los iconos
/// ni decodificar/duplicar frames (P2-1).
///
/// Es el chequeo barato previo a `parse_cursor`: un `.ani` dentro de los límites
/// estructurales (`MAX_ANI_STEPS` = 1024) pasa `validate_ani_bytes` y aun así
/// `parse_cursor` puede clonar 1024 frames de 256x256 RGBA (~256 MiB). Con esto
/// main.rs puede rechazar `steps > MAX_IMPORT_FRAMES` antes de parsear, sin
/// decodificar nada. Devuelve `None` si el buffer no es un RIFF/ACON con un
/// `anih` válido.
pub fn ani_steps(bytes: &[u8]) -> Option<usize> {
    if !bytes.starts_with(b"RIFF") || bytes.get(8..12) != Some(&b"ACON"[..]) {
        return None;
    }
    let riff_size = read_u32(bytes, 4, "cabecera RIFF").ok()? as usize;
    let limit = 8usize.checked_add(riff_size)?;
    if limit > bytes.len() {
        return None;
    }
    let mut p = 12usize;
    while p + 8 <= limit {
        let id = &bytes[p..p + 4];
        let size = read_u32(bytes, p + 4, "cabecera de chunk RIFF").ok()? as usize;
        let body_start = p + 8;
        let body_end = body_start.checked_add(size)?;
        if body_end > limit {
            return None;
        }
        if id == b"anih" {
            return parse_anih(&bytes[body_start..body_end])
                .ok()
                .map(|a| a.steps as usize);
        }
        let mut next = body_end;
        if size % 2 == 1 && next < limit {
            next += 1;
        }
        p = next;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32, rgba: [u8; 4]) -> Frame {
        let mut px = Vec::with_capacity((w * h * 4) as usize);
        for _ in 0..w * h {
            px.extend_from_slice(&rgba);
        }
        Frame { w, h, px }
    }
    fn dot_frame() -> Frame {
        let mut f = solid(32, 32, [10, 20, 30, 255]);
        let p = ((16 * 32 + 16) * 4) as usize;
        f.px[p..p + 4].copy_from_slice(&[255, 0, 0, 255]);
        f
    }

    // --- helpers de test ---

    /// FNV-1a de 64 bits: huella estable del byte stream generado.
    fn fnv1a64(bytes: &[u8]) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        for &x in bytes {
            h ^= x as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        h
    }

    fn hex_bytes(s: &str) -> Vec<u8> {
        assert!(s.len().is_multiple_of(2));
        (0..s.len() / 2)
            .map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap())
            .collect()
    }

    /// (body_start, size) del primer chunk con ese id dentro del RIFF.
    fn chunk_body(bytes: &[u8], id: &[u8; 4]) -> (usize, usize) {
        let mut p = 12usize;
        while p + 8 <= bytes.len() {
            let size = u32::from_le_bytes([bytes[p + 4], bytes[p + 5], bytes[p + 6], bytes[p + 7]])
                as usize;
            if &bytes[p..p + 4] == id {
                return (p + 8, size);
            }
            p += 8 + size + (size % 2);
        }
        panic!("no encontre el chunk {:?}", id);
    }

    /// Cuerpos de los chunks `icon` del LIST `fram`.
    fn icon_bodies(bytes: &[u8]) -> Vec<usize> {
        let mut out = Vec::new();
        let mut p = 12usize;
        while p + 8 <= bytes.len() {
            let size = u32::from_le_bytes([bytes[p + 4], bytes[p + 5], bytes[p + 6], bytes[p + 7]])
                as usize;
            let body_start = p + 8;
            let body_end = body_start + size;
            if &bytes[p..p + 4] == b"LIST"
                && size >= 4
                && &bytes[body_start..body_start + 4] == b"fram"
            {
                let mut q = body_start + 4;
                while q + 8 <= body_end {
                    let isize = u32::from_le_bytes([
                        bytes[q + 4],
                        bytes[q + 5],
                        bytes[q + 6],
                        bytes[q + 7],
                    ]) as usize;
                    if &bytes[q..q + 4] == b"icon" {
                        out.push(q + 8);
                    }
                    q += 8 + isize + (isize % 2);
                }
            }
            p += 8 + size + (size % 2);
        }
        out
    }

    /// Copia el RIFF sin el primer chunk con ese id (recalcula el tamano).
    fn remove_chunk(bytes: &[u8], id: &[u8; 4]) -> Vec<u8> {
        let mut out = bytes[..12].to_vec();
        let mut p = 12usize;
        let mut removed = false;
        while p + 8 <= bytes.len() {
            let size = u32::from_le_bytes([bytes[p + 4], bytes[p + 5], bytes[p + 6], bytes[p + 7]])
                as usize;
            let end = (p + 8 + size + (size % 2)).min(bytes.len());
            if !removed && &bytes[p..p + 4] == id {
                removed = true;
            } else {
                out.extend_from_slice(&bytes[p..end]);
            }
            p = end;
        }
        assert!(removed, "no encontre el chunk {:?}", id);
        let riff_size = (out.len() - 8) as u32;
        out[4..8].copy_from_slice(&riff_size.to_le_bytes());
        out
    }

    fn entry_off(bytes: &[u8], i: usize) -> usize {
        get_u32(bytes, 6 + 16 * i + 12).unwrap() as usize
    }
    fn entry_len(bytes: &[u8], i: usize) -> usize {
        get_u32(bytes, 6 + 16 * i + 8).unwrap() as usize
    }
    /// Slice del DIB de una entrada, para inspeccionarlo con parse_dib.
    fn dib_slice(bytes: &[u8], i: usize) -> &[u8] {
        let o = entry_off(bytes, i);
        &bytes[o..o + entry_len(bytes, i)]
    }

    /// Copia congelada del `build_cur` anterior a BE-10. Es el oraculo de
    /// no-regresion: la rama cuadrada debe producir exactamente los mismos bytes.
    fn old_build_cur(f: &Frame, hx: u16, hy: u16) -> Vec<u8> {
        let mut sizes: Vec<u32> = Vec::new();
        if f.w == f.h && (8..=256).contains(&f.w) {
            for s in [f.w, 32, 48, 24, 16] {
                if !sizes.contains(&s) {
                    sizes.push(s);
                }
            }
        } else {
            sizes.push(f.w.max(1));
        }
        let images: Vec<Vec<u8>> = sizes
            .iter()
            .map(|&s| frame_dib(&scale_frame(f, s)))
            .collect();
        let n = sizes.len() as u16;
        let header = 6 + 16 * sizes.len();
        let mut out: Vec<u8> = Vec::new();
        put_u16(&mut out, 0);
        put_u16(&mut out, 2);
        put_u16(&mut out, n);
        let mut offset = header as u32;
        for (i, &s) in sizes.iter().enumerate() {
            let shx = scaled_hotspot(hx, f.w, s);
            let shy = scaled_hotspot(hy, f.h, s);
            out.push(if s >= 256 { 0 } else { s as u8 });
            out.push(if s >= 256 { 0 } else { s as u8 });
            out.push(0);
            out.push(0);
            put_u16(&mut out, shx);
            put_u16(&mut out, shy);
            put_u32(&mut out, images[i].len() as u32);
            put_u32(&mut out, offset);
            offset += images[i].len() as u32;
        }
        for im in &images {
            out.extend_from_slice(im);
        }
        out
    }

    // --- tests existentes ---

    #[test]
    fn cur_roundtrip_and_multisize() {
        let bytes = build_cur(&dot_frame(), 3, 5);
        assert_eq!(get_u16(&bytes, 2).unwrap(), 2);
        let count = get_u16(&bytes, 4).unwrap();
        assert!(count >= 4, "esperaba multi-tamano, count={}", count);
        let parsed = parse_cursor(&bytes).unwrap();
        assert_eq!(parsed.frames.len(), 1);
        assert_eq!(parsed.frames[0].w, 48); // la entrada mas grande
        assert_eq!(parsed.hotspot, (4, 7)); // 3*48/32=4.5->4, 5*48/32=7.5->7
        let red = parsed.frames[0].px.iter().filter(|&&v| v == 255).count();
        assert!(
            red >= 8,
            "el punto rojo deberia sobrevivir al upscale nearest"
        );
    }
    #[test]
    fn ani_roundtrip_delays() {
        let a = dot_frame();
        let b = solid(32, 32, [0, 255, 0, 255]);
        let bytes = build_ani(&[a, b], &[100, 200], 1, 1, "test");
        assert!(bytes.starts_with(b"RIFF"));
        let parsed = parse_cursor(&bytes).unwrap();
        assert_eq!(parsed.frames.len(), 2);
        // .ani guarda delays en jiffies (60fps): 100ms->6, 200ms->12; al volver puede variar +-1
        assert!(
            (parsed.delays_ms[0] as i32 - 100).abs() <= 17,
            "{:?}",
            parsed.delays_ms
        );
        assert!(
            (parsed.delays_ms[1] as i32 - 200).abs() <= 17,
            "{:?}",
            parsed.delays_ms
        );
    }
    #[test]
    fn parse_rejects_garbage() {
        assert!(parse_cursor(b"esto no es un cursor").is_err());
    }

    // --- BE-09: validacion .cur ---

    #[test]
    fn validate_cur_acepta_generado() {
        let bytes = build_cur(&dot_frame(), 3, 5);
        let info = validate_cur_bytes(&bytes).expect("el .cur generado debe validar");
        assert_eq!(info.entries.len(), 4);
        assert_eq!(info.entries[0].hotspot, (3, 5));
        for e in &info.entries {
            assert_eq!(e.width, e.height, "las entradas deben ser cuadradas");
            assert!(e.hotspot.0 < e.width, "hotspot x dentro del frame");
            assert!(e.hotspot.1 < e.height, "hotspot y dentro del frame");
            assert_eq!(e.bit_count, 32);
            assert_eq!(e.planes, 1);
            assert!(e.byte_len >= 40);
            assert!(e.offset >= 6 + 16 * info.entries.len());
        }
        assert!(validate_cursor_bytes(&bytes).is_ok());
    }

    #[test]
    fn validate_cur_rechaza_truncados_sin_panic() {
        let bytes = build_cur(&dot_frame(), 3, 5);
        for cut in 0..bytes.len() {
            assert!(
                validate_cur_bytes(&bytes[..cut]).is_err(),
                "un prefijo de {cut} bytes no puede validar"
            );
        }
        assert!(validate_cur_bytes(&bytes).is_ok());
    }

    #[test]
    fn validate_cur_rechaza_offset_fuera_de_rango() {
        let mut bytes = build_cur(&dot_frame(), 3, 5);
        // offset de la entrada 0 (campo dwImageOffset)
        bytes[18..22].copy_from_slice(&0xFFFF_FFF0u32.to_le_bytes());
        assert!(matches!(
            validate_cur_bytes(&bytes),
            Err(CurError::EntryOutOfRange { index: 0, .. })
        ));

        // offset dentro de la cabecera/directorio
        let mut bytes = build_cur(&dot_frame(), 3, 5);
        bytes[18..22].copy_from_slice(&8u32.to_le_bytes());
        assert!(matches!(
            validate_cur_bytes(&bytes),
            Err(CurError::EntryOverlapsHeader { index: 0, .. })
        ));

        // largo declarado que se sale del archivo
        let mut bytes = build_cur(&dot_frame(), 3, 5);
        bytes[14..18].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(matches!(
            validate_cur_bytes(&bytes),
            Err(CurError::EntryOutOfRange { index: 0, .. })
        ));
    }

    #[test]
    fn validate_cur_rechaza_hotspot_fuera_del_frame() {
        let mut bytes = build_cur(&dot_frame(), 3, 5);
        // hotspot x de la entrada 0: 32 == ancho, invalido
        bytes[10..12].copy_from_slice(&32u16.to_le_bytes());
        match validate_cur_bytes(&bytes) {
            Err(CurError::HotspotOutOfFrame {
                index: 0,
                hotspot,
                frame,
            }) => {
                assert_eq!(hotspot, (32, 5));
                assert_eq!(frame, (32, 32));
            }
            other => panic!("esperaba HotspotOutOfFrame, obtuve {other:?}"),
        }
    }

    #[test]
    fn validate_cur_rechaza_cero_entradas() {
        let mut bytes = build_cur(&dot_frame(), 3, 5);
        bytes[4..6].copy_from_slice(&0u16.to_le_bytes());
        assert!(matches!(
            validate_cur_bytes(&bytes),
            Err(CurError::NoFrames)
        ));
        // solo cabecera, sin directorio
        assert!(validate_cur_bytes(&[0, 0, 2, 0, 0, 0]).is_err());
        // type != 2 (.ico)
        let mut ico = build_cur(&dot_frame(), 3, 5);
        ico[2..4].copy_from_slice(&1u16.to_le_bytes());
        assert!(matches!(
            validate_cur_bytes(&ico),
            Err(CurError::WrongFormat { .. })
        ));
    }

    #[test]
    fn validate_cur_rechaza_dimensiones_y_bpp_invalidos() {
        // ancho del DIB fuera de 1..=256
        let mut bytes = build_cur(&dot_frame(), 3, 5);
        let dib = entry_off(&bytes, 0);
        bytes[dib + 4..dib + 8].copy_from_slice(&300i32.to_le_bytes());
        assert!(matches!(
            validate_cur_bytes(&bytes),
            Err(CurError::BadDimensions { index: 0, .. })
        ));

        // ICONDIR y DIB en desacuerdo
        let mut bytes = build_cur(&dot_frame(), 3, 5);
        let dib = entry_off(&bytes, 0);
        bytes[dib + 4..dib + 8].copy_from_slice(&16i32.to_le_bytes());
        assert!(matches!(
            validate_cur_bytes(&bytes),
            Err(CurError::DimensionMismatch { index: 0, .. })
        ));

        // bitcount inexistente (12 no es un bpp valido de DIB)
        let mut bytes = build_cur(&dot_frame(), 3, 5);
        let dib = entry_off(&bytes, 0);
        bytes[dib + 14..dib + 16].copy_from_slice(&12u16.to_le_bytes());
        assert!(matches!(
            validate_cur_bytes(&bytes),
            Err(CurError::BadDib { index: 0, .. })
        ));

        // pixeles truncados: la entrada dice tener 40 bytes de DIB
        let mut bytes = build_cur(&dot_frame(), 3, 5);
        bytes[14..18].copy_from_slice(&40u32.to_le_bytes());
        assert!(matches!(
            validate_cur_bytes(&bytes),
            Err(CurError::PixelDataTruncated { index: 0, .. })
        ));
    }

    #[test]
    fn validate_cur_acepta_cursor_paletizado_1bpp() {
        // .cur 16x16 de 1bpp (formato valido de Windows, aunque el importador de
        // la app solo decodifique 24/32): header + paleta de 2 colores + XOR.
        let (w, h) = (16u16, 16u16);
        let xor_row = (w as usize).div_ceil(32) * 4;
        let dib_len = 40 + 8 + xor_row * h as usize;
        let mut cur: Vec<u8> = Vec::new();
        put_u16(&mut cur, 0);
        put_u16(&mut cur, 2);
        put_u16(&mut cur, 1);
        cur.push(w as u8);
        cur.push(h as u8);
        cur.push(0);
        cur.push(0);
        put_u16(&mut cur, 1); // hotspot x
        put_u16(&mut cur, 2); // hotspot y
        put_u32(&mut cur, dib_len as u32);
        put_u32(&mut cur, 22);
        // BITMAPINFOHEADER
        put_u32(&mut cur, 40);
        put_u32(&mut cur, w as u32);
        put_u32(&mut cur, (h as u32) * 2);
        put_u16(&mut cur, 1);
        put_u16(&mut cur, 1);
        put_u32(&mut cur, 0); // BI_RGB
        put_u32(&mut cur, 0);
        put_u32(&mut cur, 0);
        put_u32(&mut cur, 0);
        put_u32(&mut cur, 0);
        put_u32(&mut cur, 0);
        // paleta (biClrUsed = 0 => 2 colores para 1bpp)
        cur.extend_from_slice(&[0, 0, 0, 0, 255, 255, 255, 0]);
        cur.extend_from_slice(&vec![0u8; xor_row * h as usize]);
        assert_eq!(cur.len(), 22 + dib_len);
        let info = validate_cur_bytes(&cur).expect("un cursor 1bpp valido debe validar");
        assert_eq!(info.entries[0].bit_count, 1);
        assert_eq!((info.entries[0].width, info.entries[0].height), (16, 16));
        // si el archivo se corta, la entrada queda fuera de rango
        let mut corto = cur.clone();
        corto.pop();
        assert!(matches!(
            validate_cur_bytes(&corto),
            Err(CurError::EntryOutOfRange { index: 0, .. })
        ));
        // si la entrada declara menos bytes que header+paleta+XOR, se detecta
        let mut roto = cur.clone();
        roto[14..18].copy_from_slice(&111u32.to_le_bytes());
        assert!(matches!(
            validate_cur_bytes(&roto),
            Err(CurError::PixelDataTruncated { index: 0, .. })
        ));
    }

    // --- BE-09: validacion .ani ---

    #[test]
    fn validate_ani_acepta_generado() {
        let a = dot_frame();
        let b = solid(32, 32, [0, 255, 0, 255]);
        let bytes = build_ani(&[a, b], &[100, 200], 1, 1, "test");
        let info = validate_ani_bytes(&bytes).expect("el .ani generado debe validar");
        assert_eq!(info.frames, 2);
        assert_eq!(info.declared_frames, 2);
        assert_eq!(info.steps, 2);
        assert_eq!(info.rates.len(), 2);
        assert_eq!(info.seq, vec![0, 1]);
        assert_eq!((info.width, info.height), (32, 32));
        assert_eq!(info.icons.len(), 2);
        assert_eq!(info.icons[0].entries.len(), 4);
        assert!(validate_cursor_bytes(&bytes).is_ok());
    }

    #[test]
    fn validate_ani_rechaza_sin_anih() {
        let bytes = build_ani(&[dot_frame()], &[100], 0, 0, "test");
        let roto = remove_chunk(&bytes, b"anih");
        assert!(matches!(
            validate_ani_bytes(&roto),
            Err(CurError::MissingAnih)
        ));
    }

    #[test]
    fn validate_ani_rechaza_icono_inexistente() {
        let mut bytes = build_ani(
            &[dot_frame(), solid(32, 32, [0, 255, 0, 255])],
            &[100, 200],
            1,
            1,
            "test",
        );
        let (body, _) = chunk_body(&bytes, b"seq ");
        // el paso 0 apunta a un icono que no existe
        bytes[body..body + 4].copy_from_slice(&9u32.to_le_bytes());
        assert!(matches!(
            validate_ani_bytes(&bytes),
            Err(CurError::BadSeq { .. })
        ));
    }

    #[test]
    fn validate_ani_rechaza_icono_no_cur() {
        let mut bytes = build_ani(&[dot_frame()], &[100], 0, 0, "test");
        let icon = icon_bodies(&bytes)[0];
        // type del ICONDIR del icono a 7 (no es un .cur)
        bytes[icon + 2..icon + 4].copy_from_slice(&7u16.to_le_bytes());
        assert!(matches!(
            validate_ani_bytes(&bytes),
            Err(CurError::BadIcon { index: 0, .. })
        ));
    }

    #[test]
    fn validate_ani_rechaza_truncados_sin_panic() {
        let bytes = build_ani(&[dot_frame()], &[100], 0, 0, "test");
        for cut in 0..bytes.len() {
            assert!(
                validate_ani_bytes(&bytes[..cut]).is_err(),
                "un prefijo de {cut} bytes no puede validar"
            );
        }
        assert!(validate_ani_bytes(&bytes).is_ok());
    }

    #[test]
    fn validate_rechaza_el_formato_cruzado() {
        let cur = build_cur(&dot_frame(), 3, 5);
        let ani = build_ani(&[dot_frame()], &[100], 0, 0, "test");
        assert!(matches!(
            validate_cur_bytes(&ani),
            Err(CurError::WrongFormat { .. })
        ));
        assert!(matches!(
            validate_ani_bytes(&cur),
            Err(CurError::WrongFormat { .. })
        ));
        // basura: nunca panic
        assert!(validate_cur_bytes(b"").is_err());
        assert!(validate_cur_bytes(b"RIFF").is_err());
        assert!(validate_ani_bytes(b"RIFF").is_err());
        assert!(validate_ani_bytes(b"RIFFxxxxACON").is_err());
    }

    // --- BE-10: letterbox de frames no cuadrados ---

    #[test]
    fn letterbox_centra_y_conserva_aspecto() {
        // 8x4: el lienzo cuadrado mide 8 y el contenido queda 8x4 centrado (2 filas).
        let mut f = solid(8, 4, [0, 0, 255, 255]);
        f.px[0..4].copy_from_slice(&[0, 255, 0, 255]); // pixel (0,0) verde
        let bytes = build_cur(&f, 1, 1);
        let info = validate_cur_bytes(&bytes).unwrap();
        assert_eq!(info.entries.len(), 5); // 8,32,48,24,16
        let first = &info.entries[0];
        assert_eq!((first.width, first.height), (8, 8));
        assert_eq!(first.hotspot, (1, 3)); // y original 1 + offset vertical 2
        let decoded = parse_dib(dib_slice(&bytes, 0)).unwrap();
        assert_eq!((decoded.w, decoded.h), (8, 8));
        let px = |x: usize, y: usize| {
            let p = (y * 8 + x) * 4;
            [
                decoded.px[p],
                decoded.px[p + 1],
                decoded.px[p + 2],
                decoded.px[p + 3],
            ]
        };
        assert_eq!(px(0, 0), [0, 0, 0, 0], "fila de arriba transparente");
        assert_eq!(px(7, 1), [0, 0, 0, 0], "fila de arriba transparente");
        assert_eq!(px(0, 2), [0, 255, 0, 255], "contenido 1:1, sin escalar");
        assert_eq!(px(7, 5), [0, 0, 255, 255]);
        assert_eq!(px(0, 6), [0, 0, 0, 0], "fila de abajo transparente");
        assert_eq!(px(7, 7), [0, 0, 0, 0], "fila de abajo transparente");
        for e in &info.entries {
            assert_eq!(e.width, e.height);
            assert!(e.width <= 256);
        }
    }

    #[test]
    fn letterbox_32x24_hotspot_escalado() {
        let bytes = build_cur(&solid(32, 24, [50, 60, 70, 255]), 3, 5);
        let info = validate_cur_bytes(&bytes).unwrap();
        // la entrada original (32x32) tiene el contenido 24 de alto centrado: 4 filas
        let first = &info.entries[0];
        assert_eq!((first.width, first.height), (32, 32));
        assert_eq!(first.hotspot, (3, 9)); // 5 + offset vertical 4
        let decoded = parse_dib(dib_slice(&bytes, 0)).unwrap();
        assert_eq!((decoded.w, decoded.h), (32, 32));
        assert_eq!(decoded.px[3], 0, "fila 0 transparente");
        assert_eq!(decoded.px[(3 * 32) * 4 + 3], 0, "fila 3 transparente");
        assert_eq!(decoded.px[(4 * 32) * 4 + 3], 255, "fila 4 con contenido");
        assert_eq!(decoded.px[(27 * 32) * 4 + 3], 255, "fila 27 con contenido");
        assert_eq!(
            decoded.px[(28 * 32) * 4 + 3],
            0,
            "fila 28 transparente (24 + 4 de offset)"
        );
        // el .cur parseado por el import debe ser cuadrado y con el hotspot reescalado
        let parsed = parse_cursor(&bytes).unwrap();
        assert_eq!((parsed.frames[0].w, parsed.frames[0].h), (48, 48));
        assert_eq!(parsed.hotspot, (4, 13)); // 3*48/32=4, 9*48/32=13.5->13
    }

    #[test]
    fn no_cuadrado_ya_no_se_deforma() {
        let f = solid(32, 24, [50, 60, 70, 255]);
        let old = old_build_cur(&f, 3, 5);
        let new = build_cur(&f, 3, 5);
        assert_ne!(new, old, "BE-10: el frame no cuadrado ya no se estira");
        // el viejo output deformaba; el nuevo solo tiene frames cuadrados validos
        let info = validate_cur_bytes(&new).unwrap();
        assert!(info.entries.iter().all(|e| e.width == e.height));
    }

    #[test]
    fn cur_32x32_byte_identico_al_writer_anterior() {
        // Golden capturado del build_cur previo a BE-10. Si cambia la rama
        // cuadrada, esto falla: es la garantia de no-regresion.
        let cases: [(Frame, u16, u16, usize, u64); 5] = [
            (dot_frame(), 3, 5, 17542, 0xb471c055edde30ed),
            (
                solid(48, 48, [1, 2, 3, 255]),
                7,
                9,
                17542,
                0x36f8bff981db5634,
            ),
            (
                solid(16, 16, [9, 8, 7, 200]),
                2,
                2,
                17542,
                0xe9218528b6d525ee,
            ),
            (
                solid(64, 64, [4, 4, 4, 255]),
                63,
                63,
                34494,
                0x79d2e7cd5169c54a,
            ),
            (
                solid(256, 256, [5, 6, 7, 255]),
                100,
                200,
                287934,
                0xfca40f2cb2056c82,
            ),
        ];
        for (f, hx, hy, len, fnv) in cases {
            let bytes = build_cur(&f, hx, hy);
            assert_eq!(bytes.len(), len, "largo del .cur de {}x{}", f.w, f.h);
            assert_eq!(
                fnv1a64(&bytes),
                fnv,
                "bytes distintos al writer previo para {}x{}",
                f.w,
                f.h
            );
            assert_eq!(
                bytes,
                old_build_cur(&f, hx, hy),
                "referencia directa para {}x{}",
                f.w,
                f.h
            );
        }
        // Cabecera literal esperada para el frame de prueba 32x32 con hotspot (3,5).
        let bytes = build_cur(&dot_frame(), 3, 5);
        let expected = hex_bytes(
            "0000020004002020000003000500a8100000460000003030000004000700a8250000ee100000",
        );
        assert_eq!(&bytes[..expected.len()], expected.as_slice());
    }

    #[test]
    fn ani_steps_lee_los_pasos_sin_decodificar_frames() {
        let bytes = build_ani(
            &[dot_frame(), solid(32, 32, [0, 255, 0, 255])],
            &[100, 200],
            0,
            0,
            "test",
        );
        assert_eq!(ani_steps(&bytes), Some(2), "pasos del .ani generado");

        // Un .cur no tiene anih: no hay pasos que leer.
        assert_eq!(ani_steps(&build_cur(&dot_frame(), 0, 0)), None);
        // Buffers que no son un RIFF/ACON completo.
        assert_eq!(ani_steps(b""), None);
        assert_eq!(ani_steps(b"RIFF"), None);
        let mut truncado = bytes.clone();
        truncado.truncate(truncado.len() - 8);
        assert_eq!(ani_steps(&truncado), None, "RIFF truncado");

        // anih con mas pasos que MAX_ANI_STEPS: el probe lo rechaza igual que el
        // validador, sin decodificar ningun icono.
        let mut roto = bytes.clone();
        let (body, _) = chunk_body(&roto, b"anih");
        roto[body + 8..body + 12].copy_from_slice(&5000u32.to_le_bytes());
        assert_eq!(ani_steps(&roto), None);

        // Sin anih no se pueden saber los pasos.
        let sin_anih = remove_chunk(&bytes, b"anih");
        assert_eq!(ani_steps(&sin_anih), None);
    }
}
