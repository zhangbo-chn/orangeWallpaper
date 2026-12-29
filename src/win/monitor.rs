//! 显示器枚举 + 全屏前台检测（对应原版 GetBoundsForMonitor / IsFullscreenForeground）。

use super::ffi;
use super::ffi::{BOOL, HDC, HMONITOR, HWND, LPARAM, RECT};
use crate::log;

struct RectWithFlags {
    rect: RECT,
    primary: bool,
}

extern "system" fn enum_proc(hmon: HMONITOR, _hdc: HDC, rect: *mut RECT, lparam: LPARAM) -> BOOL {
    unsafe {
        let out = &mut *(lparam as *mut Vec<RectWithFlags>);
        let mut primary = false;
        if !hmon.is_null() {
            let mut mi = ffi::MONITORINFO {
                cbSize: std::mem::size_of::<ffi::MONITORINFO>() as u32,
                ..Default::default()
            };
            if ffi::GetMonitorInfoW(hmon, &mut mi) != 0 {
                primary = (mi.dwFlags & ffi::MONITORINFOF_PRIMARY) != 0;
            }
        }
        let r = if rect.is_null() {
            RECT::default()
        } else {
            *rect
        };
        out.push(RectWithFlags { rect: r, primary });
    }
    ffi::TRUE
}

fn enumerate() -> Vec<RectWithFlags> {
    let mut v: Vec<RectWithFlags> = Vec::new();
    unsafe {
        ffi::EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(enum_proc),
            &mut v as *mut Vec<RectWithFlags> as LPARAM,
        );
    }
    v
}

/// 各屏矩形，主屏固定在索引 0（与原版 monitor=0 的语义一致）。
pub fn list() -> Vec<RECT> {
    let mut items = enumerate();
    if items.is_empty() {
        unsafe {
            let x = ffi::GetSystemMetrics(ffi::SM_XVIRTUALSCREEN);
            let y = ffi::GetSystemMetrics(ffi::SM_YVIRTUALSCREEN);
            let w = ffi::GetSystemMetrics(ffi::SM_CXVIRTUALSCREEN).max(1920);
            let h = ffi::GetSystemMetrics(ffi::SM_CYVIRTUALSCREEN).max(1080);
            return vec![RECT::new(x, y, x + w, y + h)];
        }
    }
    items.sort_by_key(|i| if i.primary { 0 } else { 1 });
    items.into_iter().map(|i| i.rect).collect()
}

/// 取第 index 块屏，越界时夹到边界（与原版一致）。
pub fn bounds_for(index: i32) -> RECT {
    let all = list();
    let idx = (index.max(0) as usize).min(all.len().saturating_sub(1));
    all.get(idx).copied().unwrap_or(RECT::new(0, 0, 1920, 1080))
}

const IGNORED_CLASSES: [&str; 4] = ["Progman", "WorkerW", "Shell_TrayWnd", "Windows.UI.Core.CoreWindow"];

/// 前台窗口是否全屏覆盖指定显示器。
pub fn is_fullscreen_foreground(monitor: &RECT, own_pid: u32, mpv_pid: u32) -> bool {
    unsafe {
        let fg = ffi::GetForegroundWindow();
        if fg.is_null() {
            return false;
        }
        let mut root = ffi::GetAncestor(fg, ffi::GA_ROOT);
        if root.is_null() {
            root = fg;
        }
        let cls = ffi::get_class_name(root);
        if IGNORED_CLASSES.iter().any(|c| *c == cls) {
            return false;
        }
        if ffi::IsWindowVisible(root) == 0 || ffi::IsIconic(root) != 0 {
            return false;
        }
        let mut pid: u32 = 0;
        ffi::GetWindowThreadProcessId(root, &mut pid);
        if pid == 0 || pid == own_pid || (mpv_pid != 0 && pid == mpv_pid) {
            return false;
        }
        let mut cloaked: i32 = 0;
        if ffi::DwmGetWindowAttribute(
            root,
            ffi::DWMWA_CLOAKED,
            &mut cloaked as *mut i32 as *mut std::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        ) == 0
            && cloaked != 0
        {
            return false;
        }
        let mut r = RECT::default();
        if ffi::GetWindowRect(root, &mut r) == 0 {
            return false;
        }
        const TOL: i32 = 2;
        r.left <= monitor.left + TOL
            && r.top <= monitor.top + TOL
            && r.right >= monitor.right - TOL
            && r.bottom >= monitor.bottom - TOL
    }
}

pub fn hwnd_alive(h: HWND) -> bool {
    unsafe { !h.is_null() && ffi::IsWindow(h) != 0 }
}

/// 3×3 网格的中心点（不做遮挡过滤，仅诊断/自测用）。
pub fn grid_points(monitor: &RECT) -> Vec<(i32, i32)> {
    let mut pts = Vec::new();
    for gx in 0..3 {
        for gy in 0..3 {
            let x = monitor.left + ((gx as f64 + 0.5) * monitor.width() as f64 / 3.0) as i32;
            let y = monitor.top + ((gy as f64 + 0.5) * monitor.height() as f64 / 3.0) as i32;
            pts.push((x, y));
        }
    }
    pts
}

