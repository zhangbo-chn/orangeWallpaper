//! mpv 播放器子进程管理：启动参数、命名管道 IPC、作业对象回收。
//! 对应原版 BuildMpvArgs / StartMpv / StartPipe / PipeLoop / AssignToJob。

use crate::config::Config;
use crate::log;
use crate::win::ffi::*;
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 作业对象：主进程退出时一起带走 mpv，避免残留黑窗。
pub struct JobSlot(*mut std::ffi::c_void);

unsafe impl Send for JobSlot {}
unsafe impl Sync for JobSlot {}

impl JobSlot {
    pub fn create() -> Self {
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                log::warn("CreateJobObjectW 失败，mpv 将不会随主进程自动退出");
                return JobSlot(std::ptr::null_mut());
            }
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let ok = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const std::ffi::c_void,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            if ok == 0 {
                log::warn("SetInformationJobObject 失败");
            }
            JobSlot(job)
        }
    }

    fn assign(&self, pid: u32) {
        if self.0.is_null() {
            return;
        }
        unsafe {
            let h = OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid);
            if h.is_null() {
                log::warn(&format!("OpenProcess 失败 pid={pid}"));
                return;
            }
            if AssignProcessToJobObject(self.0, h) == 0 {
                log::warn("AssignProcessToJobObject 失败");
            }
            CloseHandle(h);
        }
    }
}

impl Drop for JobSlot {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CloseHandle(self.0) };
        }
    }
}

pub struct Player {
    child: Child,
    pub pid: u32,
    pipe_name: String,
    /// 命令通过队列交给写线程，UI 线程永不阻塞在管道写（实测 mpv 忙时 write 会卡好几秒）
    tx: Option<mpsc::Sender<(std::time::Instant, String)>>,
    connected: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    pub paused: bool,
    /// 声音是否处于开启状态（muted = !audio）
    pub muted: bool,
}

static PIPE_SEQ: AtomicU64 = AtomicU64::new(0);

impl Player {
    /// 启动 mpv，窗口目标为 wid（壁纸窗口句柄）。
    pub fn spawn(
        mpv_exe: &Path,
        wall_wnd: *mut std::ffi::c_void,
        video: &Path,
        cfg: &Config,
        monitor_w: i32,
        monitor_h: i32,
        base_dir: &Path,
        job: &JobSlot,
    ) -> std::io::Result<Self> {
        let seq = PIPE_SEQ.fetch_add(1, Ordering::Relaxed) + 1;
        let pipe_name = format!(
            "orangeWallpaper-{}-{}-{}",
            std::process::id(),
            seq,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.subsec_nanos())
                .unwrap_or(0)
        );

        let mut cmd = Command::new(mpv_exe);
        cmd.current_dir(base_dir);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.args(["--no-config"]);
        cmd.args(["--no-terminal", "--input-terminal=no", "--no-input-default-bindings"]);
        cmd.args(["--osc=no", "--osd-level=0", "--force-window=yes"]);
        cmd.args(["--sid=no", "--sub-auto=no"]);
        cmd.args(["--idle=no", "--keep-open=no", "--loop-file=inf", "--loop-playlist=inf", "--no-resume-playback"]);
        cmd.arg(format!("--hwdec={}", cfg.hwdec));
        cmd.args(["--hwdec-extra-frames=2"]);
        cmd.args(["--demuxer-readahead-secs=1", "--demuxer-max-bytes=8MiB"]);
        cmd.args(["--vd-queue-max-bytes=32MiB", "--vd-queue-max-samples=4"]);
        cmd.arg(format!("--wid={}", wall_wnd as isize));
        cmd.arg(format!(r"--input-ipc-server=\\.\pipe\{pipe_name}"));
        if cfg.is_cover() {
            cmd.arg("--panscan=1.0");
        } else if cfg.is_stretch() {
            let g = gcd(monitor_w.max(1), monitor_h.max(1));
            cmd.arg(format!("--video-aspect-override={}:{}", monitor_w / g, monitor_h / g));
        }
        // 音量始终下发：菜单里“取消静音”是运行期切 audio 轨道属性，
        // 若启动时没带 --volume，切换后会用 mpv 默认音量而不是配置里的值。
        cmd.arg(format!("--volume={}", cfg.volume));
        if !cfg.audio {
            cmd.arg("--audio=no");
        }
        if cfg.debug {
            let log_path = base_dir.join("mpv.log");
            cmd.arg(format!("--log-file={}", log_path.display()));
            cmd.arg("--msg-level=all=info");
        } else {
            cmd.arg("--really-quiet");
        }
        let extra = cfg.extra_args.trim();
        if !extra.is_empty() {
            for tok in split_args(extra) {
                cmd.arg(tok);
            }
        }
        cmd.arg(video);

