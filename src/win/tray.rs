//! 托盘图标 + 右键菜单（对应原版 NotifyIcon / BuildTray）。
//! 直接使用 Shell_NotifyIconW；菜单为原生弹出菜单，点击后用 TPM_RETURNCMD 取回命令 ID。

use super::ffi;
use super::ffi::{HICON, HMENU, HWND, NOTIFYICONDATAW};
use crate::log;

/// 托盘回调消息：wnd_proc 里收到这个就开始处理托盘事件
pub const WM_TRAY: u32 = ffi::WM_APP + 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuCmd {
    TogglePause,
    ToggleMute,
    ChangeVideo,
    Reload,
    ToggleAutostart,
    OpenLog,
    Exit,
    None,
}

impl MenuCmd {
    fn from_id(id: u32) -> Self {
        match id {
            1 => MenuCmd::TogglePause,
            2 => MenuCmd::ToggleMute,
            3 => MenuCmd::ChangeVideo,
            4 => MenuCmd::Reload,
            5 => MenuCmd::ToggleAutostart,
            6 => MenuCmd::OpenLog,
            7 => MenuCmd::Exit,
            _ => MenuCmd::None,
        }
    }
}

pub struct Tray {
    hwnd: HWND,
    icon: HICON,
    added: bool,
    uid: u32,
    tip: String,

}

impl Tray {
    pub fn new(base_dir: &std::path::Path, hwnd: HWND, tooltip: &str) -> Self {
        let icon = load_app_icon(base_dir);
        let mut t = Tray {
            hwnd,
            icon,
            added: false,
            uid: 1,
            tip: tooltip.to_string(),

        };
        t.add();
        t
    }

