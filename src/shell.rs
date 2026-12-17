//! 和 Windows 打交道的部分：读写快捷方式、取图标图片、刷新/重建图标缓存、选择文件对话框。
//!
//! 快捷方式有两种：
//! - `.lnk`：普通程序的快捷方式，图标位置存在文件里，要用 Windows 的 ShellLink 接口读写
//! - `.url`：网址快捷方式（Steam 游戏的桌面图标就是这种），其实是个文本文件，里面有一行 `IconFile=...`
//!
//! Steam 游戏图标变白，十有八九是 `IconFile` 指向的 .ico 被删了。

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::i18n::{tr, trf};

use windows::Win32::Foundation::{HWND, LPARAM, SIZE};
use windows::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, GetObjectW, HBITMAP,
    HGDIOBJ, ReleaseDC,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile,
    STGM_READ, STGM_READWRITE,
};
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::System::WindowsProgramming::{GetPrivateProfileStringW, WritePrivateProfileStringW};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_PublicDesktop, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM,
    FOS_NODEREFERENCELINKS, FileOpenDialog, IFileOpenDialog, IShellItemImageFactory, IShellLinkW, KF_FLAG_DEFAULT,
    SHCNE_ASSOCCHANGED, SHCNE_UPDATEITEM, SHCNF_FLUSH, SHCNF_IDLIST, SHCNF_PATHW, SHChangeNotify,
    SHCreateItemFromParsingName, SHGetKnownFolderPath, SIGDN_FILESYSPATH, SIIGBF_ICONONLY, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId};
use windows::core::{BOOL, GUID, HSTRING, Interface, PCWSTR, w};

/// 后台命令不弹出黑色窗口
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Lnk,
    Url,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Status {
    Ok,
    /// 指定的图标文件不存在了 → 图标会变白
    IconMissing,
    /// 快捷方式指向的程序不存在了
    TargetMissing,
    /// 用本软件换过图标
    Custom,
}

#[derive(Clone)]
pub struct Shortcut {
    /// 快捷方式文件本身
    pub path: PathBuf,
    /// 显示的名字（文件名去掉扩展名）
    pub name: String,
    pub kind: Kind,
    /// 指向哪里（程序路径或网址）
    pub target: String,
    /// 图标文件位置（已经把 %SystemRoot% 这种变量展开了），空 = 用程序自带的图标
    pub icon_path: String,
    pub icon_index: i32,
    /// 在"公用桌面"里（所有用户共享，改它需要管理员权限）
    pub public: bool,
    pub status: Status,
    /// 现在 Windows 实际显示的图标：(宽, 高, 预乘透明度的 RGBA)
    pub image: Option<(usize, usize, Vec<u8>)>,
}

impl Shortcut {
    /// 能不能"改用程序自带的图标"：普通快捷方式、程序还在、而且现在用的是别的图标文件
    pub fn can_use_target_icon(&self) -> bool {
        self.kind == Kind::Lnk && !self.icon_path.is_empty() && is_local_path(&self.target) && Path::new(&self.target).exists()
    }
}

// ---------------- 基础工具 ----------------

/// 每个线程用 COM 之前要先初始化一次（重复调用没关系）
fn com_init() {
    // SAFETY: 只是初始化 COM，参数都合法
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
}

fn known_folder(id: &GUID) -> Option<PathBuf> {
    // SAFETY: 返回的字符串用 CoTaskMemFree 释放
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const c_void));
        s.map(PathBuf::from)
    }
}

/// 把 "%SystemRoot%\\a.ico" 这种写法展开成真实路径
pub fn expand_env(s: &str) -> String {
    if !s.contains('%') {
        return s.to_string();
    }
    let src = HSTRING::from(s);
    let mut buf = vec![0u16; 2048];
    // SAFETY: 缓冲区足够大，返回值是写入的长度（含结尾 0）
    let n = unsafe { ExpandEnvironmentStringsW(&src, Some(&mut buf)) } as usize;
    if n == 0 || n > buf.len() {
        return s.to_string();
    }
    String::from_utf16_lossy(&buf[..n - 1])
}

fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// 像不像本机的文件路径（C:\... 或 \\server\...），网址、steam:// 之类不算
fn is_local_path(s: &str) -> bool {
    let b = s.as_bytes();
    (b.len() > 2 && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')) || s.starts_with("\\\\")
}

fn local_app_data() -> PathBuf {
    known_folder(&FOLDERID_LocalAppData)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
        .unwrap_or_else(std::env::temp_dir)
}

/// 本软件存数据的文件夹：%LOCALAPPDATA%\Mend
pub fn data_dir() -> PathBuf {
    local_app_data().join("Mend")
}

/// 改名前（叫"图标医生"时）用的数据文件夹
fn old_data_dir() -> PathBuf {
    local_app_data().join("IconDoctor")
}

/// 从旧名字的数据文件夹搬家到新的，并把用着旧图标路径的快捷方式改过来。
/// 顺序很重要：先复制 → 再改快捷方式 → 全部成功才删旧文件夹，
/// 中途出错时旧文件还在，桌面图标不会变白。返回改了几个快捷方式。
pub fn migrate_old_data() -> usize {
    com_init();
    let (old, new) = (old_data_dir(), data_dir());
    if !old.exists() || new.exists() {
        return 0;
    }
    // 1. 复制（只有两层：backups.txt 和 icons\*.ico）
    let copy = || -> std::io::Result<()> {
        std::fs::create_dir_all(new.join("icons"))?;
        for e in std::fs::read_dir(&old)?.flatten() {
            if e.path().is_file() {
                std::fs::copy(e.path(), new.join(e.file_name()))?;
            }
        }
        if let Ok(rd) = std::fs::read_dir(old.join("icons")) {
            for e in rd.flatten() {
                std::fs::copy(e.path(), new.join("icons").join(e.file_name()))?;
            }
        }
        Ok(())
    };
    if copy().is_err() {
        let _ = std::fs::remove_dir_all(&new); // 复制失败就当没搬过，下次再试
        return 0;
    }
    // 2. 改快捷方式：所有改过图标的快捷方式都记在备份里
    let old_str = old.to_string_lossy().into_owned();
    let old_prefix = old_str.to_lowercase();
    let (mut moved, mut failed) = (0, 0);
    for (sc_path, ..) in backups() {
        let Some(sc) = read(Path::new(&sc_path)) else { continue };
        if !sc.icon_path.to_lowercase().starts_with(&old_prefix) {
            continue;
        }
        let new_icon = format!("{}{}", new.to_string_lossy(), &sc.icon_path[old_str.len()..]);
        match write_icon(&sc.path, sc.kind, &new_icon, sc.icon_index) {
            Ok(()) => moved += 1,
            Err(_) => failed += 1,
        }
    }
    // 3. 全部改好了才删旧的
    if failed == 0 {
        let _ = std::fs::remove_dir_all(&old);
    }
    moved
}

/// 生成的 .ico 放这里。不放临时文件夹，否则被系统清理后图标又会变白。
pub fn icons_dir() -> PathBuf {
    data_dir().join("icons")
}

fn is_ours(icon_path: &str) -> bool {
    !icon_path.is_empty() && Path::new(icon_path).starts_with(icons_dir())
}

fn win_err(e: &windows::core::Error) -> String {
    if e.code().0 as u32 == 0x8007_0005 {
        tr("没有权限修改这个快捷方式（如果它在「所有用户共享」的桌面上，需要用管理员身份运行本软件）").into()
    } else {
        trf("Windows 返回错误：{}", &[&e.message()])
    }
}

// ---------------- 读取快捷方式 ----------------

/// 演示模式：用一个普通文件夹代替桌面（拍宣传截图用，不会露出真实桌面上的东西）
static DEMO_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

pub fn set_demo_dir(dir: PathBuf) {
    let _ = DEMO_DIR.set(dir);
}

/// 桌面文件夹：(路径, 是不是公用桌面)
pub fn desktop_dirs() -> Vec<(PathBuf, bool)> {
    if let Some(dir) = DEMO_DIR.get() {
        return vec![(dir.clone(), false)];
    }
    let mut v = Vec::new();
    if let Some(p) = known_folder(&FOLDERID_Desktop) {
        v.push((p, false));
    }
    if let Some(p) = known_folder(&FOLDERID_PublicDesktop) {
        v.push((p, true));
    }
    v
}

/// 扫描桌面上所有的快捷方式（在后台线程里调用）
pub fn scan() -> Vec<Shortcut> {
    com_init();
    let mut out = Vec::new();
    for (dir, public) in desktop_dirs() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            let path = entry.path();
            if let Some(mut sc) = read(&path) {
                sc.public = public;
                out.push(sc);
            }
        }
    }
    out.sort_by_key(|s| s.name.to_lowercase());
    out
}

