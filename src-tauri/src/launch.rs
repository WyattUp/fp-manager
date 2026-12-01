//! 拼启动参数、启动内核、按数据目录找浏览器主进程、切换和关闭窗口。

use crate::store::{norm_path, Profile};
use serde::Serialize;
use std::ffi::OsString;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

pub fn build_args(p: &Profile) -> Vec<String> {
    let c = &p.launch;
    let mut a = vec![format!("--fingerprint={}", p.seed)];
    push_opt(&mut a, "--fingerprint-platform", &c.platform);
    push_opt(&mut a, "--fingerprint-platform-version", &c.platform_version);
    push_opt(&mut a, "--fingerprint-brand", &c.brand);
    push_opt(&mut a, "--fingerprint-brand-version", &c.brand_version);
    if let Some(n) = c.hardware_concurrency {
        a.push(format!("--fingerprint-hardware-concurrency={n}"));
    }
    a.push(format!("--user-data-dir={}", p.user_data_dir.trim()));
    push_opt(&mut a, "--lang", &c.lang);
    push_opt(&mut a, "--accept-lang", &c.accept_lang);
    push_opt(&mut a, "--timezone", &c.timezone);
    push_opt(&mut a, "--proxy-server", &c.proxy);
    if !c.disable_spoofing.is_empty() {
        a.push(format!("--disable-spoofing={}", c.disable_spoofing.join(",")));
    }
    a.extend(non_empty(&c.extra_args));
    let urls: Vec<String> = non_empty(&c.start_urls).collect();
    if urls.iter().any(|u| u.starts_with('-')) {
        a.push("--".into());
    }
    a.extend(urls);
    a
}

fn push_opt(a: &mut Vec<String>, flag: &str, value: &str) {
    let v = value.trim();
    if !v.is_empty() {
        a.push(format!("{flag}={v}"));
    }
}

