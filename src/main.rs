// 发布版不弹出黑色的命令行窗口
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]


//! Mend：修复空白的桌面图标，或者把任意图片换成快捷方式的图标。
//!
//! 代码分成这几块：
//! - main.rs     界面（就是这个文件）
//! - ico.rs      图片 → .ico 图标文件
//! - shell.rs    和 Windows 打交道：读写快捷方式、重建图标缓存
//! - theme.rs    配色、字体、按钮等小部件
//! - titlebar.rs 自己画的标题栏

mod i18n;
mod ico;
mod shell;
mod theme;
mod titlebar;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Instant;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Id, Margin, Rect, Sense, Stroke, TextureHandle, TextureOptions, pos2,
    vec2,
};
use image::RgbaImage;

use i18n::{Lang, tr, trf};
use ico::{Fit, Style};
use shell::{Kind, Shortcut, Status};
use theme::*;

/// 官方仓库地址（设置 → 关于 里显示）
const REPO_URL: &str = "https://github.com/Finalitys/mend-icons";

fn main() -> eframe::Result {
    let icon = egui::IconData { rgba: include_bytes!("../assets/icon_64.rgba").to_vec(), width: 64, height: 64 };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Mend")
            .with_app_id("mend")
            .with_decorations(false)
            .with_drag_and_drop(true)
            .with_inner_size([980.0, 720.0])
            .with_min_inner_size([820.0, 560.0])
            .with_icon(Arc::new(icon)),
        renderer: eframe::Renderer::Glow,
        system_font_fallback: false,
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "mend",
        options,
        Box::new(|cc| {
            Ok(Box::new(App::new(cc.egui_ctx.clone())))
        }),
    )
}

/// 后台线程做完事情后发回来的消息
enum Msg {
    /// (第几次扫描, 结果)：只用最新一次的结果
    Scanned(u64, Vec<Shortcut>),
    Rebuilt(Result<String, String>),
    Refreshed,
}

/// 列表里的一项：快捷方式信息 + 它现在的图标（已经传给显卡的贴图）
struct Item {
    sc: Shortcut,
    tex: Option<TextureHandle>,
}

/// 用户选的图片，以及按当前样式生成的预览
struct Picked {
    path: PathBuf,
    /// 原图（太大的已经先缩到最长边 1024，后面处理更快）
    img: RgbaImage,
    master: RgbaImage,
    /// 预览贴图：256 的大图，以及 48 / 32 / 16 的实际大小
    big: TextureHandle,
    small: Vec<(u32, TextureHandle)>,
}

struct Toast {
    text: String,
    color: Color32,
    born: f64,
}

#[derive(Clone, Copy, PartialEq)]
enum Busy {
    None,
    Refreshing,
    Rebuilding,
}

pub struct App {
    ctx: egui::Context,
    start: Instant,
    started: bool,
    app_icon: Option<TextureHandle>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,

    items: Vec<Item>,
    scanning: bool,
    scan_gen: u64,
    /// 用"选择其他快捷方式"打开的、不在桌面上的
    extra: Vec<PathBuf>,
    selected: Option<PathBuf>,
    only_problems: bool,

    picked: Option<Picked>,
    style: Style,
    /// 「自定义颜色」按钮里选的底色
    custom_bg: [u8; 3],

    busy: Busy,
    confirm_rebuild: bool,
    /// 彻底重建失败时显示的说明
    alert: Option<String>,
    toasts: Vec<Toast>,

    /// 主题设置，以及现在实际用的是不是浅色
    theme_pref: ThemePref,
    light: bool,
    /// 上次检查 Windows 深浅色设置的时间（跟随系统时每两秒看一次）
    theme_checked: f64,
    show_settings: bool,
    lang: Lang,
    /// 主题渐变：(从, 到, 开始时间)，0 = 深色、1 = 浅色
    theme_anim: Option<(f32, f32, f64)>,
    /// 上次换选中快捷方式的时间（右边详情淡入用）
    selected_at: f64,
}

impl App {
    fn new(ctx: egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        let mut app = Self {
            ctx,
            start: Instant::now(),
            started: false,
            app_icon: None,
            tx,
            rx,
            items: Vec::new(),
            scanning: false,
            scan_gen: 0,
            extra: Vec::new(),
            selected: None,
            only_problems: false,
            picked: None,
            style: Style::default(),
            custom_bg: [0x2F, 0x6F, 0xD8],
            busy: Busy::None,
            confirm_rebuild: false,
            alert: None,
            toasts: Vec::new(),
            theme_pref: shell::load_setting("theme").and_then(|v| ThemePref::parse(&v)).unwrap_or(ThemePref::System),
            light: false,
            theme_checked: 0.0,
            show_settings: false,
            // 第一次打开时跟 Windows 的界面语言一致，之后用用户选的
            theme_anim: None,
            selected_at: 0.0,
            lang: shell::load_setting("lang").and_then(|v| Lang::parse(&v)).unwrap_or_else(shell::system_lang),
        };
        i18n::set_lang(app.lang);
        setup_fonts(&app.ctx, app.lang);
        app.light = app.wants_light();
        set_light(&app.ctx, app.light);
        app.rescan();
        // 把快捷方式或图片拖到 exe 图标上打开时，它们会作为参数传进来。
        // 另外 `Mend.exe --demo <文件夹>` 是演示模式：把那个文件夹当成桌面。
        let mut args = std::env::args_os().skip(1);
        while let Some(arg) = args.next() {
            if arg == "--demo" {
                if let Some(dir) = args.next() {
                    shell::set_demo_dir(PathBuf::from(dir));
                    app.rescan();
                }
            } else {
                app.open_path(PathBuf::from(arg));
            }
        }
        app
    }

    /// 按设置，现在应该用浅色还是深色
    fn wants_light(&self) -> bool {
        match self.theme_pref {
            ThemePref::Light => true,
            ThemePref::Dark => false,
            ThemePref::System => shell::system_uses_light(),
        }
    }

