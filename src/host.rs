//! 主控制器：隐藏宿主窗口 + 托盘 + 定时巡检 + 壁纸窗口/播放器生命周期。
//! 对应原版 WallpaperHost 的 OnTick / Reinit / Cleanup / 菜单处理。

use crate::config::Config;
use crate::log;
use crate::mpv::{self, JobSlot, Player};
use crate::win::ffi;
use crate::win::ffi::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use crate::win::monitor;
use crate::win::tray::{MenuCmd, Tray, WM_TRAY};
use crate::win::wallpaper::{self, Desktop};
use std::path::PathBuf;
use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::time::{Duration, Instant};

const HOST_CLASS: &str = "orangeWallpaperHost";
const HOST_TITLE: &str = "orangeWallpaper";
const TIMER_ID: usize = 1;
const TICK_MS: u32 = 1000;
/// 恢复播放后的"连续重绘"计时器（UI 线程驱动，不跨线程碰裸 HWND）
const REPAINT_TIMER_ID: usize = 2;
const REPAINT_STEP_MS: u32 = 100;
const REPAINT_STEPS: u32 = 10;
/// 全屏检测专用快定时器：只做一次 GetForegroundWindow + GetWindowRect，
/// 让"进入/退出全屏"的暂停恢复从最长 1 秒缩到 250 ms 内。
const FULLSCREEN_TIMER_ID: usize = 3;
const FULLSCREEN_CHECK_MS: u32 = 250;
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "orangeWallpaper";

static HOST_PTR: AtomicPtr<Host> = AtomicPtr::new(ptr::null_mut());

static ACTIVATE_MSG: std::sync::OnceLock<u32> = std::sync::OnceLock::new();

/// 注册"唤醒已运行实例"的窗口消息（重复双击 exe 时由新进程广播）。
pub fn activate_msg() -> u32 {
    *ACTIVATE_MSG.get_or_init(|| unsafe {
        let name = ffi::wide("orangeWallpaper_Activate");
        ffi::RegisterWindowMessageW(name.as_ptr())
    })
}

/// 通知已运行实例：用户又点了图标。
pub fn broadcast_activate() {
    let msg = activate_msg();
    if msg == 0 {
        return;
    }
    unsafe {
        ffi::PostMessageW(ffi::HWND_BROADCAST, msg, 0, 0);
    }
}

pub struct Host {
    pub base_dir: PathBuf,
    pub cfg_path: PathBuf,
    pub cfg: Config,
    pub own_pid: u32,
    pub hwnd: HWND,
    pub wall: HWND,
    pub desk: Option<Desktop>,
    pub monitor: RECT,
    pub player: Option<Player>,
    pub tray: Option<Tray>,
    pub job: JobSlot,
    pub manual_pause: bool,
    pub auto_paused: bool,
    pub display_changed: bool,
    pub reposition_pending: bool,
    pub next_retry: Option<Instant>,
    pub tick: u64,
    pub last_error: String,
    pub mpv_path: Option<PathBuf>,
    pub video: Option<PathBuf>,
    /// 已发起退出（只表示"正在退出"，用于拦住重复 shutdown）
    pub exiting: bool,
    /// 壁纸/播放器/托盘已释放（清理幂等标记，不参与退出判定）
    pub cleaned: bool,
    /// 当前挂载策略序号（看门狗不可见时逐级降级）
    pub strategy: usize,
    /// 下一次可见性巡检时间
    pub vis_next: Option<Instant>,
    /// 已取到第一组采样，等下一 tick 取第二组比对
    pub vis_pending_sample: Option<(Vec<(i32, i32)>, Vec<u32>)>,
    /// 是否尚未确认"画面真的显示在桌面上"
    pub vis_unconfirmed: bool,
    /// 连续"不可见"计数
    pub vis_attempts: u32,
    /// 已走过的完整降级轮数
    pub degrade_cycles: u32,
    /// 暂停状态下检测到画面仍在动的次数
    pub pause_strikes: u32,
    /// Explorer 重启广播消息（TaskbarCreated）
    pub taskbar_created_msg: u32,
    /// 连续检测到运动（画面变化）的轮数
    pub vis_motion_streak: u32,
    /// 托盘菜单是否正处于模态打开状态
    pub menu_open: bool,
    /// 菜单打开的时刻（用于异常兜底）
    pub menu_opened: Option<Instant>,
    /// 菜单最近一次关闭的时刻（用于丢弃重复右键通知）
    pub menu_closed: Option<Instant>,
    /// 处于模态交互中的计数（托盘菜单、文件选择框都算）：>0 时 tick 不做重活
    pub modal_depth: u32,
    /// 恢复播放后还剩几轮重绘（由 REPAINT_TIMER_ID 计时器在 UI 线程推进）
    pub repaint_left: u32,
    /// 上一次真实下发的暂停状态（用来识别“恢复播放”这一跳变）
    pub applied_pause: bool,
    /// 连续"采样全黑"的轮数（排除首帧未出的情况）
    pub dark_rounds: u8,
    /// 正在响应会话结束（WM_ENDSESSION(TRUE)）：期间不许 tick 把播放器再拉起来
    pub session_ending: bool,
}

