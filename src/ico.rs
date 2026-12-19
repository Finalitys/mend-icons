//! 把任意图片（PNG / JPG / WebP / BMP / ICO）变成 Windows 图标文件（.ico）。
//!
//! 一个 .ico 文件里其实装着好几张不同大小的图：桌面上用大的，
//! 任务栏、文件列表里用小的。我们一次生成 7 种尺寸，Windows 自己挑最合适的。

use image::imageops::{self, FilterType};
use image::{ImageEncoder, RgbaImage};

use crate::i18n::tr;

/// .ico 里放哪些尺寸（从大到小）
pub const SIZES: [u32; 7] = [256, 128, 64, 48, 32, 24, 16];

/// 图片不是正方形时怎么处理
#[derive(Clone, Copy, PartialEq)]
pub enum Fit {
    /// 完整显示，四周留透明
    Contain,
    /// 从中间裁成正方形，填满
    Cover,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Style {
    pub fit: Fit,
    /// 切成圆角方块（像手机 App 图标那样）
    pub rounded: bool,
    /// 底色：None 表示保持透明。透明图片加个底色，看起来更像正规软件的图标
    pub background: Option<[u8; 3]>,
    /// 四周留白，占边长的比例（0 ~ 0.25）
    pub padding: f32,
    /// 给图片加一点柔和的投影，显得更立体
    pub shadow: bool,
}

impl Default for Style {
    fn default() -> Self {
        Style { fit: Fit::Contain, rounded: false, background: None, padding: 0.0, shadow: false }
    }
}

/// 打开一张图片。失败时返回给用户看的原因（已翻译成当前语言）。
pub fn load(path: &std::path::Path) -> Result<RgbaImage, String> {
    let img = image::open(path).map_err(|e| match e {
        image::ImageError::Unsupported(_) => tr("不支持这种图片格式（可以用 PNG、JPG、WebP、BMP、ICO）").to_string(),
        image::ImageError::IoError(_) => tr("读不到这个文件").to_string(),
        _ => tr("这张图片好像损坏了，打不开").to_string(),
    })?;
    Ok(img.to_rgba8())
}

/// 第一步：把原图变成 256×256 的正方形"母版"，后面所有尺寸都从它缩小。
///
/// 一层一层叠起来：底色 → 投影 → 图片 → 最后整体切圆角。
pub fn master(src: &RgbaImage, style: Style) -> RgbaImage {
    const N: u32 = 256;
    // 图片能占的区域（去掉四周留白）
    let inner = ((N as f32 * (1.0 - 2.0 * style.padding.clamp(0.0, 0.25))).round() as u32).clamp(16, N);
    let content = fit_into(src, style.fit, inner);
    let (cw, ch) = content.dimensions();
    let (x, y) = (((N - cw) / 2) as i64, ((N - ch) / 2) as i64);

    let mut out = match style.background {
        Some([r, g, b]) => RgbaImage::from_pixel(N, N, image::Rgba([r, g, b, 255])),
        None => RgbaImage::new(N, N), // 全透明
    };
    if style.shadow {
        // 投影：图片的轮廓涂黑、往下挪一点、再模糊
        let mut sh = RgbaImage::new(N, N);
        for (px, py, p) in content.enumerate_pixels() {
            let (tx, ty) = (x + px as i64, y + py as i64 + (N as f32 * 0.025) as i64);
            if (0..N as i64).contains(&tx) && (0..N as i64).contains(&ty) {
                sh.put_pixel(tx as u32, ty as u32, image::Rgba([0, 0, 0, (p[3] as f32 * 0.5) as u8]));
            }
        }
        let sh = imageops::blur(&sh, N as f32 * 0.03);
        over(&mut out, &sh, 0, 0);
    }
    over(&mut out, &content, x, y);
    if style.rounded {
        round_corners(&mut out, N as f32 * 0.225);
    }
    out
}

/// 把原图缩放到 side×side 的框里：完整显示（可能不是正方形）或裁剪填满（正方形）
fn fit_into(src: &RgbaImage, fit: Fit, side: u32) -> RgbaImage {
    let (w, h) = src.dimensions();
    let mut src = src.clone();
    premultiply(&mut src);
    let mut out = match fit {
        Fit::Cover => {
            let s = w.min(h);
            let square = imageops::crop_imm(&src, (w - s) / 2, (h - s) / 2, s, s).to_image();
            imageops::resize(&square, side, side, FilterType::Lanczos3)
        }
        Fit::Contain => {
            let scale = side as f32 / w.max(h) as f32;
            let nw = ((w as f32 * scale).round() as u32).clamp(1, side);
            let nh = ((h as f32 * scale).round() as u32).clamp(1, side);
            imageops::resize(&src, nw, nh, FilterType::Lanczos3)
        }
    };
    unpremultiply(&mut out);
    out
}

/// 把 top 叠到 dst 上（标准的透明度混合）
fn over(dst: &mut RgbaImage, top: &RgbaImage, x: i64, y: i64) {
    for (px, py, t) in top.enumerate_pixels() {
        let (dx, dy) = (x + px as i64, y + py as i64);
        if dx < 0 || dy < 0 || dx >= dst.width() as i64 || dy >= dst.height() as i64 || t[3] == 0 {
            continue;
        }
        let d = dst.get_pixel_mut(dx as u32, dy as u32);
        let ta = t[3] as f32 / 255.0;
        let da = d[3] as f32 / 255.0;
        let oa = ta + da * (1.0 - ta);
        for c in 0..3 {
            let v = (t[c] as f32 * ta + d[c] as f32 * da * (1.0 - ta)) / oa;
            d[c] = v.round().clamp(0.0, 255.0) as u8;
        }
        d[3] = (oa * 255.0).round() as u8;
    }
}

/// 从母版缩出某个尺寸
pub fn scaled(master: &RgbaImage, size: u32) -> RgbaImage {
    if size == master.width() {
        return master.clone();
    }
    let mut m = master.clone();
    premultiply(&mut m);
    let mut out = imageops::resize(&m, size, size, FilterType::Lanczos3);
    unpremultiply(&mut out);
    out
}

/// 第二步：把所有尺寸打包成 .ico 文件的内容。
///
/// .ico 的结构很简单：
/// 6 字节文件头 → 每张图 16 字节的目录 → 每张图的数据（这里每张都存成 PNG）
pub fn encode(master: &RgbaImage) -> Vec<u8> {
    let pngs: Vec<(u32, Vec<u8>)> = SIZES
        .iter()
        .map(|&s| {
            let img = scaled(master, s);
            let mut buf = Vec::new();
            image::codecs::png::PngEncoder::new(&mut buf)
                .write_image(img.as_raw(), s, s, image::ExtendedColorType::Rgba8)
                .expect("写入内存不会失败");
            (s, buf)
        })
        .collect();

    let mut out = Vec::new();
    // 文件头：保留位 0、类型 1（图标）、图片数量
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&(pngs.len() as u16).to_le_bytes());