    /// 换配色，同时让 Windows 画的窗口边框也跟着变。animate = 用 0.3 秒渐变过去
    fn apply_theme(&mut self, animate: bool) {
        let was_light = self.light;
        self.light = self.wants_light();
        if animate && was_light != self.light {
            let from = if was_light { 1.0 } else { 0.0 };
            self.theme_anim = Some((from, 1.0 - from, self.now()));
        } else {
            self.theme_anim = None;
            set_light(&self.ctx, self.light);
            self.finish_theme();
        }
    }

    /// 渐变结束后：窗口边框颜色、系统的深浅色标记
    fn finish_theme(&self) {
        let c = |c: Color32| [c.r(), c.g(), c.b()];
        shell::style_window(c(bg()), c(text()), c(border()));
        let sys = if self.light { egui::SystemTheme::Light } else { egui::SystemTheme::Dark };
        self.ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(sys));
    }

    /// 每帧推进主题渐变
    fn tick_theme(&mut self) {
        let Some((from, to, start)) = self.theme_anim else { return };
        let t = ((self.now() - start) / 0.3) as f32;
        if t >= 1.0 {
            self.theme_anim = None;
            set_mix(&self.ctx, to);
            self.finish_theme();
        } else {
            set_mix(&self.ctx, from + (to - from) * ease_out(t));
            self.ctx.request_repaint();
        }
    }

    fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
        i18n::set_lang(lang);
        setup_fonts(&self.ctx, lang);
        shell::save_setting("lang", lang.code());
    }

    fn set_theme_pref(&mut self, pref: ThemePref) {
        self.theme_pref = pref;
        shell::save_setting("theme", pref.as_str());
        self.apply_theme(true);
    }

    fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }

    fn toast(&mut self, text: impl Into<String>, color: Color32) {
        let born = self.now();
        self.toasts.push(Toast { text: text.into(), color, born });
    }

    /// 在后台重新扫描桌面（读图标可能要一点时间，不卡界面）
    fn rescan(&mut self) {
        self.scanning = true;
        self.scan_gen += 1;
        let generation = self.scan_gen;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let extra = self.extra.clone();
        std::thread::spawn(move || {
            shell::migrate_old_data(); // 改名前的数据搬到新文件夹（只在第一次有事可做）
            let mut list = shell::scan();
            for p in extra {
                if !list.iter().any(|s| s.path == p) {
                    if let Some(sc) = shell::read(&p) {
                        list.push(sc);
                    }
                }
            }
            let _ = tx.send(Msg::Scanned(generation, list));
            ctx.request_repaint();
        });
    }

    fn poll(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Scanned(generation, _) if generation != self.scan_gen => {} // 过时的结果，丢掉
                Msg::Scanned(_, list) => {
                    self.scanning = false;
                    self.items = list
                        .into_iter()
                        .map(|sc| {
                            let tex = sc.image.as_ref().map(|(w, h, px)| {
                                let img = egui::ColorImage::from_rgba_premultiplied([*w, *h], px);
                                self.ctx.load_texture(sc.path.to_string_lossy(), img, TextureOptions::LINEAR)
                            });
                            Item { sc, tex }
                        })
                        .collect();
                    // 选中的快捷方式被删掉了就取消选中
                    if let Some(sel) = &self.selected {
                        if !self.items.iter().any(|i| &i.sc.path == sel) {
                            self.selected = None;
                        }
                    }
                }
                Msg::Rebuilt(r) => {
                    self.busy = Busy::None;
                    match r {
                        Ok(text) => self.toast(text, ok()),
                        Err(text) => self.alert = Some(text),
                    }
                    self.rescan();
                }
                Msg::Refreshed => {
                    self.busy = Busy::None;
                    self.toast(tr("已让 Windows 重新读取图标，看看桌面好了没有"), ok());
                    self.rescan();
                }
            }
        }
    }

    fn selected_item(&self) -> Option<&Item> {
        let sel = self.selected.as_ref()?;
        self.items.iter().find(|i| &i.sc.path == sel)
    }

    // ---------------- 操作 ----------------

    fn light_refresh(&mut self) {
        self.busy = Busy::Refreshing;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            shell::light_refresh();
            let _ = tx.send(Msg::Refreshed);
            ctx.request_repaint();
        });
    }

    fn full_rebuild(&mut self) {
        self.busy = Busy::Rebuilding;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let r = shell::full_rebuild();
            let _ = tx.send(Msg::Rebuilt(r));
            ctx.request_repaint();
        });
    }

    /// 打开一张图片作为新图标
    fn pick_image(&mut self, path: PathBuf) {
        match ico::load(&path) {
            Ok(mut img) => {
                if img.width().max(img.height()) > 1024 {
                    let s = 1024.0 / img.width().max(img.height()) as f32;
                    let (w, h) = ((img.width() as f32 * s).max(1.0) as u32, (img.height() as f32 * s).max(1.0) as u32);
                    img = image::imageops::resize(&img, w, h, image::imageops::FilterType::Lanczos3);
                }
                // 不是正方形的图，默认完整显示；接近正方形的（比如本来就是图标），直接填满
                let ratio = img.width() as f32 / img.height() as f32;
                self.style.fit = if (0.9..=1.1).contains(&ratio) { Fit::Cover } else { Fit::Contain };
                let master = ico::master(&img, self.style);
                let (big, small) = self.preview_textures(&master);
                self.picked = Some(Picked { path, img, master, big, small });
                if self.selected.is_none() {
                    self.toast(tr("图片已就绪，再在左边选一个要换图标的快捷方式"), accent());
                }
            }
            Err(e) => self.toast(e, danger()),
        }
    }

    fn preview_textures(&self, master: &RgbaImage) -> (TextureHandle, Vec<(u32, TextureHandle)>) {
        let load = |name: String, img: &RgbaImage, opt| {
            let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
            self.ctx.load_texture(name, ci, opt)
        };
        let big = load("preview_big".into(), master, TextureOptions::LINEAR);
        let small = [48u32, 32, 16]
            .iter()
            .map(|&s| (s, load(format!("preview_{s}"), &ico::scaled(master, s), TextureOptions::NEAREST)))
            .collect();
        (big, small)
    }

    fn restyle(&mut self) {
        if let Some(p) = &self.picked {
            let master = ico::master(&p.img, self.style);
            let (big, small) = self.preview_textures(&master);
            let p = self.picked.as_mut().unwrap();
            p.master = master;
            p.big = big;
            p.small = small;
        }
    }

    fn apply_picked(&mut self) {
        let (Some(item), Some(p)) = (self.selected_item(), &self.picked) else { return };
        let sc = item.sc.clone();
        let data = ico::encode(&p.master);
        match shell::apply_ico(&sc, &data) {
            Ok(()) => {
                self.toast(trf("「{}」的图标换好了", &[&short(&sc.name, 16)]), ok());
                self.picked = None;
                self.rescan();
            }
            Err(e) => self.toast(e, danger()),
        }
    }

    fn handle_drops(&mut self) {
        let dropped: Vec<PathBuf> = self.ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        for path in dropped {
            self.open_path(path);
        }
    }

    /// 打开一个文件：快捷方式就选中它，其他的当作图片
    fn open_path(&mut self, path: PathBuf) {
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if ext == "lnk" || ext == "url" {
            self.open_shortcut(path);
        } else {
            self.pick_image(path);
        }
    }

    fn open_shortcut(&mut self, path: PathBuf) {
        if !self.items.iter().any(|i| i.sc.path == path) {
            if !self.extra.contains(&path) {
                self.extra.push(path.clone());
            }
            self.rescan();
        }
        if self.selected.as_ref() != Some(&path) {
            self.selected_at = self.now();
        }
        self.selected = Some(path);
    }

}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll();
        if !self.started {
            self.started = true;
            self.apply_theme(false);
        }
        self.tick_theme();
        // 跟随系统时，Windows 切换深浅色后这里也跟着换（读一个设置项，几乎不花时间）
        if self.theme_pref == ThemePref::System && self.now() - self.theme_checked > 2.0 {
            self.theme_checked = self.now();
            if shell::system_uses_light() != self.light {
                self.apply_theme(true);
            }
        }
        self.handle_drops();
        self.resize_edges(&ctx);

        egui::Panel::top("titlebar")
            .exact_size(titlebar::TITLE_H)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(bg()))
            .show(ui, |ui| self.title_bar(ui));

        egui::CentralPanel::no_frame()
            .frame(egui::Frame::new().fill(bg()).inner_margin(Margin { left: 20, right: 20, top: 4, bottom: 20 }))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 14.0;
                self.hero(ui);
                let h = ui.available_height();
                let w = ui.available_width();
                let left_w = (w * 0.42).clamp(300.0, 420.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    ui.allocate_ui_with_layout(vec2(left_w, h), egui::Layout::top_down(egui::Align::Min), |ui| {
                        self.list_card(ui, left_w, h);
                    });
                    let right_w = ui.available_width();
                    ui.allocate_ui_with_layout(vec2(right_w, h), egui::Layout::top_down(egui::Align::Min), |ui| {
                        self.detail_card(ui, right_w, h);
                    });
                });
            });

        self.drop_overlay(&ctx);
        self.dialogs(&ctx);
        self.draw_toasts(&ctx);
    }
}

