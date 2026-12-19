//! 配色、字体、通用的小部件和线条图标。

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Pos2,
    Rect, Shadow, Stroke, pos2, vec2,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

// ---------- 配色 ----------
// 暖色调：深色是炭灰底 + 米白字，浅色是米白纸底 + 炭灰字，强调色都是陶土橙，不用偏蓝的冷灰。
// 两套配色放在下面，切换主题时只改一个开关，所有颜色函数自动跟着变。

#[derive(Clone, Copy)]
pub struct Palette {
    chrome: Color32,
    bg: Color32,
    card: Color32,
    card_hi: Color32,
    /// 按钮鼠标悬停 / 按下时的底色
    hover: Color32,
    press: Color32,
    border: Color32,
    text: Color32,
    text_dim: Color32,
    text_faint: Color32,
    accent: Color32,
    danger: Color32,
    clay: Color32,
    chip_on: Color32,
    chip_on_border: Color32,
    ok: Color32,
    warn: Color32,
    /// 开关关着时的底色
    toggle_off: Color32,
    /// 棋盘格的两种格子
    checker: (Color32, Color32),
    /// "压暗"的强度：浅色模式下黑色蒙层要淡很多，否则脏
    shade: f32,
    /// 鼠标悬停时叠加的一层：深色模式下提亮，浅色模式下压暗
    tint: Color32,
}

const DARK: Palette = Palette {
    chrome: Color32::from_rgb(0x1F, 0x1E, 0x1D),
    bg: Color32::from_rgb(0x26, 0x26, 0x24),
    card: Color32::from_rgb(0x30, 0x30, 0x2E),
    card_hi: Color32::from_rgb(0x3A, 0x39, 0x35),
    hover: Color32::from_rgb(0x42, 0x40, 0x3B),
    press: Color32::from_rgb(0x4A, 0x47, 0x42),
    border: Color32::from_rgb(0x45, 0x44, 0x3F),
    text: Color32::from_rgb(0xF5, 0xF4, 0xEE),
    text_dim: Color32::from_rgb(0xB7, 0xB5, 0xAC),
    text_faint: Color32::from_rgb(0x8E, 0x8C, 0x84),
    accent: Color32::from_rgb(0xD9, 0x77, 0x57),
    danger: Color32::from_rgb(0xE0, 0x6A, 0x5C),
    clay: Color32::from_rgb(0xC6, 0x61, 0x3F),
    chip_on: Color32::from_rgb(0x3E, 0x3D, 0x39),
    chip_on_border: Color32::from_rgb(0x6A, 0x68, 0x62),
    ok: Color32::from_rgb(0x8C, 0xC0, 0x84),
    warn: Color32::from_rgb(0xE8, 0xB0, 0x4A),
    toggle_off: Color32::from_rgb(0x4A, 0x47, 0x42),
    checker: (Color32::from_rgb(0x3A, 0x39, 0x35), Color32::from_rgb(0x44, 0x43, 0x3E)),
    shade: 1.0,
    tint: Color32::WHITE,
};

const LIGHT: Palette = Palette {
    chrome: Color32::from_rgb(0xE8, 0xE6, 0xDC),
    bg: Color32::from_rgb(0xF0, 0xEE, 0xE6),
    card: Color32::from_rgb(0xFA, 0xF9, 0xF5),
    card_hi: Color32::from_rgb(0xEC, 0xEA, 0xE2),
    hover: Color32::from_rgb(0xE2, 0xDF, 0xD5),
    press: Color32::from_rgb(0xD8, 0xD4, 0xC8),
    border: Color32::from_rgb(0xDD, 0xDA, 0xCF),
    text: Color32::from_rgb(0x1F, 0x1E, 0x1D),
    text_dim: Color32::from_rgb(0x55, 0x53, 0x4D),
    text_faint: Color32::from_rgb(0x87, 0x84, 0x7B),
    accent: Color32::from_rgb(0xC9, 0x64, 0x42),
    danger: Color32::from_rgb(0xC4, 0x48, 0x3A),
    clay: Color32::from_rgb(0xB8, 0x56, 0x35),
    chip_on: Color32::from_rgb(0xEE, 0xEB, 0xE2),
    chip_on_border: Color32::from_rgb(0xCB, 0xC7, 0xBB),
    ok: Color32::from_rgb(0x4F, 0x8F, 0x48),
    warn: Color32::from_rgb(0xC2, 0x8A, 0x1C),
    toggle_off: Color32::from_rgb(0xCF, 0xCB, 0xC0),
    checker: (Color32::from_rgb(0xE6, 0xE4, 0xDD), Color32::from_rgb(0xF8, 0xF7, 0xF3)),
    shade: 0.3,
    tint: Color32::BLACK,
};

