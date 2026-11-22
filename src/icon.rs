//! Значок приложения, рисуется кодом: тёмный скруглённый квадрат с бирюзовым индикатором.

pub fn rgba(n: u32) -> Vec<u8> {
    let nf = n as f32;
    let c = (nf - 1.0) / 2.0;
    let r = nf * 0.22;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (xf, yf) = (x as f32, y as f32);
            let dx = ((xf - c).abs() - (nf / 2.0 - r)).max(0.0);
            let dy = ((yf - c).abs() - (nf / 2.0 - r)).max(0.0);
            let inside = (dx * dx + dy * dy).sqrt() <= r;
            let d = ((xf - c).powi(2) + (yf - c).powi(2)).sqrt();
            let px: [u8; 4] = if !inside {
                [0, 0, 0, 0]
            } else if d < nf * 0.17 || (d > nf * 0.26 && d < nf * 0.31) {
                [0x4f, 0xc3, 0xb5, 255]
            } else {
                [0x11, 0x14, 0x1c, 255]
            };
            out.extend_from_slice(&px);
        }
    }
    out
}
