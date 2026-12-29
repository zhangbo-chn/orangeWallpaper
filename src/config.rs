//! config.ini 的读写，键名与原 C# 版保持完全一致，可直接复用旧配置文件。

use crate::log;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Config {
    pub video: String,
    pub monitor: i32,
    pub fit: String,
    pub audio: bool,
    pub volume: i32,
    pub hwdec: String,
    pub mpv_path: String,
    pub extra_args: String,
    pub debug: bool,
    pub proxy: bool,
    pub proxy_height: i32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            video: String::new(),
            monitor: 0,
            fit: "cover".into(),
            audio: false,
            volume: 50,
            hwdec: "auto".into(),
            mpv_path: String::new(),
            extra_args: String::new(),
            debug: false,
            // 注意：低内存模式还没移植，这里默认关；用户手动开会在启动日志里看到告警
            proxy: false,
            proxy_height: 0,
        }
    }
}

fn parse_bool(v: &str) -> bool {
    matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on")
}

/// 把 `值  ; 行尾注释` / `值  # 注释` 拆成 (值, 注释)。
///
/// 只有"前面带空格或制表的 ; / #"才算注释起点，这样路径里的分号不会被误切。
/// 读的时候要切（否则 `mpv_args=--x=1 ; 说明` 会把 `;` 和 `说明` 当参数喂给 mpv），
/// 写回的时候要把注释接回去（否则用户手写的行尾注释会被吃掉）。
fn split_inline_comment(s: &str) -> (&str, &str) {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if (b[i] == b';' || b[i] == b'#') && i > 0 && (b[i - 1] == b' ' || b[i - 1] == b'\t') {
            return (&s[..i], &s[i..]);
        }
        i += 1;
    }
    (s, "")
}

/// 去掉可能存在的 UTF-8 BOM。
///
/// 记事本"UTF-8 带 BOM"另存后，BOM 会粘在第一个键上变成 `\u{feff}video`，
/// 而 Rust 的 `trim()` 不认 U+FEFF → 键名匹配不上 → video 被当成未知键、值丢失。
fn strip_bom(s: &str) -> &str {
    s.trim_start_matches('\u{feff}')
}

fn flag(v: bool) -> String {
    if v { "1".into() } else { "0".into() }
}

/// 本程序认识的键（写回时按此顺序补齐缺失项，其余键一律原样保留）。
const KEYS: [&str; 11] = [
    "video", "monitor", "fit", "audio", "volume", "hwdec", "mpv", "mpv_args", "proxy", "proxy_height", "debug",
];

