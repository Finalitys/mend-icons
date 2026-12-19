<p align="center">
  <img src="docs/icon.png" width="96" alt="Mend">
</p>

<h1 align="center">Mend</h1>

<p align="center">
  修复变成白块的 Windows 桌面图标，或者把任意图片换成快捷方式的图标。<br>
  Fix blank desktop icons on Windows, or turn any picture into a shortcut icon.
</p>

<p align="center">
  <a href="#中文">中文</a> · <a href="#english">English</a>
</p>

![Mend 界面截图](docs/screenshot.png)

---

## 中文

### 它能做什么

| 功能 | 说明 |
|---|---|
| **轻度刷新** | 让 Windows 重新读一遍图标，不关闭任何东西 |
| **彻底重建** | 清空 Windows 的图标缓存后重新生成（见下方说明） |
| **自动检查** | 扫描桌面快捷方式：🔴 图标文件丢了 · 🟡 指向的程序已经不存在 |
| **换成自己的图片** | 拖入 PNG / JPG / WebP / BMP / ICO，可选"完整显示 / 裁剪填满"、圆角、底色、边距和阴影，实时预览真实大小 |
| **改用程序自带的图标** | 图标文件丢了但程序还在时，一键改回程序本身的图标 |
| **恢复原来的图标** | 第一次修改前自动备份，随时改回去 |
| **深色 / 浅色** | 标题栏的齿轮里可以选跟随系统、浅色或深色 |
| **多语言** | 简体中文、繁體中文、English、日本語，第一次打开时自动跟随 Windows 的语言 |

普通快捷方式（`.lnk`）和网址/游戏快捷方式（`.url`，比如 Steam 游戏）都支持。

### 下载

