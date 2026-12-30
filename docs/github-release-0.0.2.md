# GitHub 发布物料 · v0.0.2

复制下面各段到 GitHub 对应位置即可。

---

## 1. 仓库简介（About → Description，一句话）

> 用 Rust 零依赖重制的 Windows 桌面视频动态壁纸，常驻托盘、mpv 渲染、约 470 KB 外壳程序，无广告无账号无网络请求。

英文：

> A zero-dependency Rust remake of a Windows desktop video wallpaper app: tray-resident, mpv-powered, ~470 KB shell, no ads, no account, no network access.

## 2. Topics（仓库首页 → ⚙️ → Topics）

```
rust windows wallpaper live-wallpaper video-wallpaper mpv win32 tray no-dependencies desktop
```

## 3. Release 标题与说明（Releases → Draft a new release）

Tag：`v0.0.2` 　Target：main 　Release title：`orangeWallpaper v0.0.2 — 安装目录可选，全屏暂停更快`

> 说明正文直接用 `docs/RELEASE-NOTES-0.0.2.md`（精简版，适合发布 Release 用）。

### 英文短版（可选，贴在中文正文下方）

```markdown
## English

v0.0.2 — smaller updates on top of the first release.

- **Custom install directory**: press Enter to reuse the last location, paste any absolute path,
  or type `b` to pick a folder. Installing into `Program Files`-style locations asks for elevation
  automatically, and the chosen path is remembered for the next upgrade (existing `config.ini` is
  carried over byte-for-byte). Unattended: `set OW_INSTALL_DIR=D:\Apps\orangeWallpaper` before setup.
- **Faster fullscreen pause**: a dedicated 250 ms timer drives the check — measured ~170–280 ms to
  stop decoding when a fullscreen app takes the foreground, ~70 ms to resume, GPU video-decode
  utilization drops to zero while paused.
- Installer/uninstaller now call `powershell.exe`, `taskkill.exe` and `reg.exe` by absolute path,
  so a trimmed PATH cannot break installation.

Assets: `orangeWallpaper-0.0.2-setup.exe` (35 MB), `orangeWallpaper-0.0.2-portable.tar.xz`
(35 MB), `orangeWallpaper-0.0.2-portable.zip` (48 MB). All ship mpv plus a demo clip.
Windows x64 only · single monitor · unsigned (SmartScreen may warn) · no network access.
```

## 4. 校验（与 `dist/release/SHA256SUMS.txt` 一致）

```
2bd63372ca418122864facd3f7e4bfe5e34ecea450f56feabf11b685657c543a  orangeWallpaper-0.0.2-setup.exe
e815c127a2bc6f5a335d684c2a7b24a095140e3adcad1161c31c341fc920d2d7  orangeWallpaper-0.0.2-portable.tar.xz
ad6cd39e7e4c5be05b092fd5b043ecd2243c02e19a02e2acf4742235be49236d  orangeWallpaper-0.0.2-portable.zip
```

## 5. 发布前的仓库设置小清单

- [ ] `Cargo.toml` 版本已是 `0.0.2`
- [ ] `tools\installer\install.ps1` 里的 `$Version` 与 `setup.cmd` 的标题版本一致（0.0.2）
- [ ] `config.ini` 里 `video=videos\demo.mp4` 是相对路径，别让本地私有路径进仓库
- [ ] `dist/`、`target/`、`*.log` 在 `.gitignore` 里
- [ ] 三个资产上传完后再把 SHA256 段落核对一遍
- [ ] Release 勾选 "Set as the latest release"
