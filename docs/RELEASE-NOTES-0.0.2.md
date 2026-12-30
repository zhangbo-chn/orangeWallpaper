## orangeWallpaper v0.0.2

小版本更新：安装目录可自定义并记住，全屏检测从"每秒一次"改成独立 250 ms 快通道，暂停时 GPU 视频解码占用直接归零。

### 本次新增

- **安装器可选目录**：直接回车用上次的位置（默认 `%LOCALAPPDATA%`），粘贴任意绝对路径，或输 `b` 打开文件夹选择框；装到 `Program Files` 自动请求管理员权限
- **记住安装路径**：写 `HKCU\Software\orangeWallpaper\InstallPath`，下次升级回车就装回原处
- **换目录不丢配置**：新目录没有 `config.ini` 时，自动从旧目录按字节沿用
- **可顺手清理旧目录**：装到新位置后会问"删除旧目录？(Y/n)"
- **无人值守安装**：`set OW_INSTALL_DIR=D:\Apps\orangeWallpaper` 后再运行 `setup.exe`，全程不提问
- **全屏暂停更快**：专用 250 ms 定时器，实测进入全屏约 170–280 ms 停止解码、退出约 70 ms 恢复，暂停期间 GPU 视频解码引擎占用 0%
- 安装/卸载脚本改用绝对路径调用 `powershell.exe`、`taskkill.exe`、`reg.exe`，PATH 被裁剪也不会失败

### 下载

| 文件 | 说明 | 大小 |
|---|---|---|
| `orangeWallpaper-0.0.2-setup.exe` | 安装版（推荐）：安装目录可自定义并记住，有开始菜单快捷方式，可在「应用和功能」卸载；升级保留配置 | 35 MB |
| `orangeWallpaper-0.0.2-portable.tar.xz` | 绿色版（推荐）：最小包。Win10 1803+/Win11 双击打开或右键「全部解压」即可，无需第三方软件 | 35 MB |
| `orangeWallpaper-0.0.2-portable.zip` | 绿色版（兼容）：任何解压工具都能开，体积最大 | 48 MB |

### 用法

1. 安装或解压后自动开始播放，托盘区出现橙子图标（Win11 收在 `^` 里）
2. **右键**托盘图标：暂停/继续、换视频、开机自启、静音、重新加载配置
3. 换自己的视频：改程序目录 `config.ini` 里的 `video=`（可填视频文件或文件夹），再点「重新加载壁纸」

### 功能

- 支持 mp4 / mkv / webm / mov / avi / gif，`cover`/`contain`/`stretch` 三种适配
- 全屏程序自动暂停，暂停期间 GPU 解码占用归零；退出全屏自动恢复
- 暂停/继续约 0.3 秒生效；Explorer 重启后自动恢复，不留黑屏
- 单实例、开机自启（可随时关）、默认静音
- 配置就是一个 `config.ini`，保留注释和顺序；日志超 4 MB 自动滚动
- 无网络访问：二进制里没有任何网络 API 符号，没有任何遥测

### 已知限制

- 仅 Windows 10/11 x64；同时只服务一块显示器；全屏暂停只在壁纸所在那块屏上判定
- 无播放列表、无设置界面，`proxy`（低内存转码）未实现
- 不修改系统设置（任务栏透明功能已彻底移除）
- 安装包未签名，首次运行可能弹 SmartScreen → 更多信息 → 仍要运行

### 校验

```
2bd63372ca418122864facd3f7e4bfe5e34ecea450f56feabf11b685657c543a  orangeWallpaper-0.0.2-setup.exe
e815c127a2bc6f5a335d684c2a7b24a095140e3adcad1161c31c341fc920d2d7  orangeWallpaper-0.0.2-portable.tar.xz
ad6cd39e7e4c5be05b092fd5b043ecd2243c02e19a02e2acf4742235be49236d  orangeWallpaper-0.0.2-portable.zip
```

MIT License · 详见 [README](../README.md) / [code signing policy](code-signing-policy.md)
