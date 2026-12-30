# GitHub 发布物料 · v0.0.1

复制下面各段到 GitHub 对应位置即可。

---

## 1. 仓库简介（About → Description，一句话）

中文备选（≤350 字符，GitHub 建议 200 字符内更醒目）：

> 用 Rust 零依赖重制的 Windows 桌面视频动态壁纸，常驻托盘、mpv 渲染、约 470 KB 外壳程序，无广告无账号无网络请求。

英文：

> A zero-dependency Rust remake of a Windows desktop video wallpaper app: tray-resident, mpv-powered, ~470 KB shell, no ads, no account, no network access.

## 2. Topics（仓库首页 → ⚙️ → Topics）

```
rust windows wallpaper live-wallpaper video-wallpaper mpv win32 tray no-dependencies desktop
```

建议语言标记：Rust。

## 3. Release 标题与说明（Releases → Draft a new release）

Tag：`v0.0.1` 　Target：main 　Release title：`orangeWallpaper v0.0.1 — 首个公开版本`

### 正文（中文，可直接粘贴）

```markdown
首个公开版本。用 Rust 从零重写（原版为 C#），Win32 API 全部手写声明，**零第三方依赖**，
主程序只有约 470 KB，视频渲染交给内置的 mpv。

## 下载

| 文件 | 说明 | 大小 |
| --- | --- | --- |
| `orangeWallpaper-0.0.1-setup.exe` | 安装程序（推荐）。**安装目录可自定义**：直接回车用上次的位置（默认 `%LOCALAPPDATA%\Programs\orangeWallpaper`），也可以粘贴任意绝对路径或输入 `b` 打开文件夹选择框；装到受保护目录时自动请求管理员权限。自动建开始菜单快捷方式，并出现在"应用和功能"里可一键卸载。升级时回车即覆盖原目录，`config.ini` 原样保留。 | 35.1 MB |
| `orangeWallpaper-0.0.1-portable.tar.xz` | 绿色版（xz 压缩，体积最小，`tar -xf` 解压）。解压到任意目录，双击 `orangeWallpaper.exe` 即用，不写注册表。 | 34.9 MB |
| `orangeWallpaper-0.0.1-portable.zip` | 绿色版（Windows 资源管理器直接右键解压）。同上。 | 48.4 MB |

三个包都已内置 mpv 和一段演示视频，**开箱即用，不需要额外装什么**。

> 无人值守安装：先 `set OW_INSTALL_DIR=D:\Apps\orangeWallpaper` 再运行 `setup.exe`，安装器不再提问。

## 校验

```
4be70e0ed006db6c5653db66793132b1ce4e3768ed3a0fe62851ba39b4e71c98  orangeWallpaper-0.0.1-setup.exe
e383b44dec4fd381c612026f859b6d4af97e872c846d2623ff48f8df873bedd5  orangeWallpaper-0.0.1-portable.tar.xz
66573bcad6fe084033db227ae84a49d0b5f7056b27ed0545810064c4e08b1b2e  orangeWallpaper-0.0.1-portable.zip
```

## 三分钟上手

1. 安装（或解压绿色版）后程序直接开始播放，托盘区多一个橙子图标。
2. Win11 的托盘图标默认收在 `^` 折叠区里，找不到就点一下 `^`。
3. **右键**托盘图标可以暂停/继续、换视频、开开机自启、重新加载配置。
4. 想换自己的视频：编辑程序目录下的 `config.ini`，把 `video=` 改成你的视频路径（也支持填一个装着视频的文件夹），然后右键托盘 →「重新加载壁纸」。

## 功能

- 把本地视频铺在桌面图标下层，随分辨率自动 cover/contain/stretch
- mpv 渲染 + `hwdec=auto` 硬解，默认静音，空闲时 CPU 接近 0
- 暂停/继续、停止、换视频、开机自启（写 HKCU Run，可随时关掉）
- 单实例：重复双击只会叫出已有实例的托盘菜单
- 智能暂停：全屏应用/游戏自动让路，退出全屏自动恢复
- Explorer 重启（改分辨率、装主题）后自动重建窗口，不留黑屏
- 配置就一个 `config.ini`，改完点一下「重新加载壁纸」即可生效
- 日志 `wallpaper.log` 超过 4 MB 自动滚成 `wallpaper.old.log`
- 关机/注销安全退出：只停播放器，不在关机流程里重启它
- **无网络访问**：二进制里没有任何网络 API 符号，没有任何遥测

## 已知限制

- 仅 Windows x64（Win10/11）
- 同时只驱动一块显示器（`monitor=` 选哪块）
- 没有播放列表、没有图形设置界面，改配置靠 `config.ini`
- `proxy` / `proxy_height`（低内存模式）尚未移植，键位保留，设了也不生效，启动会打一条警告
- 任务栏透明功能已彻底移除，不修改系统
- **安装包未做代码签名**，首次运行 Windows 可能弹 SmartScreen「更多信息 → 仍要运行」；这是没有证书的必然结果，不是程序有问题
- exe 已带 `VERSIONINFO`（属性页可见 0.0.1.0 / 产品名 / 描述），版本号唯一来源是 `Cargo.toml`

## 从源码构建

需要 Rust 1.75+ 与 VS 生成工具（链接器）。不需要任何 crate，构建过程**完全离线**。

```
cargo build --release
powershell -ExecutionPolicy Bypass -File .\build.ps1
```

详见仓库里的 `README.md` / `README.en.md`。
```

### 英文短版（可选，贴在中文正文下方）

```markdown
## English

First public release. Rewritten from scratch in Rust (the original was C#), with Win32 declared
by hand and **zero third-party crates**; the shell is ~470 KB and delegates decoding/rendering to
a bundled mpv.

- `orangeWallpaper-0.0.1-setup.exe` — installer, per-user (no admin), installs to
  `%LOCALAPPDATA%\Programs\orangeWallpaper`, adds a Start-menu shortcut and an entry under
  "Apps & features".
- `orangeWallpaper-0.0.1-portable.zip` — portable, just unzip and run; writes no registry keys.

Both bundles ship mpv plus a short demo clip, so they work out of the box.
Right-click the tray icon for pause/resume, switching videos and autostart.
Edit `config.ini` to point `video=` at your own file or a folder of files.

Windows x64 only · single monitor · unsigned (SmartScreen may warn) · no network access.
See `README.en.md` for details.
```

## 4. 发布前的仓库设置小清单

- [ ] 仓库 Description / Topics 按上面填好
- [ ] `Cargo.toml` 版本已是 `0.0.1`（本版已改）
- [ ] `config.ini` 里 `video=videos\demo.mp4` 是相对路径，别让本地私有路径进仓库
- [ ] `dist/`、`target/`、`*.log` 加进 `.gitignore`
- [ ] Release 勾选 "Set as the latest release"
- [ ] 两个资产上传完后再把 SHA256 段落核对一遍
