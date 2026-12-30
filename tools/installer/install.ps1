# orangeWallpaper 安装脚本（由安装包里的 setup.cmd 通过 -File 调用）
# 功能：可选择安装目录（并记住，升级时回车即沿用）、必要时请求管理员权限、
#       解压 app.tar.xz、建开始菜单快捷方式、写卸载项与"记住路径"、生成 uninstall.cmd、启动程序。
# 权限：默认只写 HKCU + 用户目录；装到 Program Files 这类受保护目录时才提权。
param(
  [string]$Target = "",     # 预指定安装目录（内部用：管理员提权后回传）
  [switch]$Elevated         # 已处于管理员进程
)
$ErrorActionPreference = 'Stop'
$AppName    = 'orangeWallpaper'
$Version    = '0.0.2'
$DefaultDir = Join-Path $env:LOCALAPPDATA "Programs\$AppName"
$RememberKey  = "HKCU:\Software\$AppName"
$UninstallKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$AppName"

function Write-Step($m) { Write-Host "  $m" }

# ---------- 记住的历史安装目录 ----------
function Get-RememberedDir {
    if (Test-Path $RememberKey) {
        $v = (Get-ItemProperty -Path $RememberKey -Name InstallPath -ErrorAction SilentlyContinue).InstallPath
        if ($v) { return $v }
    }
    if (Test-Path $UninstallKey) {
        $v = (Get-ItemProperty -Path $UninstallKey -Name InstallLocation -ErrorAction SilentlyContinue).InstallLocation
        if ($v) { return $v }
    }
    return $null
}

# ---------- 目标目录是否可写（不存在就判断最近的已存在父目录） ----------
function Test-CanWrite([string]$dir) {
    try {
        $probeDir = $dir
        while ($probeDir -and -not (Test-Path -LiteralPath $probeDir)) { $probeDir = Split-Path $probeDir -Parent }
        if (-not $probeDir) { return $false }
        $probe = Join-Path $probeDir ('.ow_wtest_' + [guid]::NewGuid().ToString('N'))
        [IO.File]::WriteAllText($probe, 'x')
        Remove-Item -LiteralPath $probe -Force
        return $true
    } catch { return $false }
}

# ---------- 文件夹选择框（WinForms，出问题就退回手输） ----------
function Pick-Folder([string]$start) {
    try {
        Add-Type -AssemblyName System.Windows.Forms -ErrorAction Stop
        $dlg = New-Object System.Windows.Forms.FolderBrowserDialog
        $dlg.Description = "选择 $AppName 的安装目录"
        $dlg.ShowNewFolderButton = $true
        if ($start -and (Test-Path -LiteralPath (Split-Path $start -Parent))) { $dlg.SelectedPath = $start }
        if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK -and $dlg.SelectedPath) { return $dlg.SelectedPath }
    } catch { }
    return $null
}

