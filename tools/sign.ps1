# 给 exe 打 Authenticode 签名（用完 Windows SDK 里的 signtool，找不到会自动去 SDK 目录里找）
#
# 三种用法：
#   1) 本地测试（自签名证书，只对本机有意义，别人机器照样 SmartScreen 警告）
#        powershell -ExecutionPolicy Bypass -File tools\sign.ps1 -TestCert
#   2) 有 .pfx 证书文件
#        powershell -ExecutionPolicy Bypass -File tools\sign.ps1 -Pfx D:\cert\my.pfx -PfxPassword 123456
#   3) 证书已装在当前用户证书存储里（云签名/硬件令牌解锁后也会出现在这里）
#        powershell -ExecutionPolicy Bypass -File tools\sign.ps1 -Thumbprint ABCDEF...
#
# 默认签 target\release\orangeWallpaper.exe 和 dist\release\*.exe，可用 -Path 覆盖。
param(
  [string[]]$Path = @("target\release\orangeWallpaper.exe"),
  [string]$Pfx,
  [string]$PfxPassword,
  [string]$Thumbprint,
  [switch]$TestCert,
  [string]$TestSubject = "CN=orangeWallpaper Test Signing",
  [string]$TimestampUrl = "http://timestamp.digicert.com",
  [switch]$SkipTimestamp
)
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

# ---------- 找 signtool ----------
function Find-SignTool {
    $cmd = Get-Command signtool.exe -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    $roots = @("${env:ProgramFiles(x86)}\Windows Kits\10\bin", "$env:ProgramFiles\Windows Kits\10\bin")
    $found = @()
    foreach ($r in $roots) {
        if (-not (Test-Path $r)) { continue }
        $found += Get-ChildItem $r -Directory -ErrorAction SilentlyContinue |
            Where-Object { $_.Name -match '^\d+\.\d+\.\d+\.\d+$' } |
            ForEach-Object { Join-Path $_.FullName "x64\signtool.exe" } |
            Where-Object { Test-Path $_ }
    }
    if ($found.Count -eq 0) { return $null }
    # 版本号最大的那个 SDK
    return ($found | Sort-Object -Descending | Select-Object -First 1)
}

$signtool = Find-SignTool
if (-not $signtool) {
    throw "找不到 signtool.exe。装一个 Windows SDK（勾选 Windows SDK Signing Tools for Desktop Apps），或把 signtool 所在目录加进 PATH。"
}
Write-Host "signtool: $signtool"

# ---------- 决定用哪张证书 ----------
if ($TestCert -and -not $Pfx -and -not $Thumbprint) {
    $store = "Cert:\CurrentUser\My"
    $existing = Get-ChildItem $store -CodeSigningCert | Where-Object { $_.Subject -eq $TestSubject } |
        Sort-Object NotAfter -Descending | Select-Object -First 1
    if ($existing) {
        $cert = $existing
        Write-Host "复用已有的测试证书: $($cert.Thumbprint)"
    } else {
        $cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject $TestSubject `
            -KeyUsage DigitalSignature -KeySpec Signature -KeyLength 2048 -KeyAlgorithm RSA `
            -CertStoreLocation $store -NotAfter (Get-Date).AddYears(3) `
            -TextExtension @("2.5.29.37={text}1.3.6.1.5.5.7.3.3", "2.5.29.19={text}")
        Write-Host "已创建测试证书: $($cert.Thumbprint)"
    }
    $useThumb = $cert.Thumbprint
    Write-Host "注意：自签名证书只在本机可信（把公钥装进“受信任的根证书颁发机构”+“受信任的发布者”后本机不再报警），对别人没有任何作用。" -ForegroundColor Yellow
}
elseif ($Thumbprint) { $useThumb = $Thumbprint }
elseif (-not $Pfx) {
    # 没指定就用证书存储里第一个代码签名证书
    $cert = Get-ChildItem "Cert:\CurrentUser\My" -CodeSigningCert |
        Sort-Object NotAfter -Descending | Select-Object -First 1
    if (-not $cert) { throw "当前用户证书存储里没有代码签名证书；用 -Pfx 或 -TestCert。" }
    $useThumb = $cert.Thumbprint
    Write-Host "使用证书存储中的: $($cert.Subject) ($useThumb)"
}

# ---------- 逐个签名 ----------
$files = @()
foreach ($p in $Path) { $files += Get-ChildItem $p -File -ErrorAction SilentlyContinue }
if ($files.Count -eq 0) { throw "没有匹配到要签名的文件：$($Path -join ', ')" }

foreach ($f in $files) {
    Write-Host "签名中: $($f.FullName)"
    $cmdArgs = @("sign", "/fd", "SHA256")
    if ($Pfx) { $cmdArgs += @("/f", $Pfx); if ($PfxPassword) { $cmdArgs += @("/p", $PfxPassword) } }
    else { $cmdArgs += @("/sha1", $useThumb) }

    if (-not $SkipTimestamp -and $TimestampUrl) {
        & $signtool @($cmdArgs + @("/tr", $TimestampUrl, "/td", "SHA256", $f.FullName))
        if ($LASTEXITCODE -ne 0) {
            Write-Warning "带时间戳签名失败（退出码 $LASTEXITCODE），改成本地签名重试。没有时间戳的签名在证书过期后会失效。"
            & $signtool @($cmdArgs + $f.FullName)
        }
    } else {
        & $signtool @($cmdArgs + $f.FullName)
    }
    if ($LASTEXITCODE -ne 0) { throw "签名失败: $($f.Name)（退出码 $LASTEXITCODE）" }

    $sig = Get-AuthenticodeSignature $f.FullName
    Write-Host ("  -> Status={0}  Signer={1}" -f $sig.Status, ($(if ($sig.SignerCertificate) { $sig.SignerCertificate.Subject } else { "无" })))
    if ($sig.Status -ne "Valid") {
        Write-Host "     若 Status 是 UnknownError/NotTrusted，通常就是证书链没装到本机受信任存储（自签名必然如此）。" -ForegroundColor Yellow
    }
}