/// 深色和浅色混合的比例：0 = 深色，1 = 浅色，中间的值是切换主题时的渐变过程。
/// （存成 f32 的二进制，这样可以放进原子变量里）
static MIX: AtomicU32 = AtomicU32::new(0);

fn mix() -> f32 {
    f32::from_bits(MIX.load(Ordering::Relaxed))
}

fn pal() -> Palette {
    let t = mix();
    if t <= 0.0 {
        return DARK;
    }
    if t >= 1.0 {
        return LIGHT;
    }
    let (a, b) = (DARK, LIGHT);
    let c = |x: Color32, y: Color32| lerp_color(x, y, t);
    Palette {
        chrome: c(a.chrome, b.chrome),
        bg: c(a.bg, b.bg),
        card: c(a.card, b.card),
        card_hi: c(a.card_hi, b.card_hi),
        hover: c(a.hover, b.hover),
        press: c(a.press, b.press),
        border: c(a.border, b.border),
        text: c(a.text, b.text),
        text_dim: c(a.text_dim, b.text_dim),
        text_faint: c(a.text_faint, b.text_faint),
        accent: c(a.accent, b.accent),
        danger: c(a.danger, b.danger),
        clay: c(a.clay, b.clay),
        chip_on: c(a.chip_on, b.chip_on),
        chip_on_border: c(a.chip_on_border, b.chip_on_border),
        ok: c(a.ok, b.ok),
        warn: c(a.warn, b.warn),
        toggle_off: c(a.toggle_off, b.toggle_off),
        checker: (c(a.checker.0, b.checker.0), c(a.checker.1, b.checker.1)),
        shade: a.shade + (b.shade - a.shade) * t,
        tint: c(a.tint, b.tint),
    }
}

pub fn bg() -> Color32 { pal().bg }
pub fn card_bg() -> Color32 { pal().card }
pub fn card_hi() -> Color32 { pal().card_hi }
pub fn border() -> Color32 { pal().border }
pub fn text() -> Color32 { pal().text }
pub fn text_dim() -> Color32 { pal().text_dim }
pub fn text_faint() -> Color32 { pal().text_faint }
/// 陶土橙
pub fn accent() -> Color32 { pal().accent }
pub fn danger() -> Color32 { pal().danger }
/// 主按钮的陶土橙（比 accent 深一点）
pub fn clay() -> Color32 { pal().clay }
/// 选中的选项
pub fn chip_on() -> Color32 { pal().chip_on }
pub fn chip_on_border() -> Color32 { pal().chip_on_border }
pub fn ok() -> Color32 { pal().ok }
/// 提醒色：琥珀色（"程序不存在"之类不算严重的问题）
pub fn warn() -> Color32 { pal().warn }
pub fn checker_colors() -> (Color32, Color32) { pal().checker }
/// 压暗的蒙层（a 是深色模式下的强度，浅色模式自动减淡）
pub fn shade(a: f32) -> Color32 { alpha(Color32::BLACK, a * pal().shade) }
/// 鼠标悬停时叠加的一层
pub fn tint(a: f32) -> Color32 { alpha(pal().tint, a) }
/// 对话框后面的半透明遮罩
pub fn backdrop() -> Color32 { shade(0.6) }

pub const R_CARD: u8 = 16;