try {
    Write-Host ""
    Write-Host "  $AppName $Version — 安装程序" -ForegroundColor Cyan
    Write-Host "  ------------------------------------"

    $pkg = Join-Path $PSScriptRoot 'app.tar.xz'
    if (-not (Test-Path -LiteralPath $pkg)) { throw '安装包损坏：找不到 app.tar.xz' }

    $previous   = Get-RememberedDir
    $defaultDir = if ($previous) { $previous } else { $DefaultDir }
    $auto       = $false

    # ---------- 1. 选安装目录 ----------
    # 无人值守：预先设置环境变量 OW_INSTALL_DIR=目标目录，安装器不再提问（脚本/CI 用）
    if (-not $Elevated -and -not $Target -and $env:OW_INSTALL_DIR) {
        $Target = $env:OW_INSTALL_DIR.Trim().Trim('"').TrimEnd('\')
        $auto = $true
        Write-Step "无人值守安装到 $Target"
    }
    if (-not $Elevated -and -not $Target) {
        Write-Host ""
        Write-Host "  安装目录（直接回车 = $defaultDir）"
        Write-Host "  也可以粘贴绝对路径，或输入 b 打开文件夹选择框"
        while ($true) {
            $ans = Read-Host '  目录'
            if ([string]::IsNullOrWhiteSpace($ans)) { $Target = $defaultDir; break }
            if ($ans.Trim().ToLower() -eq 'b') {
                $picked = Pick-Folder $defaultDir
                if ($picked) { $Target = $picked; break } else { continue }
            }
            $t = $ans.Trim().Trim('"').TrimEnd('\')
            if (-not [IO.Path]::IsPathRooted($t)) { Write-Host "  需要绝对路径，例如 D:\Apps\$AppName" -ForegroundColor Yellow; continue }
            $Target = $t; break
        }
    }

    $dest    = $Target.TrimEnd('\')
    $exe     = Join-Path $dest "$AppName.exe"
    $cfgPath = Join-Path $dest 'config.ini'

    # ---------- 2. 权限检查 / 提权 ----------
    if (-not (Test-CanWrite $dest)) {
        if ($Elevated) { throw "没有写入权限：$dest" }
        Write-Host ""
        Write-Host "  当前用户没有权限写入 $dest（Program Files 之类的受保护目录）" -ForegroundColor Yellow
        $ans = Read-Host '  用管理员权限重新安装？(Y/n)'
        if ($ans.Trim().ToLower() -eq 'n') { throw '已取消安装' }
        Write-Step '正在请求管理员权限 ...'
        $ps  = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
        $arg = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$($MyInvocation.MyCommand.Path)`"", '-Elevated', '-Target', "`"$dest`"")
        Start-Process -FilePath $ps -ArgumentList $arg -Verb RunAs -Wait
        Write-Host "  管理员进程已结束，安装目录：$dest"
        Start-Sleep -Seconds 2
        exit 0
    }

    # ---------- 3. 停掉正在运行的实例 ----------
    Write-Step "停止正在运行的 $AppName ..."
    Get-Process $AppName -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 500

    # ---------- 4. 解压到临时目录（系统自带 tar.exe） ----------
    Write-Step '解压程序文件（xz，约 20 秒）...'
    $tmp = Join-Path $env:TEMP ('ow_install_' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Force -Path $tmp | Out-Null
    $tar = Join-Path $env:SystemRoot 'System32\tar.exe'
    if (-not (Test-Path $tar)) { throw '系统缺少 tar.exe，需要 Windows 10 1803 或更高版本' }
    & $tar -xf $pkg -C $tmp
    if ($LASTEXITCODE -ne 0) { throw "解压失败（tar 退出码 $LASTEXITCODE）" }

    # ---------- 5. 安装；已有 config.ini 按字节保留（换目录时从旧目录沿用） ----------
    New-Item -ItemType Directory -Force -Path $dest | Out-Null
    $cfgBackup = Join-Path $env:TEMP ('ow_cfg_' + [guid]::NewGuid().ToString('N'))
    $hadCfg = $false
    if (Test-Path -LiteralPath $cfgPath) {
        Copy-Item -LiteralPath $cfgPath -Destination $cfgBackup -Force; $hadCfg = $true
    } elseif ($previous -and $previous.TrimEnd('\') -ne $dest) {
        $oldCfg = Join-Path $previous 'config.ini'
        if (Test-Path -LiteralPath $oldCfg) {
            Copy-Item -LiteralPath $oldCfg -Destination $cfgBackup -Force; $hadCfg = $true
            Write-Step '已从旧安装目录沿用 config.ini'
        }
    }

    Write-Step "复制到 $dest ..."
    Copy-Item -Path (Join-Path $tmp '*') -Destination $dest -Recurse -Force
    if ($hadCfg) {
        Copy-Item -LiteralPath $cfgBackup -Destination $cfgPath -Force
        Remove-Item -LiteralPath $cfgBackup -Force -ErrorAction SilentlyContinue
        Write-Step '已保留原有 config.ini'
    }
    Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath (Join-Path $dest 'mpv\d3dcompiler_43.dll') -Force -ErrorAction SilentlyContinue

    if (-not (Test-Path -LiteralPath $exe)) { throw "安装失败：$exe 没有生成" }

    # ---------- 6. 开始菜单快捷方式 ----------
    Write-Step '创建开始菜单快捷方式 ...'
    $startMenu = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'
    $lnk = Join-Path $startMenu "$AppName.lnk"
    $ws = New-Object -ComObject WScript.Shell
    $sc = $ws.CreateShortcut($lnk)
    $sc.TargetPath = $exe
    $sc.WorkingDirectory = $dest
    $sc.IconLocation = "$exe,0"
    $sc.Description = "$AppName - 桌面上播放本地视频壁纸"
    $sc.Save()

    # ---------- 7. 卸载脚本（实际安装路径写死进去） ----------
    $uninstallCmd = @"
@echo off
"%SystemRoot%\System32\taskkill.exe" /IM $AppName.exe /F >nul 2>&1
"%SystemRoot%\System32\reg.exe" delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v $AppName /f >nul 2>&1
"%SystemRoot%\System32\reg.exe" delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\$AppName" /f >nul 2>&1
"%SystemRoot%\System32\reg.exe" delete "HKCU\Software\$AppName" /f >nul 2>&1
del "%APPDATA%\Microsoft\Windows\Start Menu\Programs\$AppName.lnk" >nul 2>&1
start "" "%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -WindowStyle Hidden -Command "Start-Sleep -Seconds 2; Remove-Item -LiteralPath '$dest' -Recurse -Force -ErrorAction SilentlyContinue"
exit /b 0
"@
    $uninstallPath = Join-Path $dest 'uninstall.cmd'
    $uninstallCmd = $uninstallCmd -replace "`r?`n", "`r`n"
    [System.IO.File]::WriteAllText($uninstallPath, $uninstallCmd, [System.Text.Encoding]::Default)

    # ---------- 8. 注册表：卸载项 + 记住路径 ----------
    Write-Step '注册卸载信息 / 记住安装路径 ...'
    $sizeKb = [int](((Get-ChildItem -LiteralPath $dest -Recurse -File | Measure-Object Length -Sum).Sum) / 1KB)
    New-Item -Path $UninstallKey -Force | Out-Null
    Set-ItemProperty -Path $UninstallKey -Name 'DisplayName'     -Value "$AppName $Version"
    Set-ItemProperty -Path $UninstallKey -Name 'DisplayVersion'  -Value $Version
    Set-ItemProperty -Path $UninstallKey -Name 'Publisher'       -Value $AppName
    Set-ItemProperty -Path $UninstallKey -Name 'DisplayIcon'     -Value "$exe,0"
    Set-ItemProperty -Path $UninstallKey -Name 'InstallLocation' -Value $dest
    Set-ItemProperty -Path $UninstallKey -Name 'UninstallString' -Value "cmd.exe /c `"`"$uninstallPath`"`""
    Set-ItemProperty -Path $UninstallKey -Name 'QuietUninstallString' -Value "cmd.exe /c `"`"$uninstallPath`"`""
    Set-ItemProperty -Path $UninstallKey -Name 'NoModify'        -Value 1 -Type DWord
    Set-ItemProperty -Path $UninstallKey -Name 'NoRepair'        -Value 1 -Type DWord
    Set-ItemProperty -Path $UninstallKey -Name 'EstimatedSize'   -Value $sizeKb -Type DWord
    Set-ItemProperty -Path $UninstallKey -Name 'InstallDate'     -Value (Get-Date -Format 'yyyyMMdd')

    New-Item -Path $RememberKey -Force | Out-Null
    Set-ItemProperty -Path $RememberKey -Name 'InstallPath' -Value $dest
    Set-ItemProperty -Path $RememberKey -Name 'Version'     -Value $Version

    # ---------- 9. 启动 ----------
    Write-Step "启动 $AppName ..."
    Start-Process -FilePath $exe -WorkingDirectory $dest

    Write-Host '  ------------------------------------'
    Write-Host "  安装完成：$dest" -ForegroundColor Green
    Write-Host "  程序在任务栏通知区域（Win11 默认收在 ^ 折叠区），右键图标操作。"
    Write-Host "  下次升级直接回车就装回这个目录。"
    Write-Host ''

    # ---------- 10. 换了目录就问要不要清理旧目录（无人值守时只提示，不自动删） ----------
    if ($previous -and $previous.TrimEnd('\') -ne $dest -and (Test-Path -LiteralPath $previous)) {
        if ($auto) {
            Write-Host "  旧安装目录仍在：$previous（未自动删除）" -ForegroundColor Yellow
        } else {
            Write-Host "  检测到旧安装目录：$previous" -ForegroundColor Yellow
            $ans = Read-Host '  删除旧目录？(Y/n)'
            if ($ans.Trim().ToLower() -ne 'n') {
                Get-Process $AppName -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
                Start-Sleep -Milliseconds 500
                Remove-Item -LiteralPath $previous -Recurse -Force -ErrorAction SilentlyContinue
                if (Test-Path -LiteralPath $previous) { Write-Host "  旧目录未完全删除，请手动清理：$previous" -ForegroundColor Yellow }
                else { Write-Host '  旧目录已删除。' }
                Start-Process -FilePath $exe -WorkingDirectory $dest
            }
        }
    }

    Start-Sleep -Seconds 2
}
catch {
    $msg = $_.Exception.Message
    # 探测通过、实际写入时才被拒绝的情况：给出提权选项
    if (-not $Elevated -and $dest -and ($msg -match '拒绝访问|Access is denied|UnauthorizedAccess')) {
        Write-Host ''
        Write-Host "  写入 $dest 被拒绝（权限不足）" -ForegroundColor Yellow
        $ans = Read-Host '  用管理员权限重试？(Y/n)'
        if ($ans.Trim().ToLower() -ne 'n') {
            $ps  = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
            $arg = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$($MyInvocation.MyCommand.Path)`"", '-Elevated', '-Target', "`"$dest`"")
            try { Start-Process -FilePath $ps -ArgumentList $arg -Verb RunAs -Wait; exit 0 } catch { }
        }
    }
    Write-Host ''
    Write-Host "  安装失败：$msg" -ForegroundColor Red
    Write-Host '  请把上面的信息截图反馈。'
    Read-Host '按回车关闭'
    exit 1
}
