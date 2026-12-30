# 一键出发布包：便携版（zip / tar.xz）+ 安装程序 exe + SHA256SUMS
#
# 体积优化要点（相对 0.0.1 初版 50 MB 的量级）：
#   1) 不打包 mpv\d3dcompiler_43.dll —— 只有 Win7/8 的 d3d9 路径需要它，Win10/11 自带 d3dcompiler_47
#   2) 安装程序不再内嵌 zip（deflate 只能压到 ~48%），改为内嵌 app.tar.xz（xz 能压到 ~28%）
#      解压用系统自带的 tar.exe（Win10 1803+ / Win11 都内置），不需要任何第三方工具
#
# 用法：.\tools\build-release.ps1            （版本号自动取 Cargo.toml）
#       .\tools\build-release.ps1 -Version 0.0.1
param(
    [string]$Version = "",
    [string]$OutDir = "dist\release",
    [switch]$SkipZip          # 只出 tar.xz 便携版（zip 兼容版最慢、最大，可跳过）
)
$ErrorActionPreference = "Stop"
$repo = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Set-Location $repo
if (-not [System.IO.Path]::IsPathRooted($OutDir)) { $OutDir = Join-Path $repo $OutDir }

$tar = Join-Path $env:SystemRoot "System32\tar.exe"
if (-not (Test-Path $tar)) { throw "系统里没有 tar.exe（需要 Win10 1803+ / Win11）" }

if (-not $Version) {
    $Version = ([regex]::Match((Get-Content (Join-Path $repo "Cargo.toml") -Raw), '(?m)^\s*version\s*=\s*"([^"]+)"')).Groups[1].Value
}
if (-not $Version) { throw "读不到版本号" }
Write-Host "版本: $Version"

$app = Join-Path $repo "dist\orangeWallpaper"
if (-not (Test-Path "$app\orangeWallpaper.exe")) { throw "先跑 .\build.ps1 生成 $app" }

$stageRoot = Join-Path $OutDir "build"
$stage = Join-Path $stageRoot "orangeWallpaper-$Version"
$payload = Join-Path $stageRoot "payload"
Remove-Item $OutDir -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $stage, $payload | Out-Null

# ---- 1. 整理发布内容 ----
Copy-Item "$app\orangeWallpaper.exe" $stage -Force
Copy-Item (Join-Path $repo "config.ini") $stage -Force
Copy-Item (Join-Path $repo "LICENSE") $stage -Force
Copy-Item (Join-Path $repo "README.md"), (Join-Path $repo "README.en.md") $stage -Force -ErrorAction SilentlyContinue
foreach ($d in @("assets", "mpv", "videos")) {
    if (Test-Path "$app\$d") { Copy-Item "$app\$d" $stage -Recurse -Force }
}
Get-ChildItem $stage -Recurse -Include "*.old.ico", "wallpaper.log", "mpv.log" -ErrorAction SilentlyContinue | Remove-Item -Force
# 见文件头：Win10/11 用系统 d3dcompiler_47，这个 4.3 MB 的老 DLL 可以不发
Remove-Item "$stage\mpv\d3dcompiler_43.dll" -Force -ErrorAction SilentlyContinue

function Tar-Xz([string]$Target) {
    if (Test-Path $Target) { Remove-Item $Target -Force }
    & $tar -cJf $Target -C $stage . 2>&1 | Out-Null
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $Target)) { throw "tar 打包失败: $Target" }
}

# ---- 2. 便携版 tar.xz（最小）----
$portableXz = Join-Path $OutDir "orangeWallpaper-$Version-portable.tar.xz"
Write-Host "压缩 tar.xz（约 1 分钟）..."
Tar-Xz $portableXz
Write-Host ("便携版(tar.xz): {0}  {1:N1} MB" -f (Split-Path $portableXz -Leaf), ((Get-Item $portableXz).Length/1MB))

# ---- 3. 便携版 zip（兼容一切解压工具，体积最大，可 -SkipZip 跳过）----
$portableZip = Join-Path $OutDir "orangeWallpaper-$Version-portable.zip"
if (-not $SkipZip) {
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [System.IO.Compression.ZipFile]::CreateFromDirectory($stage, $portableZip, [System.IO.Compression.CompressionLevel]::Optimal, $true)
    Write-Host ("便携版(zip):    {0}  {1:N1} MB" -f (Split-Path $portableZip -Leaf), ((Get-Item $portableZip).Length/1MB))
}

# ---- 4. 安装程序：IExpress 只当外壳，真正压缩的是 app.tar.xz ----
Copy-Item (Join-Path $repo "tools\installer\setup.cmd"), (Join-Path $repo "tools\installer\install.ps1") $payload -Force
Copy-Item $portableXz (Join-Path $payload "app.tar.xz") -Force

$setup = Join-Path $OutDir "orangeWallpaper-$Version-setup.exe"
$sed = @"
[Version]
Class=IEXPRESS
SEDVersion=3
[Options]
PackagePurpose=InstallApp
ShowInstallProgramWindow=1
HideExtractAnimation=1
UseLongFileName=1
InsideCompressed=0
CAB_FixedSize=0
CAB_ResvCodeSigning=0
RebootMode=N
InstallPrompt=
DisplayLicense=
FinishMessage=
TargetName=$setup
FriendlyName=orangeWallpaper $Version
AppLaunched=setup.cmd
PostInstallCmd=<None>
AdminQuotaPolicy=
SourceFiles=SourceFiles
[SourceFiles]
SourceFiles0=$payload\
[SourceFiles0]
%FILE0%=
%FILE1%=
%FILE2%=
[Strings]
FILE0=setup.cmd
FILE1=install.ps1
FILE2=app.tar.xz
"@
$sedPath = Join-Path $stageRoot "owp.sed"
Set-Content -LiteralPath $sedPath -Value $sed -Encoding ascii

& (Join-Path $env:SystemRoot "System32\iexpress.exe") /N /Q $sedPath
$deadline = (Get-Date).AddSeconds(900)
while ((Get-Date) -lt $deadline) {
    if (-not (Get-Process iexpress, makecab -ErrorAction SilentlyContinue)) { break }
    Start-Sleep -Seconds 3
}
Get-ChildItem $OutDir -Filter "~*" -Force -ErrorAction SilentlyContinue | Remove-Item -Force
if (-not (Test-Path $setup)) { throw "安装程序没生成：$setup" }
Write-Host ("安装程序:       {0}  {1:N1} MB" -f (Split-Path $setup -Leaf), ((Get-Item $setup).Length/1MB))

# ---- 5. 校验值 ----
$sums = Join-Path $OutDir "SHA256SUMS.txt"
$targets = @($setup, $portableXz)
if (Test-Path $portableZip) { $targets += $portableZip }
Get-FileHash $targets -Algorithm SHA256 |
    ForEach-Object { "$($_.Hash.ToLower())  $(Split-Path $_.Path -Leaf)" } |
    Set-Content -LiteralPath $sums -Encoding ascii
Write-Host "校验值: $sums"
Get-Content $sums
