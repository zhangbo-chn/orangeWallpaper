# 构建 release 并组装可分发目录 dist\orangeWallpaper
#   .\build.ps1                 普通构建
#   .\build.ps1 -Sign           构建 + 给 dist 里的 exe 打签名（用证书存储里的代码签名证书）
param(
    [switch]$Sign,
    [string]$TimestampUrl = "http://timestamp.digicert.com"
)
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

$cargo = if (Get-Command cargo -ErrorAction SilentlyContinue) { "cargo" } else { Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe" }
& $cargo build --release
if ($LASTEXITCODE -ne 0) { throw "cargo build 失败" }

# 版本号以 Cargo.toml 为唯一来源，喂给 VERSIONINFO
$verRaw = ([regex]::Match((Get-Content "Cargo.toml" -Raw), '(?m)^\s*version\s*=\s*"([^"]+)"')).Groups[1].Value
if (-not $verRaw) { throw "读不到 Cargo.toml 里的 version" }
$ver4 = if ($verRaw -match '^\d+\.\d+\.\d+$') { "$verRaw.0" } else { $verRaw }

# 把 assets\app.ico 嵌进 exe（资源管理器/任务栏显示橙子图标）
& "$PSScriptRoot\tools\set-exe-icon.ps1"
if (-not $?) { throw "写入 exe 图标失败" }

# 再写版本资源：资源管理器“属性 → 详细信息”里能看到版本/描述/版权
& "$PSScriptRoot\tools\set-exe-version.ps1" `
    -Exe "target\release\orangeWallpaper.exe" `
    -FileVersion $ver4 -ProductVersion $ver4 `
    -CompanyName "orangeWallpaper" `
    -FileDescription "桌面视频动态壁纸" `
    -ProductName "orangeWallpaper" `
    -LegalCopyright "Copyright (C) 2026 orangeWallpaper" `
    -OriginalFilename "orangeWallpaper.exe" `
    -InternalName "orangeWallpaper"
if (-not $?) { throw "写入 exe 版本资源失败" }

$out = Join-Path $PSScriptRoot "dist\orangeWallpaper"
New-Item -ItemType Directory -Force -Path $out | Out-Null
Copy-Item "target\release\orangeWallpaper.exe" $out -Force
# config.ini 只在分发目录里还没有时才放模板：否则每次构建都会把用户通过托盘菜单
# 选好的视频路径、音量、音频开关等覆盖回默认值
if (-not (Test-Path "$out\config.ini")) {
    Copy-Item "config.ini" $out -Force
} else {
    Write-Host "保留已有的 dist\orangeWallpaper\config.ini（不覆盖用户配置）"
}
Copy-Item "assets" $out -Recurse -Force
Copy-Item "mpv" $out -Recurse -Force
if (Test-Path "videos") { Copy-Item "videos" $out -Recurse -Force }
if (Test-Path "README.md") { Copy-Item "README.md","README.en.md" $out -Force -ErrorAction SilentlyContinue }
# 备份图标不进分发目录
Get-ChildItem "$out\assets" -Filter "*.old.ico" -Recurse -ErrorAction SilentlyContinue | Remove-Item -Force

# 可选：给分发用的 exe 打签名（先签名再打包，否则资源改动会让签名失效）
if ($Sign) {
    & "$PSScriptRoot\tools\sign.ps1" -Path "$out\orangeWallpaper.exe" -TimestampUrl $TimestampUrl
    if (-not $?) { throw "签名失败" }
}

Write-Host "已生成: $out"
Get-ChildItem $out | Select-Object Name, Length
