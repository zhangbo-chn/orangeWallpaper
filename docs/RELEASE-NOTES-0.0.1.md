## orangeWallpaper v0.0.1

C# 版用 Rust 重写：零第三方 crate、主程序 466 KB、托盘常驻、mpv 渲染、无网络请求。
三个包都自带 mpv 和演示视频，装完直接有画面。

### 下载

| 文件 | 说明 | 大小 |
|---|---|---|
| `orangeWallpaper-0.0.1-setup.exe` | 安装版（推荐）：**安装目录可自定义**（回车沿用上次位置，默认 `%LOCALAPPDATA%`；也可粘路径或输 `b` 选文件夹），装到受保护目录时自动提权；有开始菜单快捷方式，可在「应用和功能」卸载；升级保留配置 | 35 MB |
| `orangeWallpaper-0.0.1-portable.tar.xz` | 绿色版（推荐）：最小包。Win10 1803+/Win11 双击打开或右键「全部解压」即可，无需第三方软件 | 35 MB |
| `orangeWallpaper-0.0.1-portable.zip` | 绿色版（兼容）：任何解压工具都能开，体积最大 | 48 MB |

### 用法

1. 安装或解压后自动开始播放，托盘区出现橙子图标（Win11 收在 `^` 里）
2. **右键**托盘图标：暂停/继续、换视频、开机自启、静音、重新加载配置
3. 换自己的视频：改程序目录 `config.ini` 里的 `video=`（可填视频文件或文件夹），再点「重新加载壁纸」

### 功能

- 支持 mp4 / mkv / webm / mov / avi / gif，`cover`/`contain`/`stretch` 三种适配
- 全屏程序自动暂停，退出全屏自动恢复
- 暂停/继续约 0.3 秒生效；Explorer 重启后自动恢复，不留黑屏
- 单实例、开机自启（可随时关）、默认静音
- 安装器可选安装目录并记住：直接回车沿用、换目录时沿用旧 `config.ini`、可顺手删掉旧目录（无人值守用 `OW_INSTALL_DIR` 环境变量）
- 配置就是一个 `config.ini`，保留注释和顺序；日志超 4 MB 自动滚动

### 已知限制

- 仅 Windows 10/11 x64；同时只服务一块显示器
- 无播放列表、无设置界面，`proxy`（低内存转码）未实现
- 任务栏透明功能已移除，不修改系统设置
- 安装包未签名，首次运行可能弹 SmartScreen → 更多信息 → 仍要运行

### 校验

```
4be70e0ed006db6c5653db66793132b1ce4e3768ed3a0fe62851ba39b4e71c98  orangeWallpaper-0.0.1-setup.exe
e383b44dec4fd381c612026f859b6d4af97e872c846d2623ff48f8df873bedd5  orangeWallpaper-0.0.1-portable.tar.xz
66573bcad6fe084033db227ae84a49d0b5f7056b27ed0545810064c4e08b1b2e  orangeWallpaper-0.0.1-portable.zip
```

MIT License · 详见 [README](README.md) / [code signing policy](docs/code-signing-policy.md)