// ---------------- 界面各部分 ----------------
impl App {
    /// 顶部：缓存修复
    fn hero(&mut self, ui: &mut egui::Ui) {
        let w = ui.available_width();
        card().show(ui, |ui| {
            ui.set_width(w - 34.0);
            ui.horizontal(|ui| {
                // 右边留出两个按钮的位置，文字太长（比如英文）就自动换行
                let text_w = (ui.available_width() - 290.0).max(240.0);
                ui.vertical(|ui| {
                    ui.set_max_width(text_w);
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.label(egui::RichText::new(tr("图标变成白色方块了？")).font(serif(20.0)).color(text()));
                    ui.label(
                        egui::RichText::new(tr("一大片一起变白，多半是 Windows 的图标缓存坏了：先点「轻度刷新」，不行再「彻底重建」。"))
                            .color(text_dim()),
                    );
                    ui.label(
                        egui::RichText::new(tr("只有个别几个变白，往往是图标文件真的丢了：在下面选中它，换一张图片就好。"))
                            .color(text_faint())
                            .size(12.5),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let idle = self.busy == Busy::None;
                    ui.add_enabled_ui(idle, |ui| {
                        if icon_button(ui, Some(Icon::Wand), tr("彻底重建"), false)
                            .on_hover_text(tr("关掉桌面 → 清空图标缓存 → 重新打开桌面，大约 5 秒"))
                            .clicked()
                        {
                            self.confirm_rebuild = true;
                        }
                        let label = if self.busy == Busy::Refreshing { tr("刷新中…") } else { tr("轻度刷新") };
                        if icon_button(ui, Some(Icon::Refresh), label, false)
                            .on_hover_text(tr("让 Windows 重新读一遍图标，不会关闭任何窗口"))
                            .clicked()
                        {
                            self.light_refresh();
                        }
                    });
                });
            });
        });
    }

    /// 左边：快捷方式列表
    fn list_card(&mut self, ui: &mut egui::Ui, w: f32, h: f32) {
        card().inner_margin(Margin::same(12)).show(ui, |ui| {
            ui.set_width(w - 26.0);
            ui.set_height(h - 26.0);
            let problems = self.items.iter().filter(|i| matches!(i.sc.status, Status::IconMissing | Status::TargetMissing)).count();
            ui.horizontal(|ui| {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(tr("桌面快捷方式")).font(serif(17.0)).color(text()));
                ui.label(egui::RichText::new(format!("{}", self.items.len())).color(text_faint()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (r, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::CLICK);
                    if resp.hovered() {
                        ui.painter().rect_filled(r, CornerRadius::same(7), card_hi());
                    }
                    icon(ui.painter(), r.center(), 14.0, Icon::Refresh, if self.scanning { text_faint() } else { text_dim() });
                    if resp.on_hover_text(tr("重新扫描")).clicked() {
                        self.rescan();
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.add_space(4.0);
                toggle(ui, &mut self.only_problems);
                ui.label(egui::RichText::new(trf("只看有问题的（{}）", &[&problems])).color(text_dim()));
            });
            ui.add_space(2.0);

            let footer_h = 34.0;
            let list_h = ui.available_height() - footer_h - 6.0;
            // 两个滚动区域必须各有自己的名字（id_salt），否则会被当成同一个，滚轮只会滚右边
            egui::ScrollArea::vertical().id_salt("shortcut_list").max_height(list_h).auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let mut clicked = None;
                let mut shown = 0;
                // 选中的高亮条先占个位置（画在每一行下面），等知道选中行在哪之后再填上，这样它可以滑过去
                let highlight = ui.painter().add(egui::Shape::Noop);
                let origin = ui.cursor().top();
                let mut selected_rect = None;
                for item in &self.items {
                    let bad = matches!(item.sc.status, Status::IconMissing | Status::TargetMissing);
                    if self.only_problems && !bad {
                        continue;
                    }
                    shown += 1;
                    let selected = self.selected.as_ref() == Some(&item.sc.path);
                    let resp = list_row(ui, item, selected);
                    if selected {
                        selected_rect = Some(resp.rect);
                    }
                    if resp.clicked() {
                        clicked = Some(item.sc.path.clone());
                    }
                }
                if shown == 0 {
                    ui.add_space(30.0);
                    ui.vertical_centered(|ui| {
                        let text = if self.scanning {
                            tr("正在读取桌面…")
                        } else if self.only_problems {
                            tr("没有发现有问题的快捷方式 🎉")
                        } else {
                            tr("桌面上没有快捷方式")
                        };
                        ui.label(egui::RichText::new(text).color(text_faint()));
                    });
                }
                if let Some(r) = selected_rect {
                    let y = ui.ctx().animate_value_with_time(Id::unique("list_highlight"), r.top() - origin, 0.16);
                    let r = Rect::from_min_size(pos2(r.left(), origin + y), r.size());
                    ui.painter().set(
                        highlight,
                        egui::epaint::RectShape::new(r, CornerRadius::same(9), chip_on(), Stroke::new(1.0, chip_on_border()), egui::StrokeKind::Inside),
                    );
                }
                if let Some(p) = clicked {
                    if self.selected.as_ref() != Some(&p) {
                        self.selected = Some(p);
                        self.selected_at = self.now();
                    }
                }
            });

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if icon_button(ui, Some(Icon::Plus), tr("选择其他快捷方式…"), false)
                    .on_hover_text(tr("比如开始菜单、任务栏里的快捷方式（也可以直接拖进窗口）"))
                    .clicked()
                {
                    if let Some(p) = shell::pick_file(tr("选择一个快捷方式"), &[(tr("快捷方式"), "*.lnk;*.url")], true) {
                        self.open_shortcut(p);
                    }
                }
            });
        });
    }

    /// 右边：选中的快捷方式详情 + 换图标
    fn detail_card(&mut self, ui: &mut egui::Ui, w: f32, h: f32) {
        card().inner_margin(Margin::same(18)).show(ui, |ui| {
            ui.set_width(w - 38.0);
            ui.set_height(h - 38.0);
            if self.selected_item().is_none() {
                self.empty_detail(ui);
                return;
            }
            // 换了选中的快捷方式时，右边内容淡入
            let t = ((self.now() - self.selected_at) / 0.18) as f32;
            if t < 1.0 {
                ui.ctx().request_repaint();
                ui.set_opacity(ease_out(t));
            }
            // 窗口很矮时内容放不下，可以上下滚动
            egui::ScrollArea::vertical().id_salt("detail").auto_shrink([false, false]).show(ui, |ui| self.detail_body(ui));
        });
    }

    fn detail_body(&mut self, ui: &mut egui::Ui) {
        {
            let Some(item) = self.selected_item() else { return };
            let sc = item.sc.clone();
            let tex = item.tex.clone();

            // 头部：现在的图标 + 名字 + 状态
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
                ui.painter().rect_filled(r, CornerRadius::same(12), shade(0.2));
                if let Some(t) = &tex {
                    ui.painter().image(t.id(), r.shrink(8.0), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.label(egui::RichText::new(short(&sc.name, 30)).font(serif(19.0)).color(text()));
                    let target = if sc.target.is_empty() { tr("（系统特殊快捷方式）").to_string() } else { sc.target.clone() };
                    ui.label(egui::RichText::new(short_path(&target, 60)).color(text_faint()).size(12.0))
                        .on_hover_text(&target);
                    let (color, text) = status_text(&sc);
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(8.0, 14.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 3.5, color);
                        ui.add(egui::Label::new(egui::RichText::new(text).color(text_dim()).size(12.5)).wrap());
                    });
                });
            });

            // 快捷操作
            ui.horizontal_wrapped(|ui| {
                if sc.can_use_target_icon()
                    && icon_button(ui, Some(Icon::Check), tr("改用程序自带的图标"), false)
                        .on_hover_text(tr("不再使用另外指定的图标文件，直接显示程序本身的图标"))
                        .clicked()
                {
                    match shell::use_target_icon(&sc) {
                        Ok(()) => {
                            self.toast(tr("已改用程序自带的图标"), ok());
                            self.rescan();
                        }
                        Err(e) => self.toast(e, danger()),
                    }
                }
                if shell::has_backup(&sc.path)
                    && icon_button(ui, Some(Icon::Undo), tr("恢复原来的图标"), false)
                        .on_hover_text(tr("变回第一次用本软件修改之前的样子"))
                        .clicked()
                {
                    match shell::restore(&sc) {
                        Ok(()) => {
                            self.toast(tr("已恢复原来的图标"), ok());
                            self.rescan();
                        }
                        Err(e) => self.toast(e, danger()),
                    }
                }
                if icon_button(ui, Some(Icon::Folder), tr("打开所在位置"), false).clicked() {
                    shell::show_in_folder(&sc.path);
                }
            });

            ui.add_space(4.0);
            ui.separator();
            ui.add_space(2.0);
            ui.label(egui::RichText::new(tr("换成自己的图片")).font(serif(17.0)).color(text()));

            self.drop_zone(ui);

            if self.picked.is_some() {
                ui.horizontal(|ui| {
                    let mut fit = self.style.fit;
                    if segmented(ui, "fit", &mut fit, &[(Fit::Contain, tr("完整显示")), (Fit::Cover, tr("裁剪填满"))]) {
                        self.style.fit = fit;
                        self.restyle();
                    }
                    ui.add_space(12.0);
                    if toggle(ui, &mut self.style.rounded).changed() {
                        self.restyle();
                    }
                    ui.label(egui::RichText::new(tr("圆角")).color(text_dim()));
                });
                self.style_extras(ui);
            }

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let ready = self.picked.is_some();
                if primary_button(ui, Some(Icon::Check), tr("换上这个图标"), ready).clicked() {
                    self.apply_picked();
                }
                if ready && icon_button(ui, None, tr("取消"), false).clicked() {
                    self.picked = None;
                }
            });
            if sc.public {
                ui.label(
                    egui::RichText::new(tr("这是所有用户共享的快捷方式，修改可能需要右键本软件 →「以管理员身份运行」"))
                        .color(text_faint())
                        .size(12.0),
                );
            }
        }
    }

    /// 底色、留白、投影
    fn style_extras(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(tr("底色")).color(text_dim()));
            ui.add_space(4.0);
            // 透明 + 几个常用色
            const PRESETS: [[u8; 3]; 5] =
                [[0xFF, 0xFF, 0xFF], [0x26, 0x26, 0x24], [0xD9, 0x77, 0x57], [0x3B, 0x82, 0xF6], [0x4C, 0xA8, 0x6A]];
            if swatch(ui, None, self.style.background.is_none()).on_hover_text(tr("透明")).clicked() {
                self.style.background = None;
                changed = true;
            }
            for c in PRESETS {
                if swatch(ui, Some(c), self.style.background == Some(c)).clicked() {
                    self.style.background = Some(c);
                    changed = true;
                }
            }
            // 自定义颜色：点开是调色板
            let custom_on = self.style.background.is_some_and(|c| !PRESETS.contains(&c));
            let resp = ui.color_edit_button_srgb(&mut self.custom_bg).on_hover_text(tr("自定义颜色"));
            if custom_on {
                ui.painter().rect_stroke(resp.rect.expand(2.5), CornerRadius::same(6), Stroke::new(2.0, accent()), egui::StrokeKind::Middle);
            }
            if resp.changed() || (resp.clicked() && !custom_on) {
                self.style.background = Some(self.custom_bg);
                changed = true;
            }
        });
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(tr("边距")).color(text_dim()));
            let mut pct = (self.style.padding * 100.0).round();
            ui.spacing_mut().slider_width = 150.0;
            if ui.add(egui::Slider::new(&mut pct, 0.0..=25.0).step_by(1.0).suffix("%")).changed() {
                self.style.padding = pct / 100.0;
                changed = true;
            }
            ui.add_space(12.0);
            if toggle(ui, &mut self.style.shadow).changed() {
                changed = true;
            }
            ui.label(egui::RichText::new(tr("阴影")).color(text_dim()));
        });
        if changed {
            self.restyle();
        }
    }

    fn empty_detail(&self, ui: &mut egui::Ui) {
        ui.add_space(ui.available_height() * 0.28);
        ui.vertical_centered(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
            ui.painter().rect_filled(r, CornerRadius::same(16), alpha(accent(), 0.14));
            icon(ui.painter(), r.center(), 30.0, Icon::Image, accent());
            ui.add_space(8.0);
            ui.label(egui::RichText::new(tr("在左边选一个快捷方式")).font(serif(18.0)).color(text()));
            ui.label(egui::RichText::new(tr("红点 = 图标文件丢了，黄点 = 程序已经不在了")).color(text_faint()));
            ui.label(egui::RichText::new(tr("也可以直接把快捷方式或图片拖进这个窗口")).color(text_faint()));
        });
    }

    /// 放图片的区域：没有图片时是虚线框，有图片时显示预览
    fn drop_zone(&mut self, ui: &mut egui::Ui) {
        let w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 164.0), Sense::CLICK);
        let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(14), lerp_color(shade(0.18), shade(0.28), hover));

        match &self.picked {
            None => {
                dashed_rect(painter, rect.shrink(1.0), lerp_color(border(), accent(), hover));
                let c = rect.center();
                icon(painter, pos2(c.x, c.y - 26.0), 30.0, Icon::Image, lerp_color(text_dim(), accent(), hover));
                painter.text(pos2(c.x, c.y + 12.0), Align2::CENTER_CENTER, tr("把图片拖到这里"), FontId::proportional(15.0), text());
                painter.text(
                    pos2(c.x, c.y + 34.0),
                    Align2::CENTER_CENTER,
                    tr("或者点击选择图片 · PNG / JPG / WebP / BMP / ICO"),
                    FontId::proportional(12.0),
                    text_faint(),
                );
            }
            Some(p) => {
                // 左边大预览（棋盘格背景，透明的地方看得出来）
                let big = Rect::from_min_size(pos2(rect.left() + 16.0, rect.top() + 16.0), vec2(132.0, 132.0));
                checker(painter, big);
                painter.image(p.big.id(), big, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                // 右边：桌面上实际看到的大小
                let mut x = big.right() + 28.0;
                let base = big.center().y + 8.0;
                painter.text(
                    pos2(x, big.top() + 8.0),
                    Align2::LEFT_TOP,
                    tr("实际大小"),
                    FontId::proportional(12.0),
                    text_faint(),
                );
                for (s, t) in &p.small {
                    let sz = *s as f32 / ui.ctx().pixels_per_point(); // 真实像素大小，不受屏幕缩放影响
                    let r = Rect::from_min_size(pos2(x, base - sz / 2.0), vec2(sz, sz));
                    painter.image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    painter.text(pos2(r.center().x, base + 24.0), Align2::CENTER_CENTER, format!("{s}"), FontId::proportional(11.0), text_faint());
                    x += sz + 24.0;
                }
                let name = p.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                painter.text(
                    pos2(big.right() + 28.0, big.bottom() - 4.0),
                    Align2::LEFT_BOTTOM,
                    trf("{} · 点击换一张", &[&short(&name, 28)]),
                    FontId::proportional(12.0),
                    lerp_color(text_faint(), accent(), hover),
                );
            }
        }

        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            let filters = [(tr("图片"), "*.png;*.jpg;*.jpeg;*.webp;*.bmp;*.ico"), (tr("所有文件"), "*.*")];
            if let Some(path) = shell::pick_file(tr("选择一张图片"), &filters, false) {
                self.pick_image(path);
            }
        }
    }

    /// 从外面拖文件进窗口时，整个窗口盖一层提示
    fn drop_overlay(&self, ctx: &egui::Context) {
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let t = ctx.animate_bool_with_time(Id::unique("drop_overlay"), hovering, 0.12);
        if t <= 0.0 {
            return;
        }
        let screen = ctx.content_rect();
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("drop_layer")));
        painter.rect_filled(screen, CornerRadius::ZERO, alpha(shade(0.67), t));
        let r = screen.shrink(18.0);
        dashed_rect(&painter, r, alpha(accent(), t));
        icon(&painter, pos2(r.center().x, r.center().y - 24.0), 40.0, Icon::Image, alpha(accent(), t));
        painter.text(
            pos2(r.center().x, r.center().y + 22.0),
            Align2::CENTER_CENTER,
            tr("松开鼠标：图片会用作新图标，快捷方式会被选中"),
            FontId::proportional(16.0),
            alpha(text(), t),
        );
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if self.show_settings {
            self.settings_dialog(ctx);
        }
        if self.confirm_rebuild {
            let modal = show_modal(ctx, Id::unique("confirm_rebuild"), |ui| {
                    ui.set_width(380.0);
                    ui.spacing_mut().item_spacing.y = 8.0;
                    ui.label(egui::RichText::new(tr("彻底重建图标缓存")).font(serif(19.0)).color(text()));
                    ui.label(egui::RichText::new(tr("接下来大约 5 秒：")).color(text_dim()));
                    for line in [
                        tr("· 桌面和任务栏会暂时消失，然后自动回来"),
                        tr("· 已经打开的文件夹窗口会被关掉"),
                        tr("· 不会删除你的任何文件，只清掉 Windows 自己存的图标缓存"),
                    ] {
                        ui.label(egui::RichText::new(line).color(text_dim()));
                    }
                    ui.label(egui::RichText::new(tr("建议先保存好正在资源管理器里进行的复制、移动。")).color(text_faint()).size(12.5));
                    ui.add_space(6.0);
                    let mut go = false;
                    ui.horizontal(|ui| {
                        if primary_button(ui, Some(Icon::Wand), tr("开始重建"), true).clicked() {
                            go = true;
                        }
                        if icon_button(ui, None, tr("取消"), false).clicked() {
                            self.confirm_rebuild = false;
                        }
                    });
                    go
                });
            if modal.inner {
                self.confirm_rebuild = false;
                self.full_rebuild();
            } else if modal.should_close() {
                self.confirm_rebuild = false;
            }
        }

        if self.busy == Busy::Rebuilding {
            show_modal(ctx, Id::unique("rebuilding"), |ui| {
                    ui.set_width(320.0);
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().size(18.0).color(accent()));
                        ui.label(egui::RichText::new(tr("正在重建图标缓存…")).font(serif(17.0)).color(text()));
                    });
                    ui.label(egui::RichText::new(tr("桌面会闪一下，请稍等，不要关掉本软件")).color(text_dim()));
                });
        }

        if let Some(text) = self.alert.clone() {
            let modal = show_modal(ctx, Id::unique("alert"), |ui| {
                    ui.set_width(380.0);
                    ui.label(egui::RichText::new(tr("需要你手动处理一下")).font(serif(18.0)).color(theme::text()));
                    ui.label(egui::RichText::new(&text).color(text_dim()));
                    ui.add_space(6.0);
                    primary_button(ui, None, tr("知道了"), true).clicked()
                });
            if modal.inner || modal.should_close() {
                self.alert = None;
            }
        }
    }

    /// 齿轮按钮打开的设置：主题 + 关于
    fn settings_dialog(&mut self, ctx: &egui::Context) {
        let mut pref = self.theme_pref;
        let mut lang = self.lang;
        let modal = show_modal(ctx, Id::unique("settings"), |ui| {
                ui.set_width(420.0);
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.label(egui::RichText::new(tr("设置")).font(serif(20.0)).color(text()));
                ui.add_space(2.0);
                // 两行左边的名字一样宽，右边的选项才能对齐
                let label_w = [tr("外观"), tr("语言")]
                    .iter()
                    .map(|t| ui.painter().layout_no_wrap(t.to_string(), FontId::proportional(13.5), text()).size().x)
                    .fold(0.0f32, f32::max);
                let row_label = |ui: &mut egui::Ui, t: &str| {
                    ui.allocate_ui_with_layout(vec2(label_w, 30.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(t).color(text_dim()));
                    });
                };
                ui.horizontal(|ui| {
                    row_label(ui, tr("外观"));
                    ui.add_space(12.0);
                    segmented(ui, "theme", &mut pref, &[(ThemePref::System, tr("跟随系统")), (ThemePref::Light, tr("浅色")), (ThemePref::Dark, tr("深色"))]);
                });
                ui.horizontal(|ui| {
                    row_label(ui, tr("语言"));
                    ui.add_space(12.0);
                    let opts: Vec<(Lang, &str)> = Lang::ALL.iter().map(|l| (*l, l.name())).collect();
                    segmented(ui, "lang", &mut lang, &opts);
                });

                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);

                // 关于
                ui.horizontal(|ui| {
                    if let Some(t) = &self.app_icon {
                        let (r, _) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::hover());
                        ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(egui::RichText::new("Mend").font(serif(19.0)).color(text()));
                        ui.label(egui::RichText::new(trf("版本 {}", &[&env!("CARGO_PKG_VERSION")])).color(text_faint()).size(12.5));
                    });
                });
                ui.label(
                    egui::RichText::new(tr("修复空白的桌面图标，或者把任意图片换成快捷方式的图标。完全离线运行，不收集任何信息。"))
                        .color(text_dim()),
                );
                ui.label(
                    egui::RichText::new(
                        tr("开源许可：GPL-3.0。可以免费使用、修改和转发；转发或修改后再发布的版本，必须同样公开源代码，并保留原作者信息。"),
                    )
                    .color(text_dim()),
                );
                ui.label(
                    egui::RichText::new(tr("本软件永久免费。如果你是花钱买到的，说明被人倒卖了，请到下面的官方地址免费下载。"))
                        .color(warn()),
                );
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(tr("官方地址")).color(text_faint()));
                    let link = ui
                        .add(egui::Label::new(egui::RichText::new(REPO_URL.trim_start_matches("https://")).color(accent())).sense(Sense::CLICK))
                        .on_hover_text(tr("用浏览器打开"))
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if link.hovered() {
                        let r = link.rect;
                        ui.painter().hline(r.left()..=r.right(), r.bottom(), Stroke::new(1.0, accent()));
                    }
                    if link.clicked() {
                        shell::open_url(REPO_URL);
                    }
                });
                ui.label(egui::RichText::new("© 2026 Finalitys").color(text_faint()).size(12.0));
                ui.add_space(6.0);
                primary_button(ui, None, tr("完成"), true).clicked()
            });
        if lang != self.lang {
            self.set_lang(lang);
        }
        if pref != self.theme_pref {
            self.set_theme_pref(pref);
        }
        if modal.inner || modal.should_close() {
            self.show_settings = false;
        }
    }

    fn draw_toasts(&mut self, ctx: &egui::Context) {
        let now = self.now();
        const LIFE: f64 = 3.2;
        self.toasts.retain(|t| now - t.born < LIFE);
        if self.toasts.is_empty() {
            return;
        }
        ctx.request_repaint();
        let screen = ctx.content_rect();
        let mut y = screen.bottom() - 28.0;
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("toasts")));
        for t in self.toasts.iter().rev() {
            let age = (now - t.born) as f32;
            let a = ease_out(age / 0.2).min(ease_out((LIFE as f32 - age) / 0.3));
            let galley = painter.layout_no_wrap(t.text.clone(), FontId::proportional(13.5), alpha(text(), a));
            let size = vec2(galley.size().x + 44.0, 40.0);
            let rect = Rect::from_min_size(pos2(screen.center().x - size.x / 2.0, y - size.y + (1.0 - a) * 12.0), size);
            painter.rect(rect, CornerRadius::same(10), alpha(card_hi(), a), Stroke::new(1.0, alpha(border(), a)), egui::StrokeKind::Inside);
            painter.circle_filled(pos2(rect.left() + 18.0, rect.center().y), 4.0, alpha(t.color, a));
            painter.galley(pos2(rect.left() + 32.0, rect.center().y - galley.size().y / 2.0), galley, alpha(text(), a));
            y -= size.y + 8.0;
        }
    }
}

