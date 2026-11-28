//! Escritor de cursores .cur (RIFF-less, ICONDIR) y .ani (RIFF ACON).
//! Puerto directo de tools/curlib.py: mismos bytes, mismos hotspots.

use crate::model::Frame;

fn put_u16(v: &mut Vec<u8>, x: u16) { v.extend_from_slice(&x.to_le_bytes()); }
fn put_u32(v: &mut Vec<u8>, x: u32) { v.extend_from_slice(&x.to_le_bytes()); }

/// Un .cur de 1 frame, 32bpp, con hotspot.
pub fn build_cur(f: &Frame, hx: u16, hy: u16) -> Vec<u8> {
    let w = f.w as u16;
    let h = f.h as u16;

    let mut img: Vec<u8> = Vec::new();
    // BITMAPINFOHEADER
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

    // XOR: BGRA, bottom-up
    let row = (f.w * 4) as usize;
    for y in (0..f.h as usize).rev() {
        let start = y * row;
        for x in 0..f.w as usize {
            let p = start + x * 4;
            img.extend_from_slice(&[f.px[p + 2], f.px[p + 1], f.px[p], f.px[p + 3]]);
        }
    }

    // AND mask 1bpp, bottom-up, filas alineadas a 4 bytes
    let stride = ((f.w as usize + 31) / 32) * 4;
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

    let mut out: Vec<u8> = Vec::with_capacity(22 + img.len());
    // ICONDIR
    put_u16(&mut out, 0);
    put_u16(&mut out, 2);
    put_u16(&mut out, 1);
    // ICONDIRENTRY
    out.push(if w >= 256 { 0 } else { w as u8 });
    out.push(if h >= 256 { 0 } else { h as u8 });
    out.push(0);
    out.push(0);
    put_u16(&mut out, hx);
    put_u16(&mut out, hy);
    put_u32(&mut out, img.len() as u32);
    put_u32(&mut out, 22);
    out.extend_from_slice(&img);
    out
}

fn chunk(name: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(8 + body.len() + 1);
    v.extend_from_slice(name);
    put_u32(&mut v, body.len() as u32);
    v.extend_from_slice(body);
    if body.len() % 2 == 1 { v.push(0); }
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

    // LIST INFO -> INAM
    let mut inam: Vec<u8> = name.as_bytes().to_vec();
    inam.push(0);
    let info = list(b"INFO", &chunk(b"INAM", &inam));

    // anih (36 bytes)
    let mut anih: Vec<u8> = Vec::new();
    let avg = if delays.is_empty() { 6.0f32 } else {
        (delays.iter().sum::<u32>() as f32 / n as f32) * 60.0 / 1000.0
    };
    put_u32(&mut anih, 36);
    put_u32(&mut anih, n as u32);      // cFrames
    put_u32(&mut anih, n as u32);      // cSteps
    put_u32(&mut anih, frames[0].w);   // cx
    put_u32(&mut anih, frames[0].h);   // cy
    put_u32(&mut anih, 32);            // cBitCount
    put_u32(&mut anih, 1);             // cPlanes
    put_u32(&mut anih, avg.max(1.0) as u32);
    put_u32(&mut anih, 1);             // flags: ICON
    let anih = chunk(b"anih", &anih);

    let mut rate: Vec<u8> = Vec::new();
    for i in 0..n {
        put_u32(&mut rate, if delays.is_empty() { 100 } else { delays[i.min(delays.len() - 1)] });
    }
    let rate = chunk(b"rate", &rate);

    let mut seq: Vec<u8> = Vec::new();
    for i in 0..n { put_u32(&mut seq, i as u32); }
    let seq = chunk(b"seq ", &seq);

    let mut fram_body: Vec<u8> = Vec::new();
    for ib in &icon_bytes { fram_body.extend_from_slice(&chunk(b"icon", ib)); }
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