pub fn alpha(c: Color32, a: f32) -> Color32 {
    c.gamma_multiply(a.clamp(0.0, 1.0))
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

// ---------- 字体 ----------

/// 字体：(名字, 文件, 文件里的第几个字体)
type FontFile = (&'static str, &'static str, u32);

/// 加载系统字体。界面语言不同，用的中文 / 日文字体也不同（同一个汉字，简体、繁体、日文的写法有细微差别）。
/// 用内存映射（mmap）而不是整个读进来，十几 MB 的字体文件也几乎不花时间。
pub fn setup_fonts(ctx: &egui::Context, lang: crate::i18n::Lang) {
    use crate::i18n::Lang;
    let mut fonts = FontDefinitions::default();
    // (名字, 文件, 文件里的第几个字体)
    #[cfg(windows)]
    let (body, light): (&[FontFile], &[FontFile]) = {
        const YAHEI: FontFile = ("yahei", r"C:\Windows\Fonts\msyh.ttc", 1); // Microsoft YaHei UI
        const YAHEI_W7: FontFile = ("yahei7", r"C:\Windows\Fonts\msyh.ttf", 0); // Win7 上是单独的 ttf
        const JHENGHEI: FontFile = ("jhenghei", r"C:\Windows\Fonts\msjh.ttc", 1); // Microsoft JhengHei UI
        const YUGOTHIC: FontFile = ("yugothic", r"C:\Windows\Fonts\YuGothM.ttc", 0);
        const SEGOE: FontFile = ("segoe", r"C:\Windows\Fonts\segoeui.ttf", 0);
        const YAHEI_L: FontFile = ("yahei_l", r"C:\Windows\Fonts\msyhl.ttc", 1);
        const JHENGHEI_L: FontFile = ("jhenghei_l", r"C:\Windows\Fonts\msjhl.ttc", 1);
        const YUGOTHIC_L: FontFile = ("yugothic_l", r"C:\Windows\Fonts\YuGothL.ttc", 0);
        match lang {
            Lang::ZhHans => (&[YAHEI, YAHEI_W7], &[YAHEI_L]),
            Lang::ZhHant => (&[JHENGHEI, YAHEI, YAHEI_W7], &[JHENGHEI_L, YAHEI_L]),
            Lang::Ja => (&[YUGOTHIC, YAHEI, YAHEI_W7], &[YUGOTHIC_L, YAHEI_L]),
            // 英文用 Segoe UI，快捷方式名字里的中文由后面的雅黑补上
            Lang::En => (&[SEGOE, YAHEI, YAHEI_W7], &[YAHEI_L]),
        }
    };
    // 在 Linux 上测试界面时用的中文字体
    #[cfg(not(windows))]
    let (body, light): (&[FontFile], &[FontFile]) = {
        let _ = lang;
        (&[("cjk", "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc", 0)], &[])
    };
    #[cfg(windows)]
    let serif_latin = ("serif_latin", r"C:\Windows\Fonts\georgia.ttf", 0);
    #[cfg(not(windows))]
    let serif_latin = ("serif_latin", "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf", 0);

    let mut load = |(name, path, index): (&str, &str, u32)| -> bool {
        let Ok(file) = std::fs::File::open(path) else { return false };
        // SAFETY: 系统字体文件在程序运行期间不会被改写
        let Ok(map) = (unsafe { memmap2::Mmap::map(&file) }) else { return false };
        fonts.font_data.insert(name.to_string(), Arc::new(FontData::from_blob(Arc::new(map), index)));
        true
    };
    // 正文：按顺序排在最前面，英文数字也用它，整体风格统一；默认字体留作后备（符号等）
    let body_names: Vec<String> = body.iter().filter(|f| load(**f)).map(|f| f.0.to_string()).collect();
    // 标题：英文用衬线体 Georgia，中日文用细一点的字体，看起来更柔和
    let mut serif: Vec<String> = Vec::new();
    if load(serif_latin) {
        serif.push(serif_latin.0.to_string());
    }
    serif.extend(light.iter().filter(|f| load(**f)).map(|f| f.0.to_string()));

    let prop = fonts.families.entry(FontFamily::Proportional).or_default();
    for (i, n) in body_names.iter().enumerate() {
        prop.insert(i, n.clone());
    }
    fonts.families.entry(FontFamily::Monospace).or_default().extend(body_names.iter().cloned());
    // "serif" 字体族：找不到的字形依次退回到普通字体，所以哪台电脑上都不会缺字
    serif.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    fonts.families.insert(FontFamily::Name("serif".into()), serif);
    ctx.set_fonts(fonts);
}

/// 标题用的衬线字体
pub fn serif(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("serif".into()))
}

// ---------- 全局样式 ----------

/// 主题设置：跟随系统 / 浅色 / 深色
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemePref {
    System,
    Light,
    Dark,
}

