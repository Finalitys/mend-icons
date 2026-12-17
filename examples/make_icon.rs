//! 生成本软件自己的图标：`cargo run --release --example make_icon`
//! 输出 assets/icon.ico（嵌进 exe）和 assets/icon_64.rgba（窗口左上角用）。

#![allow(dead_code)]

#[allow(dead_code)]
#[path = "../src/i18n.rs"]
mod i18n;
#[path = "../src/ico.rs"]
mod ico;

use image::{Rgba, RgbaImage};

fn rounded_rect_inside(x: f32, y: f32, l: f32, t: f32, r: f32, b: f32, rad: f32) -> bool {
    if x < l || x > r || y < t || y > b {
        return false;
    }
    let cx = x.clamp(l + rad, r - rad);
    let cy = y.clamp(t + rad, b - rad);
    (x - cx).powi(2) + (y - cy).powi(2) <= rad * rad
}

fn in_polygon(x: f32, y: f32, pts: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let (xi, yi) = pts[i];
        let (xj, yj) = pts[j];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn main() {
    const N: u32 = 1024; // 先画 4 倍大，再缩小，边缘就是平滑的
    let top = [0xE0, 0x86, 0x66];
    let bottom = [0xB8, 0x55, 0x36];
    let mut img = RgbaImage::new(N, N);
    let mountains = [(0.25, 0.70), (0.42, 0.48), (0.53, 0.60), (0.61, 0.53), (0.75, 0.70)];
    for (px, py, p) in img.enumerate_pixels_mut() {
        let (x, y) = ((px as f32 + 0.5) / N as f32, (py as f32 + 0.5) / N as f32);
        if !rounded_rect_inside(x, y, 0.04, 0.04, 0.96, 0.96, 0.21) {
            continue;
        }
        let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * y) as u8;
        let mut c = Rgba([mix(top[0], bottom[0]), mix(top[1], bottom[1]), mix(top[2], bottom[2]), 255]);
        let white = Rgba([255, 250, 244, 255]);
        let outer = rounded_rect_inside(x, y, 0.20, 0.25, 0.80, 0.75, 0.08);
        let inner = rounded_rect_inside(x, y, 0.245, 0.295, 0.755, 0.705, 0.04);
        if outer && !inner {
            c = white; // 相框
        }
        if inner && in_polygon(x, y, &mountains) {
            c = white; // 山
        }
        if (x - 0.635).powi(2) + (y - 0.40).powi(2) <= 0.055f32.powi(2) {
            c = white; // 太阳
        }
        *p = c;
    }
    let master = image::imageops::resize(&img, 256, 256, image::imageops::FilterType::Lanczos3);
    std::fs::write("assets/icon.ico", ico::encode(&master)).unwrap();
    std::fs::write("assets/icon_64.rgba", ico::scaled(&master, 64).as_raw()).unwrap();
    master.save("assets/icon_preview.png").unwrap();
    println!("图标已生成");
}
