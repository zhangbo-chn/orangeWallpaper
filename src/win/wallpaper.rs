//! 桌面挂载：Progman / WorkerW 定位、渲染窗口创建与定位、可见性像素探针。
//! 策略与原 C# 版一致（这台机器是 Win11 raised-desktop 模式，主路径是 Progman 分层子窗口）：
//!   1. 经典路径：WorkerW（含 DefView 的宿主之后的同级 WorkerW）
//!   2. Progman 分层子窗口 + LWA_ALPHA；不可见时用 0x052C(0xD,0x1) 让 Explorer 切到透明壁纸模式
//!   3. DefView 子窗口
//!   4. 兜底：Progman 子窗口（尽力而为）
//! 每步都用洋红探针验证"是否真的看得见"，避免出现"挂上了但屏幕没变化"。

use super::ffi;
use super::ffi::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use crate::log;

use std::sync::Once;

const WALL_CLASS: &str = "OrangeWallpaperRender";
const WALL_WINDOW_NAME: &str = "orangeWallpaper";

const WS_EX_NOREDIRECTIONBITMAP: isize = 0x0020_0000;
const SMTO_NORMAL: u32 = 0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Placement {
    WorkerW,
    ProgmanChild,
    DefViewChild,
}

pub struct Desktop {
    pub parent: HWND,
    pub defview: HWND,
    pub placement: Placement,
    pub progman: HWND,
}

static REGISTER_ONCE: Once = Once::new();