// ---------------- 小工具 ----------------

/// 列表里的一行：图标、名字、状态点
fn list_row(ui: &mut egui::Ui, item: &Item, selected: bool) -> egui::Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 44.0), Sense::CLICK);
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.1);
    let painter = ui.painter();
    // 选中的高亮条由列表统一画（会滑动），这里只管鼠标悬停
    if !selected && hover > 0.0 {
        painter.rect_filled(rect, CornerRadius::same(9), tint(0.04 * hover));
    }
    let ir = Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), vec2(28.0, 28.0));
    match &item.tex {
        Some(t) => {
            painter.image(t.id(), ir, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        None => {
            painter.rect_stroke(ir, CornerRadius::same(5), Stroke::new(1.0, border()), egui::StrokeKind::Inside);
        }
    }
    let (color, _) = status_text(&item.sc);
    let show_dot = item.sc.status != Status::Ok;
    let right = if show_dot { rect.right() - 28.0 } else { rect.right() - 10.0 };
    let name = fit_text(painter, &item.sc.name, FontId::proportional(13.5), right - (ir.right() + 12.0));
    painter.text(pos2(ir.right() + 12.0, rect.center().y), Align2::LEFT_CENTER, name, FontId::proportional(13.5), text());
    if show_dot {
        painter.circle_filled(pos2(rect.right() - 16.0, rect.center().y), 4.0, color);
    }
    let tip = status_text(&item.sc).1;
    resp.on_hover_text(format!("{}\n{tip}", item.sc.name)).on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn status_text(sc: &Shortcut) -> (Color32, String) {
    match sc.status {
        Status::IconMissing => (danger(), tr("图标文件丢失了，所以显示成白色。换一张图片就能修好").into()),
        Status::TargetMissing => (warn(), tr("它指向的程序已经不存在了，双击也打不开（可能卸载过或者搬了位置）").into()),
        Status::Custom => (accent(), tr("用本软件换过图标").into()),
        Status::Ok => {
            let what = if sc.kind == Kind::Url { tr("网址 / 游戏快捷方式") } else { tr("快捷方式") };
            (ok(), trf("{}，看起来正常", &[&what]))
        }
    }
}

/// 对话框：出现时从 94% 放大到 100%，后面的遮罩同时淡入
fn show_modal<T>(ctx: &egui::Context, id: Id, content: impl FnOnce(&mut egui::Ui) -> T) -> egui::ModalResponse<T> {
    // 记下这个对话框上一帧有没有显示；隔了一帧以上再出现，就重新播放动画
    let frame = ctx.cumulative_frame_nr();
    let now = ctx.input(|i| i.time);
    let key = id.with("pop");
    let start = ctx.data_mut(|d| {
        let (last, start) = d.get_temp::<(u64, f64)>(key).unwrap_or((0, now));
        let start = if last + 1 < frame { now } else { start };
        d.insert_temp(key, (frame, start));
        start
    });
    let t = ((now - start) / 0.18) as f32;
    if t < 1.0 {
        ctx.request_repaint();
    }
    let t = ease_out(t);
    let screen = ctx.content_rect();
    // 遮罩自己画在对话框下面一层，这样对话框缩放时遮罩不会跟着缩
    ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, id.with("backdrop")))
        .rect_filled(screen, CornerRadius::ZERO, alpha(backdrop(), t));
    let s = 0.94 + 0.06 * t;
    let c = screen.center().to_vec2();
    ctx.set_transform_layer(
        egui::LayerId::new(egui::Order::Foreground, id),
        egui::emath::TSTransform { scaling: s, translation: c * (1.0 - s) },
    );
    egui::Modal::new(id)
        .backdrop_color(Color32::TRANSPARENT)
        .frame(card().inner_margin(Margin::same(22)))
        .show(ctx, content)
}