/// 读一个快捷方式文件。不是 .lnk / .url 就返回 None。
pub fn read(path: &Path) -> Option<Shortcut> {
    com_init();
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    let kind = match ext.as_str() {
        "lnk" => Kind::Lnk,
        "url" => Kind::Url,
        _ => return None,
    };
    let (target, raw_icon, icon_index) = match kind {
        Kind::Lnk => read_lnk(path)?,
        Kind::Url => read_url(path),
    };
    let icon_path = expand_env(&raw_icon);
    let status = if !icon_path.is_empty() && !Path::new(&icon_path).exists() {
        Status::IconMissing
    } else if is_local_path(&target) && !Path::new(&target).exists() {
        Status::TargetMissing
    } else if is_ours(&icon_path) {
        Status::Custom
    } else {
        Status::Ok
    };
    let public = desktop_dirs().iter().any(|(d, p)| *p && path.starts_with(d));
    Some(Shortcut {
        path: path.to_path_buf(),
        name: path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
        kind,
        target,
        icon_path,
        icon_index,
        public,
        status,
        image: shell_image(path, 64),
    })
}

fn open_lnk(path: &Path, mode: windows::Win32::System::Com::STGM) -> windows::core::Result<(IShellLinkW, IPersistFile)> {
    // SAFETY: 标准的 ShellLink 用法
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let file: IPersistFile = link.cast()?;
        file.Load(&HSTRING::from(path.as_os_str()), mode)?;
        Ok((link, file))
    }
}

/// 返回 (指向的程序, 图标位置原文, 图标序号)
fn read_lnk(path: &Path) -> Option<(String, String, i32)> {
    let (link, _file) = open_lnk(path, STGM_READ).ok()?;
    let mut target = vec![0u16; 1024];
    let mut icon = vec![0u16; 1024];
    let mut index = 0i32;
    // SAFETY: 缓冲区都够大；有些特殊快捷方式（比如商店应用）取不到路径，失败就当空字符串
    unsafe {
        let _ = link.GetPath(&mut target, std::ptr::null_mut(), 0);
        let _ = link.GetIconLocation(&mut icon, &mut index);
    }
    Some((from_wide(&target), from_wide(&icon), index))
}

fn ini_get(path: &Path, key: PCWSTR) -> String {
    let mut buf = vec![0u16; 2048];
    let file = HSTRING::from(path.as_os_str());
    // SAFETY: 缓冲区够大，读不到就返回空字符串
    let n = unsafe { GetPrivateProfileStringW(w!("InternetShortcut"), key, w!(""), Some(&mut buf), &file) } as usize;
    String::from_utf16_lossy(&buf[..n.min(buf.len())])
}

fn read_url(path: &Path) -> (String, String, i32) {
    let target = ini_get(path, w!("URL"));
    let icon = ini_get(path, w!("IconFile"));
    let index = ini_get(path, w!("IconIndex")).trim().parse().unwrap_or(0);
    (target, icon, index)
}