    // 目录：每张图记下大小和数据在文件里的位置
    let mut offset = 6 + 16 * pngs.len() as u32;
    for (size, data) in &pngs {
        let byte = if *size >= 256 { 0 } else { *size as u8 }; // 256 要写成 0
        out.extend_from_slice(&[byte, byte, 0, 0]); // 宽、高、调色板颜色数、保留
        out.extend_from_slice(&1u16.to_le_bytes()); // 色彩平面
        out.extend_from_slice(&32u16.to_le_bytes()); // 每像素 32 位
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for (_, data) in &pngs {
        out.extend_from_slice(data);
    }
    out
}

/// 圆角：四个角外面的像素变透明，边缘做抗锯齿，看起来不毛糙
fn round_corners(img: &mut RgbaImage, r: f32) {
    let (w, h) = (img.width() as f32, img.height() as f32);
    for (x, y, px) in img.enumerate_pixels_mut() {
        let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
        // 离最近的圆角圆心的距离（不在角上时不用处理）
        let dx = if cx < r { r - cx } else if cx > w - r { cx - (w - r) } else { 0.0 };
        let dy = if cy < r { r - cy } else if cy > h - r { cy - (h - r) } else { 0.0 };
        if dx > 0.0 && dy > 0.0 {
            let d = (dx * dx + dy * dy).sqrt();
            let keep = (r - d + 0.5).clamp(0.0, 1.0);
            px[3] = (px[3] as f32 * keep).round() as u8;
        }
    }
}

// 缩放透明图片前先"预乘透明度"，缩完再还原。
// 不这样做的话，透明区域里看不见的颜色会被混进边缘，出现一圈黑边或白边。
fn premultiply(img: &mut RgbaImage) {
    for px in img.pixels_mut() {
        let a = px[3] as u32;
        for c in 0..3 {
            px[c] = ((px[c] as u32 * a + 127) / 255) as u8;
        }
    }
}

fn unpremultiply(img: &mut RgbaImage) {
    for px in img.pixels_mut() {
        let a = px[3] as u32;
        if a == 0 {
            px.0 = [0, 0, 0, 0];
        } else if a < 255 {
            for c in 0..3 {
                px[c] = ((px[c] as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ico_header_and_sizes() {
        // 一张 300×100 的红色长条
        let src = RgbaImage::from_pixel(300, 100, image::Rgba([255, 0, 0, 255]));
        let m = master(&src, Style::default());
        assert_eq!(m.dimensions(), (256, 256));
        // 完整显示：上下留透明，中间是红色
        assert_eq!(m.get_pixel(128, 2)[3], 0);
        assert_eq!(m.get_pixel(128, 128).0, [255, 0, 0, 255]);

        let ico = encode(&m);
        assert_eq!(&ico[0..6], &[0, 0, 1, 0, 7, 0]);
        // 用 image 库把我们生成的 .ico 再读回来，确认格式正确
        let back = image::load_from_memory_with_format(&ico, image::ImageFormat::Ico).unwrap();
        assert_eq!(back.width(), 256);
    }

    #[test]
    fn cover_and_rounded() {
        let src = RgbaImage::from_pixel(100, 300, image::Rgba([0, 0, 255, 255]));
        let m = master(&src, Style { fit: Fit::Cover, rounded: true, ..Style::default() });
        assert_eq!(m.get_pixel(128, 2)[3], 255); // 裁剪填满：顶部也有颜色
        assert_eq!(m.get_pixel(0, 0)[3], 0); // 圆角：左上角透明
    }

    #[test]
    fn background_padding_shadow() {
        // 一个透明背景上的白色小方块
        let mut src = RgbaImage::new(100, 100);
        for y in 30..70 {
            for x in 30..70 {
                src.put_pixel(x, y, image::Rgba([255, 255, 255, 255]));
            }
        }
        let style = Style { background: Some([10, 20, 30]), padding: 0.2, shadow: true, ..Style::default() };
        let m = master(&src, style);
        // 角落是底色，而且不透明
        assert_eq!(m.get_pixel(2, 2).0, [10, 20, 30, 255]);
        // 中间是白色图片
        assert_eq!(m.get_pixel(128, 128).0, [255, 255, 255, 255]);
        // 白块正下方有投影：比底色更暗
        let below = m.get_pixel(128, 128 + 46);
        assert!(below[0] < 10 || below[2] < 30, "应该有投影：{below:?}");
        // 留白：图片被缩小了，原来贴边的位置现在是底色
        let edge = master(&src, Style { padding: 0.25, background: Some([0, 0, 0]), ..Style::default() });
        assert_eq!(edge.get_pixel(40, 128).0, [0, 0, 0, 255]);
    }
}