/// 颜色小圆点（选底色用）。color 为 None 时画成棋盘格，表示透明
fn swatch(ui: &mut egui::Ui, color: Option<[u8; 3]>, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::CLICK);
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.1);
    let sel = ui.ctx().animate_bool_with_time(resp.id.with("sel"), selected, 0.15);
    let painter = ui.painter();
    let c = rect.center();
    let r = 9.0 + hover * 1.0;
    match color {
        Some([red, g, b]) => {
            painter.circle_filled(c, r, Color32::from_rgb(red, g, b));
        }
        None => {
            // 透明：四格棋盘
            let (a, b) = checker_colors();
            painter.circle_filled(c, r, a);
            for (dx, dy) in [(-1.0, -1.0), (1.0, 1.0)] {
                let q = Rect::from_two_pos(c, c + vec2(dx * r * 0.7, dy * r * 0.7));
                painter.rect_filled(q, CornerRadius::ZERO, b);
            }
        }
    }
    painter.circle_stroke(c, r, Stroke::new(1.0, border()));
    if sel > 0.0 {
        painter.circle_stroke(c, r + 3.0, Stroke::new(2.0, alpha(accent(), sel)));
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// 太长的文字截断，末尾加"…"
fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n).collect::<String>()) }
}

/// 太长的路径保留开头和结尾
fn short_path(s: &str, n: usize) -> String {
    let len = s.chars().count();
    if len <= n {
        return s.to_string();
    }
    let head: String = s.chars().take(n / 3).collect();
    let tail: String = s.chars().skip(len - n * 2 / 3).collect();
    format!("{head}…{tail}")
}