/// 取 Windows 现在给这个文件显示的图标（和桌面上看到的一样）
pub fn shell_image(path: &Path, size: i32) -> Option<(usize, usize, Vec<u8>)> {
    // SAFETY: HBITMAP 用完就 DeleteObject；GetDIBits 的缓冲区大小和图片尺寸一致
    unsafe {
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(&HSTRING::from(path.to_string_lossy().replace('/', "\\")), None).ok()?;
        let hbm: HBITMAP = factory.GetImage(SIZE { cx: size, cy: size }, SIIGBF_ICONONLY).ok()?;
        let result = bitmap_to_rgba(hbm);
        let _ = DeleteObject(HGDIOBJ(hbm.0));
        result
    }
}

unsafe fn bitmap_to_rgba(hbm: HBITMAP) -> Option<(usize, usize, Vec<u8>)> {
    // SAFETY: 调用者保证 hbm 有效
    unsafe {
        let mut bm = BITMAP::default();
        if GetObjectW(HGDIOBJ(hbm.0), size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut c_void)) == 0 {
            return None;
        }
        let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
        if w <= 0 || h <= 0 || w > 1024 || h > 1024 {
            return None;
        }
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // 负数 = 从上往下存
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let dc = GetDC(None);
        let lines = GetDIBits(dc, hbm, 0, h as u32, Some(buf.as_mut_ptr() as *mut c_void), &mut info, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        if lines == 0 {
            return None;
        }
        // Windows 给的是 BGRA，换成 RGBA；完全没有透明度信息的老式图标，当作不透明
        let has_alpha = buf.chunks_exact(4).any(|p| p[3] != 0);
        for p in buf.chunks_exact_mut(4) {
            p.swap(0, 2);
            if !has_alpha {
                p[3] = 255;
            }
        }
        Some((w as usize, h as usize, buf))
    }
}

// ---------------- 修改图标 ----------------

/// 直接改快捷方式里记录的图标位置。icon 为空 = 用程序自带的图标。
fn write_icon(sc_path: &Path, kind: Kind, icon: &str, index: i32) -> Result<(), String> {
    match kind {
        Kind::Lnk => {
            let (link, file) = open_lnk(sc_path, STGM_READWRITE).map_err(|e| win_err(&e))?;
            // SAFETY: 标准用法；Save 传空文件名 = 存回原来的文件
            unsafe {
                link.SetIconLocation(&HSTRING::from(icon), index).map_err(|e| win_err(&e))?;
                file.Save(PCWSTR::null(), true).map_err(|e| win_err(&e))?;
            }
        }
        Kind::Url => {
            let file = HSTRING::from(sc_path.as_os_str());
            // SAFETY: 都是合法的字符串；传空值 = 删掉这一行
            unsafe {
                if icon.is_empty() {
                    WritePrivateProfileStringW(w!("InternetShortcut"), w!("IconFile"), PCWSTR::null(), &file)
                        .map_err(|e| win_err(&e))?;
                    let _ = WritePrivateProfileStringW(w!("InternetShortcut"), w!("IconIndex"), PCWSTR::null(), &file);
                } else {
                    WritePrivateProfileStringW(w!("InternetShortcut"), w!("IconFile"), &HSTRING::from(icon), &file)
                        .map_err(|e| win_err(&e))?;
                    WritePrivateProfileStringW(
                        w!("InternetShortcut"),
                        w!("IconIndex"),
                        &HSTRING::from(index.to_string()),
                        &file,
                    )
                    .map_err(|e| win_err(&e))?;
                }
            }
        }
    }
    notify_changed(sc_path);
    Ok(())
}

/// 告诉桌面"这个文件变了"，让它重新读图标
pub fn notify_changed(path: &Path) {
    let p = HSTRING::from(path.as_os_str());
    // SAFETY: 路径字符串在调用期间有效
    unsafe {
        SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW | SHCNF_FLUSH, Some(p.as_ptr() as *const c_void), None);
    }
}

// 备份：第一次改某个快捷方式前，把它原来的图标位置记下来，以后可以一键恢复。
// 文件格式：每行 "快捷方式路径<TAB>原图标位置<TAB>序号"

fn backup_file() -> PathBuf {
    data_dir().join("backups.txt")
}

