//! 多语言：简体中文 / 繁體中文 / English / 日本語。
//!
//! 代码里的文字都写成简体中文，用 `tr("…")` 包起来；切换语言后，`tr` 会从下面的表里找到对应的翻译。
//! 带参数的句子用 `{}` 占位，配合 `trf("…{}…", &[&值])` 使用。
//! 表里找不到的句子会原样显示简体中文（不会出错），测试 `every_text_is_translated` 会检查有没有漏掉的。

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    ZhHans,
    ZhHant,
    En,
    Ja,
}

impl Lang {
    pub const ALL: [Lang; 4] = [Lang::ZhHans, Lang::ZhHant, Lang::En, Lang::Ja];

    /// 语言自己的名字（不翻译，这样无论现在是什么语言都认得出来）
    pub fn name(self) -> &'static str {
        match self {
            Lang::ZhHans => "简体中文",
            Lang::ZhHant => "繁體中文",
            Lang::En => "English",
            Lang::Ja => "日本語",
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Lang::ZhHans => "zh-Hans",
            Lang::ZhHant => "zh-Hant",
            Lang::En => "en",
            Lang::Ja => "ja",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Lang::ALL.into_iter().find(|l| l.code() == s.trim())
    }
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn lang() -> Lang {
    Lang::ALL[LANG.load(Ordering::Relaxed) as usize % Lang::ALL.len()]
}

pub fn set_lang(l: Lang) {
    let i = Lang::ALL.iter().position(|x| *x == l).unwrap_or(0);
    LANG.store(i as u8, Ordering::Relaxed);
}

/// 翻译一句话
pub fn tr(zh: &'static str) -> &'static str {
    let col = match lang() {
        Lang::ZhHans => return zh,
        Lang::ZhHant => 0,
        Lang::En => 1,
        Lang::Ja => 2,
    };
    table().get(zh).map(|t| t[col]).unwrap_or(zh)
}

/// 翻译带参数的一句话：依次把 `{}` 换成参数
pub fn trf(zh: &'static str, args: &[&dyn Display]) -> String {
    let mut out = String::new();
    let mut rest = tr(zh);
    for a in args {
        match rest.split_once("{}") {
            Some((head, tail)) => {
                out.push_str(head);
                out.push_str(&a.to_string());
                rest = tail;
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

fn table() -> &'static HashMap<&'static str, [&'static str; 3]> {
    static T: OnceLock<HashMap<&'static str, [&'static str; 3]>> = OnceLock::new();
    T.get_or_init(|| TEXTS.iter().map(|(zh, hant, en, ja)| (*zh, [*hant, *en, *ja])).collect())
}

/// (简体中文, 繁體中文, English, 日本語)
const TEXTS: &[(&str, &str, &str, &str)] = &[
    // ---- 顶部 ----
    ("图标变成白色方块了？", "圖示變成白色方塊了？", "Icons turned into blank white squares?", "アイコンが白い四角になった？"),
    (
        "一大片一起变白，多半是 Windows 的图标缓存坏了：先点「轻度刷新」，不行再「彻底重建」。",
        "一大片一起變白，多半是 Windows 的圖示快取壞了：先點「輕度重新整理」，不行再「徹底重建」。",
        "If lots of icons went blank at once, the Windows icon cache is probably broken: try \"Quick refresh\" first, then \"Full rebuild\".",
        "たくさんのアイコンが一斉に白くなったなら、Windows のアイコンキャッシュの破損が原因のことが多いです。まず「簡易リフレッシュ」、だめなら「完全再構築」を試してください。",
    ),
    (
        "只有个别几个变白，往往是图标文件真的丢了：在下面选中它，换一张图片就好。",
        "只有個別幾個變白，往往是圖示檔案真的不見了：在下面選取它，換一張圖片就好。",
        "If only a few went blank, their icon files are usually really gone: select one below and give it a new picture.",
        "一部だけが白い場合は、アイコンファイルが本当に消えていることが多いです。下で選んで、別の画像に変えれば直ります。",
    ),
    ("彻底重建", "徹底重建", "Full rebuild", "完全再構築"),
    (
        "关掉桌面 → 清空图标缓存 → 重新打开桌面，大约 5 秒",
        "關閉桌面 → 清空圖示快取 → 重新開啟桌面，大約 5 秒",
        "Close the desktop → clear the icon cache → reopen the desktop, about 5 seconds",
        "デスクトップを閉じる → アイコンキャッシュを削除 → デスクトップを再起動（約 5 秒）",
    ),
    ("刷新中…", "重新整理中…", "Refreshing…", "リフレッシュ中…"),
    ("轻度刷新", "輕度重新整理", "Quick refresh", "簡易リフレッシュ"),
    (
        "让 Windows 重新读一遍图标，不会关闭任何窗口",
        "讓 Windows 重新讀一遍圖示，不會關閉任何視窗",
        "Ask Windows to re-read the icons. Nothing gets closed",
        "Windows にアイコンを読み込み直させます。ウィンドウは何も閉じません",
    ),
    (
        "已让 Windows 重新读取图标，看看桌面好了没有",
        "已讓 Windows 重新讀取圖示，看看桌面好了沒有",
        "Windows has re-read the icons. Check whether your desktop looks right now",
        "Windows にアイコンを読み込み直させました。デスクトップが直ったか確認してください",
    ),
    // ---- 左边列表 ----
    ("桌面快捷方式", "桌面捷徑", "Desktop shortcuts", "デスクトップのショートカット"),
    ("重新扫描", "重新掃描", "Rescan", "再スキャン"),
    ("只看有问题的（{}）", "只看有問題的（{}）", "Only show problems ({})", "問題のあるものだけ表示（{}）"),
    ("正在读取桌面…", "正在讀取桌面…", "Reading the desktop…", "デスクトップを読み込み中…"),
    ("没有发现有问题的快捷方式 🎉", "沒有發現有問題的捷徑 🎉", "No problem shortcuts found 🎉", "問題のあるショートカットは見つかりませんでした 🎉"),
    ("桌面上没有快捷方式", "桌面上沒有捷徑", "No shortcuts on the desktop", "デスクトップにショートカットがありません"),
    ("选择其他快捷方式…", "選擇其他捷徑…", "Choose another shortcut…", "他のショートカットを選ぶ…"),
    (
        "比如开始菜单、任务栏里的快捷方式（也可以直接拖进窗口）",
        "例如「開始」功能表、工作列裡的捷徑（也可以直接拖進視窗）",
        "For example shortcuts in the Start menu or on the taskbar (you can also drag them into the window)",
        "スタートメニューやタスクバーのショートカットなど（ウィンドウに直接ドラッグしても OK）",
    ),
    ("选择一个快捷方式", "選擇一個捷徑", "Choose a shortcut", "ショートカットを選択"),
    ("快捷方式", "捷徑", "Shortcut", "ショートカット"),
    // ---- 右边详情 ----
    ("（系统特殊快捷方式）", "（系統特殊捷徑）", "(special system shortcut)", "（システムの特殊なショートカット）"),
    ("改用程序自带的图标", "改用程式內建的圖示", "Use the program's own icon", "プログラム本来のアイコンを使う"),
    (
        "不再使用另外指定的图标文件，直接显示程序本身的图标",
        "不再使用另外指定的圖示檔案，直接顯示程式本身的圖示",
        "Stop using a separate icon file and show the program's own icon",
        "別に指定したアイコンファイルをやめて、プログラム自身のアイコンを表示します",
    ),
    ("已改用程序自带的图标", "已改用程式內建的圖示", "Now using the program's own icon", "プログラム本来のアイコンに戻しました"),
    ("恢复原来的图标", "還原原本的圖示", "Restore original icon", "元のアイコンに戻す"),
    (
        "变回第一次用本软件修改之前的样子",
        "變回第一次用本軟體修改之前的樣子",
        "Go back to how it was before Mend first changed it",
        "Mend で最初に変更する前の状態に戻します",
    ),
    ("已恢复原来的图标", "已還原原本的圖示", "Original icon restored", "元のアイコンに戻しました"),
    ("打开所在位置", "開啟檔案位置", "Open file location", "ファイルの場所を開く"),
    ("换成自己的图片", "換成自己的圖片", "Use your own picture", "好きな画像に変える"),
    ("完整显示", "完整顯示", "Fit", "全体を表示"),
    ("裁剪填满", "裁切填滿", "Fill", "トリミング"),
    ("圆角", "圓角", "Rounded corners", "角丸"),
    ("底色", "底色", "Background", "背景色"),
    ("透明", "透明", "Transparent", "透明"),
    ("自定义颜色", "自訂顏色", "Custom color", "カスタムカラー"),
    ("边距", "邊距", "Padding", "余白"),
    ("阴影", "陰影", "Shadow", "影"),
    ("换上这个图标", "換上這個圖示", "Apply this icon", "このアイコンにする"),
    ("取消", "取消", "Cancel", "キャンセル"),
    (
        "这是所有用户共享的快捷方式，修改可能需要右键本软件 →「以管理员身份运行」",
        "這是所有使用者共用的捷徑，修改可能需要對本軟體按右鍵 →「以系統管理員身分執行」",
        "This shortcut is shared by all users. Changing it may require right-clicking Mend → \"Run as administrator\"",
        "すべてのユーザーで共有されているショートカットです。変更するには Mend を右クリック →「管理者として実行」が必要な場合があります",
    ),
    ("在左边选一个快捷方式", "從左邊選一個捷徑", "Select a shortcut on the left", "左の一覧からショートカットを選んでください"),
    (
        "红点 = 图标文件丢了，黄点 = 程序已经不在了",
        "紅點 = 圖示檔案不見了，黃點 = 程式已經不在了",
        "Red dot = icon file missing, yellow dot = program no longer exists",
        "赤い点 = アイコンファイルがない、黄色い点 = プログラムがもうない",
    ),
    (
        "也可以直接把快捷方式或图片拖进这个窗口",
        "也可以直接把捷徑或圖片拖進這個視窗",
        "You can also drag a shortcut or picture into this window",
        "ショートカットや画像をこのウィンドウに直接ドラッグすることもできます",
    ),
    ("把图片拖到这里", "把圖片拖到這裡", "Drop a picture here", "ここに画像をドロップ"),
    (
        "或者点击选择图片 · PNG / JPG / WebP / BMP / ICO",
        "或點擊選擇圖片 · PNG / JPG / WebP / BMP / ICO",
        "or click to choose one · PNG / JPG / WebP / BMP / ICO",
        "またはクリックして選択 · PNG / JPG / WebP / BMP / ICO",
    ),
    ("实际大小", "實際大小", "Actual size", "実際のサイズ"),
    ("{} · 点击换一张", "{} · 點擊換一張", "{} · click to change", "{} · クリックで変更"),
    ("图片", "圖片", "Pictures", "画像"),
    ("所有文件", "所有檔案", "All files", "すべてのファイル"),
    ("选择一张图片", "選擇一張圖片", "Choose a picture", "画像を選択"),
    (
        "图片已就绪，再在左边选一个要换图标的快捷方式",
        "圖片已就緒，再從左邊選一個要換圖示的捷徑",
        "Picture ready. Now pick a shortcut on the left to apply it to",
        "画像の準備ができました。左の一覧からアイコンを変えるショートカットを選んでください",
    ),
    ("「{}」的图标换好了", "「{}」的圖示換好了", "Icon changed for \"{}\"", "「{}」のアイコンを変更しました"),
    (
        "松开鼠标：图片会用作新图标，快捷方式会被选中",
        "放開滑鼠：圖片會用作新圖示，捷徑會被選取",
        "Drop it: pictures become the new icon, shortcuts get selected",
        "ドロップすると、画像は新しいアイコンに、ショートカットは選択されます",
    ),
    // ---- 状态 ----
    (
        "图标文件丢失了，所以显示成白色。换一张图片就能修好",
        "圖示檔案不見了，所以顯示成白色。換一張圖片就能修好",
        "The icon file is missing, so it shows as blank. A new picture will fix it",
        "アイコンファイルがないため白く表示されています。画像を変えれば直ります",
    ),
    (
        "它指向的程序已经不存在了，双击也打不开（可能卸载过或者搬了位置）",
        "它指向的程式已經不存在了，按兩下也打不開（可能解除安裝過或搬了位置）",
        "The program it points to no longer exists, so it won't open (maybe uninstalled or moved)",
        "リンク先のプログラムが存在しないため、開けません（アンインストールまたは移動された可能性があります）",
    ),
    ("用本软件换过图标", "用本軟體換過圖示", "Icon changed with Mend", "Mend でアイコンを変更済み"),
    ("网址 / 游戏快捷方式", "網址／遊戲捷徑", "Internet / game shortcut", "URL／ゲームのショートカット"),
    ("{}，看起来正常", "{}，看起來正常", "{}, looks fine", "{}・問題なし"),
    // ---- 对话框 ----
    ("彻底重建图标缓存", "徹底重建圖示快取", "Fully rebuild the icon cache", "アイコンキャッシュを完全に再構築"),
    ("接下来大约 5 秒：", "接下來大約 5 秒：", "For about 5 seconds:", "これから約 5 秒間："),
    (
        "· 桌面和任务栏会暂时消失，然后自动回来",
        "· 桌面和工作列會暫時消失，然後自動回來",
        "· The desktop and taskbar disappear briefly, then come back on their own",
        "· デスクトップとタスクバーが一時的に消え、自動で戻ります",
    ),
    (
        "· 已经打开的文件夹窗口会被关掉",
        "· 已經開啟的資料夾視窗會被關閉",
        "· Open folder windows will be closed",
        "· 開いているフォルダーのウィンドウは閉じられます",
    ),
    (
        "· 不会删除你的任何文件，只清掉 Windows 自己存的图标缓存",
        "· 不會刪除你的任何檔案，只清掉 Windows 自己存的圖示快取",
        "· None of your files are deleted, only the icon cache Windows keeps for itself",
        "· あなたのファイルは削除されません。消すのは Windows 自身のアイコンキャッシュだけです",
    ),
    (
        "建议先保存好正在资源管理器里进行的复制、移动。",
        "建議先等檔案總管裡正在進行的複製、移動完成。",
        "Let any copy or move in File Explorer finish first.",
        "エクスプローラーでのコピーや移動が終わってから実行してください。",
    ),
    ("开始重建", "開始重建", "Rebuild now", "再構築する"),
    ("正在重建图标缓存…", "正在重建圖示快取…", "Rebuilding the icon cache…", "アイコンキャッシュを再構築中…"),
    (
        "桌面会闪一下，请稍等，不要关掉本软件",
        "桌面會閃一下，請稍候，不要關閉本軟體",
        "The desktop will flicker. Please wait and don't close Mend",
        "デスクトップが一瞬消えます。Mend を閉じずにお待ちください",
    ),
    ("需要你手动处理一下", "需要你手動處理一下", "Needs your attention", "手動での対応が必要です"),
    ("知道了", "知道了", "OK", "OK"),
    // ---- 设置 ----
    ("设置和关于", "設定和關於", "Settings and about", "設定と情報"),
    ("设置", "設定", "Settings", "設定"),
    ("外观", "外觀", "Theme", "外観"),
    ("语言", "語言", "Language", "言語"),
    ("跟随系统", "跟隨系統", "System", "システム"),
    ("浅色", "淺色", "Light", "ライト"),
    ("深色", "深色", "Dark", "ダーク"),
    ("版本 {}", "版本 {}", "Version {}", "バージョン {}"),
    (
        "修复空白的桌面图标，或者把任意图片换成快捷方式的图标。完全离线运行，不收集任何信息。",
        "修復空白的桌面圖示，或把任意圖片換成捷徑的圖示。完全離線執行，不收集任何資訊。",
        "Fixes blank desktop icons and turns any picture into a shortcut icon. Runs fully offline and collects nothing.",
        "白くなったデスクトップアイコンを直したり、好きな画像をショートカットのアイコンにしたりできます。完全オフラインで動作し、情報は一切収集しません。",
    ),
    (
        "开源许可：GPL-3.0。可以免费使用、修改和转发；转发或修改后再发布的版本，必须同样公开源代码，并保留原作者信息。",
        "開源授權：GPL-3.0。可以免費使用、修改和轉發；轉發或修改後再發布的版本，必須同樣公開原始碼，並保留原作者資訊。",
        "License: GPL-3.0. You may use, modify and share it for free; any version you share or modify must also publish its source code and keep the original author's notice.",
        "ライセンス：GPL-3.0。無料で使用・改変・再配布できます。ただし再配布や改変したものを公開する場合は、同じくソースコードを公開し、原作者の表示を残す必要があります。",
    ),
    (
        "本软件永久免费。如果你是花钱买到的，说明被人倒卖了，请到下面的官方地址免费下载。",
        "本軟體永久免費。如果你是花錢買到的，代表被人轉賣了，請到下方的官方網址免費下載。",
        "Mend is free forever. If you paid for it, someone resold it to you. Download it free from the official page below.",
        "このソフトは永久に無料です。お金を払って入手した場合は転売されたものです。下の公式ページから無料でダウンロードしてください。",
    ),
    ("官方地址", "官方網址", "Official page", "公式ページ"),
    ("用浏览器打开", "用瀏覽器開啟", "Open in browser", "ブラウザで開く"),
    ("完成", "完成", "Done", "完了"),
    // ---- 错误和结果（shell.rs / ico.rs）----
    (
        "没有权限修改这个快捷方式（如果它在「所有用户共享」的桌面上，需要用管理员身份运行本软件）",
        "沒有權限修改這個捷徑（如果它在「所有使用者共用」的桌面上，需要以系統管理員身分執行本軟體）",
        "No permission to change this shortcut (if it's on the desktop shared by all users, run Mend as administrator)",
        "このショートカットを変更する権限がありません（全ユーザー共通のデスクトップにある場合は、Mend を管理者として実行してください）",
    ),
    ("Windows 返回错误：{}", "Windows 傳回錯誤：{}", "Windows reported an error: {}", "Windows がエラーを返しました：{}"),
    ("建不了数据文件夹：{}", "無法建立資料資料夾：{}", "Couldn't create the data folder: {}", "データフォルダーを作成できません：{}"),
    ("写不了备份文件：{}", "無法寫入備份檔案：{}", "Couldn't write the backup file: {}", "バックアップファイルを書き込めません：{}"),
    ("建不了图标文件夹：{}", "無法建立圖示資料夾：{}", "Couldn't create the icons folder: {}", "アイコンフォルダーを作成できません：{}"),
    ("保存图标文件失败：{}", "儲存圖示檔案失敗：{}", "Couldn't save the icon file: {}", "アイコンファイルを保存できません：{}"),
    ("没有找到这个快捷方式的备份", "找不到這個捷徑的備份", "No backup found for this shortcut", "このショートカットのバックアップが見つかりません"),
    ("找不到 AppData 文件夹", "找不到 AppData 資料夾", "Couldn't find the AppData folder", "AppData フォルダーが見つかりません"),
    (
        "桌面没有自动回来。请按 Ctrl+Shift+Esc 打开任务管理器 → 运行新任务 → 输入 explorer 回车",
        "桌面沒有自動回來。請按 Ctrl+Shift+Esc 開啟工作管理員 → 執行新工作 → 輸入 explorer 後按 Enter",
        "The desktop didn't come back on its own. Press Ctrl+Shift+Esc to open Task Manager → Run new task → type explorer and press Enter",
        "デスクトップが自動で戻りませんでした。Ctrl+Shift+Esc でタスクマネージャーを開き →「新しいタスクを実行」→ explorer と入力して Enter を押してください",
    ),
    (
        "已清掉 {} 个图标缓存文件，Windows 会重新生成",
        "已清除 {} 個圖示快取檔案，Windows 會重新產生",
        "Cleared {} icon cache files. Windows will rebuild them",
        "アイコンキャッシュファイルを {} 個削除しました。Windows が作り直します",
    ),
    (
        "已清掉 {} 个缓存文件，{} 个被占用没删掉（重启电脑后再试一次效果更好）",
        "已清除 {} 個快取檔案，{} 個被占用沒有刪除（重新開機後再試一次效果更好）",
        "Cleared {} cache files; {} were in use and couldn't be deleted (try again after restarting your PC)",
        "キャッシュファイルを {} 個削除しました。{} 個は使用中のため削除できませんでした（PC を再起動してからもう一度試すと効果的です）",
    ),
    (
        "不支持这种图片格式（可以用 PNG、JPG、WebP、BMP、ICO）",
        "不支援這種圖片格式（可以用 PNG、JPG、WebP、BMP、ICO）",
        "Unsupported picture format (use PNG, JPG, WebP, BMP or ICO)",
        "この画像形式には対応していません（PNG、JPG、WebP、BMP、ICO が使えます）",
    ),
    ("读不到这个文件", "讀不到這個檔案", "Couldn't read this file", "このファイルを読み込めません"),
    ("这张图片好像损坏了，打不开", "這張圖片好像損壞了，打不開", "This picture seems damaged and can't be opened", "この画像は壊れているようで、開けません"),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// 找出源代码里所有 tr("…") / trf("…") 的文字
    fn used_keys() -> Vec<String> {
        let sources =
            [include_str!("main.rs"), include_str!("titlebar.rs"), include_str!("shell.rs"), include_str!("ico.rs")];
        let mut keys = Vec::new();
        for src in sources {
            for pat in ["tr(\"", "trf(\""] {
                let mut rest = src;
                while let Some(i) = rest.find(pat) {
                    // 前一个字符是字母的（比如 str("）不算
                    let prev = rest[..i].chars().last();
                    rest = &rest[i + pat.len()..];
                    if prev.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                        continue;
                    }
                    let end = rest.find('"').unwrap();
                    keys.push(rest[..end].to_string());
                }
            }
        }
        keys
    }

    #[test]
    fn every_text_is_translated() {
        let missing: Vec<_> = used_keys().into_iter().filter(|k| !table().contains_key(k.as_str())).collect();
        assert!(missing.is_empty(), "这些文字还没有翻译：{missing:?}");
    }

    #[test]
    fn placeholders_match() {
        for (zh, hant, en, ja) in TEXTS {
            let n = zh.matches("{}").count();
            for t in [hant, en, ja] {
                assert_eq!(t.matches("{}").count(), n, "占位符数量不一致：{zh} / {t}");
            }
        }
    }

    #[test]
    fn no_duplicates() {
        assert_eq!(table().len(), TEXTS.len(), "表里有重复的句子");
    }

    #[test]
    fn trf_fills_in_order() {
        set_lang(Lang::En);
        assert_eq!(trf("已清掉 {} 个缓存文件，{} 个被占用没删掉（重启电脑后再试一次效果更好）", &[&3, &1]).split(';').next(), Some("Cleared 3 cache files"));
        set_lang(Lang::ZhHans);
        assert_eq!(trf("版本 {}", &[&"0.2.0"]), "版本 0.2.0");
    }
}
