//! orangeWallpaper —— Windows 桌面动态视频壁纸（Rust 重制版）
//!
//! 分层：
//!   win/ffi       Win32 直接绑定
//!   win/wallpaper Progman/WorkerW 挂载与渲染窗口
//!   win/monitor   显示器枚举、全屏前台检测
//!   win/tray      托盘图标与原生右键菜单
//!   mpv           播放器子进程 + 命名管道 IPC + 作业对象
//!   host          主控制器（定时巡检、生命周期、菜单动作）
//!   config        与旧版兼容的 config.ini

#![windows_subsystem = "windows"]
#![allow(dead_code)]

mod config;
mod host;
mod log;
mod mpv;
mod win;

use std::path::PathBuf;
use std::ptr;

fn base_dir() -> PathBuf {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    // 开发期直接从 target\debug 运行：回落到源码目录，方便读 config.ini / mpv / assets。
    // 只在 debug 构建里启用：release 包会把编译机的源码绝对路径烘进 exe，
    // 分发包里 config.ini 一旦丢失就会去写编译机的目录，换台机器行为不一致。
    #[cfg(debug_assertions)]
    {
        if !exe_dir.join("config.ini").exists() {
            if let Some(manifest) = option_env!("CARGO_MANIFEST_DIR") {
                let p = PathBuf::from(manifest);
                if p.join("config.ini").exists() {
                    return p;
                }
            }
        }
    }
    exe_dir
}

fn main() {
    let dir = base_dir();
    // 先建日志再读配置：Config::load 的读取失败告警要能落盘
    log::init(dir.join("wallpaper.log"), false);
    let cfg = config::Config::load(&dir.join("config.ini"));
    log::set_verbose(cfg.debug);
    log::info(&format!("== orangeWallpaper 启动 dir={}", dir.display()));
    if cfg.proxy {
        // 这两个键目前只是保留位：Rust 版还没移植"生成屏幕等尺寸副本"的低内存模式，
        // 明确告警，避免用户以为改 proxy=1 生效了。
        log::warn("配置项 proxy/proxy_height 尚未实现（Rust 版暂未移植低内存模式），当前不生效");
    }

    unsafe {
        // 让窗口坐标与真实像素一致，避免缩放屏下尺寸算错
        let _ = win::ffi::SetProcessDPIAware();
    }

    if !acquire_single_instance() {
        log::warn("已有实例在运行，通知它显示托盘菜单后退出");
        host::broadcast_activate();
        return;
    }

    let mut h = host::Host::new(dir);
    h.start();
    if h.hwnd.is_null() {
        return;
    }
    // 启动即提示：避免"双击没反应"的错觉（Win11 默认把新托盘图标收进折叠区）
    if let Some(t) = h.tray.as_ref() {
        t.balloon("orangeWallpaper 已启动，图标在通知区域（点任务栏 ^ 可展开）", false);
    }
    h.run_message_loop();
    log::info("== 进程结束");
}

/// 单实例互斥体；返回 false 表示已在运行。
fn acquire_single_instance() -> bool {
    unsafe {
        let name = win::ffi::wide(r"Local\orangeWallpaper_SingleInstance");
        let handle = win::ffi::CreateMutexW(ptr::null(), 0, name.as_ptr());
        if handle.is_null() {
            return true;
        }
        win::ffi::GetLastError() != win::ffi::ERROR_ALREADY_EXISTS
    }
}