impl Config {
    /// 读取；文件**不存在**时写出默认配置并返回默认值。
    /// 其他读取失败（非 UTF-8/被占用/无权限）一律保留原文件不动，只告警并返回默认值，
    /// 避免把用户手写的配置（video 路径等）覆盖成模板。
    pub fn load(path: &Path) -> Self {
        let mut cfg = Config::default();
        let text = match fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let _ = fs::write(path, DEFAULT_INI);
                return cfg;
            }
            Err(e) => {
                log::warn(&format!(
                    "读取配置失败（{e}），本次按默认配置运行，原文件未改动: {}",
                    path.display()
                ));
                return cfg;
            }
        };
        for raw in strip_bom(&text).lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') || line.starts_with('[') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            // 行尾注释先剥掉，避免 `mpv_args=--x=1 ; 说明` 把注释当参数
            let v = split_inline_comment(v).0.trim().trim_matches('"');
            let k = strip_bom(k.trim()).to_ascii_lowercase();
            match k.as_str() {
                "video" => cfg.video = v.to_string(),
                "monitor" => cfg.monitor = v.parse().unwrap_or(0),
                "fit" => cfg.fit = if v.is_empty() { "cover".into() } else { v.to_ascii_lowercase() },
                "audio" => cfg.audio = parse_bool(v),
                "volume" => cfg.volume = v.parse().unwrap_or(50).clamp(0, 150),
                "hwdec" => cfg.hwdec = if v.is_empty() { "auto".into() } else { v.to_string() },
                "mpv" => cfg.mpv_path = v.to_string(),
                "mpv_args" => cfg.extra_args = v.to_string(),
                "debug" => cfg.debug = parse_bool(v),
                "proxy" => cfg.proxy = parse_bool(v),
                "proxy_height" => cfg.proxy_height = v.parse().unwrap_or(0),

                _ => {}
            }
        }
        cfg
    }

    /// 写回：只更新已识别的键，保留用户注释、空行、键顺序和未知键。
    /// 文件不存在时写一份带注释的模板；读不出来（编码/占用）时直接返回错误，绝不覆盖。
    ///
    /// 先写 `config.ini.tmp` 再 rename 覆盖：中途崩溃/断电不会留下被截断的配置
    /// （截断的 config.ini 会让下次启动丢掉 video 等全部值）。
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let body = match fs::read_to_string(path) {
            Ok(text) => self.merge_into(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => self.template(),
            Err(e) => return Err(e),
        };
        let tmp = path.with_extension("ini.tmp");
        fs::write(&tmp, body)?;
        match fs::rename(&tmp, path) {
            Ok(()) => Ok(()),
            Err(e) => {
                let _ = fs::remove_file(&tmp);
                Err(e)
            }
        }
    }

    /// 某个已识别键当前应有的字面值；未知键返回 None。
    fn value_of(&self, key: &str) -> Option<String> {
        let v = match key {
            "video" => self.video.clone(),
            "monitor" => self.monitor.to_string(),
            "fit" => self.fit.clone(),
            "audio" => flag(self.audio),
            "volume" => self.volume.to_string(),
            "hwdec" => self.hwdec.clone(),
            "mpv" => self.mpv_path.clone(),
            "mpv_args" => self.extra_args.clone(),
            "proxy" => flag(self.proxy),
            "proxy_height" => self.proxy_height.to_string(),
            "debug" => flag(self.debug),
            _ => return None,
        };
        Some(v)
    }

    /// 在既有内容上原地替换已识别键的值，其余行原样保留。
    fn merge_into(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len() + 128);
        // 沿用原文件的换行风格：CRLF 的配置改写后不会整份变成 LF
        let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let mut seen: Vec<&'static str> = Vec::new();
        for raw in strip_bom(text).lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') || line.starts_with('[') {
                out.push_str(raw);
                out.push_str(nl);
                continue;
            }
            let Some((k, rest)) = line.split_once('=') else {
                out.push_str(raw);
                out.push_str(nl);
                continue;
            };
            let key = strip_bom(k.trim()).to_ascii_lowercase();
            let (_, comment) = split_inline_comment(rest);
            match KEYS.iter().copied().find(|x| *x == key.as_str()) {
                Some(known) => {
                    out.push_str(strip_bom(k.trim()));
                    out.push('=');
                    out.push_str(&self.value_of(known).unwrap_or_default());
                    // 行尾注释接回去（BOM 顺带被丢掉，不会留在行中）
                    let c = comment.trim();
                    if !c.is_empty() {
                        out.push(' ');
                        out.push_str(c);
                    }
                    out.push_str(nl);
                    seen.push(known);
                }
                // 未知键（旧版/将来版本/用户自定义）原样保留，绝不丢
                None => {
                    out.push_str(raw);
                    out.push_str(nl);
                }
            }
        }
        // 补齐缺失的已识别键，避免新版新增字段时写不进去
        for key in KEYS {
            if !seen.contains(&key) {
                out.push_str(key);
                out.push('=');
                out.push_str(&self.value_of(key).unwrap_or_default());
                out.push_str(nl);
            }
        }
        out
    }

    /// 全新配置文件的模板内容（带注释）。
    fn template(&self) -> String {
        format!(
            "# 桌面视频壁纸 配置文件（UTF-8，修改后到托盘菜单点“重新加载壁纸”）\n\
             # ------------------------------\n\
             # 视频文件路径，或包含视频的文件夹（相对路径以本程序目录为基准）\n\
             video={video}\n\
             # 显示器序号：0=主屏，1=第二块显示器…\n\
             monitor={monitor}\n\
             # 画面适配：cover=裁剪铺满  contain=完整显示(黑边)  stretch=拉伸铺满\n\
             fit={fit}\n\
             # 声音：0=静音（默认，最省资源）  1=播放声音\n\
             audio={audio}\n\
             volume={volume}\n\
             # 硬件解码：auto / auto-safe / d3d11va / dxva2 / no\n\
             hwdec={hwdec}\n\
             # mpv.exe 路径（留空则自动查找 程序目录\\mpv\\mpv.exe）\n\
             mpv={mpv}\n\
             # 追加的 mpv 参数（高级，一般留空）\n\
             mpv_args={extra}\n\
             # 低内存模式：视频分辨率高于屏幕时生成屏幕等尺寸副本再播放\n\
             proxy={proxy}\n\
             # 副本目标高度：0=跟随所选显示器\n\
             proxy_height={proxy_height}\n\
             # 调试日志：1=输出详细日志（wallpaper.log / mpv.log）\n\
             debug={debug}\n",
            video = self.video,
            monitor = self.monitor,
            fit = self.fit,
            audio = flag(self.audio),
            volume = self.volume,
            hwdec = self.hwdec,
            mpv = self.mpv_path,
            extra = self.extra_args,
            proxy = flag(self.proxy),
            proxy_height = self.proxy_height,
            debug = flag(self.debug),
        )
    }

    pub fn is_cover(&self) -> bool {
        self.fit.eq_ignore_ascii_case("cover")
    }
    pub fn is_stretch(&self) -> bool {
        self.fit.eq_ignore_ascii_case("stretch")
    }
}

const DEFAULT_INI: &str = "# 桌面视频壁纸 配置文件（UTF-8，修改后到托盘菜单点“重新加载壁纸”）
# ------------------------------
video=
monitor=0
fit=cover
audio=0
volume=50
hwdec=auto
mpv=
mpv_args=
proxy=0
proxy_height=0
debug=0
";

/// 在目录里找一个可播放的视频文件（用于 video 配置为文件夹的情况）。
pub fn pick_video_in_dir(dir: &Path) -> Option<PathBuf> {
    const EXT: [&str; 8] = ["mp4", "webm", "mkv", "mov", "avi", "m4v", "wmv", "gif"];
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .map(|e| EXT.iter().any(|x| x.eq_ignore_ascii_case(e)))
                    .unwrap_or(false)
        })
        .collect();
    files.sort();
    files.into_iter().next()
}
