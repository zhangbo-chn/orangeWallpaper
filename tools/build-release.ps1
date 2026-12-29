# 一键出发布包：绿色版 zip + 安装程序 exe + SHA256SUMS
# 依赖：先跑过 .\build.ps1（dist\orangeWallpaper 已就绪）、Windows 自带 iexpress.exe
# 用法：.\tools\build-release.ps1            （版本号自动取 Cargo.toml）
#       .\tools\build-release.ps1 -Version 0.0.1
param(
    [string]$Version = "",
    [string]$OutDir = "dist\release"
)
$ErrorActionPreference = "Stop"
$repo = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Set-Location $repo
if (-not [System.IO.Path]::IsPathRooted($OutDir)) { $OutDir = Join-Path $repo $OutDir }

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

# ---- 1. 整理发布内容：模板 config.ini、不含日志、含 README ----
Copy-Item "$app\orangeWallpaper.exe" $stage -Force
Copy-Item (Join-Path $repo "config.ini") $stage -Force
Copy-Item (Join-Path $repo "LICENSE") $stage -Force
Copy-Item (Join-Path $repo "README.md"), (Join-Path $repo "README.en.md") $stage -Force -ErrorAction SilentlyContinue
foreach ($d in @("assets", "mpv", "videos")) {
    if (Test-Path "$app\$d") { Copy-Item "$app\$d" $stage -Recurse -Force }
}
Get-ChildItem $stage -Recurse -Include "*.old.ico", "wallpaper.log", "mpv.log" -ErrorAction SilentlyContinue | Remove-Item -Force

Add-Type -AssemblyName System.IO.Compression.FileSystem

# ---- 2. 绿色版 ----
$portable = Join-Path $OutDir "orangeWallpaper-$Version-portable.zip"
[System.IO.Compression.ZipFile]::CreateFromDirectory($stage, $portable, [System.IO.Compression.CompressionLevel]::Optimal, $true)
Write-Host "绿色版: $portable"

# ---- 3. 安装程序（IExpress 自解压：setup.cmd + install.ps1 + app.zip）----
Copy-Item (Join-Path $repo "tools\installer\setup.cmd"), (Join-Path $repo "tools\installer\install.ps1") $payload -Force
[System.IO.Compression.ZipFile]::CreateFromDirectory($stage, (Join-Path $payload "app.zip"), [System.IO.Compression.CompressionLevel]::Optimal, $false)

$setup = Join-Path (Resolve-Path $OutDir).Path "orangeWallpaper-$Version-setup.exe"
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
FILE2=app.zip
"@
$sedPath = Join-Path $stageRoot "owp.sed"
Set-Content -LiteralPath $sedPath -Value $sed -Encoding ascii

& "$env:WINDIR\System32\iexpress.exe" /N /Q $sedPath
# iexpress 是异步的：等 makecab 收工
$deadline = (Get-Date).AddSeconds(600)
while ((Get-Date) -lt $deadline) {
    if (-not (Get-Process iexpress, makecab -ErrorAction SilentlyContinue)) { break }
    Start-Sleep -Seconds 3
}
Get-ChildItem $OutDir -Filter "~*" -Force -ErrorAction SilentlyContinue | Remove-Item -Force
if (-not (Test-Path $setup)) { throw "安装程序没生成：$setup" }
Write-Host "安装程序: $setup"

# ---- 4. 校验值 ----
$sums = Join-Path $OutDir "SHA256SUMS.txt"
Get-FileHash $setup, $portable -Algorithm SHA256 |
    ForEach-Object { "$($_.Hash.ToLower())  $(Split-Path $_.Path -Leaf)" } |
    Set-Content -LiteralPath $sums -Encoding ascii
Write-Host "校验值: $sums"
Get-Content $sums
