# orangeWallpaper 安装脚本（由安装包里的 setup.cmd 通过 -File 调用）
# 目标：把 app.zip 解到 %LOCALAPPDATA%\Programs\orangeWallpaper，建开始菜单快捷方式、
#       写"应用和功能"里的卸载项、生成 uninstall.cmd，然后启动程序。
# 不需要管理员权限：全程只写 HKCU 和用户目录。

$ErrorActionPreference = 'Stop'
$Version = '0.0.1'
$AppName = 'orangeWallpaper'

function Write-Step($msg) { Write-Host "  $msg" }

try {
    Write-Host ""
    Write-Host "  $AppName $Version — 安装程序" -ForegroundColor Cyan
    Write-Host "  ------------------------------------"

    $zip = Join-Path $PSScriptRoot 'app.zip'
    if (-not (Test-Path -LiteralPath $zip)) { throw "安装包损坏：找不到 app.zip" }

    $dest = Join-Path $env:LOCALAPPDATA "Programs\$AppName"
    $exe  = Join-Path $dest "$AppName.exe"

    # 1) 先停掉正在运行的实例（便携版或旧版），否则 exe 被占用无法覆盖
    Write-Step "停止正在运行的 $AppName ..."
    Get-Process $AppName -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 500

    # 2) 解开到临时目录
    Write-Step "解压程序文件 ..."
    $tmp = Join-Path $env:TEMP ("ow_install_" + [guid]::NewGuid().ToString('N'))
    Expand-Archive -LiteralPath $zip -DestinationPath $tmp -Force

    # 3) 安装到目标目录；已存在的 config.ini（用户选好的视频路径）要保留
    New-Item -ItemType Directory -Force -Path $dest | Out-Null
    $cfgPath = Join-Path $dest 'config.ini'
    # 按字节备份（不做文本读写，避免中文路径被重新编码搞坏）
    $cfgBackup = Join-Path $env:TEMP ("ow_cfg_" + [guid]::NewGuid().ToString('N'))
    if (Test-Path -LiteralPath $cfgPath) { Copy-Item -LiteralPath $cfgPath -Destination $cfgBackup -Force }

    Write-Step "复制到 $dest ..."
    Copy-Item -Path (Join-Path $tmp '*') -Destination $dest -Recurse -Force
    if (Test-Path -LiteralPath $cfgBackup) {
        Copy-Item -LiteralPath $cfgBackup -Destination $cfgPath -Force
        Remove-Item -LiteralPath $cfgBackup -Force -ErrorAction SilentlyContinue
        Write-Step "已保留原有 config.ini"
    }
    Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue

    if (-not (Test-Path -LiteralPath $exe)) { throw "安装失败：$exe 没有生成" }

    # 4) 开始菜单快捷方式
    Write-Step "创建开始菜单快捷方式 ..."
    $startMenu = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'
    $lnk = Join-Path $startMenu "$AppName.lnk"
    $ws = New-Object -ComObject WScript.Shell
    $sc = $ws.CreateShortcut($lnk)
    $sc.TargetPath = $exe
    $sc.WorkingDirectory = $dest
    $sc.IconLocation = "$exe,0"
    $sc.Description = "orangeWallpaper - 桌面上播放本地视频壁纸"
    $sc.Save()

    # 5) 生成卸载脚本（用户点"应用和功能"里的卸载就是跑它）
    $uninstallCmd = @"
@echo off
taskkill /IM $AppName.exe /F >nul 2>&1
reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v $AppName /f >nul 2>&1
reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\$AppName" /f >nul 2>&1
del "%APPDATA%\Microsoft\Windows\Start Menu\Programs\$AppName.lnk" >nul 2>&1
start "" powershell -NoProfile -WindowStyle Hidden -Command "Start-Sleep -Seconds 2; Remove-Item -LiteralPath '$dest' -Recurse -Force -ErrorAction SilentlyContinue"
exit /b 0
"@
    $uninstallPath = Join-Path $dest 'uninstall.cmd'
    $uninstallCmd = $uninstallCmd -replace "`r?`n", "`r`n"
    [System.IO.File]::WriteAllText($uninstallPath, $uninstallCmd, [System.Text.Encoding]::Default)

    # 6) 写卸载注册表项（HKCU，不需要管理员）
    Write-Step "注册卸载信息 ..."
    $sizeKb = [int]((( Get-ChildItem -LiteralPath $dest -Recurse -File | Measure-Object Length -Sum).Sum) / 1KB)
    $key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$AppName"
    New-Item -Path $key -Force | Out-Null
    Set-ItemProperty -Path $key -Name 'DisplayName'      -Value "$AppName $Version"
    Set-ItemProperty -Path $key -Name 'DisplayVersion'   -Value $Version
    Set-ItemProperty -Path $key -Name 'Publisher'        -Value $AppName
    Set-ItemProperty -Path $key -Name 'DisplayIcon'      -Value "$exe,0"
    Set-ItemProperty -Path $key -Name 'InstallLocation'  -Value $dest
    Set-ItemProperty -Path $key -Name 'UninstallString'  -Value "cmd.exe /c `"`"$uninstallPath`"`""
    Set-ItemProperty -Path $key -Name 'QuietUninstallString' -Value "cmd.exe /c `"`"$uninstallPath`"`""
    Set-ItemProperty -Path $key -Name 'NoModify'         -Value 1 -Type DWord
    Set-ItemProperty -Path $key -Name 'NoRepair'         -Value 1 -Type DWord
    Set-ItemProperty -Path $key -Name 'EstimatedSize'    -Value $sizeKb -Type DWord
    Set-ItemProperty -Path $key -Name 'InstallDate'      -Value (Get-Date -Format 'yyyyMMdd')

    # 7) 启动
    Write-Step "启动 $AppName ..."
    Start-Process -FilePath $exe -WorkingDirectory $dest

    Write-Host "  ------------------------------------"
    Write-Host "  安装完成：$dest" -ForegroundColor Green
    Write-Host "  程序在任务栏通知区域（Win11 默认收在 ^ 折叠区），右键图标操作。"
    Write-Host ""
    Start-Sleep -Seconds 2
}
catch {
    Write-Host ""
    Write-Host "  安装失败：$($_.Exception.Message)" -ForegroundColor Red
    Write-Host "  请把上面的信息截图反馈。"
    Read-Host "按回车关闭"
    exit 1
}