到 [Releases](https://github.com/Finalitys/mend-icons/releases) 下载 `Mend.exe`，双击就能用，不用安装。

- 只支持 Windows 10 / 11（64 位）。
- **完全不联网**，不收集任何数据（只有你在「设置 → 关于」里点官方地址时，才会用浏览器打开这个页面）。
- 本软件永久免费。如果你是花钱买到的，说明被人倒卖了，请到这里免费下载。
- 程序没有购买数字签名，第一次打开时 Windows 可能提示"Windows 已保护你的电脑"，点 **更多信息 → 仍要运行** 即可。不放心的话，可以对照 Releases 里的 SHA256 校验值，或者按下面的方法自己从源码编译。

### 图标为什么会变白？

Windows 为了让桌面打开得快，会把每个图标提前画好存起来（图标缓存）。

- **一大片图标一起变白**：多半是图标缓存坏了。先点「轻度刷新」，不行再点「彻底重建」。
- **只有个别几个变白**：往往是快捷方式指定的图标文件真的被删了（软件更新、卸载、搬家之后很常见）。在 Mend 里选中它，换一张图片，或者点「改用程序自带的图标」。

### 「彻底重建」会发生什么

1. 关闭资源管理器（负责显示桌面和任务栏的程序）
2. 删除 Windows 的图标缓存文件（`%LOCALAPPDATA%\IconCache.db` 和 `%LOCALAPPDATA%\Microsoft\Windows\Explorer\iconcache_*.db`）
3. 重新打开资源管理器，Windows 会自动重新生成缓存

整个过程大约 5 秒：任务栏和桌面图标会暂时消失后自动回来，已打开的文件夹窗口会被关闭。其他程序不受影响，**不会删除你的任何文件**。

万一桌面没有自动回来：按 `Ctrl + Shift + Esc` 打开任务管理器 → 运行新任务 → 输入 `explorer` → 回车。

### 数据存在哪里

- 生成的图标：`%LOCALAPPDATA%\Mend\icons\`
- 修改前的备份：`%LOCALAPPDATA%\Mend\backups.txt`
- 设置（外观、语言）：`%LOCALAPPDATA%\Mend\settings.txt`

不要删除 `icons` 文件夹，否则换过的图标会重新变白。想全部还原时，先在 Mend 里对每个快捷方式点「恢复原来的图标」，再删除这个文件夹。

### 小技巧

- 可以直接把快捷方式或图片拖进窗口，也可以拖到 `Mend.exe` 上打开。
- 开始菜单、任务栏里的快捷方式，用「选择其他快捷方式…」打开。
- 「所有用户共享」的桌面快捷方式（在 `C:\Users\Public\Desktop`）需要右键 Mend →「以管理员身份运行」才能修改。

### 从源码编译

需要 [Rust](https://www.rust-lang.org/)（1.95 以上）：

```powershell
git clone https://github.com/Finalitys/mend-icons.git
cd mend-icons
cargo build --release
# 生成的程序在 target\release\mend.exe
```

其他命令：

```powershell
cargo test --release                          # 运行测试
cargo run --release --example make_icon       # 重新生成软件图标
powershell -File scripts\make-demo.ps1 -Dir C:\Temp\mend-demo\桌面
target\release\mend.exe --demo C:\Temp\mend-demo\桌面   # 演示模式：把一个文件夹当成桌面
```

代码结构：

| 文件 | 内容 |
|---|---|
| `src/main.rs` | 界面 |
| `src/ico.rs` | 图片 → 多尺寸 `.ico` 文件 |
| `src/shell.rs` | 读写快捷方式、图标缓存、系统对话框 |
| `src/theme.rs` | 配色（深色 / 浅色）、字体、按钮等小部件 |
| `src/i18n.rs` | 多语言：所有界面文字的翻译表 |
| `src/titlebar.rs` | 自绘标题栏 |

---

## English

> The interface is available in Simplified Chinese, Traditional Chinese, English and Japanese. It follows your Windows display language on first launch; change it any time with the gear icon.

### Features

- **Light refresh**: ask Windows to re-read icons, nothing gets closed.
- **Full rebuild**: restart Explorer and delete the icon cache (`IconCache.db`, `iconcache_*.db`) so Windows regenerates it. The taskbar disappears for about 5 seconds and open folder windows are closed. None of your files are touched.
- **Scan**: marks desktop shortcuts whose icon file is missing (red) or whose target program no longer exists (yellow).
- **Custom icon from any picture**: drop a PNG / JPG / WebP / BMP / ICO, choose fit or fill, rounded corners, a background color, padding and a soft shadow, and Mend writes a 7-size `.ico` (16–256 px) and applies it.
- **Use the program's own icon** and **restore the original icon** (the original is backed up before the first change).
- Supports both `.lnk` shortcuts and `.url` internet shortcuts (e.g. Steam games).
- Light and dark themes (gear icon in the title bar): follow Windows, light or dark.
- Languages: 简体中文, 繁體中文, English, 日本語.

### Download

Get `Mend.exe` from [Releases](https://github.com/Finalitys/mend-icons/releases). No installation, works offline, collects no data. Windows 10 / 11, 64-bit. Mend is free; if you paid for it, you were sold a copy of free software.

The executable is not code-signed, so SmartScreen may warn on first launch: click **More info → Run anyway**, or verify the SHA256 checksum, or build it yourself.

### Data location

Generated icons are stored in `%LOCALAPPDATA%\Mend\icons\`, backups in `%LOCALAPPDATA%\Mend\backups.txt` and the theme and language settings in `%LOCALAPPDATA%\Mend\settings.txt`. Deleting the `icons` folder will make customised icons blank again.

### Build

```powershell
cargo build --release
cargo test --release
```

Requires Rust 1.95+.

---

## 许可证 / License

从 0.2.0 起，Mend 采用 [GNU GPL v3.0](LICENSE) 许可证：可以免费使用、修改和转发；转发或修改后再发布的版本，必须同样以 GPL-3.0 公开全部源代码，并保留原作者的版权信息，不能改成闭源软件。0.1.0 和 0.1.1 两个早期版本按当时的 MIT / Apache-2.0 许可发布。

Copyright © 2026 Finalitys

Starting with 0.2.0, Mend is licensed under the [GNU General Public License v3.0](LICENSE) only. You may use, modify and redistribute it, but any redistributed or modified version must also be released under GPL-3.0 with its complete source code and the original copyright notice; it may not be turned into closed-source software. The earlier releases 0.1.0 and 0.1.1 were published under MIT / Apache-2.0.