unsafe extern "system" fn host_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let host = HOST_PTR.load(Ordering::Relaxed);
    if msg != 0 && host != ptr::null_mut() && msg == (*host).taskbar_created_msg {
        // Explorer 重启：托盘图标丢了，WorkerW 链也重建了
        log::warn("[shell] 资源管理器已重启，恢复托盘图标与壁纸");
        if let Some(t) = (*host).tray.as_mut() {
            t.readd();
        }
        (*host).strategy = 0;
        (*host).reinit(true);
        if let Some(t) = (*host).tray.as_ref() {
            t.balloon("资源管理器已重启，壁纸已重新挂载", false);
        }
        return 0;
    }
    if msg != 0 && msg == activate_msg() {
        // 用户又双击了一次 exe：不静默退出，给个明确反馈
        if !host.is_null() {
            log::info("[ipc] 收到重复启动通知，弹托盘菜单");
            if let Some(t) = (*host).tray.as_ref() {
                t.balloon("orangeWallpaper 已在后台运行，图标在通知区域（点任务栏 ^ 可展开）", false);
                (*host).on_tray_menu();
            }
        }
        return 0;
    }
    match msg {
        ffi::WM_TIMER => {
            if !host.is_null() {
                if wparam == REPAINT_TIMER_ID {
                    (*host).repaint_step();
                } else if wparam == FULLSCREEN_TIMER_ID {
                    (*host).check_fullscreen();
                } else {
                    (*host).tick();
                }
            }
            0
        }
        WM_TRAY => {
            if !host.is_null() {
                let event = (lparam as u32) & 0xFFFF;
                match event {
                    // NOTIFYICON_VERSION_4 下右键送 WM_CONTEXTMENU（v3 才是 WM_RBUTTONUP），
                    // 两个都接；重复通知由 on_tray_menu 里的"打开中忽略 + 250ms 冷却"兜住。
                    ffi::WM_RBUTTONUP | ffi::WM_CONTEXTMENU => (*host).on_tray_menu(),
                    ffi::WM_LBUTTONUP | ffi::NIN_SELECT => {
                        if let Some(t) = (*host).tray.as_ref() {
                            t.balloon("右键托盘图标可以暂停、静音或更换视频", false);
                        }
                    }
                    _ => {}
                }
            }
            0
        }
        ffi::WM_DISPLAYCHANGE => {
            if !host.is_null() {
                log::debug("收到 WM_DISPLAYCHANGE");
                (*host).display_changed = true;
            }
            0
        }
        ffi::WM_SETTINGCHANGE => {
            // 广播很频繁（主题、任务栏、输入法都会发），这里只重新摆放窗口，不重启播放器
            if !host.is_null() {
                (*host).reposition_pending = true;
            }
            0
        }
        ffi::WM_QUERYENDSESSION => {
            // 这里只回答"可以结束"，不做任何不可逆清理：关机可能被别的程序否决或被用户取消，
            // 真正结束时（WM_ENDSESSION）也只停播放器，托盘/壁纸窗口留到进程终止由系统回收。
            log::debug("收到 WM_QUERYENDSESSION（不清理，等 WM_ENDSESSION）");
            1
        }
        ffi::WM_ENDSESSION => {
            if !host.is_null() {
                if wparam != 0 {
                    // 只停播放器，不删托盘/不销毁壁纸窗口/不置 cleaned：
                    // Windows 允许关机在 WM_ENDSESSION(TRUE) 之后被取消（别的程序拒绝关机、用户取消），
                    // 一旦提前做不可逆清理，程序会变成"活着但没界面、没壁纸、tick 永久停摆"的僵尸。
                    log::info("收到 WM_ENDSESSION(TRUE)：会话即将结束，先停播放器");
                    (*host).session_ending = true;
                    (*host).stop_player();
                } else {
                    // wParam=0：关机被取消，把刚才停掉的播放器拉回来，并恢复 tick
                    log::warn("收到 WM_ENDSESSION(FALSE)：关机已取消，恢复壁纸");
                    (*host).session_ending = false;
                    (*host).reinit(true);
                    (*host).update_tip();
                }
            }
            0
        }
        ffi::WM_CLOSE => {
            if !host.is_null() {
                (*host).shutdown();
            } else {
                ffi::PostQuitMessage(0);
            }
            0
        }
        ffi::WM_DESTROY => {
            ffi::PostQuitMessage(0);
            0
        }
        _ => ffi::DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

impl Host {
    pub fn new(base_dir: PathBuf) -> Self {
        let cfg_path = base_dir.join("config.ini");
        let cfg = Config::load(&cfg_path);
        let monitor = monitor::bounds_for(cfg.monitor);
        Host {
            base_dir,
            cfg_path,
            cfg,
            own_pid: std::process::id(),
            hwnd: ptr::null_mut(),
            wall: ptr::null_mut(),
            desk: None,
            monitor,
            player: None,
            tray: None,
            job: JobSlot::create(),
            manual_pause: false,
            auto_paused: false,
            display_changed: false,
            reposition_pending: false,
            next_retry: None,
            tick: 0,
            last_error: String::new(),
            mpv_path: None,
            video: None,
            exiting: false,
            cleaned: false,
            strategy: 0,
            vis_next: None,
            vis_pending_sample: None,
            vis_unconfirmed: true,
            vis_attempts: 0,
            taskbar_created_msg: unsafe {
                let n = ffi::wide("TaskbarCreated");
                ffi::RegisterWindowMessageW(n.as_ptr())
            },
            vis_motion_streak: 0,
            menu_open: false,
            menu_opened: None,
            menu_closed: None,
            modal_depth: 0,
            repaint_left: 0,
            applied_pause: false,
            dark_rounds: 0,
            session_ending: false,
            degrade_cycles: 0,
            pause_strikes: 0,
        }
    }

    /// 创建隐藏宿主窗口、托盘、定时器，并启动第一帧壁纸。
    pub fn start(&mut self) {
        unsafe {
            let cls = ffi::wide(HOST_CLASS);
            let wc = ffi::WNDCLASSEXW {
                cbSize: std::mem::size_of::<ffi::WNDCLASSEXW>() as u32,
                style: 0,
                lpfnWndProc: Some(host_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: ffi::GetModuleHandleW(ptr::null()),
                hIcon: ptr::null_mut(),
                hCursor: ptr::null_mut(),
                hbrBackground: ptr::null_mut(),
                lpszMenuName: ptr::null(),
                lpszClassName: cls.as_ptr(),
                hIconSm: ptr::null_mut(),
            };
            ffi::RegisterClassExW(&wc);

            let title = ffi::wide(HOST_TITLE);
            let hwnd = ffi::CreateWindowExW(
                ffi::WS_EX_TOOLWINDOW,
                cls.as_ptr(),
                title.as_ptr(),
                0, // 不显示
                0,
                0,
                0,
                0,
                ptr::null_mut(),
                ptr::null_mut(),
                ffi::GetModuleHandleW(ptr::null()),
                ptr::null_mut(),
            );
            if hwnd.is_null() {
                log::error("创建宿主窗口失败，程序退出");
                return;
            }
            self.hwnd = hwnd;
            HOST_PTR.store(self as *mut Host, Ordering::Relaxed);

            let tray = Tray::new(&self.base_dir, hwnd, "orangeWallpaper 动态壁纸");
            self.tray = Some(tray);

            if ffi::SetTimer(hwnd, TIMER_ID, TICK_MS, ptr::null_mut()) == 0 {
                log::error("SetTimer 创建巡检定时器失败：壁纸不会自动巡检/全屏暂停/自愈");
            }
            if ffi::SetTimer(hwnd, FULLSCREEN_TIMER_ID, FULLSCREEN_CHECK_MS, ptr::null_mut()) == 0 {
                log::warn("SetTimer 创建全屏检测计时器失败，全屏暂停退化为每秒检测");
            }

            self.reinit(true);
            self.update_tip();
        }
    }

    /// 消息循环，返回后进程退出。
    pub fn run_message_loop(&mut self) {
        unsafe {
            let mut msg: ffi::MSG = std::mem::zeroed();
            loop {
                let r = ffi::GetMessageW(&mut msg, ptr::null_mut(), 0, 0);
                if r <= 0 {
                    break;
                }
                ffi::TranslateMessage(&msg);
                ffi::DispatchMessageW(&msg);
            }
            ffi::KillTimer(self.hwnd, TIMER_ID);
            ffi::KillTimer(self.hwnd, FULLSCREEN_TIMER_ID);
            self.cleanup();
        }
    }

    // ---------------- 壁纸生命周期 ----------------

    /// 重建一次：定位桌面 → 建/复用渲染窗口 → 重启播放器。
    pub fn reinit(&mut self, reload_config: bool) {
        if reload_config {
            self.cfg = Config::load(&self.cfg_path);
            log::set_verbose(self.cfg.debug);
            self.monitor = monitor::bounds_for(self.cfg.monitor);
        }

        // 1. 销毁旧渲染窗口，重新挂载（挂载策略由 wallpaper::attach 逐级尝试并做像素验证）
        self.stop_player();
        unsafe {
            if !self.wall.is_null() {
                ffi::DestroyWindow(self.wall);
                self.wall = ptr::null_mut();
            }
        }
        let Some(attached) = wallpaper::attach(&self.monitor, self.strategy) else {
            self.fail("所有挂载策略均失败，稍后重试");
            return;
        };
        self.wall = attached.wall;
        self.strategy = attached.strategy;
        self.desk = Some(attached.desk);
        // 挂好后立即安排一次可见性巡检（3 秒后），比原版的"确认可见→120s"更积极
        self.vis_pending_sample = None;
        self.vis_unconfirmed = true;
        self.vis_attempts = 0;
        // 这些计数器必须跟着重建一起归零：否则"给首帧两轮机会"的宽限只在进程生命周期内生效一次
        self.dark_rounds = 0;
        self.vis_motion_streak = 0;
        self.pause_strikes = 0;
        self.vis_next = Some(Instant::now() + Duration::from_secs(3));

        // 2. 解析媒体与播放器
        self.mpv_path = mpv::resolve_mpv_path(&self.base_dir, &self.cfg);
        if self.mpv_path.is_none() {
            self.fail("未找到 mpv.exe（请放到程序目录下的 mpv 文件夹中）");
            return;
        }
        self.video = mpv::resolve_video(&self.base_dir, &self.cfg);
        if self.video.is_none() {
            self.fail("视频文件不存在或目录里没有可播放的视频");
            return;
        }

        // 3. 启动播放器并挂上暂停状态
        self.start_player();
        self.apply_pause_state(true);
        log::info("壁纸已就绪");
    }

    fn start_player(&mut self) -> bool {
        let (Some(mpv), Some(video)) = (self.mpv_path.clone(), self.video.clone()) else {
            return false;
        };
        let w = self.monitor.width();
        let h = self.monitor.height();
        match Player::spawn(&mpv, self.wall, &video, &self.cfg, w, h, &self.base_dir, &self.job) {
            Ok(p) => {
                self.player = Some(p);
                self.last_error.clear();
                true
            }
            Err(e) => {
                self.fail(&format!("启动播放器失败: {e}"));
                false
            }
        }
    }

    /// 巡检重试：先重新解析 mpv.exe / 视频路径（文件可能刚被放回原处），
    /// 只有真正启动成功才清掉退避时间，否则保持 `next_retry` 继续等待。
    fn retry_start_player(&mut self) {
        if self.mpv_path.is_none() || self.video.is_none() {
            self.mpv_path = mpv::resolve_mpv_path(&self.base_dir, &self.cfg);
            self.video = mpv::resolve_video(&self.base_dir, &self.cfg);
        }
        if self.mpv_path.is_none() {
            self.fail("未找到 mpv.exe（请放到程序目录下的 mpv 文件夹中）");
            return;
        }
        if self.video.is_none() {
            self.fail("视频文件不存在或目录里没有可播放的视频");
            return;
        }
        if self.start_player() {
            self.next_retry = None;
        }
    }

    fn stop_player(&mut self) {
        if let Some(mut p) = self.player.take() {
            p.kill();
        }
    }

    fn fail(&mut self, msg: &str) {
        log::warn(msg);
        if self.last_error != msg {
            self.last_error = msg.to_string();
            if let Some(t) = self.tray.as_ref() {
                t.balloon(msg, true);
            }
        }
        self.next_retry = Some(Instant::now() + Duration::from_secs(5));
    }

    // ---------------- 定时巡检 ----------------

    pub fn tick(&mut self) {
        // 已清理/正在退出时不要再重建壁纸、重启播放器（否则会话结束被取消后会"复活"半边状态）
        if self.exiting || self.cleaned || self.session_ending {
            return;
        }
        self.tick = self.tick.wrapping_add(1);
        // 任何模态交互（托盘菜单、文件选择框）自带消息循环，期间同样会派发 WM_TIMER。
        // 统一看 modal_depth：>0 就不做重活，避免和模态窗口抢同一份状态。
        // 菜单卡死超过 60 秒时兜底取消一次，否则之后永远按不动菜单。
        if self.modal_depth > 0 {
            if self.menu_open {
                if let Some(t) = self.menu_opened {
                    if t.elapsed() > Duration::from_secs(60) {
                        // 用 SendMessage 同步把 WM_CANCELMODE 交给本窗口的 DefWindowProc，
                        // 它会释放鼠标捕获并结束菜单模态。注意：不在这里伪造"菜单已关闭"
                        // （menu_open/modal_depth 只由菜单真正返回时更新），否则 tick 会在
                        // 菜单仍然打开的情况下恢复重活。
                        log::warn("托盘菜单疑似卡死，发送 WM_CANCELMODE 尝试取消");
                        unsafe {
                            ffi::SendMessageW(self.hwnd, ffi::WM_CANCELMODE, 0, 0);
                        }
                        // 重置计时，最多每 60 秒重试一次，避免每秒刷日志/重复发消息
                        self.menu_opened = Some(Instant::now());
                    }
                }
            }
            return;
        }

        if self.display_changed {
            self.display_changed = false;
            let fresh = monitor::bounds_for(self.cfg.monitor);
            if fresh != self.monitor {
                // 分辨率/排列真的变了才重建（启动时的广播会让坐标不变）
                log::info(&format!("显示器区域变化 {:?} → {:?}", self.monitor, fresh));
                self.monitor = fresh;
                self.reinit(false);
                self.update_tip();
                return;
            }
            if let Some(desk) = &self.desk {
                wallpaper::position(self.wall, desk, &self.monitor);
            }
        }

        // 任务栏/工作区变化：只重新摆放
        if self.reposition_pending {
            self.reposition_pending = false;
            self.monitor = monitor::bounds_for(self.cfg.monitor);
            if let Some(desk) = &self.desk {
                wallpaper::position(self.wall, desk, &self.monitor);
                log::debug("工作区变化，已重新摆放壁纸窗口");
            }
        }

        // 桌面/父窗口失效（Explorer 重启、切换用户等）→ 重建
        let parent_gone = match &self.desk {
            Some(d) => !wallpaper::parent_valid(d),
            None => true,
        };
        if parent_gone || self.wall.is_null() || !monitor::hwnd_alive(self.wall) {
            // 重试要退避，避免挂载失败时每秒重建一次
            let due = self.next_retry.map(|t| Instant::now() >= t).unwrap_or(true);
            if due {
                log::info("壁纸窗口或父窗口失效，重建");
                // 不要把 self.wall 置空：交给 reinit 内部 DestroyWindow 真正销毁旧窗口
                self.reinit(false);
                self.update_tip();
                return;
            }
        }

        // 还没有可用渲染窗口时不做后续动作（等退避到点再重建）
        if self.wall.is_null() {
            return;
        }
        if let Some(p) = self.player.as_mut() {
            if p.poll_exited() {
                log::warn("mpv 已退出，准备重启");
                self.player = None;
                self.next_retry = Some(Instant::now() + Duration::from_secs(3));
            }
        }
        if self.player.is_none() {
            let due = self.next_retry.map(|t| Instant::now() >= t).unwrap_or(true);
            if due {
                self.retry_start_player();
                self.apply_pause_state(true);
            }
        }

        // 全屏自动暂停（每秒巡检里再跑一次，兜住 250 ms 定时器漏拍的情况）
        self.check_fullscreen();

        // 可见性看门狗：确认视频真的显示在桌面上，不显示就自动换策略
        self.watchdog();
    }

    // ---------------- 可见性看门狗（对应原版 VisibilityCheckWorker / DetectScreenMotion）----------------

    fn watchdog(&mut self) {
        if self.wall.is_null() || self.player.is_none() {
            return;
        }
        let now = Instant::now();

        // 第二阶段：拿第二组采样，和 1 秒前的比对
        if let Some((pts, first)) = self.vis_pending_sample.take() {
            // 复检遮挡：这 1 秒内若有窗口（托盘菜单、通知、切窗）盖上来，该点判据会失真，直接剔除
            let pts2 = if vis_test() || self.desk.is_none() {
                pts.clone()
            } else {
                let d = self.desk.as_ref().unwrap();
                pts.iter()
                    .copied()
                    .filter(|&(x, y)| {
                        monitor::is_uncovered(x, y, self.wall, d.parent, d.progman)
                    })
                    .collect::<Vec<_>>()
            };
            if pts2.len() < 2 {
                log::debug("[vis] 两次采样之间被窗口打断，本次跳过");
                self.vis_next = Some(now + Duration::from_secs(15));
                return;
            }
            let (pts, first) = if pts2.len() == pts.len() {
                (pts, first)
            } else {
                // 点位变了（部分被窗口盖住/移开），重新取第一次采样保持两组同源。
                // 第二次采样必须留到下一 tick，否则两次间隔≈0，运动判定必然为"没动"。
                match monitor::sample_pixels(&pts2) {
                    Some(a) => {
                        self.vis_pending_sample = Some((pts2, a));
                        self.vis_next = None;
                        return;
                    }
                    None => {
                        self.vis_next = Some(now + Duration::from_secs(10));
                        return;
                    }
                }
            };
            let Some(second) = monitor::sample_pixels(&pts) else {
                self.vis_next = Some(now + Duration::from_secs(10));
                return;
            };
            let motion = monitor::pixels_differ(&first, &second);
            let paused = self.manual_pause || self.auto_paused;

            if paused {
                // 暂停状态：桌面必须是静止的；还在动说明暂停命令没生效
                if motion {
                    self.pause_strikes += 1;
                    log::warn(&format!("[vis] 暂停中画面仍在动，第 {} 次", self.pause_strikes));
                    if self.pause_strikes >= 2 {
                        self.pause_strikes = 0;
                        self.restart_player("暂停未生效");
                        self.vis_next = Some(now + Duration::from_secs(30));
                    } else {
                        self.apply_pause_state(true);
                        self.vis_next = Some(now + Duration::from_secs(8));
                    }
                } else {
                    self.pause_strikes = 0;
                    self.vis_next = Some(now + Duration::from_secs(20));
                }
                return;
            }

            if motion {
                // 一次运动可能是噪声（聚焦壁纸切换、通知动画、窗口过渡），要求连续两轮都动才算真显示
                self.vis_motion_streak += 1;
                log::debug(&format!(
                    "[vis] 本轮检测到运动（连续 {} 次）点位={:?} 前后={:x?}/{:x?}",
                    self.vis_motion_streak, pts, first, second
                ));
                if self.vis_motion_streak < 2 {
                    self.vis_next = Some(now + Duration::from_secs(4));
                    return;
                }
                if self.vis_unconfirmed {
                    log::info("[vis] 连续两轮确认画面已在桌面上播放");
                    if let Some(t) = self.tray.as_ref() {
                        t.balloon("视频壁纸已显示在桌面上", false);
                    }
                }
                self.vis_unconfirmed = false;
                self.vis_attempts = 0;
                self.degrade_cycles = 0;
                self.dark_rounds = 0;
                self.vis_next = Some(now + Duration::from_secs(120));
                return;
            }
            self.vis_motion_streak = 0;

            // 画面没变化，但不一定是"没显示"：静止画面/幻灯片式视频本来就不动。
            // 只有采样点全是纯黑（壁纸窗口没渲染时的底色）才当作真的没显示，
            // 否则旧逻辑会把正常播放的静态视频一路降级到最差策略。
            let dark = monitor::pixels_all_dark(&second);
            if !dark {
                if self.vis_unconfirmed {
                    log::info("[vis] 画面静止但可见（静态画面或慢速视频），判定为正常显示");
                    if let Some(t) = self.tray.as_ref() {
                        t.balloon("视频壁纸已显示在桌面上", false);
                    }
                }
                self.dark_rounds = 0;
                self.vis_unconfirmed = false;
                self.vis_attempts = 0;
                self.degrade_cycles = 0;
                self.vis_next = Some(now + Duration::from_secs(120));
                return;
            }
            // 全黑：可能是首帧还没出来（解码/加载慢），给两轮机会再判定
            self.dark_rounds = self.dark_rounds.saturating_add(1);
            if self.dark_rounds < 2 {
                log::debug("[vis] 采样全黑，等首帧");
                self.vis_next = Some(now + Duration::from_secs(4));
                return;
            }

            // 画面没变化 → 很可能没真正显示
            self.vis_unconfirmed = true;
            self.vis_attempts += 1;
            self.on_invisible();
            return;
        }

        // 调度下一次巡检
        let due = self.vis_next.map(|t| now >= t).unwrap_or(true);
        if !due {
            return;
        }
        let Some(desk) = &self.desk else { return };
        let pts = if vis_test() {
            // 自测通道：忽略遮挡过滤，直接取网格点（桌布被窗口盖住时也能跑通判定阶梯）
            monitor::grid_points(&self.monitor)
        } else {
            monitor::uncovered_points(&self.monitor, self.wall, desk.parent, desk.progman)
        };
        if pts.len() < 2 {
            // 桌面被用户窗口挡住了，判断不了，跳过（对应原版 motion<0 的处理）
            log::debug("[vis] 桌面被窗口遮挡，本次无法判定");
            self.vis_next = Some(now + Duration::from_secs(20));
            return;
        }
        match monitor::sample_pixels(&pts) {
            Some(a) => {
                self.vis_pending_sample = Some((pts, a));
                self.vis_next = None; // 下一 tick 比对
            }
            None => self.vis_next = Some(now + Duration::from_secs(10)),
        }
    }

    /// 判定"没显示"后的处理阶梯：先催 Explorer → 再重摆 → 再逐级降级策略。
    fn on_invisible(&mut self) {
        let now = Instant::now();
        let n = self.vis_attempts;
        log::debug(&format!("[vis] 第 {n} 次判定不可见（策略 {}）", self.strategy));

        // 一轮策略全都试过了：直接跳过 1~4 的"催 Explorer / 重摆"阶梯，只做低频采样。
        // （否则 vis_attempts 归零后每 60 秒又会把整条阶梯重放一遍）
        if self.degrade_cycles > wallpaper::STRATEGY_COUNT as u32 {
            self.vis_attempts = 0;
            self.vis_next = Some(now + Duration::from_secs(60));
            return;
        }

        if n <= 2 {
            wallpaper::nudge_transparency();
            if let Some(desk) = &self.desk {
                wallpaper::restack(self.wall, desk, &self.monitor);
            }
            self.vis_next = Some(now + Duration::from_secs(3));
            return;
        }
        if n <= 4 {
            if let Some(desk) = &self.desk {
                wallpaper::restack(self.wall, desk, &self.monitor);
            }
            self.vis_next = Some(now + Duration::from_secs(3));
            return;
        }

        // 逐级降级
        self.degrade_cycles += 1;
        if self.degrade_cycles > wallpaper::STRATEGY_COUNT as u32 {
            // 一圈策略都试过了，别再折腾窗口，放慢巡检
            if self.degrade_cycles == wallpaper::STRATEGY_COUNT as u32 + 1 {
                let msg = "所有挂载策略都试过仍未显示，已放慢巡检。请按 Win+D 查看桌面，或检查显卡/驱动。";
                log::warn(&format!("[vis] {msg}"));
                if let Some(t) = self.tray.as_ref() {
                    t.balloon(msg, true);
                }
            }
            self.vis_attempts = 0;
            self.vis_next = Some(now + Duration::from_secs(60));
            return;
        }

        let next = (self.strategy + 1) % wallpaper::STRATEGY_COUNT;
        log::warn(&format!(
            "[vis] 策略 {}（{}）不可见，降级到 {}（{}）",
            self.strategy,
            wallpaper::strategy_name(self.strategy),
            next,
            wallpaper::strategy_name(next)
        ));
        self.strategy = next;
        self.vis_attempts = 0;
        self.reinit(false);
        self.update_tip();
    }

    /// 重启播放器（保留当前挂载窗口）。
    fn restart_player(&mut self, reason: &str) {
        log::warn(&format!("[mpv] 重启播放器：{reason}"));
        self.stop_player();
        self.start_player();
        self.apply_pause_state(true);
    }

    /// 全屏自动暂停：前台窗口铺满壁纸所在显示器 → 停掉解码（GPU 解码引擎占用直接归零）；
    /// 退出全屏 → 恢复播放并重绘。
    /// 由 250 ms 快定时器驱动，另有每秒巡检兜底；座机交互（托盘点开）期间同样按此判断。
    fn check_fullscreen(&mut self) {
        if self.hwnd.is_null() {
            return;
        }
        let mpv_pid = self.player.as_ref().map(|p| p.pid).unwrap_or(0);
        let full = monitor::is_fullscreen_foreground(&self.monitor, self.own_pid, mpv_pid);
        if full == self.auto_paused {
            return;
        }
        self.auto_paused = full;
        if full {
            log::info("[pause] 检测到全屏前台，暂停壁纸以释放 GPU");
        } else {
            log::info("[pause] 全屏结束，恢复壁纸");
        }
        self.apply_pause_state(false);
        self.update_tip();
    }

    /// 合并手动暂停与自动暂停，仅在状态变化时下发命令。
    /// `force=true` 表示"必须真的再下发一次"（暂停未生效时的补救）。
    fn apply_pause_state(&mut self, force: bool) {
        let want = self.manual_pause || self.auto_paused;
        if let Some(p) = self.player.as_mut() {
            if force || p.paused != want {
                p.set_pause(want, force);
            }
        }
        let was_paused = self.applied_pause;
        self.applied_pause = want;
        if was_paused && !want {
            // 恢复播放：先轻推一帧让 mpv 立刻提交新画面，再重绘壁纸窗口把它带进合成
            if let Some(p) = self.player.as_ref() {
                p.nudge_frame();
            }
            self.resume_repaint();
        }
    }

    /// 恢复播放后强制壁纸窗口重绘。
    /// 实测：暂停久了以后 mpv 虽已继续播放（日志里有循环、有 restart complete），桌面却一直停在
    /// 暂停那一帧，直到窗口被重绘一次才重新参与合成。所以恢复瞬间重绘一次，之后再重绘几轮。
    /// 后续几轮交给 UI 线程的 REPAINT_TIMER_ID 计时器推进，不再从后台线程碰裸 HWND
    /// （否则窗口被 reinit 销毁后句柄可能已被复用，重绘会打到不相干的窗口）。
    fn resume_repaint(&mut self) {
        let wall = self.wall;
        if wall.is_null() {
            return;
        }
        let flags = ffi::RDW_INVALIDATE | ffi::RDW_UPDATENOW | ffi::RDW_ALLCHILDREN | ffi::RDW_FRAME;
        unsafe {
            ffi::RedrawWindow(wall, ptr::null(), ptr::null_mut(), flags);
            if ffi::SetTimer(self.hwnd, REPAINT_TIMER_ID, REPAINT_STEP_MS, ptr::null_mut()) != 0 {
                self.repaint_left = REPAINT_STEPS;
            } else {
                self.repaint_left = 0;
                log::warn("SetTimer 创建重绘计时器失败，恢复播放后只重绘一次");
            }
        }
        log::debug("恢复播放：已请求壁纸窗口重绘");
    }

    /// 恢复播放后的补充重绘（UI 线程定时器回调）。窗口已失效就停掉计时器。
    fn repaint_step(&mut self) {
        if self.repaint_left == 0 {
            self.stop_repaint();
            return;
        }
        self.repaint_left -= 1;
        if !monitor::hwnd_alive(self.wall) {
            self.repaint_left = 0;
            self.stop_repaint();
            return;
        }
        unsafe {
            ffi::RedrawWindow(
                self.wall,
                ptr::null(),
                ptr::null_mut(),
                ffi::RDW_INVALIDATE | ffi::RDW_ALLCHILDREN,
            );
        }
        if self.repaint_left == 0 {
            self.stop_repaint();
        }
    }

    fn stop_repaint(&mut self) {
        if !self.hwnd.is_null() {
            unsafe {
                ffi::KillTimer(self.hwnd, REPAINT_TIMER_ID);
            }
        }
    }

    fn update_tip(&mut self) {
        let t0 = Instant::now();
        self.update_tip_inner();
        let ms = t0.elapsed().as_millis();
        if ms > 50 {
            log::debug(&format!("update_tip 耗时 {ms}ms"));
        }
    }

    fn update_tip_inner(&mut self) {
        let paused = self.manual_pause || self.auto_paused;
        let state = if paused {
            if self.auto_paused { "全屏中·已暂停" } else { "已暂停" }
        } else {
            "播放中"
        };
        let name = self
            .video
            .as_ref()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
            .unwrap_or_else(|| "未加载视频".into());
        let muted = self.player.as_ref().map(|p| p.muted).unwrap_or(!self.cfg.audio);
        let tip = format!(
            "orangeWallpaper · {state} · {name} · {}{}",
            if muted { "静音" } else { "" },
            if self.player.is_none() { "（播放器未运行）" } else { "" }
        );
        if let Some(t) = self.tray.as_mut() {
            t.set_tip(&tip);
        }
    }

    // ---------------- 托盘菜单 ----------------

    fn on_tray_menu(&mut self) {
        // 菜单是模态的（TrackPopupMenu 自带消息循环），期间禁止 tick 再动 tray/player，
        // 否则会和菜单里的持有借用互相踩，实测会导致下一次右键弹不出菜单。
        if self.menu_open {
            log::debug("托盘菜单已在打开中，忽略重复右键");
            return;
        }
        // 刚关掉菜单 250ms 内的重复通知直接丢弃，避免菜单被“弹回来”
        if let Some(t) = self.menu_closed {
            if t.elapsed() < Duration::from_millis(250) {
                log::debug("托盘菜单刚关闭，忽略重复右键");
                return;
            }
        }
        log::info("托盘菜单：打开");
        self.menu_open = true;
        self.menu_opened = Some(Instant::now());
        self.modal_depth += 1;
        let (paused, muted, autostart) = self.tray_checks();
        let cmd = match self.tray.as_ref() {
            Some(tray) => tray.popup(paused, muted, autostart),
            None => MenuCmd::None,
        };
        self.modal_depth = self.modal_depth.saturating_sub(1);
        self.menu_open = false;
        self.menu_opened = None;
        self.menu_closed = Some(Instant::now());
        log::info(&format!("托盘菜单：已关闭，选择 {cmd:?}"));
        match cmd {
            MenuCmd::TogglePause => {
                self.manual_pause = !self.manual_pause;
                log::info(&format!("手动暂停={}", self.manual_pause));
                let t0 = Instant::now();
                self.apply_pause_state(false);
                let t1 = t0.elapsed().as_millis();
                self.update_tip();
                let t2 = t0.elapsed().as_millis();
                log::debug(&format!("暂停动作耗时: 下发={t1}ms 更新托盘提示={}ms", t2 - t1));
            }
            MenuCmd::ToggleMute => {
                // 真正开关声音输出（旧实现只发 mute，在 --audio=no 下毫无效果），并写回配置，
                // 这样 mpv 重启/换视频后仍然保持用户的选择。
                let enable = !self.cfg.audio;
                self.cfg.audio = enable;
                if let Err(e) = self.cfg.save(&self.cfg_path) {
                    log::warn(&format!("写回 config.ini 失败: {e}"));
                }
                if let Some(p) = self.player.as_mut() {
                    p.set_audio(enable);
                }
                log::info(&format!("声音输出={}", if enable { "开" } else { "关" }));
                self.update_tip();
            }
            MenuCmd::ChangeVideo => self.pick_video(),
            MenuCmd::Reload => {
                self.manual_pause = false;
                self.auto_paused = false;
                self.reinit(true);
                self.update_tip();
            }
            MenuCmd::ToggleAutostart => {
                let on = !self.autostart_enabled();
                self.set_autostart(on);
                if let Some(t) = self.tray.as_ref() {
                    t.balloon(if on { "已设置为开机自启" } else { "已取消开机自启" }, false);
                }
            }

            MenuCmd::OpenLog => {
                let path = self.base_dir.join("wallpaper.log");
                let _ = std::process::Command::new("notepad").arg(path).spawn();
            }
            MenuCmd::Exit => {
                self.manual_pause = true;
                self.apply_pause_state(false);
                self.update_tip();
                self.shutdown();
            }
            MenuCmd::None => {}
        }
    }

    fn tray_checks(&self) -> (bool, bool, bool) {
        let paused = self.manual_pause || self.auto_paused;
        let muted = self.player.as_ref().map(|p| p.muted).unwrap_or(!self.cfg.audio);
        (paused, muted, self.autostart_enabled())
    }

    fn pick_video(&mut self) {
        const FILTER: &str = "视频文件\0*.mp4;*.webm;*.mkv;*.mov;*.gif\0所有文件\0*.*\0";
        let mut filter: Vec<u16> = FILTER.encode_utf16().collect();
        filter.push(0);
        let mut buf = [0u16; 1024];
        let title = ffi::wide("选择壁纸视频");
        unsafe {
            let mut ofn: ffi::OPENFILENAMEW = std::mem::zeroed();
            ofn.lStructSize = std::mem::size_of::<ffi::OPENFILENAMEW>() as u32;
            ofn.hwndOwner = self.hwnd;
            ofn.lpstrFilter = filter.as_ptr();
            ofn.lpstrFile = buf.as_mut_ptr();
            ofn.nMaxFile = buf.len() as u32;
            ofn.lpstrTitle = title.as_ptr();
            ofn.Flags = ffi::OFN_FILEMUSTEXIST | ffi::OFN_PATHMUSTEXIST | ffi::OFN_NOCHANGEDIR | ffi::OFN_EXPLORER;
            // 文件选择框也是模态循环（会派发 WM_TIMER），同样计入 modal_depth，期间禁止 tick 重活
            self.modal_depth += 1;
            let picked = ffi::GetOpenFileNameW(&mut ofn) != 0;
            self.modal_depth = self.modal_depth.saturating_sub(1);
            if !picked {
                return;
            }
        }
        let path = unsafe { ffi::from_wide(&buf) };
        if path.is_empty() {
            return;
        }
        log::info(&format!("更换视频: {path}"));
        self.cfg.video = path;
        if let Err(e) = self.cfg.save(&self.cfg_path) {
            log::warn(&format!("写回 config.ini 失败: {e}"));
        }
        self.reinit(false);
        self.update_tip();
    }



    // ---------------- 开机自启 ----------------

    fn autostart_enabled(&self) -> bool {
        unsafe {
            let key = ffi::wide(RUN_KEY);
            let mut hkey: ffi::HKEY = ptr::null_mut();
            if ffi::RegCreateKeyExW(
                ffi::HKEY_CURRENT_USER,
                key.as_ptr(),
                0,
                ptr::null(),
                ffi::REG_OPTION_NON_VOLATILE,
                ffi::KEY_QUERY_VALUE,
                ptr::null(),
                &mut hkey,
                ptr::null_mut(),
            ) != 0
            {
                return false;
            }
            let name = ffi::wide(RUN_VALUE);
            let mut buf = [0u8; 1024];
            let mut size = buf.len() as u32;
            let r = ffi::RegQueryValueExW(
                hkey,
                name.as_ptr(),
                ptr::null_mut(),
                ptr::null_mut(),
                buf.as_mut_ptr(),
                &mut size,
            );
            ffi::RegCloseKey(hkey);
            r == 0 && size > 2
        }
    }

    fn set_autostart(&self, on: bool) {
        unsafe {
            let key = ffi::wide(RUN_KEY);
            let mut hkey: ffi::HKEY = ptr::null_mut();
            if ffi::RegCreateKeyExW(
                ffi::HKEY_CURRENT_USER,
                key.as_ptr(),
                0,
                ptr::null(),
                ffi::REG_OPTION_NON_VOLATILE,
                ffi::KEY_SET_VALUE,
                ptr::null(),
                &mut hkey,
                ptr::null_mut(),
            ) != 0
            {
                log::warn("打开注册表 Run 键失败");
                return;
            }
            let name = ffi::wide(RUN_VALUE);
            if on {
                let exe = std::env::current_exe().unwrap_or_default();
                let cmd = format!("\"{}\"", exe.display());
                let w = ffi::wide(&cmd);
                let bytes = (w.len() * 2) as u32;
                let r = ffi::RegSetValueExW(
                    hkey,
                    name.as_ptr(),
                    0,
                    ffi::REG_SZ,
                    w.as_ptr() as *const u8,
                    bytes,
                );
                if r != 0 {
                    log::warn(&format!("写注册表失败 code={r}"));
                }
            } else {
                ffi::RegDeleteValueW(hkey, name.as_ptr());
            }
            ffi::RegCloseKey(hkey);
        }
    }

    // ---------------- 收尾 ----------------

    pub fn shutdown(&mut self) {
        if self.exiting {
            return;
        }
        self.exiting = true;
        log::info("退出：开始清理");
        self.cleanup();
        unsafe { ffi::PostQuitMessage(0) };
    }

    /// 释放播放器/壁纸/托盘。可重复调用；它不代表"用户要退出"，
    /// 因此只置 `cleaned`，不动 `exiting`（否则关机遇阻或会话结束被取消后菜单"退出"会永久失效）。
    pub fn cleanup(&mut self) {
        if self.cleaned {
            return;
        }
        self.cleaned = true;
        self.stop_player();
        self.stop_repaint();
        unsafe {
            if !self.wall.is_null() {
                ffi::DestroyWindow(self.wall);
                self.wall = ptr::null_mut();
            }
        }
        self.tray = None; // Drop 里会删除托盘图标
        log::info("退出：清理完成");
    }


}

/// 自测用：设置环境变量 ORANGE_WP_VIS_TEST=1 时跳过遮挡过滤，便于在桌面被窗口盖住时验证判定阶梯。
fn vis_test() -> bool {
    std::env::var_os("ORANGE_WP_VIS_TEST").is_some()
}
