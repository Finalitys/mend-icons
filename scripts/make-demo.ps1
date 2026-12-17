# 生成演示用的"假桌面"文件夹，配合 `Mend.exe --demo <文件夹>` 拍截图用。
# 里面只有 Windows 自带程序的快捷方式，外加两个故意弄坏的例子，不会露出你真实桌面上的东西。
# 用法：powershell -ExecutionPolicy Bypass -File scripts\make-demo.ps1 -Dir C:\Temp\mend-demo
param([Parameter(Mandatory)][string]$Dir)

New-Item -ItemType Directory -Force -Path $Dir | Out-Null
$sys = "$env:SystemRoot\System32"
$ws = New-Object -ComObject WScript.Shell

function New-Link($name, $target, $icon) {
    $s = $ws.CreateShortcut((Join-Path $Dir "$name.lnk"))
    $s.TargetPath = $target
    if ($icon) { $s.IconLocation = $icon }
    $s.Save()
}

New-Link "记事本" "$sys\notepad.exe"
New-Link "命令提示符" "$sys\cmd.exe"
New-Link "文件资源管理器" "$env:SystemRoot\explorer.exe"
New-Link "控制面板" "$sys\control.exe"
New-Link "任务管理器" "$sys\Taskmgr.exe"
New-Link "远程桌面连接" "$sys\mstsc.exe"
New-Link "字符映射表" "$sys\charmap.exe"
New-Link "放大镜" "$sys\magnify.exe"
# 坏掉的例子 1：程序已经不存在（黄点）
New-Link "旧版工具" "C:\Program Files\OldTool\tool.exe"
# 坏掉的例子 2：游戏快捷方式，图标文件被删了（红点）
Set-Content -Path (Join-Path $Dir "我的游戏.url") -Encoding ascii -Value @"
[InternetShortcut]
URL=steam://rungameid/0
IconFile=C:\Program Files\MyGame\missing.ico
IconIndex=0
"@

# 一张演示图片：渐变天空 + 太阳 + 山
Add-Type -AssemblyName System.Drawing
$b = New-Object System.Drawing.Bitmap 600, 400
$g = [System.Drawing.Graphics]::FromImage($b)
$g.SmoothingMode = 'AntiAlias'
$br = New-Object System.Drawing.Drawing2D.LinearGradientBrush((New-Object System.Drawing.Point 0, 0), (New-Object System.Drawing.Point 600, 400), [System.Drawing.Color]::FromArgb(255, 70, 130, 220), [System.Drawing.Color]::FromArgb(255, 140, 80, 200))
$g.FillRectangle($br, 0, 0, 600, 400)
$g.FillEllipse([System.Drawing.Brushes]::Gold, 380, 60, 140, 140)
$pts = @((New-Object System.Drawing.Point 0, 400), (New-Object System.Drawing.Point 200, 170), (New-Object System.Drawing.Point 330, 330), (New-Object System.Drawing.Point 420, 250), (New-Object System.Drawing.Point 600, 400))
$g.FillPolygon([System.Drawing.Brushes]::White, $pts)
$b.Save((Join-Path (Split-Path $Dir) "mend-demo-image.png"))
"演示文件夹已生成：$Dir"
