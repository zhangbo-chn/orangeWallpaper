# orangeWallpaper

[![License: MIT](https://img.shields.io/badge/license-MIT-green.svg)](LICENSE)
![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-blue.svg)
![Size](https://img.shields.io/badge/binary-470%20KB-lightgrey.svg)

把**本地视频**变成 Windows 桌面壁纸的小工具。托盘常驻、没有主窗口，双击即用，不装任何运行库。

English version: [README.en.md](README.en.md)

---

## 一句话概览

| | |
|---|---|
| 平台 | Windows 10 / 11（x64） |
| 播放引擎 | 自带 `mpv.exe`（播放本地视频文件） |
| 主程序体积 | 约 470 KB，纯 Rust + Win32，无第三方依赖 |
| 常驻形态 | 托盘图标 + 隐藏宿主窗口（无主界面） |
| 配置 | `config.ini`，键名与旧 C# 版完全一致，可直接复用 |
| 日志 | `wallpaper.log`（超过 4 MB 自动滚成 `wallpaper.old.log`） |

程序只做三件事：把视频画面**挂到桌面最底层**、**管理 mpv 的生命周期**、提供**托盘交互**。所有解码/渲染都交给 mpv。

## 下载与安装

到本仓库的 **Releases** 页面下载 v0.0.2，两种形态任选：

| 形态 | 文件 | 大小 | 用法 |
|---|---|---|---|
| 安装版（推荐） | `orangeWallpaper-0.0.2-setup.exe` | 35 MB | 双击安装，**安装目录可自定义**：直接回车沿用上次位置（默认 `%LOCALAPPDATA%\Programs\orangeWallpaper`），也可粘贴绝对路径或输入 `b` 打开文件夹选择框；装到 `Program Files` 这类受保护目录会自动请求管理员权限。自动建开始菜单快捷方式，出现在「应用和功能」里可一键卸载；升级回车即覆盖原目录并保留 `config.ini`。 |
| 绿色版（推荐） | `orangeWallpaper-0.0.2-portable.tar.xz` | 35 MB | 最小包。Win10 1803+/Win11 双击打开或右键「全部解压」即可（系统自带 tar），也可用 7-Zip；解压出的目录里双击 `orangeWallpaper.exe`。 |
| 绿色版（兼容） | `orangeWallpaper-0.0.2-portable.zip` | 48 MB | 体积最大但任何解压工具都能开。同上，解压即用。 |

两个包都**自带 mpv 和一段演示视频**，开箱即有画面。安装包未做代码签名，首次运行可能弹 SmartScreen 提示，点「更多信息 → 仍要运行」即可。

安装器会记住上一次的安装目录：再装/升级时直接回车就装回原处。批量部署可以不提问——`set OW_INSTALL_DIR=D:\Apps\orangeWallpaper` 后运行 `setup.exe`。

## 功能一览

- **视频当壁纸**：`mp4 / webm / mkv / mov / m4v / avi / wmv / gif`，也支持慢镜头、静态图片（当作 1 帧视频）。
- **画面适配**三种：`cover` 裁剪铺满（默认）、`contain` 完整显示留黑边、`stretch` 拉伸铺满。
- **多显示器支持**：按 `monitor=0/1/2…` 选一块屏（索引 0 恒为主屏），越界自动夹到有效范围。
- **声音可控**：默认静音（最省资源）；托盘一键开关，状态写回配置，换视频/重启后仍然保持。
- **全屏自动暂停**：检测到前台有全屏程序（游戏、视频、演示）就暂停壁纸，退出全屏自动恢复；排除了桌面自身、任务栏、被 DWM cloak 的窗口和本程序自己的窗口。专用 250 ms 快定时器专管这一项，实测进入全屏 ~170 ms 停解码、退出 ~70 ms 恢复，暂停期间 GPU 视频解码引擎占用归零。
- **暂停/继续即时生效**：命令异步投递，实测暂停约 0.3 秒画面停住、继续约 0.3 秒恢复运动，不会把界面卡住。
- **显示自愈**：不假设"挂上了就是显示了"。持续用像素运动检测确认画面真的在播；发现没显示会自动催 Explorer、重摆窗口、逐级换挂载策略。
- **资源管理器重启自动恢复**：任务栏崩溃 / 重启 explorer 后，托盘图标和壁纸都会自动重建，不用手动重启程序。
- **分辨率/显示器变化自适配**：坐标真的变了才重建，单纯的工作区变化只重新摆放。
- **单实例**：重复双击 exe 不会起第二份进程和第二个 mpv，而是把已在运行实例的托盘菜单弹出来。
- **干净退出**：mpv 挂在作业对象上，主程序被杀（任务管理器结束进程也算）时不会留下孤儿 mpv。
- **安静无打扰**：全部气泡通知已关闭，事件只写日志；不会在你看视频/打游戏时弹窗。
- **托盘菜单**：暂停/继续、静音/取消静音、更换视频、重新加载、开机自启、打开日志、退出。
- **开机自启**：写 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`，勾选状态实时反映注册表。
- **配置友好**：只更新认识的键，整行注释、未知键、键顺序、换行风格（CRLF/LF）、行尾 `; #` 注释都保留；UTF-8 BOM 也能正常读；写入走 `config.ini.tmp` + rename，断电不会留下截断的配置。

## 快速开始

1. 解压 `dist\orangeWallpaper` 到任意目录（例如 `D:\Tools\orangeWallpaper`）。
2. 把视频放进去，或编辑 `config.ini` 的 `video=`（可以是单个文件，也可以是一个文件夹——程序会取其中按名字排序的第一个视频）。
3. 双击 `orangeWallpaper.exe`。**没有主窗口**，图标在任务栏右下角通知区域；Win11 默认把新图标收进 `^` 折叠区。
4. **右键**托盘图标操作；左键单击没有动作（只写一行日志）。
5. 想换壁纸：右键 → 「更换壁纸视频…」选文件，路径会自动写回 `config.ini`。
6. 想关掉：右键 → 「退出」。若想它开机就生效：右键 → 「开机自启」。

## 托盘菜单

| 菜单项 | 行为 |
|---|---|
| 暂停播放 / 继续播放 | 切换暂停态，画面立刻停/走；打勾表示当前处于暂停 |
| 静音 / 取消静音 | 切换声音输出，写回 `audio=`，打勾表示当前静音 |
| 更换壁纸视频… | 原生文件选择框选视频，自动写回 `video=` 并即时生效 |
| 重新加载壁纸 | 重新读 `config.ini`，清掉暂停态并重建播放器（手改配置后用这个） |
| 开机自启 | 勾选状态来自注册表 Run 键，点击即写/删 |
| 打开日志 | 用记事本打开 `wallpaper.log` |
| 退出 | 停止 mpv、删除托盘图标、退出进程 |

## 配置文件 `config.ini`

| 键 | 取值 | 说明 |
|---|---|---|
| `video` | 文件路径 / 文件夹路径 | 相对路径以程序目录为基准；文件夹取排序第一个可播放文件 |
| `monitor` | `0`=主屏，`1`=第二块屏… | 越界自动夹到有效范围 |
| `fit` | `cover` / `contain` / `stretch` | 画面适配方式 |
| `audio` | `0` / `1` | 是否播放声音（默认 0，最省资源） |
| `volume` | `0`–`150` | 音量，默认 50 |
| `hwdec` | `auto` / `auto-safe` / `d3d11va` / `dxva2` / `no` | 硬件解码；画面异常或花屏可试 `no` |
| `mpv` | 路径或留空 | 留空则用 `程序目录\mpv\mpv.exe` |
| `mpv_args` | 追加参数 | 高级用法，一般留空；支持行尾 `; 注释` |
| `proxy` / `proxy_height` | `0` / `1` | **当前版本未实现**（低内存代理转码），设成 1 无效，启动日志会告警 |
| `debug` | `0` / `1` | `1` 时输出详细日志并额外生成 `mpv.log` |

改完配置：右键 → 「重新加载壁纸」（或重启程序）。

## 值得知道的行为

- **启动没有界面**：这是设计如此。Win11 把新托盘图标塞进 `^` 折叠区，所以"双击没反应"通常是图标被折叠了。再双击一次 exe 会直接弹出托盘菜单。
- **暂停是"真暂停"**：暂停后会校验桌面画面是否真的静止，仍在动就重新下发命令，连续两次失败会重启播放器（日志里有 `[vis] 暂停中画面仍在动`）。
- **静态画面不会被误判**：用图片或慢镜头视频当壁纸时，程序按"画面不动但颜色正常"判定为正常显示，不会因为"没检测到运动"就去换挂载策略。
- **换显示器/改分辨率**：重建后会自动重新确认可见性，最多几秒。
- **配置里有两条同名键**时以最后一条为准；程序回写会保留原顺序。
- **日志会滚动**：超过 4 MB 自动改名为 `wallpaper.old.log`，不会无限增长。

## 排障速查

| 现象 | 先看这里 |
|---|---|
| 双击没反应 | 通知区域右下角 `^`；再双击一次 exe 会弹出托盘菜单 |
| 桌面画面不动 | 自带 `videos\demo.mp4` 是慢速植物虚化，看着像静态；换节奏快的视频对比。日志找 `[vis] 连续两轮确认画面已在桌面上播放` |
| 桌面纯黑 | 日志找 `挂载策略`／`所有挂载策略都试过仍未显示`；按 `Win+D` 看一眼桌面，或把 `hwdec` 改成 `no` |
| 右键没菜单 | 日志找 `托盘菜单：打开`；若只有 `未弹出（耗时…ms）` 说明前台抢占失败，会自动重试一次 |
| 提示"未找到 mpv.exe" | 确认 `mpv\mpv.exe` 与主程序同目录 |
| 提示"视频文件不存在" | 检查 `video=` 路径（相对路径以程序目录为准）；配置带 BOM、引号都已兼容 |
| 有画面没声音 | 菜单里取消静音，或 `audio=1` |
| 播放卡顿 | `hwdec=auto-safe` 或 `no`；超大 4K 视频建议先自己转成屏幕尺寸（内置 proxy 模式还没实现） |

## 已知限制

- 同一时间只服务**一块显示器**（`monitor=` 选哪块）；多屏各自独立壁纸未实现。
- **播放列表/轮播**未实现，一个配置对应一个视频（或文件夹取第一个）。
- **低内存代理转码**（`proxy`）未实现，配置键保留但无效。
- **设置界面**未实现，全部通过托盘菜单 + `config.ini`。
- 仅 Windows；仅 x64。

## Code signing policy

**Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).**

签名只覆盖 CI 产出的 `orangeWallpaper.exe` 与 `orangeWallpaper-<version>-setup.exe`；`mpv/` 下是上游
未修改的第三方二进制，随包分发但不使用本项目的证书签名。角色分工、构建来源与隐私说明见
[`docs/code-signing-policy.md`](docs/code-signing-policy.md)。

**隐私**：本程序不会向任何外部系统传输信息，只有在你主动要求时才会读取你指定的本地视频文件；
二进制里没有任何网络 API 引用。

## 许可证

[MIT](LICENSE) © 2026 orangeWallpaper。

`mpv/mpv.exe` 与 `mpv/` 下的动态库来自 [mpv](https://mpv.io/) / FFmpeg 项目，遵循其各自的许可证
（GPLv2+/LGPL），与本项目的 MIT 许可相互独立。

## 从源码构建

```powershell
cd orangeWallpaper
cargo build --release      # 产物 target\release\orangeWallpaper.exe
.\build.ps1                # 编译 + 嵌入图标 + 组装 dist\orangeWallpaper（可直接分发）
```

- 构建不需要联网：零第三方 crate，Win32 全部在 `src\win\ffi.rs` 手工声明。
- `build.ps1` **不会覆盖** `dist\orangeWallpaper\config.ini`（避免冲掉你已经选好的视频路径）。
- 开发期可直接跑 `target\debug\orangeWallpaper.exe`：debug 构建在 exe 目录找不到配置时会回落到源码目录（release 不做这个回落）。
- **版本资源**：版本号唯一来源是 `Cargo.toml`，`build.ps1` 会把 `0.0.2` 写成 exe 的 `VERSIONINFO`（属性页里可见文件版本/产品版本/描述/版权），工具是 `tools\set-exe-version.ps1`，不需要装 Windows SDK。
- **签名**：`tools\sign.ps1` 负责 Authenticode 签名，`.\build.ps1 -Sign` 会在打包后顺手签 `dist` 里的 exe。

```powershell
.\tools\sign.ps1 -TestCert                                  # 本机自签名，只用于验证流程
.\tools\sign.ps1 -Pfx D:\cert\my.pfx -PfxPassword 123456     # 用 pfx 证书
.\tools\sign.ps1 -Thumbprint ABC123...                       # 用证书存储里已装的证书（云签名/令牌）
```

## 目录结构

```
orangeWallpaper/
├─ build.ps1               # 一键出 release + 组装可分发的 dist
├─ tools/build-release.ps1 # 一键出 setup.exe + portable.zip + SHA256SUMS
├─ config.ini              # 配置模板（键名与旧 C# 版一致）
├─ LICENSE                 # MIT
├─ assets/app.ico          # 程序/托盘图标
├─ videos/demo.mp4         # 自带示例视频
├─ mpv/                    # mpv.exe + 运行库（不上传仓库，见 .gitignore）
├─ tools/                  # 图标/版本资源、签名、出包、诊断与测试脚本
├─ docs/                   # 发布说明、签名政策、SignPath 接入步骤
├─ .github/workflows/      # CI：构建 + SignPath 签名 + 发 Release
└─ src/
   ├─ main.rs              # 入口：单实例、DPI、日志、消息循环
   ├─ host.rs              # 主控制器：巡检、全屏暂停、看门狗、菜单动作
   ├─ mpv.rs               # mpv 子进程 + 命名管道 IPC + 作业对象
   ├─ config.rs            # config.ini 读写（保留注释/顺序/换行）
   ├─ log.rs               # wallpaper.log（4 MB 滚动）
   └─ win/                 # ffi / wallpaper 挂载 / monitor / tray
```