unsafe extern "system" fn wall_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        ffi::WM_PAINT => {
            let mut ps: ffi::PAINTSTRUCT = std::mem::zeroed();
            let hdc = ffi::BeginPaint(hwnd, &mut ps);
            if !hdc.is_null() {
                // 没渲染出画面时涂纯黑：watchdog 正是靠"采样全黑"判断窗口真的没显示
                let brush = ffi::GetStockObject(ffi::BLACK_BRUSH) as ffi::HBRUSH;
                ffi::FillRect(hdc, &ps.rcPaint, brush);
                ffi::EndPaint(hwnd, &ps);
            }
            0
        }
        ffi::WM_ERASEBKGND => 1,
        _ => ffi::DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn register_class() {
    REGISTER_ONCE.call_once(|| unsafe {
        let cls = ffi::wide(WALL_CLASS);
        let wc = ffi::WNDCLASSEXW {
            cbSize: std::mem::size_of::<ffi::WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(wall_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: ffi::GetModuleHandleW(std::ptr::null()),
            hIcon: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: ffi::GetStockObject(ffi::BLACK_BRUSH) as ffi::HBRUSH,
            lpszMenuName: std::ptr::null(),
            lpszClassName: cls.as_ptr(),
            hIconSm: std::ptr::null_mut(),
        };
        if ffi::RegisterClassExW(&wc) == 0 {
            log::warn(&format!("RegisterClassExW 失败 class={WALL_CLASS}"));
        }
    });
}

/// 创建壁纸渲染窗口。
fn create_wall_window(parent: HWND, layered: bool) -> HWND {
    register_class();
    unsafe {
        let cls = ffi::wide(WALL_CLASS);
        let name = ffi::wide(WALL_WINDOW_NAME);
        let ex = ffi::WS_EX_NOACTIVATE | if layered { ffi::WS_EX_LAYERED } else { 0 };
        let hwnd = ffi::CreateWindowExW(
            ex,
            cls.as_ptr(),
            name.as_ptr(),
            ffi::WS_CHILD | ffi::WS_VISIBLE | ffi::WS_CLIPSIBLINGS | ffi::WS_CLIPCHILDREN,
            0,
            0,
            16,
            16,
            parent,
            std::ptr::null_mut(),
            ffi::GetModuleHandleW(std::ptr::null()),
            std::ptr::null_mut(),
        );
        if hwnd.is_null() {
            let err = ffi::GetLastError();
            log::error(&format!(
                "CreateWindowExW 壁纸窗口失败 err={err} layered={layered} parent={parent:?}"
            ));
            if layered {
                // 某些环境不接受分层子窗口，退回普通子窗口
                return create_wall_window_plain(parent);
            }
            return hwnd;
        }
        if layered {
            // 子窗口分层必须显式给 alpha，否则完全不绘制
            ffi::SetLayeredWindowAttributes(hwnd, 0, 255, ffi::LWA_ALPHA);
        }
        hwnd
    }
}

/// 不带分层的普通子窗口（退路）。
fn create_wall_window_plain(parent: HWND) -> HWND {
    register_class();
    unsafe {
        let cls = ffi::wide(WALL_CLASS);
        let name = ffi::wide(WALL_WINDOW_NAME);
        let hwnd = ffi::CreateWindowExW(
            ffi::WS_EX_NOACTIVATE,
            cls.as_ptr(),
            name.as_ptr(),
            ffi::WS_CHILD | ffi::WS_VISIBLE | ffi::WS_CLIPSIBLINGS | ffi::WS_CLIPCHILDREN,
            0,
            0,
            16,
            16,
            parent,
            std::ptr::null_mut(),
            ffi::GetModuleHandleW(std::ptr::null()),
            std::ptr::null_mut(),
        );
        log::info(&format!("普通子窗口创建结果 hwnd={hwnd:?} parent={parent:?}"));
        hwnd
    }
}

// ---------------- 桌面窗口定位 ----------------

unsafe fn find_progman() -> HWND {
    let shell = ffi::GetShellWindow();
    if !shell.is_null() {
        return shell;
    }
    let mut p = ffi::FindWindowW(ffi::wide("Progman").as_ptr(), std::ptr::null());
    if !p.is_null() {
        return p;
    }
    struct Ctx {
        found: HWND,
    }
    extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> ffi::BOOL {
        unsafe {
            let ctx = &mut *(lparam as *mut Ctx);
            if ffi::get_class_name(hwnd) == "Progman" {
                ctx.found = hwnd;
                return ffi::FALSE;
            }
            ffi::TRUE
        }
    }
    let mut ctx = Ctx { found: std::ptr::null_mut() };
    ffi::EnumWindows(Some(cb), &mut ctx as *mut Ctx as LPARAM);
    if ctx.found.is_null() {
        p = std::ptr::null_mut();
    } else {
        p = ctx.found;
    }
    p
}

/// 顶层窗口里"持有 SHELLDLL_DefView 的那个 WorkerW"。
unsafe fn find_defview_holder() -> (HWND, HWND) {
    let cls_w = ffi::wide("WorkerW");
    let cls_dv = ffi::wide("SHELLDLL_DefView");
    let mut h = ffi::FindWindowExW(std::ptr::null_mut(), std::ptr::null_mut(), cls_w.as_ptr(), std::ptr::null());
    while !h.is_null() {
        let dv = ffi::FindWindowExW(h, std::ptr::null_mut(), cls_dv.as_ptr(), std::ptr::null());
        if !dv.is_null() {
            return (h, dv);
        }
        h = ffi::FindWindowExW(std::ptr::null_mut(), h, cls_w.as_ptr(), std::ptr::null());
    }
    (std::ptr::null_mut(), std::ptr::null_mut())
}

unsafe fn find_workerw_after(holder: HWND) -> HWND {
    if holder.is_null() {
        return std::ptr::null_mut();
    }
    let cls = ffi::wide("WorkerW");
    ffi::FindWindowExW(std::ptr::null_mut(), holder, cls.as_ptr(), std::ptr::null())
}

/// 0x052C：让 Explorer 生成/切换到透明壁纸宿主。
unsafe fn raise_workerw(progman: HWND) {
    let mut res: usize = 0;
    ffi::SendMessageTimeoutW(progman, 0x052C, 0xD, 0x1, SMTO_NORMAL, 1500, &mut res);
    std::thread::sleep(std::time::Duration::from_millis(120));
    ffi::SendMessageTimeoutW(progman, 0x052C, 0, 0, SMTO_NORMAL, 1500, &mut res);
    std::thread::sleep(std::time::Duration::from_millis(120));
}

/// 把窗口压到 Progman 子窗口的最底层（在桌面图标层之下）。
fn push_to_bottom(hwnd: HWND) {
    unsafe {
        ffi::SetWindowPos(
            hwnd,
            1usize as HWND, // HWND_BOTTOM
            0,
            0,
            0,
            0,
            ffi::SWP_NOMOVE | ffi::SWP_NOSIZE | ffi::SWP_NOACTIVATE,
        );
    }
}

// ---------------- 对外：建立挂载 ----------------

pub struct Attached {
    pub wall: HWND,
    pub desk: Desktop,
    /// 实际使用的挂载策略序号（供看门狗降级时推进）
    pub strategy: usize,
}

/// 挂载策略总数：0=Progman\WorkerW 1=顶层 WorkerW 2=Progman 子窗口 3=DefView 子窗口
pub const STRATEGY_COUNT: usize = 4;

pub fn strategy_name(idx: usize) -> &'static str {
    match idx {
        0 => "Progman\\WorkerW",
        1 => "顶层WorkerW",
        2 => "Progman子窗口",
        _ => "DefView子窗口",
    }
}

/// 从指定策略开始尝试挂载；失败则自动往后试，全部失败返回 None。
/// `prefer` 用于看门狗降级时指定起点。
pub fn attach(monitor: &RECT, prefer: usize) -> Option<Attached> {
    let start = prefer.min(STRATEGY_COUNT - 1);
    for step in 0..STRATEGY_COUNT {
        let idx = (start + step) % STRATEGY_COUNT;
        if let Some((wall, desk)) = try_strategy(idx, monitor) {
            log::info(&format!("挂载策略 {idx}（{}）成功 wall={wall:?}", strategy_name(idx)));
            return Some(Attached { wall, desk, strategy: idx });
        }
        log::warn(&format!("挂载策略 {idx}（{}）失败，尝试下一个", strategy_name(idx)));
    }
    None
}