    fn base(&self) -> NOTIFYICONDATAW {
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: self.uid,
            uFlags: ffi::NIF_MESSAGE | ffi::NIF_ICON | ffi::NIF_TIP | ffi::NIF_SHOWTIP,
            uCallbackMessage: WM_TRAY,
            hIcon: self.icon,
            szTip: [0; 128],
            dwState: 0,
            dwStateMask: 0,
            szInfo: [0; 256],
            uTimeoutOrVersion: 0,
            szInfoTitle: [0; 64],
            dwInfoFlags: 0,
            guidItem: ffi::GUID::default(),
            hBalloonIcon: std::ptr::null_mut(),
        };
        let tip: Vec<u16> = self.tip.encode_utf16().take(127).collect();
        nid.szTip[..tip.len()].copy_from_slice(&tip);
        nid
    }

    /// 资源管理器重启后重新注册图标（图标句柄仍有效，只需重新 NIM_ADD）。
    pub fn readd(&mut self) {
        self.added = false;
        self.add();
        log::info("托盘图标已重新注册");
    }

    fn add(&mut self) {
        unsafe {
            let mut nid = self.base();
            if ffi::Shell_NotifyIconW(ffi::NIM_ADD, &mut nid) != 0 {
                self.added = true;
                let mut ver = self.base();
                ver.uTimeoutOrVersion = ffi::NOTIFYICON_VERSION_4;
                ffi::Shell_NotifyIconW(ffi::NIM_SETVERSION, &mut ver);
            } else {
                log::warn("Shell_NotifyIconW(NIM_ADD) 失败");
            }
        }
    }

    pub fn set_tip(&mut self, tip: &str) {
        if self.tip == tip {
            return;
        }
        self.tip = tip.to_string();
        if !self.added {
            return;
        }
        unsafe {
            let mut nid = self.base();
            ffi::Shell_NotifyIconW(ffi::NIM_MODIFY, &mut nid);
        }
    }

    /// 气泡提醒：已按用户要求关闭，只写日志不弹通知（保留接口，方便需要时再打开）。
    pub fn balloon(&self, msg: &str, _warning: bool) {
        log::debug(&format!("[通知气泡已禁用] {msg}"));
    }

    /// 弹出菜单并返回所选命令。
    ///
    /// 关键点：TrackPopupMenu 要求宿主窗口是前台窗口，否则会立刻返回 0（菜单一闪不出）。
    /// 我们的宿主是隐藏窗口，直接 SetForegroundWindow 经常被系统拒绝，所以用
    /// AttachThreadInput 借用当前前台线程的输入状态再置前台——这是托盘程序的标准做法。
    /// 万一还是没弹出来（返回 0 且几乎没耗时），自动重试一次。
    pub fn popup(&self, paused: bool, muted: bool, autostart: bool) -> MenuCmd {
        for attempt in 0..2 {
            let started = std::time::Instant::now();
            let cmd = self.popup_once(paused, muted, autostart);
            let ms = started.elapsed().as_millis();
            if cmd != MenuCmd::None {
                return cmd;
            }
            // 正常人点菜单至少几百毫秒；瞬间返回 0 说明菜单压根没显示出来
            if ms > 300 {
                return MenuCmd::None; // 用户主动点了菜单外面，取消
            }
            log::warn(&format!(
                "托盘菜单未弹出（耗时 {ms}ms，第 {} 次），重试",
                attempt + 1
            ));
            unsafe {
                ffi::Sleep(120);
            }
        }
        MenuCmd::None
    }

    fn popup_once(&self, paused: bool, muted: bool, autostart: bool) -> MenuCmd {
        unsafe {
            let menu: HMENU = ffi::CreatePopupMenu();
            if menu.is_null() {
                return MenuCmd::None;
            }
            let item = |flags: u32, id: usize, text: &str| {
                let w = ffi::wide(text);
                ffi::AppendMenuW(menu, ffi::MF_STRING | flags, id, w.as_ptr());
            };
            let chk = |on: bool| if on { ffi::MF_CHECKED } else { 0 };
            item(chk(paused), 1, if paused { "继续播放" } else { "暂停播放" });
            item(chk(muted), 2, if muted { "取消静音" } else { "静音" });
            ffi::AppendMenuW(menu, ffi::MF_SEPARATOR, 0, std::ptr::null());
            item(0, 3, "更换壁纸视频…");
            item(0, 4, "重新加载壁纸");
            item(chk(autostart), 5, "开机自启");
            ffi::AppendMenuW(menu, ffi::MF_SEPARATOR, 0, std::ptr::null());
            item(0, 6, "打开日志");
            item(0, 7, "退出");

            // 借用前台线程的输入队列，让隐藏的宿主窗口临时成为前台
            let fg = ffi::GetForegroundWindow();
            let fg_tid = if fg.is_null() {
                0
            } else {
                ffi::GetWindowThreadProcessId(fg, std::ptr::null_mut())
            };
            let my_tid = ffi::GetCurrentThreadId();
            let attached = fg_tid != 0 && fg_tid != my_tid && ffi::AttachThreadInput(my_tid, fg_tid, 1) != 0;
            ffi::BringWindowToTop(self.hwnd);
            ffi::SetForegroundWindow(self.hwnd);

            let mut pt = ffi::POINT::default();
            ffi::GetCursorPos(&mut pt);
            let cmd = ffi::TrackPopupMenu(
                menu,
                ffi::TPM_LEFTALIGN | ffi::TPM_RIGHTBUTTON | ffi::TPM_RETURNCMD,
                pt.x,
                pt.y,
                0,
                self.hwnd,
                std::ptr::null(),
            );
            // 让菜单在点外面时也能正常消失
            ffi::PostMessageW(self.hwnd, ffi::WM_NULL, 0, 0);
            if attached {
                ffi::AttachThreadInput(my_tid, fg_tid, 0);
            }
            ffi::DestroyMenu(menu);
            let c = MenuCmd::from_id(cmd);
            log::debug(&format!("托盘菜单选择 {c:?}"));
            c
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            if self.added {
                let mut nid = self.base();
                ffi::Shell_NotifyIconW(ffi::NIM_DELETE, &mut nid);
                self.added = false;
            }
            if !self.icon.is_null() {
                ffi::DestroyIcon(self.icon);
                self.icon = std::ptr::null_mut();
            }
        }
    }
}

/// 载入 assets/app.ico：先找 exe 同级目录，找不到再回落到 base_dir（开发期从 target\debug 运行时
/// base_dir 是源码目录），都没有则返回空图标让系统用默认占位。
fn load_app_icon(base_dir: &std::path::Path) -> HICON {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_default();
    let mut candidates = vec![exe_dir.join("assets").join("app.ico")];
    let fallback = base_dir.join("assets").join("app.ico");
    if !candidates.contains(&fallback) {
        candidates.push(fallback);
    }
    for path in candidates {
        if !path.exists() {
            continue;
        }
        unsafe {
            let w = ffi::wide(&path.to_string_lossy());
            let h = ffi::LoadImageW(
                std::ptr::null_mut(),
                w.as_ptr(),
                ffi::IMAGE_ICON,
                0,
                0,
                ffi::LR_LOADFROMFILE | ffi::LR_DEFAULTSIZE,
            );
            if !h.is_null() {
                return h as HICON;
            }
        }
        log::warn(&format!("LoadImageW 图标失败: {}", path.display()));
    }
    std::ptr::null_mut()
}

// 供 host 使用：暴露一下勾选状态，避免重复查询
impl Tray {

}