impl ThemePref {
    pub fn as_str(self) -> &'static str {
        match self {
            ThemePref::System => "system",
            ThemePref::Light => "light",
            ThemePref::Dark => "dark",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim() {
            "system" => Some(ThemePref::System),
            "light" => Some(ThemePref::Light),
            "dark" => Some(ThemePref::Dark),
            _ => None,
        }
    }
}

/// 直接切到深色 / 浅色（没有渐变）
pub fn set_light(ctx: &egui::Context, light: bool) {
    set_mix(ctx, if light { 1.0 } else { 0.0 });
}

/// 设置深浅色混合比例（0 = 深色，1 = 浅色），并重新设置 egui 的整体样式。渐变时每帧调用一次
pub fn set_mix(ctx: &egui::Context, t: f32) {
    MIX.store(t.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    let light = t >= 0.5;
    ctx.set_theme(egui::Theme::Dark); // 只用一套样式槽，颜色全部由上面的配色决定
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        use egui::TextStyle::*;
        s.text_styles = [
            (Small, FontId::proportional(11.5)),
            (Body, FontId::proportional(13.5)),
            (Button, FontId::proportional(13.5)),
            (Heading, FontId::proportional(20.0)),
            (Monospace, FontId::monospace(13.0)),
        ]
        .into();
        s.spacing.item_spacing = vec2(8.0, 6.0);
        s.spacing.button_padding = vec2(12.0, 6.0);
        s.spacing.interact_size.y = 28.0;
        s.spacing.menu_margin = Margin::same(6);
        s.animation_time = 0.18;

        let p = pal();
        s.visuals = if light { egui::Visuals::light() } else { egui::Visuals::dark() };
        let v = &mut s.visuals;
        v.override_text_color = None;
        v.panel_fill = p.chrome;
        v.window_fill = p.card;
        v.extreme_bg_color = if light { p.card } else { Color32::from_rgb(0x1F, 0x1E, 0x1C) };
        v.faint_bg_color = p.card;
        v.window_stroke = Stroke::new(1.0, p.border);
        v.window_corner_radius = CornerRadius::same(R_CARD);
        v.menu_corner_radius = CornerRadius::same(10);
        let sh = if light { 40 } else { 140 };
        v.window_shadow = Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(sh) };
        v.popup_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(sh * 6 / 7) };
        v.selection.bg_fill = alpha(p.accent, if light { 0.3 } else { 0.45 });
        v.selection.stroke = Stroke::new(1.0, p.text);
        v.hyperlink_color = p.accent;
        v.slider_trailing_fill = true; // 滑块左边那段涂上强调色

        let r = CornerRadius::same(8);
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = p.card;
        w.noninteractive.weak_bg_fill = p.card;
        w.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
        w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
        w.noninteractive.corner_radius = r;
        w.inactive.bg_fill = p.card_hi;
        w.inactive.weak_bg_fill = p.card_hi;
        w.inactive.bg_stroke = Stroke::NONE;
        w.inactive.fg_stroke = Stroke::new(1.0, p.text);
        w.inactive.corner_radius = r;
        w.hovered.bg_fill = p.hover;
        w.hovered.weak_bg_fill = p.hover;
        w.hovered.bg_stroke = Stroke::new(1.0, p.chip_on_border);
        w.hovered.fg_stroke = Stroke::new(1.0, p.text);
        w.hovered.corner_radius = r;
        w.active.bg_fill = p.press;
        w.active.weak_bg_fill = p.press;
        w.active.bg_stroke = Stroke::new(1.0, p.accent);
        w.active.fg_stroke = Stroke::new(1.0, p.text);
        w.active.corner_radius = r;
        w.open = w.active;
    });
}

// ---------- 动画辅助 ----------

pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

// ---------- 小部件 ----------

/// 卡片外框
pub fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(card_bg())
        .stroke(Stroke::new(1.0, border()))
        .corner_radius(CornerRadius::same(R_CARD))
        .inner_margin(Margin::same(16))
}

