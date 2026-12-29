//! 极简文件日志：wallpaper.log，按 debug 开关决定是否记录细节。
//! 不引入任何日志框架，避免多余依赖。

use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

struct Sink {
    path: PathBuf,
    verbose: bool,
}

static SINK: OnceLock<Mutex<Sink>> = OnceLock::new();

pub fn init(path: PathBuf, verbose: bool) {
    let _ = SINK.set(Mutex::new(Sink { path, verbose }));
}

pub fn set_verbose(v: bool) {
    if let Some(m) = SINK.get() {
        if let Ok(mut s) = m.lock() {
            s.verbose = v;
        }
    }
}

fn stamp() -> String {
    let d = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    // 毫秒精度，用来定位“点了菜单到画面真的停住”这类几百毫秒级延迟
    format!("[{}.{:03}]", d.as_secs(), d.subsec_millis())
}

const MAX_LOG_BYTES: u64 = 4 * 1024 * 1024;

fn write(level: &str, msg: &str) {
    let Some(m) = SINK.get() else {
        return;
    };
    let Ok(sink) = m.lock() else { return };
    let line = format!("{} {} {}\r\n", stamp(), level, msg);
    // 长期运行（托盘常驻）时日志会无限增长，超过 4MB 就滚一份 wallpaper.old.log
    if let Ok(meta) = std::fs::metadata(&sink.path) {
        if meta.len() > MAX_LOG_BYTES {
            let old = sink.path.with_extension("old.log");
            let _ = std::fs::remove_file(&old);
            let _ = std::fs::rename(&sink.path, &old);
        }
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&sink.path) {
        let _ = f.write_all(line.as_bytes());
    }
}

/// 关键事件，不论 debug 都记录。
pub fn info(msg: &str) {
    write("INFO", msg);
}

/// 细节事件，仅 debug=1 时记录。
pub fn debug(msg: &str) {
    if let Some(m) = SINK.get() {
        if let Ok(s) = m.lock() {
            if !s.verbose {
                return;
            }
        }
    }
    write("DEBUG", msg);
}

pub fn warn(msg: &str) {
    write("WARN", msg);
}

pub fn error(msg: &str) {
    write("ERROR", msg);
}
