# orangeWallpaper

[![License: MIT](https://img.shields.io/badge/license-MIT-green.svg)](LICENSE)
![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-blue.svg)
![Size](https://img.shields.io/badge/binary-470%20KB-lightgrey.svg)

A small Windows app that turns a **local video** into your desktop wallpaper. It lives in the system tray, has no main window, runs straight from an unzipped folder and needs no runtimes installed.

中文版：[README.md](README.md)

---

## At a glance

| | |
|---|---|
| Platform | Windows 10 / 11 (x64) |
| Playback engine | Bundled `mpv.exe` (plays local video files) |
| Main binary | ~470 KB, pure Rust + Win32, no third-party dependencies |
| Footprint | Tray icon + hidden host window (no UI) |
| Configuration | `config.ini`, key names identical to the legacy C# version |
| Logging | `wallpaper.log` (rolls over to `wallpaper.old.log` past 4 MB) |

The program only does three things: put the video **at the very bottom of the desktop**, **manage the mpv process**, and provide **tray interaction**. Decoding and rendering are entirely mpv's job.

## Download and install

Grab v0.0.2 from this repository's **Releases** page — pick either form:

| Form | File | Size | How it works |
|---|---|---|---|
| Installer (recommended) | `orangeWallpaper-0.0.2-setup.exe` | 35 MB | Installs with a **custom install directory**: press Enter to reuse the last location (default `%LOCALAPPDATA%\Programs\orangeWallpaper`), paste any absolute path, or type `b` to pick a folder; installing into `Program Files`-style locations triggers a UAC elevation prompt automatically. Adds a Start-menu shortcut and an entry under "Apps & features" for one-click uninstall. Upgrading with Enter overwrites the same folder and keeps your `config.ini`. |
| Portable (recommended) | `orangeWallpaper-0.0.2-portable.tar.xz` | 35 MB | Smallest. Windows 10 1803+/11 can open or extract it out of the box (built-in tar); 7-Zip works too. Run `orangeWallpaper.exe` from the extracted folder. |
| Portable (compatible) | `orangeWallpaper-0.0.2-portable.zip` | 48 MB | Largest but readable by any unzip tool. Unzip anywhere and run; no registry keys, deleting the folder is the uninstall. |

Both bundles **ship mpv and a short demo clip**, so there is a picture on first run. The installer is unsigned, so SmartScreen may warn once — choose "More info → Run anyway".

The installer remembers the last install directory: press Enter on a later run to reinstall in the same place. For unattended deployment, `set OW_INSTALL_DIR=D:\Apps\orangeWallpaper` before running `setup.exe`.

## Features

- **Video as wallpaper**: `mp4 / webm / mkv / mov / m4v / avi / wmv / gif`, including slow-motion clips and still images (treated as a one-frame video).
- **Three fit modes**: `cover` (crop to fill, default), `contain` (letterbox), `stretch`.
- **Multi-monitor aware**: pick a screen with `monitor=0/1/2…` (index 0 is always the primary); out-of-range values are clamped.
- **Controllable audio**: muted by default (cheapest); one-click toggle from the tray. The choice is written back to the config and survives video changes and restarts.
- **Auto-pause on fullscreen**: pauses the wallpaper when a fullscreen app is in the foreground (games, video, presentations) and resumes on exit. Desktop windows, the taskbar, DWM-cloaked windows and the app's own windows are excluded. A dedicated 250 ms timer drives this check: measured ~170 ms to stop decoding on entering fullscreen and ~70 ms to resume, with GPU video-decode utilization dropping to zero while paused.
- **Instant pause/resume**: commands are queued asynchronously — measured ~0.3 s for the picture to stop and ~0.3 s to resume, without blocking the UI.
- **Display self-healing**: "attached" is not assumed to mean "visible". The app keeps verifying with pixel-motion checks and, if the picture is not showing, nudges Explorer, restacks the window and escalates through mount strategies.
- **Survives Explorer restarts**: after a taskbar crash or `explorer.exe` restart, both the tray icon and the wallpaper are recreated automatically.
- **Resolution/display change handling**: rebuilds only when the geometry actually changes; workspace-only changes just reposition.
- **Single instance**: launching the exe again does not create a second process or a second mpv — it opens the running instance's tray menu instead.
- **Clean exit**: mpv is tied to a job object, so no orphan mpv is left behind even if the main process is killed from Task Manager.
- **Quiet by design**: all balloon notifications are disabled; events go to the log only. Nothing pops up while you watch a video or play a game.
- **Tray menu**: pause/resume, mute/unmute, change video, reload, autostart, open log, exit.
- **Autostart**: writes `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`; the checkmark reflects the actual registry value.
- **Config-friendly**: only known keys are rewritten — full-line comments, unknown keys, key order, line endings (CRLF/LF) and trailing `; #` comments are preserved. UTF-8 BOM is handled. Saves go through `config.ini.tmp` + rename, so a power loss never leaves a truncated config.

## Quick start

1. Unzip `dist\orangeWallpaper` anywhere (e.g. `D:\Tools\orangeWallpaper`).
2. Put a video inside it, or edit `video=` in `config.ini` (a file path, or a folder — the first playable file in alphabetical order is used).
3. Double-click `orangeWallpaper.exe`. **There is no main window**; the icon sits in the notification area. Windows 11 hides new icons in the `^` overflow by default.
4. **Right-click** the tray icon to operate it; a left click has no action (it only writes a log line).
5. To change the wallpaper: right-click → "更换壁纸视频…" (Change wallpaper video…) and pick a file; the path is written back to `config.ini`.
6. To quit: right-click → "退出" (Exit). To run at logon: right-click → "开机自启" (Autostart).

## Tray menu

| Item | Behaviour |
|---|---|
| Pause / Resume | Toggles pause; the picture stops/starts immediately; a checkmark shows the paused state |
| Mute / Unmute | Toggles audio output and writes `audio=` back; a checkmark shows the muted state |
| Change wallpaper video… | Native file picker; writes `video=` and applies immediately |
| Reload wallpaper | Re-reads `config.ini`, clears the pause state and recreates the player (use this after hand-editing the config) |
| Autostart | Checkmark comes from the Run key; clicking writes or deletes it |
| Open log | Opens `wallpaper.log` in Notepad |
| Exit | Stops mpv, removes the tray icon and terminates |

## `config.ini`

| Key | Value | Meaning |
|---|---|---|
| `video` | file or folder path | Relative paths resolve against the program folder; a folder picks the first playable file in sorted order |
| `monitor` | `0` = primary, `1` = second… | Out-of-range values are clamped |
| `fit` | `cover` / `contain` / `stretch` | How the picture is fitted |
| `audio` | `0` / `1` | Play sound (default 0, cheapest) |
| `volume` | `0`–`150` | Volume, default 50 |
| `hwdec` | `auto` / `auto-safe` / `d3d11va` / `dxva2` / `no` | Hardware decoding; try `no` if the picture looks broken |
| `mpv` | path or empty | Empty means `program folder\mpv\mpv.exe` |
| `mpv_args` | extra arguments | Advanced; usually empty. Trailing `; comment` is supported |
| `proxy` / `proxy_height` | `0` / `1` | **Not implemented** in this version (low-memory proxy transcode); setting 1 has no effect and logs a warning |
| `debug` | `0` / `1` | `1` enables verbose logging and writes `mpv.log` as well |

After editing: right-click → "Reload wallpaper" (or restart the app).

## Behaviour worth knowing

- **No UI on startup** — by design. Windows 11 tucks new tray icons into the `^` overflow, so "double-click does nothing" is usually a hidden icon. Launching the exe a second time pops the tray menu.
- **Pause is real**: after pausing, the app verifies that the desktop picture actually stopped. If it is still moving the command is re-sent, and two consecutive failures restart the player (look for `[vis] 暂停中画面仍在动` in the log).
- **Static content is not a failure**: with an image or a slow clip as wallpaper, "no motion but normal colours" is treated as healthy — the app will not start switching mount strategies just because nothing moves.
- **Monitor/resolution changes**: after a rebuild the app re-confirms visibility, usually within seconds.
- **Duplicate keys** in the config: the last one wins; rewriting keeps the original order.
- **Log rollover**: past 4 MB the file is renamed to `wallpaper.old.log`, so it never grows without bound.

## Troubleshooting

| Symptom | Where to look |
|---|---|
| Double-click does nothing | Check the `^` overflow next to the clock; launching the exe again pops the tray menu |
| Desktop picture does not move | The bundled `videos\demo.mp4` is a slow, blurred plant clip that looks almost still — try a faster video. In the log look for `[vis] 连续两轮确认画面已在桌面上播放` |
| Desktop is black | Log lines around `挂载策略` / `所有挂载策略都试过仍未显示`; press `Win+D` to look at the desktop, or set `hwdec=no` |
| Right-click shows no menu | Look for `托盘菜单：打开`; a line with `未弹出（耗时…ms）` means the foreground grab failed and a retry happened automatically |
| "未找到 mpv.exe" | Make sure `mpv\mpv.exe` sits next to the main exe |
| "视频文件不存在" | Check the `video=` path (relative to the program folder); BOM and quoted values are handled |
| Picture but no sound | Unmute from the tray menu, or set `audio=1` |
| Stuttering playback | Try `hwdec=auto-safe` or `no`; for very large 4K sources, pre-scale to screen size yourself (the built-in proxy mode is not implemented yet) |

## Known limitations

- **One monitor at a time** (`monitor=`); independent wallpapers per monitor are not implemented.
- **No playlist/rotation**: one config maps to one video (or the first file in a folder).
- **Low-memory proxy transcode** (`proxy`) is not implemented — the keys exist but do nothing.
- **No settings UI**: everything goes through the tray menu and `config.ini`.
- Windows only, x64 only.

## Code signing policy

**Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).**

Signing covers only the CI-built `orangeWallpaper.exe` and `orangeWallpaper-<version>-setup.exe`. The files
under `mpv/` are unmodified upstream binaries redistributed with the package and are **not** signed with
this project's certificate. Roles, build provenance and the privacy statement are documented in
[`docs/code-signing-policy.md`](docs/code-signing-policy.md).

**Privacy**: this program transfers no information to other networked systems. It only reads the local
video files you point it at; the binary contains no network API imports.

## License

[MIT](LICENSE) © 2026 orangeWallpaper.

`mpv/mpv.exe` and the libraries under `mpv/` come from the [mpv](https://mpv.io/) / FFmpeg projects and
remain under their own licenses (GPLv2+/LGPL); the MIT license of this project does not cover them.

## Building from source

```powershell
cd orangeWallpaper
cargo build --release      # -> target\release\orangeWallpaper.exe
.\build.ps1                # build + embed icon + assemble dist\orangeWallpaper (ready to ship)
```

- No network needed to build: zero third-party crates; all Win32 bindings are declared by hand in `src\win\ffi.rs`.
- `build.ps1` **never overwrites** `dist\orangeWallpaper\config.ini`, so your chosen video path is not clobbered.
- For development you can run `target\debug\orangeWallpaper.exe` directly: a debug build falls back to the source folder when no `config.ini` is found next to the exe (release builds do not).
- **Version resource**: `Cargo.toml` is the single source of truth for the version. `build.ps1` writes it into the exe as `VERSIONINFO` (File/Product version, description, copyright show up in the Properties page) via `tools\set-exe-version.ps1` — no Windows SDK required.
- **Signing**: `tools\sign.ps1` produces an Authenticode signature; `.\build.ps1 -Sign` signs the exe in `dist` right after packaging.

```powershell
.\tools\sign.ps1 -TestCert                                  # self-signed, local testing only
.\tools\sign.ps1 -Pfx D:\cert\my.pfx -PfxPassword 123456     # sign with a .pfx
.\tools\sign.ps1 -Thumbprint ABC123...                       # sign with a cert already in the store
```

## Layout

```
orangeWallpaper/
├─ build.ps1               # one-shot release build + distributable dist folder
├─ config.ini              # config template (same keys as the legacy C# version)
├─ assets/app.ico          # app / tray icon
├─ videos/demo.mp4         # sample video
├─ mpv/                    # mpv.exe + runtime libraries
├─ tools/                  # icon generation, diagnostics & test scripts
└─ src/
   ├─ main.rs              # entry: single instance, DPI, logging, message loop
   ├─ host.rs              # controller: tick, fullscreen pause, watchdog, menu actions
   ├─ mpv.rs               # mpv child process + named-pipe IPC + job object
   ├─ config.rs            # config.ini read/write (preserves comments/order/EOL)
   ├─ log.rs               # wallpaper.log (4 MB rollover)
   └─ win/                 # ffi / wallpaper mount / monitor / tray
```