/// 带图标的按钮。danger=true 时是红色的"危险操作"按钮。
pub fn icon_button(ui: &mut egui::Ui, ic: Option<Icon>, text: &str, danger: bool) -> egui::Response {
    let font = FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, self::text());
    let icon_w = if ic.is_some() { 20.0 } else { 0.0 };
    let size = vec2(galley.size().x + icon_w + 24.0, 30.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::CLICK);
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    let (base, fg) = if danger { (self::danger(), Color32::WHITE) } else { (card_hi(), self::text()) };
    let fill = if danger {
        lerp_color(alpha(self::danger(), 0.85), self::danger(), hover)
    } else {
        lerp_color(base, pal().hover, hover)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(8), fill);
    let mut x = rect.left() + 12.0;
    if let Some(ic) = ic {
        icon(painter, pos2(x + 7.0, rect.center().y), 14.0, ic, fg);
        x += icon_w;
    }
    painter.galley(pos2(x, rect.center().y - galley.size().y / 2.0), galley, fg);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// 开关（设置面板里用）
pub fn toggle(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(36.0, 20.0), egui::Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.15);
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(10), lerp_color(pal().toggle_off, accent(), t));
    let x = egui::lerp(rect.left() + 10.0..=rect.right() - 10.0, t);
    painter.circle_filled(pos2(x, rect.center().y), 7.0, Color32::WHITE);
    resp
}

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Folder,
    Image,
    Refresh,
    Wand,
    Undo,
    Check,
    Plus,
    Gear,
}

/// 用线条画出来的小图标（不依赖图标字体，任何电脑上都能正常显示）
pub fn icon(painter: &egui::Painter, center: Pos2, size: f32, icon: Icon, color: Color32) {
    let s = size / 2.0;
    let st = Stroke::new((size / 11.0).max(1.4), color);
    let p = |x: f32, y: f32| pos2(center.x + x * s, center.y + y * s);
    match icon {
        Icon::Folder => {
            painter.line(
                vec![p(-0.85, 0.7), p(-0.85, -0.65), p(-0.25, -0.65), p(-0.05, -0.4), p(0.85, -0.4), p(0.85, 0.7), p(-0.85, 0.7)],
                st,
            );
        }
        Icon::Image => {
            // 相框 + 山 + 太阳
            let r = Rect::from_min_max(p(-0.85, -0.7), p(0.85, 0.7));
            painter.rect_stroke(r, CornerRadius::same((s * 0.25) as u8), st, egui::StrokeKind::Middle);
            painter.line(vec![p(-0.85, 0.45), p(-0.3, -0.1), p(0.15, 0.35), p(0.4, 0.1), p(0.85, 0.5)], st);
            painter.circle_filled(p(0.38, -0.32), s * 0.14, color);
        }
        Icon::Refresh => {
            let n = 14;
            let pts: Vec<Pos2> = (0..=n)
                .map(|i| {
                    let a = std::f32::consts::PI * (0.35 + 1.55 * i as f32 / n as f32);
                    p(a.cos() * 0.7, a.sin() * 0.7)
                })
                .collect();
            let end = *pts.last().unwrap();
            painter.line(pts, st);
            painter.line(vec![pos2(end.x - s * 0.45, end.y), end, pos2(end.x, end.y - s * 0.45)], st);
        }
        Icon::Wand => {
            // 魔法棒 + 两颗小星
            painter.line_segment([p(-0.8, 0.8), p(0.35, -0.35)], st);
            for (cx, cy, r) in [(0.55, -0.6, 0.28), (-0.35, -0.55, 0.18)] {
                painter.line_segment([p(cx - r, cy), p(cx + r, cy)], st);
                painter.line_segment([p(cx, cy - r), p(cx, cy + r)], st);
            }
        }
        Icon::Undo => {
            painter.line(vec![p(-0.35, -0.75), p(-0.8, -0.3), p(-0.35, 0.15)], st);
            let n = 10;
            let mut pts = vec![p(-0.8, -0.3)];
            for i in 0..=n {
                let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / n as f32;
                pts.push(p(0.15 + a.cos() * 0.6, 0.25 + a.sin() * 0.55));
            }
            pts.push(p(-0.5, 0.8));
            painter.line(pts, st);
        }
        Icon::Check => {
            painter.line(vec![p(-0.7, 0.05), p(-0.2, 0.55), p(0.75, -0.5)], st);
        }
        Icon::Plus => {
            painter.line_segment([p(-0.7, 0.0), p(0.7, 0.0)], st);
            painter.line_segment([p(0.0, -0.7), p(0.0, 0.7)], st);
        }
        Icon::Gear => {
            // 齿轮：8 个齿的外轮廓 + 中间一个圆孔
            let teeth = 8;
            let n = teeth * 4;
            let mut pts: Vec<Pos2> = (0..n)
                .map(|i| {
                    let a = std::f32::consts::TAU * (i as f32 - 0.5) / n as f32;
                    let r = if (i / 2) % 2 == 0 { 0.88 } else { 0.64 };
                    p(a.cos() * r, a.sin() * r)
                })
                .collect();
            pts.push(pts[0]);
            painter.line(pts, st);
            painter.circle_stroke(center, s * 0.28, st);
        }
    }
}

