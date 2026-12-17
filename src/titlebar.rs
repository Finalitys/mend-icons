//! 自己画的标题栏。
//!
//! 包括：图标 + 名称、拖动移动窗口、双击最大化、最小化 / 最大化 / 关闭按钮，
//! 以及拖动窗口边缘改变大小（去掉原生边框后，这个也要自己做）。

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, Id, Rect, ResizeDirection, Sense, Stroke,
    ViewportCommand, pos2, vec2,
};

use crate::App;
use crate::i18n::tr;
use crate::theme::*;

pub const TITLE_H: f32 = 46.0;
const BTN_W: f32 = 46.0;
/// 窗口边缘多宽的范围内可以拖动改变大小
const EDGE: f32 = 5.0;

impl App {
    pub fn title_bar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let rect = ui.max_rect();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let painter = ui.painter().clone();

        // 左边：图标 + 名称。图标和左侧导航栏的图标对齐
        let tex = self.app_icon.get_or_insert_with(|| {
            let img = egui::ColorImage::from_rgba_unmultiplied([64, 64], include_bytes!("../assets/icon_64.rgba"));
            ctx.load_texture("app_icon", img, egui::TextureOptions::LINEAR)
        });
        let icon_rect = Rect::from_center_size(pos2(rect.left() + 28.0, rect.center().y), vec2(24.0, 24.0));
        painter.image(tex.id(), icon_rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        painter.text(
            pos2(icon_rect.right() + 12.0, icon_rect.center().y),
            Align2::LEFT_CENTER,
            "Mend",
            serif(19.0),
            text(),
        );

        // 右边：三个窗口按钮
        let close = Rect::from_min_size(pos2(rect.right() - BTN_W, rect.top()), vec2(BTN_W, TITLE_H));
        let max = close.translate(vec2(-BTN_W, 0.0));
        let min = max.translate(vec2(-BTN_W, 0.0));
        let gear = min.translate(vec2(-BTN_W, 0.0));

        // 中间：拖动区域（先注册，按钮在它上面，点按钮时不会触发拖动）
        let drag_rect = Rect::from_min_max(rect.min, pos2(gear.left(), rect.bottom()));
        let drag = ui.interact(drag_rect, Id::unique("title_drag"), Sense::click_and_drag());
        if drag.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        } else if drag.drag_started_by(egui::PointerButton::Primary) {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }

        if caption_button(ui, gear, "settings", Glyph::Gear, false).on_hover_text(tr("设置和关于")).clicked() {
            self.show_settings = true;
        }
        if caption_button(ui, min, "min", Glyph::Min, false).clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
        let g = if maximized { Glyph::Restore } else { Glyph::Max };
        if caption_button(ui, max, "max", g, false).clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        }
        if caption_button(ui, close, "close", Glyph::Close, true).clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    /// 拖动窗口边缘改变大小。要在其他控件之前调用，这样边缘上的按下会先被这里处理。
    pub fn resize_edges(&self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false)) {
            return;
        }
        let screen = ctx.content_rect();
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else { return };
        let (l, r) = (pos.x - screen.left() < EDGE, screen.right() - pos.x < EDGE);
        let (t, b) = (pos.y - screen.top() < EDGE, screen.bottom() - pos.y < EDGE);
        let dir = match (l, r, t, b) {
            (true, _, true, _) => Some((ResizeDirection::NorthWest, CursorIcon::ResizeNorthWest)),
            (_, true, true, _) => Some((ResizeDirection::NorthEast, CursorIcon::ResizeNorthEast)),
            (true, _, _, true) => Some((ResizeDirection::SouthWest, CursorIcon::ResizeSouthWest)),
            (_, true, _, true) => Some((ResizeDirection::SouthEast, CursorIcon::ResizeSouthEast)),
            (true, ..) => Some((ResizeDirection::West, CursorIcon::ResizeWest)),
            (_, true, ..) => Some((ResizeDirection::East, CursorIcon::ResizeEast)),
            (_, _, true, _) => Some((ResizeDirection::North, CursorIcon::ResizeNorth)),
            (_, _, _, true) => Some((ResizeDirection::South, CursorIcon::ResizeSouth)),
            _ => None,
        };
        if let Some((dir, cursor)) = dir {
            ctx.set_cursor_icon(cursor);
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Glyph {
    Min,
    Max,
    Restore,
    Close,
    Gear,
}

fn caption_button(ui: &mut egui::Ui, rect: Rect, id: &str, glyph: Glyph, danger: bool) -> egui::Response {
    let resp = ui.interact(rect, Id::unique(("caption", id)), Sense::CLICK);
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.1);
    let painter = ui.painter();
    if hover > 0.0 {
        let fill = if danger { alpha(Color32::from_rgb(0xC4, 0x2B, 0x1C), hover) } else { tint(0.08 * hover) };
        painter.rect_filled(rect, CornerRadius::ZERO, fill);
    }
    let col = if danger && hover > 0.5 { Color32::WHITE } else { text() };
    let st = Stroke::new(1.0, col);
    let c = rect.center();
    let s = 5.0;
    match glyph {
        Glyph::Min => {
            painter.hline(c.x - s..=c.x + s, c.y, st);
        }
        Glyph::Max => {
            let r = Rect::from_center_size(c, vec2(s * 2.0, s * 2.0));
            painter.rect_stroke(r, CornerRadius::same(1), st, egui::StrokeKind::Middle);
        }
        Glyph::Restore => {
            let r = Rect::from_center_size(c + vec2(-1.5, 1.5), vec2(s * 1.6, s * 1.6));
            painter.rect_stroke(r, CornerRadius::same(1), st, egui::StrokeKind::Middle);
            painter.line(
                vec![pos2(r.left() + 3.0, r.top() - 3.0), pos2(r.right() + 3.0, r.top() - 3.0), pos2(r.right() + 3.0, r.bottom() - 3.0)],
                st,
            );
        }
        Glyph::Close => {
            painter.line_segment([c + vec2(-s, -s), c + vec2(s, s)], st);
            painter.line_segment([c + vec2(s, -s), c + vec2(-s, s)], st);
        }
        Glyph::Gear => icon(painter, c, 15.0, Icon::Gear, col),
    }
    resp
}
