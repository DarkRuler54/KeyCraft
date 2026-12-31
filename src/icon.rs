// Shared by the program and build.rs (which turns it into the .exe icon).
/// The app icon as RGBA pixels: a blue rounded square with a white "K".
pub fn icon_rgba(size: u32) -> Vec<u8> {
    let mut px = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;
    let seg = |px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32| -> f32 {
        let (dx, dy) = (bx - ax, by - ay);
        let t = (((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        let (cx, cy) = (ax + t * dx, ay + t * dy);
        ((px - cx).powi(2) + (py - cy).powi(2)).sqrt()
    };
    for y in 0..size {
        for x in 0..size {
            let fx = (x as f32 + 0.5) / s;
            let fy = (y as f32 + 0.5) / s;
            // rounded square
            let r = 0.2;
            let qx = (fx - 0.5).abs() - (0.5 - r);
            let qy = (fy - 0.5).abs() - (0.5 - r);
            let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r;
            let alpha = ((-d) * s + 0.5).clamp(0.0, 1.0);
            if alpha <= 0.0 {
                continue;
            }
            let t = fy;
            let mut c = [
                (0x3A as f32 * (1.0 - t) + 0x1B as f32 * t) as u8,
                (0x7B as f32 * (1.0 - t) + 0x4A as f32 * t) as u8,
                (0xF0 as f32 * (1.0 - t) + 0xB8 as f32 * t) as u8,
            ];
            let w = 0.075;
            let k = ((0.27..=0.40).contains(&fx) && (0.22..=0.78).contains(&fy))
                || seg(fx, fy, 0.40, 0.53, 0.72, 0.24) < w
                || seg(fx, fy, 0.47, 0.47, 0.74, 0.77) < w;
            if k {
                c = [255, 255, 255];
            }
            let i = ((y * size + x) * 4) as usize;
            px[i] = c[0];
            px[i + 1] = c[1];
            px[i + 2] = c[2];
            px[i + 3] = (alpha * 255.0) as u8;
        }
    }
    px
}