fn try_strategy(idx: usize, monitor: &RECT) -> Option<(HWND, Desktop)> {
    unsafe {
        let progman = find_progman();
        if progman.is_null() {
            log::warn("未找到 Progman 窗口（Explorer 未运行或正在重启）");
            return None;
        }
        let defview = ffi::FindWindowExW(
            progman,
            std::ptr::null_mut(),
            ffi::wide("SHELLDLL_DefView").as_ptr(),
            std::ptr::null(),
        );

        match idx {
            0 => {
                // Win11：Progman 的子窗口 WorkerW 就是桌面画布
                let mut pw = ffi::FindWindowExW(
                    progman,
                    std::ptr::null_mut(),
                    ffi::wide("WorkerW").as_ptr(),
                    std::ptr::null(),
                );
                if pw.is_null() {
                    raise_workerw(progman);
                    pw = ffi::FindWindowExW(
                        progman,
                        std::ptr::null_mut(),
                        ffi::wide("WorkerW").as_ptr(),
                        std::ptr::null(),
                    );
                }
                if pw.is_null() {
                    return None;
                }
                let wall = create_wall_window(pw, false);
                if wall.is_null() {
                    return None;
                }
                let desk = Desktop { parent: pw, defview, placement: Placement::WorkerW, progman };
                position(wall, &desk, monitor);
                Some((wall, desk))
            }
            1 => {
                // Win10：持有 DefView 的宿主之后的同级 WorkerW
                let (mut holder, _dv) = find_defview_holder();
                let mut workerw = find_workerw_after(holder);
                if workerw.is_null() {
                    raise_workerw(progman);
                    let (h2, _d2) = find_defview_holder();
                    holder = h2;
                    workerw = find_workerw_after(holder);
                }
                if workerw.is_null() {
                    return None;
                }
                let wall = create_wall_window(workerw, false);
                if wall.is_null() {
                    return None;
                }
                let desk = Desktop { parent: workerw, defview, placement: Placement::WorkerW, progman };
                position(wall, &desk, monitor);
                Some((wall, desk))
            }
            2 => {
                let wall = create_wall_window_plain(progman);
                if wall.is_null() {
                    return None;
                }
                let desk = Desktop { parent: progman, defview, placement: Placement::ProgmanChild, progman };
                position(wall, &desk, monitor);
                push_to_bottom(wall);
                Some((wall, desk))
            }
            _ => {
                if defview.is_null() {
                    return None;
                }
                let wall = create_wall_window(defview, false);
                if wall.is_null() {
                    return None;
                }
                let desk = Desktop { parent: defview, defview, placement: Placement::DefViewChild, progman };
                position(wall, &desk, monitor);
                Some((wall, desk))
            }
        }
    }
}

/// 让 Explorer 切到透明壁纸宿主模式（看门狗发现"挂上了但没显示"时反复尝试）。
pub fn nudge_transparency() {
    unsafe {
        let progman = find_progman();
        if progman.is_null() {
            return;
        }
        let mut res: usize = 0;
        ffi::SendMessageTimeoutW(progman, 0x052C, 0xD, 0x1, SMTO_NORMAL, 1500, &mut res);
        log::info("[vis] 已发送 0x052C(0xD,0x1) 让桌面切透明壁纸模式");
    }
}

/// 重新压回最底层（降级/重摆时用）。
pub fn restack(wall: HWND, desk: &Desktop, monitor: &RECT) {
    position(wall, desk, monitor);
    if desk.placement != Placement::WorkerW {
        push_to_bottom(wall);
    }
}

/// 把壁纸窗口摆到指定显示器区域（坐标换算到父窗口客户区）。
pub fn position(wall: HWND, desk: &Desktop, monitor: &RECT) {
    if wall.is_null() {
        return;
    }
    unsafe {
        let mut rc: RECT = *monitor;
        if !desk.parent.is_null() {
            ffi::MapWindowPoints(std::ptr::null_mut(), desk.parent, &mut rc, 2);
        }
        let insert_after: HWND = match desk.placement {
            Placement::DefViewChild => {
                let list = ffi::FindWindowExW(
                    desk.parent,
                    std::ptr::null_mut(),
                    ffi::wide("SysListView32").as_ptr(),
                    std::ptr::null(),
                );
                if list.is_null() {
                    1usize as HWND
                } else {
                    list
                }
            }
            Placement::ProgmanChild => {
                if !desk.defview.is_null() && ffi::IsWindow(desk.defview) != 0 {
                    desk.defview
                } else {
                    1usize as HWND
                }
            }
            Placement::WorkerW => std::ptr::null_mut(),
        };
        if ffi::SetWindowPos(
            wall,
            insert_after,
            rc.left,
            rc.top,
            rc.width(),
            rc.height(),
            ffi::SWP_NOACTIVATE | ffi::SWP_SHOWWINDOW,
        ) == 0
        {
            log::warn("SetWindowPos 定位壁纸窗口失败");
        }
    }
}

/// 父窗口（Progman/WorkerW/DefView）是否仍然有效。
pub fn parent_valid(desk: &Desktop) -> bool {
    unsafe { !desk.parent.is_null() && ffi::IsWindow(desk.parent) != 0 }
}