fn non_empty(items: &[String]) -> impl Iterator<Item = String> + '_ {
    items
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// 给人看、可粘贴到终端的命令行。
pub fn preview(kernel: &str, args: &[String]) -> String {
    std::iter::once(kernel.to_string())
        .chain(args.iter().cloned())
        .map(|s| {
            if s.is_empty() || s.contains([' ', '\t', '"', '&', '^', '|', '<', '>', '%', '!']) {
                format!("\"{}\"", s.replace('"', "\\\""))
            } else {
                s
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// 浏览器脱离管理器独立运行：管理器退出不影响它。
pub fn spawn_browser(kernel: &str, args: &[String]) -> Result<u32, String> {
    platform::spawn_detached(Path::new(kernel), args)
}

/// 用某个数据目录的浏览器主进程（不带 `--type=` 的那个）。
#[derive(Debug, Clone)]
pub struct BrowserProc {
    pub pid: u32,
    pub exe: String,
    pub dir_key: String,
}

fn proc_system() -> &'static Mutex<System> {
    static SYS: OnceLock<Mutex<System>> = OnceLock::new();
    SYS.get_or_init(|| Mutex::new(System::new()))
}

/// 从进程命令行里识别浏览器主进程的数据目录；子进程（含 `--type=`）返回 `None`。
fn extract_main_browser_dir(cmd: &[OsString]) -> Option<String> {
    let mut dir = None;
    let mut iter = cmd.iter();
    while let Some(arg) = iter.next() {
        let s = arg.to_string_lossy();
        if s.starts_with("--type=") {
            return None;
        }
        if let Some(v) = s.strip_prefix("--user-data-dir=") {
            dir = Some(norm_path(v));
        } else if s == "--user-data-dir" {
            if let Some(next) = iter.next() {
                dir = Some(norm_path(&next.to_string_lossy()));
            }
        }
    }
    dir
}

pub fn scan_browsers() -> Vec<BrowserProc> {
    let mut sys = proc_system()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_cmd(UpdateKind::OnlyIfNotSet)
            .with_exe(UpdateKind::OnlyIfNotSet),
    );
    let mut out = Vec::new();
    for (pid, proc_) in sys.processes() {
        if let Some(dir_key) = extract_main_browser_dir(proc_.cmd()) {
            out.push(BrowserProc {
                pid: pid.as_u32(),
                exe: proc_
                    .exe()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                dir_key,
            });
        }
    }
    out
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum ProfileStatus {
    Stopped,
    /// 由该环境的内核运行。
    Running { pid: u32 },
    /// 数据目录被别的程序占着（比如普通 chrome.exe 或旧内核路径）。
    Foreign { pid: u32, exe: String },
}

pub fn status_of(profile: &Profile, kernel: &str, procs: &[BrowserProc]) -> ProfileStatus {
    let key = norm_path(&profile.user_data_dir);
    match procs.iter().find(|p| p.dir_key == key) {
        None => ProfileStatus::Stopped,
        Some(p) if norm_path(&p.exe) == norm_path(kernel) => ProfileStatus::Running { pid: p.pid },
        Some(p) => ProfileStatus::Foreign {
            pid: p.pid,
            exe: p.exe.clone(),
        },
    }
}

/// 把该进程的第一个浏览器窗口切到前台；没有可见窗口时返回 false。
pub fn focus(pid: u32) -> bool {
    platform::focus_window(pid)
}

/// 通知浏览器窗口正常退出、把会话写完整。返回窗口数。
pub fn close(pid: u32) -> usize {
    platform::close_windows(pid)
}

/// 强制结束仍占用该数据目录的浏览器主进程（会二次核验 PID 对应的 `--user-data-dir`，防止误杀）。
pub fn force_kill(pid: u32, expected_dir_key: &str) -> Result<(), String> {
    let mut sys = proc_system()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let target = Pid::from_u32(pid);
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[target]),
        true,
        ProcessRefreshKind::nothing()
            .with_cmd(UpdateKind::Always)
            .with_exe(UpdateKind::OnlyIfNotSet),
    );
    let Some(proc_) = sys.process(target) else {
        return Ok(());
    };
    let actual_dir = extract_main_browser_dir(proc_.cmd());
    if actual_dir.as_deref() != Some(expected_dir_key) {
        return Err("目标进程状态已变化，已取消强制结束".into());
    }
    if proc_.kill() {
        Ok(())
    } else {
        Err(format!("无法结束进程 PID {pid}，可能权限不足"))
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::os::windows::process::CommandExt;
    use windows_sys::core::BOOL;
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic,
        IsWindowVisible, PostMessageW, SetForegroundWindow, ShowWindow, SW_RESTORE, WM_CLOSE,
    };

    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;

    /// 管理器自己在不允许脱离的作业对象里时（比如从某些终端启动），退回普通分离启动。
    pub fn spawn_detached(exe: &Path, args: &[String]) -> Result<u32, String> {
        let run = |flags: u32| {
            let mut cmd = Command::new(exe);
            cmd.args(args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(flags);
            if let Some(dir) = exe.parent() {
                cmd.current_dir(dir);
            }
            cmd.spawn()
        };
        let base = DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP;
        let child = match run(base | CREATE_BREAKAWAY_FROM_JOB) {
            Err(e) if e.raw_os_error() == Some(5) => run(base),
            other => other,
        }
        .map_err(|e| format!("启动内核失败：{e}"))?;
        Ok(child.id())
    }

    fn browser_windows(pid: u32) -> Vec<HWND> {
        struct Ctx {
            pid: u32,
            out: Vec<HWND>,
        }
        unsafe extern "system" fn visit(hwnd: HWND, lp: LPARAM) -> BOOL {
            let ctx = &mut *(lp as *mut Ctx);
            let mut owner = 0u32;
            GetWindowThreadProcessId(hwnd, &mut owner);
            if owner == ctx.pid && IsWindowVisible(hwnd) != 0 && GetWindowTextLengthW(hwnd) > 0 {
                let mut buf = [0u16; 64];
                let n = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
                if n > 0 && String::from_utf16_lossy(&buf[..n as usize]) == "Chrome_WidgetWin_1" {
                    ctx.out.push(hwnd);
                }
            }
            1
        }
        let mut ctx = Ctx {
            pid,
            out: Vec::new(),
        };
        unsafe {
            EnumWindows(Some(visit), &mut ctx as *mut Ctx as LPARAM);
        }
        ctx.out
    }

    pub fn focus_window(pid: u32) -> bool {
        match browser_windows(pid).first() {
            Some(&hwnd) => unsafe {
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                }
                SetForegroundWindow(hwnd);
                true
            },
            None => false,
        }
    }

    pub fn close_windows(pid: u32) -> usize {
        let windows = browser_windows(pid);
        for &hwnd in &windows {
            unsafe {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
        }
        windows.len()
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;

    pub fn spawn_detached(exe: &Path, args: &[String]) -> Result<u32, String> {
        let mut cmd = Command::new(exe);
        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(dir) = exe.parent() {
            cmd.current_dir(dir);
        }
        let child = cmd.spawn().map_err(|e| format!("启动内核失败：{e}"))?;
        Ok(child.id())
    }

    pub fn focus_window(_pid: u32) -> bool {
        false
    }

    pub fn close_windows(_pid: u32) -> usize {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::LaunchConfig;

    #[test]
    fn args_skip_empty_fields_and_keep_order() {
        let p = Profile {
            seed: 1000,
            user_data_dir: r"C:\Data\profile-1000".into(),
            launch: LaunchConfig {
                platform: "windows".into(),
                timezone: "America/Los_Angeles".into(),
                proxy: "socks5://127.0.0.1:1080".into(),
                disable_spoofing: vec!["font".into(), "gpu".into()],
                extra_args: vec!["--no-first-run".into(), "  ".into()],
                start_urls: vec!["https://example.com".into()],
                ..LaunchConfig::default()
            },
            ..Profile::default()
        };
        assert_eq!(
            build_args(&p),
            vec![
                "--fingerprint=1000",
                "--fingerprint-platform=windows",
                r"--user-data-dir=C:\Data\profile-1000",
                "--timezone=America/Los_Angeles",
                "--proxy-server=socks5://127.0.0.1:1080",
                "--disable-spoofing=font,gpu",
                "--no-first-run",
                "https://example.com",
            ]
        );
    }

    #[test]
    fn status_distinguishes_own_kernel_from_foreign_exe() {
        let p = Profile {
            user_data_dir: r"C:\Data\profile-1".into(),
            ..Profile::default()
        };
        let kernel = r"C:\Tools\fingerprint-chromium\chrome.exe";
        let procs = vec![BrowserProc {
            pid: 7,
            exe: r"c:\tools\fingerprint-chromium\CHROME.exe".into(),
            dir_key: norm_path(r"c:/data/profile-1/"),
        }];
        assert!(matches!(
            status_of(&p, kernel, &procs),
            ProfileStatus::Running { pid: 7 }
        ));
        let foreign = vec![BrowserProc {
            exe: r"C:\Chrome\chrome.exe".into(),
            ..procs[0].clone()
        }];
        assert!(matches!(
            status_of(&p, kernel, &foreign),
            ProfileStatus::Foreign { pid: 7, .. }
        ));
        assert!(matches!(status_of(&p, kernel, &[]), ProfileStatus::Stopped));
    }

    #[test]
    fn extract_main_browser_dir_supports_equals_and_space_forms() {
        let eq: Vec<OsString> = vec![
            "chrome.exe".into(),
            r"--user-data-dir=C:\Data\p1".into(),
        ];
        assert_eq!(extract_main_browser_dir(&eq), Some(norm_path(r"C:\Data\p1")));

        let spaced: Vec<OsString> = vec![
            "chrome.exe".into(),
            "--user-data-dir".into(),
            r"C:\Data\p2".into(),
        ];
        assert_eq!(
            extract_main_browser_dir(&spaced),
            Some(norm_path(r"C:\Data\p2"))
        );

        let child: Vec<OsString> = vec![
            "chrome.exe".into(),
            "--type=renderer".into(),
            r"--user-data-dir=C:\Data\p1".into(),
        ];
        assert_eq!(extract_main_browser_dir(&child), None);
    }

    #[test]
    fn preview_quotes_spaces_and_special_chars() {
        let cmd = preview(
            r"C:\Program Files\fp\chrome.exe",
            &[
                "--fingerprint=1".into(),
                "--user-data-dir=C:\\My Data\\p1".into(),
                "https://example.com/?a=1&b=%20".into(),
            ],
        );
        assert_eq!(
            cmd,
            r#""C:\Program Files\fp\chrome.exe" --fingerprint=1 "--user-data-dir=C:\My Data\p1" "https://example.com/?a=1&b=%20""#
        );
    }
}
