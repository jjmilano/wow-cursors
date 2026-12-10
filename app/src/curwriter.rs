//! Escritor de cursores .cur (ICONDIR) y .ani (RIFF ACON), y parser de .cur/.ani
//! importados por el usuario. Puerto directo de tools/curlib.py: mismos bytes,
//! mismos hotspots. El .cur lleva entradas de varios tamanos (16/24/32/48) para
//! que Windows elija segun CursorBaseSize en vez de escalar el de 32.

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

/// Un .cur con entradas multi-tamano. La primera entrada es el tamano original
/// (es la que usan lectores simples); el resto 32/48/24/16 si difieren.
pub fn build_cur(f: &Frame, hx: u16, hy: u16) -> Vec<u8> {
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
        .map(|&s| {
            let scaled = scale_frame(f, s);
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
    put_u32(&mut anih, 36);
    put_u32(&mut anih, n as u32);
    put_u32(&mut anih, n as u32);
    put_u32(&mut anih, frames[0].w);
    put_u32(&mut anih, frames[0].h);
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
}