/// 3×3 网格取每格中心，只保留"没有被别的窗口挡住"的点（对应原版 IsDesktopAreaUncovered）。
pub fn uncovered_points(monitor: &RECT, wall: HWND, parent: HWND, progman: HWND) -> Vec<(i32, i32)> {
    let mut pts = Vec::new();
    for (x, y) in grid_points(monitor) {
        let ok = is_uncovered(x, y, wall, parent, progman);
        log::debug(&format!(
            "[vis] 采样点({x},{y}) 未遮挡={ok} 此处窗口={}",
            point_window_desc(x, y)
        ));
        if ok {
            pts.push((x, y));
        }
    }
    pts
}

/// 诊断用：看点位上是什么窗口。
fn point_window_desc(x: i32, y: i32) -> String {
    unsafe {
        let h = ffi::WindowFromPoint(ffi::POINT { x, y });
        if h.is_null() {
            return "null".into();
        }
        let cls = ffi::get_class_name(h);
        let mut root = ffi::GetAncestor(h, ffi::GA_ROOT);
        if root.is_null() {
            root = h;
        }
        let mut pid: u32 = 0;
        ffi::GetWindowThreadProcessId(root, &mut pid);
        format!("{cls}(pid={pid},root={root:?})")
    }
}

pub fn is_uncovered(x: i32, y: i32, wall: HWND, parent: HWND, progman: HWND) -> bool {
    unsafe {
        let mut pt = ffi::POINT { x, y };
        let h = ffi::WindowFromPoint(pt);
        let _ = &mut pt;
        if h.is_null() {
            return true;
        }
        if h == wall {
            return true;
        }
        let mut root = ffi::GetAncestor(h, ffi::GA_ROOT);
        if root.is_null() {
            root = h;
        }
        if root == parent || root == progman {
            return true;
        }
        // 桌面图标层 / 壁纸画布也算"没被应用窗口挡住"
        let cls = ffi::get_class_name(h);
        matches!(cls.as_str(), "WorkerW" | "Progman" | "SHELLDLL_DefView" | "SysListView32" | "OrangeWallpaperRender")
    }
}

/// 采样一组屏幕像素。
///
/// 注意：DWM 合成桌面下 `GetDC(NULL)+GetPixel` 拿到的不是用户看到的画面（实测静止壁纸上也会大幅跳变，
/// 甚至会读到未合成的 WorkerW 子窗口内容），所以这里统一走 BitBlt 到 32 位 DIB 再读像素。
pub fn sample_pixels(pts: &[(i32, i32)]) -> Option<Vec<u32>> {
    unsafe {
        let screen = ffi::GetDC(std::ptr::null_mut());
        if screen.is_null() {
            return None;
        }
        let mem = ffi::CreateCompatibleDC(screen);
        if mem.is_null() {
            ffi::ReleaseDC(std::ptr::null_mut(), screen);
            return None;
        }
        let mut bmi = ffi::BITMAPINFO {
            bmiHeader: ffi::BITMAPINFOHEADER {
                biSize: std::mem::size_of::<ffi::BITMAPINFOHEADER>() as u32,
                biWidth: 1,
                biHeight: -1, // 自上而下，第 0 行就是 y
                biPlanes: 1,
                biBitCount: 32,
                biCompression: 0, // BI_RGB
                biSizeImage: 4,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [0],
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let dib = ffi::CreateDIBSection(screen, &mut bmi, ffi::DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if dib.is_null() || bits.is_null() {
            ffi::DeleteDC(mem);
            ffi::ReleaseDC(std::ptr::null_mut(), screen);
            return None;
        }
        let old = ffi::SelectObject(mem, dib);

        let mut v = Vec::with_capacity(pts.len());
        for (x, y) in pts {
            if ffi::BitBlt(mem, 0, 0, 1, 1, screen, *x, *y, ffi::SRCCOPY) == 0 {
                v.push(0xFFFF_FFFF); // 取不到就给个"异常色"，避免误判
            } else {
                // DIB 是 BGRA，统一成 0x00RRGGBB
                let px = *(bits as *const u32);
                let b = (px & 0xFF) as u32;
                let g = ((px >> 8) & 0xFF) as u32;
                let r = ((px >> 16) & 0xFF) as u32;
                v.push((r << 16) | (g << 8) | b);
            }
        }

        ffi::SelectObject(mem, old);
        ffi::DeleteObject(dib as ffi::HANDLE);
        ffi::DeleteDC(mem);
        ffi::ReleaseDC(std::ptr::null_mut(), screen);
        Some(v)
    }
}

/// 是否整组采样都接近纯黑。壁纸窗口在“没渲染出画面”时自己涂的是纯黑，
/// 所以“全黑”可以当作“确实没显示”的强证据；反过来“没变化但有颜色”多半只是视频本身静止。
pub fn pixels_all_dark(px: &[u32]) -> bool {
    const DARK: u32 = 26;
    !px.is_empty()
        && px.iter().all(|p| {
            let r = (p >> 16) & 0xFF;
            let g = (p >> 8) & 0xFF;
            let b = p & 0xFF;
            r < DARK && g < DARK && b < DARK
        })
}

/// 两组采样任一通道差 > 6 即认为画面在动。
pub fn pixels_differ(a: &[u32], b: &[u32]) -> bool {
    for i in 0..a.len().min(b.len()) {
        let (pa, pb) = (a[i], b[i]);
        for shift in [0u32, 8, 16] {
            let d = (((pa >> shift) & 0xFF) as i32 - ((pb >> shift) & 0xFF) as i32).abs();
            if d > 6 {
                return true;
            }
        }
    }
    false
}