        let child = cmd.spawn()?;
        let pid = child.id();
        log::info(&format!("[mpv] started pid={pid} pipe={pipe_name}"));
        job.assign(pid);

        let connected = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel::<(std::time::Instant, String)>();
        {
            let connected = connected.clone();
            let stop = stop.clone();
            let pipe = format!(r"\\.\pipe\{pipe_name}");
            thread::spawn(move || connect_pipe(pipe, connected, stop, rx));
        }

        Ok(Player {
            child,
            pid,
            pipe_name,
            tx: Some(tx),
            connected,
            stop,
            paused: false,
            muted: !cfg.audio,
        })
    }

    /// 是否已经退出（并在退出时归还状态）。
    pub fn poll_exited(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(Some(_)))
    }


    /// 只入队，不等结果。
    fn send(&self, json: &str) -> bool {
        match &self.tx {
            Some(tx) => {
                let ok = tx.send((std::time::Instant::now(), json.to_string())).is_ok();
                if !ok {
                    log::warn(&format!("命令入队失败（写线程已退出）: {json}"));
                }
                ok
            }
            None => {
                log::warn(&format!("命令未发送（无管道）: {json}"));
                false
            }
        }
    }

    /// 下发暂停/继续。`force=true` 时即使内部记的状态相同也真的再发一次
    /// （暂停没生效时的"补发"要靠它，否则会被这里的早退吞掉）。
    pub fn set_pause(&mut self, paused: bool, force: bool) {
        if !force && self.paused == paused {
            return; // 状态没变就不发，避免重复命令把管道队列堵住
        }
        self.paused = paused;
        let flag = if paused { "true" } else { "false" };
        self.send(&format!(r#"{{"command":["set_property","pause",{flag}]}}"#));
    }

    /// 开关声音输出。
    ///
    /// 注意不能只发 `set_property mute`：启动参数里带 `--audio=no` 时 mpv 根本没有音频轨，
    /// mute 不会有任何听感变化（旧实现就是这样，菜单里的“静音”等于摆设）。
    /// 这里直接切 `audio` 轨道属性，开关都能立刻见效。
    pub fn set_audio(&mut self, enabled: bool) {
        self.muted = !enabled;
        let v = if enabled { "auto" } else { "no" };
        self.send(&format!(r#"{{"command":["set_property","audio","{v}"]}}"#));
    }

    /// 恢复播放后轻推一帧：向后 seek 50ms 强制解码并提交一帧，
    /// 用于硬件渲染 + --wid 子窗口在“长时间暂停 → 恢复”后不刷新画面的情况（肉眼无感）。
    pub fn nudge_frame(&self) {
        self.send(r#"{"command":["seek",-0.05,"relative","exact"]}"#);
    }

    pub fn kill(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.tx = None; // 丢掉发送端 → 写线程 recv 出错后退出
        let _ = self.child.kill();
        let _ = self.child.wait();
    }


}

impl Drop for Player {
    fn drop(&mut self) {
        self.kill();
    }
}

fn connect_pipe(path: String, connected: Arc<AtomicBool>, stop: Arc<AtomicBool>, rx: mpsc::Receiver<(std::time::Instant, String)>) {
    // mpv 需要几十毫秒才创建管道，最多等 8 秒
    for _ in 0..80 {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        match std::fs::OpenOptions::new().read(true).write(true).open(&path) {
            Ok(f) => {
                log::debug(&format!("pipe 已连接 {path}"));
                if let Ok(mut r) = f.try_clone() {
                    // 持续读走 mpv 的 JSON 回包，避免管道缓冲写满把 mpv 卡住
                    thread::spawn(move || {
                        let mut buf = [0u8; 4096];
                        loop {
                            match r.read(&mut buf) {
                                Ok(0) => break,
                                Ok(_) => {}
                                Err(_) => break,
                            }
                        }
                    });
                }
                connected.store(true, Ordering::Relaxed);
                // 本线程专职写命令：UI 线程只入队，绝不阻塞（mpv 忙时 write 会卡数秒）
                while let Ok((t_enq, json)) = rx.recv() {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let mut line = json;
                    line.push('\n');
                    let t0 = std::time::Instant::now();
                    // 每条命令用一条新连接来写：实测长期持有的那个句柄在 mpv 解码忙时
                    // write 会阻塞 1~5 秒，每次新开连接则是 0~10ms，mpv 侧照旧按序处理。
                    let r = {
                        let mut last = Err(std::io::Error::new(
                            std::io::ErrorKind::Other,
                            "connect failed",
                        ));
                        let mut ok = false;
                        for attempt in 0..3 {
                            match std::fs::OpenOptions::new().write(true).open(path.as_str()) {
                                Ok(mut w) => {
                                    last = w.write_all(line.as_bytes()).and_then(|_| w.flush());
                                    ok = last.is_ok();
                                }
                                Err(e) => last = Err(e),
                            }
                            if ok {
                                break;
                            }
                            thread::sleep(Duration::from_millis(20 * (attempt + 1) as u64));
                        }
                        last
                    };
                    let ms = t0.elapsed().as_millis();
                    if ms > 5 || t_enq.elapsed().as_millis() > 5 {
                        log::debug(&format!(
                            "pipe 排队 {}ms 写入 {ms}ms: {}",
                            t_enq.elapsed().as_millis().saturating_sub(ms),
                            line.trim_end()
                        ));
                    }
                    if r.is_err() {
                        log::warn(&format!("pipe 写入失败（{line}），丢弃该命令"));
                    }
                }
                connected.store(false, Ordering::Relaxed);
                log::warn("写线程退出（断开或停止）");
                return;
            }
            Err(_) => thread::sleep(Duration::from_millis(100)),
        }
    }
    log::warn(&format!("pipe 连接超时 {path}（暂停/静音命令将不可用）"));
}

fn gcd(a: i32, b: i32) -> i32 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    if a == 0 {
        1
    } else {
        a
    }
}

/// 简单切分追加参数（尊重双引号）。
fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quote = false;
    for ch in s.chars() {
        match ch {
            '"' => in_quote = !in_quote,
            c if c.is_whitespace() && !in_quote => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// 解析 mpv.exe：配置为空时找 程序目录\mpv\mpv.exe。
pub fn resolve_mpv_path(base_dir: &Path, cfg: &Config) -> Option<PathBuf> {
    if !cfg.mpv_path.trim().is_empty() {
        let p = PathBuf::from(cfg.mpv_path.trim());
        let p = if p.is_relative() { base_dir.join(p) } else { p };
        if p.is_file() {
            return Some(p);
        }
        log::warn(&format!("配置的 mpv 路径不存在: {}", p.display()));
    }
    let p = base_dir.join("mpv").join("mpv.exe");
    if p.is_file() {
        return Some(p);
    }
    None
}

/// 解析视频：支持文件或文件夹（相对路径以程序目录为准）。
pub fn resolve_video(base_dir: &Path, cfg: &Config) -> Option<PathBuf> {
    let raw = cfg.video.trim();
    if raw.is_empty() {
        return None;
    }
    let p = PathBuf::from(raw);
    let p = if p.is_relative() { base_dir.join(p) } else { p };
    if p.is_file() {
        return Some(p);
    }
    if p.is_dir() {
        return crate::config::pick_video_in_dir(&p);
    }
    None
}