fn backups() -> Vec<(String, String, i32)> {
    let text = std::fs::read_to_string(backup_file()).unwrap_or_default();
    text.lines()
        .filter_map(|l| {
            let mut it = l.split('\t');
            Some((it.next()?.to_string(), it.next()?.to_string(), it.next()?.parse().ok()?))
        })
        .collect()
}

fn save_backups(list: &[(String, String, i32)]) -> Result<(), String> {
    let text: String = list.iter().map(|(a, b, c)| format!("{a}\t{b}\t{c}\n")).collect();
    std::fs::create_dir_all(data_dir()).map_err(|e| trf("建不了数据文件夹：{}", &[&e]))?;
    std::fs::write(backup_file(), text).map_err(|e| trf("写不了备份文件：{}", &[&e]))
}

pub fn has_backup(sc_path: &Path) -> bool {
    let key = sc_path.to_string_lossy();
    backups().iter().any(|(p, ..)| *p == key)
}

/// 原图标位置（没展开变量的原文），用来备份
fn raw_icon(sc: &Shortcut) -> (String, i32) {
    match sc.kind {
        Kind::Lnk => read_lnk(&sc.path).map(|(_, i, n)| (i, n)).unwrap_or_default(),
        Kind::Url => {
            let (_, i, n) = read_url(&sc.path);
            (i, n)
        }
    }
}

/// 改图标的统一入口：先备份（只备份第一次的），再改，改成功后删掉不再使用的旧的自制图标
fn change_icon(sc: &Shortcut, icon: &str, index: i32) -> Result<(), String> {
    let key = sc.path.to_string_lossy().into_owned();
    let mut list = backups();
    if !list.iter().any(|(p, ..)| *p == key) {
        let (orig, idx) = raw_icon(sc);
        list.push((key, orig, idx));
        save_backups(&list)?;
    }
    write_icon(&sc.path, sc.kind, icon, index)?;
    if is_ours(&sc.icon_path) && sc.icon_path != icon {
        let _ = std::fs::remove_file(&sc.icon_path);
    }
    Ok(())
}

/// 把做好的 .ico 存起来，换到这个快捷方式上
pub fn apply_ico(sc: &Shortcut, ico: &[u8]) -> Result<(), String> {
    let dir = icons_dir();
    std::fs::create_dir_all(&dir).map_err(|e| trf("建不了图标文件夹：{}", &[&e]))?;
    // 文件名带上时间：每次都是新文件名，Windows 不会拿旧的缓存来显示
    let safe: String = sc.name.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '_' } else { c }).take(40).collect();
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let file = dir.join(format!("{safe}-{ms}.ico"));
    std::fs::write(&file, ico).map_err(|e| trf("保存图标文件失败：{}", &[&e]))?;
    let r = change_icon(sc, &file.to_string_lossy(), 0);
    if r.is_err() {
        let _ = std::fs::remove_file(&file);
    }
    r
}

/// 不指定图标文件，让 Windows 直接用程序自带的图标
pub fn use_target_icon(sc: &Shortcut) -> Result<(), String> {
    change_icon(sc, "", 0)
}

/// 恢复成第一次修改之前的样子
pub fn restore(sc: &Shortcut) -> Result<(), String> {
    let key = sc.path.to_string_lossy().into_owned();
    let mut list = backups();
    let Some(pos) = list.iter().position(|(p, ..)| *p == key) else {
        return Err(tr("没有找到这个快捷方式的备份").into());
    };
    let (_, orig, idx) = list.remove(pos);
    write_icon(&sc.path, sc.kind, &orig, idx)?;
    save_backups(&list)?;
    if is_ours(&sc.icon_path) {
        let _ = std::fs::remove_file(&sc.icon_path);
    }
    Ok(())
}

// ---------------- 图标缓存 ----------------

fn system32(exe: &str) -> PathBuf {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    root.join("System32").join(exe)
}

