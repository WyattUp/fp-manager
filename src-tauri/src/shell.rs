//! 系统外壳集成：打开目录、创建桌面快捷方式、白名单外链跳转。

use std::path::Path;

const ALLOWED_EXTERNAL_URLS: [&str; 3] = [
    "https://github.com/adryfish/fingerprint-chromium/releases",
    "https://github.com/adryfish/fingerprint-chromium",
    "https://github.com/WyattUp/fp-manager",
];

pub fn is_allowed_external_url(url: &str) -> bool {
    ALLOWED_EXTERNAL_URLS.contains(&url)
}

pub fn open_external_url(url: &str) -> Result<(), String> {
    if !is_allowed_external_url(url) {
        return Err("不允许打开该外部链接".into());
    }
    platform::open_url(url)
}

/// `select` 为真时打开所在目录并选中该文件。
pub fn reveal(path: &str, select: bool) -> Result<(), String> {
    let p = Path::new(path);
    if !p.exists() {
        return Err(format!("路径不存在：{path}"));
    }
    if path.contains('"') {
        return Err("路径包含非法引号字符".into());
    }
    platform::reveal(path, select)
}

const WINDOWS_RESERVED_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

pub fn safe_file_name(name: &str) -> String {
    let cleaned: String = name
        .trim()
        .chars()
        .map(|c| {
            if "\\/:*?\"<>|".contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim_end_matches(['.', ' ']);
    if trimmed.is_empty() {
        return "环境".into();
    }
    let stem = trimmed.split('.').next().unwrap_or(trimmed).to_ascii_uppercase();
    if WINDOWS_RESERVED_NAMES.contains(&stem.as_str()) {
        format!("_{trimmed}")
    } else {
        trimmed.to_string()
    }
}

/// 在 `lnk_path` 建快捷方式指向 `target args`。已有同名快捷方式但指向别的程序时拒绝覆盖。
pub fn create_shortcut(
    lnk_path: &Path,
    target: &Path,
    args: &str,
    icon: Option<&Path>,
    description: &str,
) -> Result<(), String> {
    platform::create_shortcut(lnk_path, target, args, icon, description)
}

#[cfg(windows)]
mod platform {
    use crate::store::norm_path;
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::process::Command;
    use windows::core::{Interface, HSTRING};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED, STGM_READ,
    };
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

    pub fn reveal(path: &str, select: bool) -> Result<(), String> {
        let mut cmd = Command::new("explorer.exe");
        if select {
            // explorer 只认 /select,"路径" 这种写法，不能整体加引号。
            cmd.raw_arg(format!("/select,\"{path}\""));
        } else {
            cmd.arg(path);
        }
        cmd.spawn()
            .map(|_| ())
            .map_err(|e| format!("打开资源管理器失败：{e}"))
    }

    pub fn open_url(url: &str) -> Result<(), String> {
        Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("打开浏览器失败：{e}"))
    }

    /// 本线程初始化过 COM 才配对反初始化；线程已是别的套间模式时直接沿用。
    struct Com(bool);

    impl Com {
        fn init() -> Self {
            Com(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
        }
    }

    impl Drop for Com {
        fn drop(&mut self) {
            if self.0 {
                unsafe { CoUninitialize() };
            }
        }
    }

    fn shortcut_target(lnk: &Path) -> windows::core::Result<String> {
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.cast::<IPersistFile>()?
                .Load(&HSTRING::from(lnk.as_os_str()), STGM_READ)?;
            let mut buf = [0u16; 1024];
            link.GetPath(&mut buf, std::ptr::null_mut(), 0)?;
            let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            Ok(String::from_utf16_lossy(&buf[..len]))
        }
    }

    fn save_shortcut(
        lnk: &Path,
        target: &Path,
        args: &str,
        icon: Option<&Path>,
        description: &str,
    ) -> windows::core::Result<()> {
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&HSTRING::from(target.as_os_str()))?;
            link.SetArguments(&HSTRING::from(args))?;
            if let Some(dir) = target.parent() {
                link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str()))?;
            }
            link.SetDescription(&HSTRING::from(description))?;
            if let Some(icon) = icon {
                link.SetIconLocation(&HSTRING::from(icon.as_os_str()), 0)?;
            }
            link.cast::<IPersistFile>()?
                .Save(&HSTRING::from(lnk.as_os_str()), true)
        }
    }

    pub fn create_shortcut(
        lnk_path: &Path,
        target: &Path,
        args: &str,
        icon: Option<&Path>,
        description: &str,
    ) -> Result<(), String> {
        let _com = Com::init();
        if lnk_path.exists() {
            let existing = shortcut_target(lnk_path).unwrap_or_default();
            if norm_path(&existing) != norm_path(&target.to_string_lossy()) {
                let to = if existing.is_empty() {
                    "别的位置"
                } else {
                    &existing
                };
                return Err(format!(
                    "桌面上已有同名快捷方式 {}，指向 {to}，没有覆盖",
                    lnk_path.display()
                ));
            }
        }
        save_shortcut(lnk_path, target, args, icon, description)
            .map_err(|e| format!("创建快捷方式失败：{}", e.message()))
    }
}

#[cfg(not(windows))]
mod platform {
    use std::path::Path;
    use std::process::Command;

    pub fn reveal(path: &str, select: bool) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        let mut cmd = {
            let mut c = Command::new("open");
            if select {
                c.arg("-R");
            }
            c.arg(path);
            c
        };
        #[cfg(not(target_os = "macos"))]
        let mut cmd = {
            let target = if select {
                Path::new(path)
                    .parent()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.to_string())
            } else {
                path.to_string()
            };
            let mut c = Command::new("xdg-open");
            c.arg(target);
            c
        };
        cmd.spawn()
            .map(|_| ())
            .map_err(|e| format!("打开文件管理器失败：{e}"))
    }

    pub fn open_url(url: &str) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        let bin = "open";
        #[cfg(not(target_os = "macos"))]
        let bin = "xdg-open";
        Command::new(bin)
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("打开浏览器失败：{e}"))
    }

    pub fn create_shortcut(
        _lnk_path: &Path,
        _target: &Path,
        _args: &str,
        _icon: Option<&Path>,
        _description: &str,
    ) -> Result<(), String> {
        Err("当前系统暂不支持自动创建桌面快捷方式".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_file_name_sanitizes_invalid_and_reserved_names() {
        assert_eq!(safe_file_name("work/shop:1*"), "work_shop_1_");
        assert_eq!(safe_file_name("  ...  "), "环境");
        assert_eq!(safe_file_name("profile."), "profile");
        assert_eq!(safe_file_name("CON"), "_CON");
        assert_eq!(safe_file_name("nul.txt"), "_nul.txt");
        assert_eq!(safe_file_name("测试环境"), "测试环境");
    }

    #[test]
    fn external_url_allowlist_blocks_arbitrary_urls() {
        assert!(is_allowed_external_url(
            "https://github.com/adryfish/fingerprint-chromium/releases"
        ));
        assert!(is_allowed_external_url("https://github.com/WyattUp/fp-manager"));
        assert!(!is_allowed_external_url("https://evil.example.com"));
        assert!(!is_allowed_external_url("file:///C:/Windows/notepad.exe"));
    }
}
