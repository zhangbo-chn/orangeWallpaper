@echo off
title orangeWallpaper 0.0.2 Setup
setlocal
cd /d "%~dp0"
rem Call powershell by absolute path: a trimmed PATH can hide the bare name
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "%~dp0install.ps1"
if errorlevel 1 pause
endlocal