fn run_hidden(exe: impl AsRef<std::ffi::OsStr>, args: &[&str]) -> Option<std::process::Output> {
    use std::os::windows::process::CommandExt;
    Command::new(exe).args(args).creation_flags(CREATE_NO_WINDOW).output().ok()
}

/// 轻度刷新：让 Windows 重新读一遍图标，不关闭任何东西
pub fn light_refresh() {
    run_hidden(system32("ie4uinit.exe"), &["-show"]);
    // SAFETY: 这个通知不需要参数
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST | SHCNF_FLUSH, None, None);
    }
}

fn explorer_running() -> bool {
    run_hidden(system32("tasklist.exe"), &["/FI", "IMAGENAME eq explorer.exe", "/NH"])
        .map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().contains("explorer.exe"))
        .unwrap_or(true) // 查不了的时候当作在运行，免得重复启动
}

fn start_explorer() {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let _ = Command::new(root.join("explorer.exe")).spawn();
}

/// 彻底重建：关掉资源管理器 → 删掉图标缓存文件 → 重新打开资源管理器。
/// 不会删除任何用户文件，只删 Windows 自己生成的缓存，下次会自动重新生成。
pub fn full_rebuild() -> Result<String, String> {
    let local = known_folder(&FOLDERID_LocalAppData).ok_or(tr("找不到 AppData 文件夹"))?;
    let mut files = vec![local.join("IconCache.db")];
    let cache_dir = local.join(r"Microsoft\Windows\Explorer");
    if let Ok(rd) = std::fs::read_dir(&cache_dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_lowercase();
            if name.starts_with("iconcache_") && name.ends_with(".db") {
                files.push(e.path());
            }
        }
    }

    run_hidden(system32("taskkill.exe"), &["/f", "/im", "explorer.exe"]);
    // 等它真的退出（最多 5 秒），不然缓存文件还被占着删不掉
    for _ in 0..25 {
        if !explorer_running() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    std::thread::sleep(std::time::Duration::from_millis(500));

    let (mut deleted, mut locked) = (0, 0);
    for f in &files {
        if !f.exists() {
            continue;
        }
        match std::fs::remove_file(f) {
            Ok(_) => deleted += 1,
            Err(_) => locked += 1,
        }
    }

    start_explorer();
    // 如果 4 秒后桌面还没回来，再启动一次
    std::thread::sleep(std::time::Duration::from_secs(4));
    if !explorer_running() {
        start_explorer();
        std::thread::sleep(std::time::Duration::from_secs(3));
        if !explorer_running() {
            return Err(tr("桌面没有自动回来。请按 Ctrl+Shift+Esc 打开任务管理器 → 运行新任务 → 输入 explorer 回车").into());
        }
    }
    light_refresh();
    Ok(if locked == 0 {
        trf("已清掉 {} 个图标缓存文件，Windows 会重新生成", &[&deleted])
    } else {
        trf("已清掉 {} 个缓存文件，{} 个被占用没删掉（重启电脑后再试一次效果更好）", &[&deleted, &locked])
    })
}

// ---------------- 对话框和窗口 ----------------

/// 系统的"打开文件"对话框。filters: [("图片", "*.png;*.jpg")]
pub fn pick_file(title: &str, filters: &[(&str, &str)], no_follow_links: bool) -> Option<PathBuf> {
    com_init();
    let names: Vec<(HSTRING, HSTRING)> = filters.iter().map(|(n, s)| (HSTRING::from(*n), HSTRING::from(*s))).collect();
    let specs: Vec<COMDLG_FILTERSPEC> = names
        .iter()
        .map(|(n, s)| COMDLG_FILTERSPEC { pszName: PCWSTR(n.as_ptr()), pszSpec: PCWSTR(s.as_ptr()) })
        .collect();
    // SAFETY: 标准的 IFileOpenDialog 用法；specs 里的字符串在 names 里，整个调用期间有效
    unsafe {
        let dlg: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let mut opts = dlg.GetOptions().ok()? | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST;
        if no_follow_links {
            opts |= FOS_NODEREFERENCELINKS; // 选快捷方式时选的是快捷方式本身，不是它指向的程序
        }
        dlg.SetOptions(opts).ok()?;
        let _ = dlg.SetTitle(&HSTRING::from(title));
        if !specs.is_empty() {
            let _ = dlg.SetFileTypes(&specs);
        }
        dlg.Show(None).ok()?; // 点"取消"会返回错误
        let item = dlg.GetResult().ok()?;
        let p = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const c_void));
        s.map(PathBuf::from)
    }
}