/// 按像素宽度截断文字
fn fit_text(painter: &egui::Painter, s: &str, font: FontId, max_w: f32) -> String {
    if painter.layout_no_wrap(s.to_string(), font.clone(), text()).size().x <= max_w {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    let mut n = chars.len();
    while n > 1 {
        n -= 1;
        let t: String = chars[..n].iter().collect::<String>() + "…";
        if painter.layout_no_wrap(t.clone(), font.clone(), text()).size().x <= max_w {
            return t;
        }
    }
    "…".into()
}

/// 虚线圆角框（简单起见四条边用虚线，四个角用实线圆弧）
fn dashed_rect(painter: &egui::Painter, r: Rect, color: Color32) {
    let st = Stroke::new(1.5, color);
    let rad = 14.0;
    let (dash, gap) = (7.0, 5.0);
    let edges = [
        (pos2(r.left() + rad, r.top()), pos2(r.right() - rad, r.top())),
        (pos2(r.left() + rad, r.bottom()), pos2(r.right() - rad, r.bottom())),
        (pos2(r.left(), r.top() + rad), pos2(r.left(), r.bottom() - rad)),
        (pos2(r.right(), r.top() + rad), pos2(r.right(), r.bottom() - rad)),
    ];
    for (a, b) in edges {
        painter.extend(egui::Shape::dashed_line(&[a, b], st, dash, gap));
    }
    let corners = [
        (pos2(r.left() + rad, r.top() + rad), std::f32::consts::PI),
        (pos2(r.right() - rad, r.top() + rad), -std::f32::consts::FRAC_PI_2),
        (pos2(r.right() - rad, r.bottom() - rad), 0.0),
        (pos2(r.left() + rad, r.bottom() - rad), std::f32::consts::FRAC_PI_2),
    ];
    for (c, start) in corners {
        let pts: Vec<_> = (0..=8)
            .map(|i| {
                let a = start + std::f32::consts::FRAC_PI_2 * i as f32 / 8.0;
                pos2(c.x + a.cos() * rad, c.y + a.sin() * rad)
            })
            .collect();
        painter.line(pts, st);
    }
}

/// 棋盘格背景：让透明的地方看得出来
fn checker(painter: &egui::Painter, r: Rect) {
    painter.rect_filled(r, CornerRadius::same(6), checker_colors().0);
    let n = 8;
    let s = r.width() / n as f32;
    for y in 0..n {
        for x in 0..n {
            if (x + y) % 2 == 0 {
                let cell = Rect::from_min_size(pos2(r.left() + x as f32 * s, r.top() + y as f32 * s), vec2(s, s));
                painter.rect_filled(cell, CornerRadius::ZERO, checker_colors().1);
            }
        }
    }
}