/// 主按钮：陶土橙底、白字，用在"最终确认"的操作上
pub fn primary_button(ui: &mut egui::Ui, ic: Option<Icon>, text: &str, enabled: bool) -> egui::Response {
    let font = FontId::proportional(14.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, Color32::WHITE);
    let icon_w = if ic.is_some() { 22.0 } else { 0.0 };
    let size = vec2(galley.size().x + icon_w + 32.0, 36.0);
    let sense = if enabled { egui::Sense::CLICK } else { egui::Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() && enabled, 0.12);
    let press = ui.ctx().animate_bool_with_time(resp.id.with("press"), resp.is_pointer_button_down_on() && enabled, 0.08);
    // 按下时微微缩小一点，松手弹回来
    let rect = rect.shrink(press * 1.5);
    let fill = if enabled { lerp_color(clay(), accent(), hover) } else { card_hi() };
    let fg = if enabled { Color32::WHITE } else { text_faint() };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(10), fill);
    let total = galley.size().x + icon_w;
    let mut x = rect.center().x - total / 2.0;
    if let Some(ic) = ic {
        icon(painter, pos2(x + 8.0, rect.center().y), 15.0, ic, fg);
        x += icon_w;
    }
    painter.galley(pos2(x, rect.center().y - galley.size().y / 2.0), galley, fg);
    if enabled { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp }
}

/// 分段选择器（像 iPhone 设置里的那种），返回是否改变了。
/// id_salt 是这个选择器自己的名字：并排的几个选择器名字必须不同，否则点一个会连带另一个一起变。
pub fn segmented<T: PartialEq + Copy>(ui: &mut egui::Ui, id_salt: &str, value: &mut T, options: &[(T, &str)]) -> bool {
    let font = FontId::proportional(13.0);
    let seg_w = options
        .iter()
        .map(|(_, t)| ui.painter().layout_no_wrap(t.to_string(), font.clone(), text()).size().x + 28.0)
        .fold(0.0f32, f32::max);
    let size = vec2(seg_w * options.len() as f32 + 4.0, 30.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(9), shade(0.25));
    // 选中的那一块会滑到新位置：先占位，最后再画
    let chip = ui.painter().add(egui::Shape::Noop);
    let mut changed = false;
    for (i, (v, text)) in options.iter().enumerate() {
        let r = Rect::from_min_size(pos2(rect.left() + 2.0 + seg_w * i as f32, rect.top() + 2.0), vec2(seg_w, 26.0));
        let resp = ui.interact(r, ui.scope_id().with(("seg", id_salt, i)), egui::Sense::CLICK);
        let mut on = *value == *v;
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !on {
            *value = *v;
            changed = true;
            on = true;
        } else if !on && ui.rect_contains_pointer(r) {
            ui.painter().rect_filled(r, CornerRadius::same(7), tint(0.04));
        }
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, *text, font.clone(), if on { self::text() } else { text_dim() });
    }
    if let Some(i) = options.iter().position(|(v, _)| *v == *value) {
        let x = ui.ctx().animate_value_with_time(ui.scope_id().with(("seg_chip", id_salt)), seg_w * i as f32, 0.16);
        let r = Rect::from_min_size(pos2(rect.left() + 2.0 + x, rect.top() + 2.0), vec2(seg_w, 26.0));
        ui.painter().set(
            chip,
            egui::epaint::RectShape::new(r, CornerRadius::same(7), chip_on(), Stroke::new(1.0, chip_on_border()), egui::StrokeKind::Inside),
        );
    }
    changed
}