/// 在资源管理器中打开文件所在位置，并选中它
pub fn show_in_folder(path: &Path) {
    use std::os::windows::process::CommandExt;
    let _ = Command::new("explorer").raw_arg(format!("/select,\"{}\"", path.display())).spawn();
}

unsafe extern "system" fn style_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: lparam 是 style_window() 里的颜色数组
    unsafe {
        let colors = &*(lparam.0 as *const [u32; 3]);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == GetCurrentProcessId() {
            let attrs = [DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_BORDER_COLOR];
            for (attr, c) in attrs.iter().zip(colors) {
                let _ = DwmSetWindowAttribute(hwnd, *attr, c as *const u32 as *const c_void, 4);
            }
            let round = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as *const c_void, 4);
        }
    }
    BOOL(1)
}

/// 窗口边框颜色和 Windows 11 圆角
pub fn style_window(caption: [u8; 3], text: [u8; 3], border: [u8; 3]) {
    let rgb = |c: [u8; 3]| c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16;
    let colors = [rgb(caption), rgb(text), rgb(border)];
    // SAFETY: colors 在 EnumWindows 执行期间一直有效
    unsafe {
        let _ = EnumWindows(Some(style_cb), LPARAM(&colors as *const _ as isize));
    }
}

// ---------------- 设置 ----------------

/// Windows 现在是不是浅色模式（读「设置 → 个性化 → 颜色」里那个选项，只读不改）
pub fn system_uses_light() -> bool {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    let mut value = 0u32;
    let mut size = 4u32;
    // SAFETY: value / size 在调用期间有效，大小正好 4 字节
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut c_void),
            Some(&mut size),
        )
    };
    r.is_ok() && value == 1
}

/// Windows 界面是什么语言：中文（简 / 繁）、日文，其他都当英文
pub fn system_lang() -> crate::i18n::Lang {
    use crate::i18n::Lang;
    // SAFETY: 没有参数，只读一个数字
    let id = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
    match (id & 0x3FF, id) {
        // 台湾 0x0404、香港 0x0C04、澳门 0x1404 用繁体
        (0x04, 0x0404 | 0x0C04 | 0x1404) => Lang::ZhHant,
        (0x04, _) => Lang::ZhHans,
        (0x11, _) => Lang::Ja,
        _ => Lang::En,
    }
}

fn settings_file() -> PathBuf {
    data_dir().join("settings.txt")
}

/// 读设置文件里的一项（格式：每行 `名字=值`）
pub fn load_setting(key: &str) -> Option<String> {
    let text = std::fs::read_to_string(settings_file()).ok()?;
    text.lines().find_map(|l| l.split_once('=').filter(|(k, _)| k.trim() == key).map(|(_, v)| v.trim().to_string()))
}

/// 保存一项设置（其他项原样保留）
pub fn save_setting(key: &str, value: &str) {
    let old = std::fs::read_to_string(settings_file()).unwrap_or_default();
    let mut lines: Vec<String> =
        old.lines().filter(|l| l.split_once('=').is_none_or(|(k, _)| k.trim() != key)).map(String::from).collect();
    lines.push(format!("{key}={value}"));
    let _ = std::fs::create_dir_all(data_dir());
    let _ = std::fs::write(settings_file(), lines.join("\n") + "\n");
}

/// 用默认浏览器打开一个网址（只在用户点了链接时调用）
pub fn open_url(url: &str) {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    // SAFETY: 参数都是有效的以 0 结尾的字符串
    unsafe {
        ShellExecuteW(None, w!("open"), &HSTRING::from(url), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
}
