//! 从旧的 .bat / .cmd 启动脚本导入环境，以及找出没登记的数据目录。

use crate::store::{norm_path, LaunchConfig, Profile, SEED_MAX};
use serde::Serialize;
use std::fs;
use std::path::Path;

/// 读 bat：先按 UTF-8，失败再按 GBK（中文 Windows 记事本默认）。
pub fn read_bat(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("读取失败：{e}"))?;
    Ok(match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => encoding_rs::GBK.decode(e.as_bytes()).0.into_owned(),
    })
}

fn is_bat_comment(line: &str) -> bool {
    let trimmed = line.trim_start();
    if trimmed.is_empty() || trimmed.starts_with("::") {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("rem") {
        return rest.is_empty()
            || rest.starts_with(|c: char| c.is_whitespace() || matches!(c, '.' | '/' | ';' | ':'));
    }
    false
}

/// 找出带 `--fingerprint` 的那条启动命令，返回 exe 之后的参数（跳过注释与重定向）。
pub fn launch_args_from_bat(text: &str, bat_dir: &Path) -> Option<Vec<String>> {
    let joined = text.replace("^\r\n", " ").replace("^\n", " ");
    joined.lines().find_map(|line| {
        if is_bat_comment(line) {
            return None;
        }
        let tokens = tokenize(&expand_vars(line.trim(), bat_dir));
        if !tokens
            .iter()
            .any(|t| t == "--fingerprint" || t.starts_with("--fingerprint="))
        {
            return None;
        }
        let exe = tokens
            .iter()
            .position(|t| t.to_ascii_lowercase().ends_with(".exe"))?;
        let args = tokens[exe + 1..]
            .iter()
            .take_while(|t| !is_shell_operator(t))
            .cloned()
            .collect();
        Some(args)
    })
}

fn is_shell_operator(token: &str) -> bool {
    matches!(token, "&" | "&&" | "|" | "||" | ">" | ">>" | "<")
        || token.starts_with('>')
        || token.starts_with("1>")
        || token.starts_with("2>")
        || token.starts_with("2>&")
}

/// 展开 `%VAR%` 和 `%~dp0`；不认识的变量原样保留。
fn expand_vars(line: &str, bat_dir: &Path) -> String {
    let dp0 = format!("{}\\", bat_dir.display());
    let line = line.replace("%~dp0", &dp0);
    let mut out = String::new();
    let mut rest = line.as_str();
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) => {
                let name = &after[..end];
                match std::env::var(name) {
                    Ok(v) if !name.is_empty() => out.push_str(&v),
                    _ => out.push_str(&rest[start..start + end + 2]),
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// cmd 风格分词：空白分隔，引号内的空白保留，引号本身去掉；引号外遇到 `&`/`|`/`>` 切分。
fn tokenize(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut has_token = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => {
                quoted = !quoted;
                has_token = true;
            }
            c if c.is_whitespace() && !quoted => {
                if has_token {
                    tokens.push(std::mem::take(&mut cur));
                    has_token = false;
                }
            }
            c @ ('&' | '|') if !quoted => {
                if has_token {
                    tokens.push(std::mem::take(&mut cur));
                    has_token = false;
                }
                let mut op = String::from(c);
                if chars.peek() == Some(&c) {
                    op.push(chars.next().unwrap());
                }
                tokens.push(op);
            }
            c => {
                cur.push(c);
                has_token = true;
            }
        }
    }
    if has_token {
        tokens.push(cur);
    }
    tokens
}

fn takes_value(flag: &str) -> bool {
    matches!(
        flag,
        "--fingerprint"
            | "--fingerprint-platform"
            | "--fingerprint-platform-version"
            | "--fingerprint-brand"
            | "--fingerprint-brand-version"
            | "--fingerprint-hardware-concurrency"
            | "--user-data-dir"
            | "--lang"
            | "--accept-lang"
            | "--timezone"
            | "--proxy-server"
            | "--disable-spoofing"
    )
}

/// 把参数映射回环境字段。内核路径不导入，统一用设置里的内核。
pub fn profile_from_args(name: &str, args: &[String]) -> Result<Profile, String> {
    let mut p = Profile {
        name: name.to_string(),
        launch: LaunchConfig::default(),
        ..Profile::default()
    };
    let c = &mut p.launch;
    let mut i = 0;
    let mut after_terminator = false;
    while i < args.len() {
        let arg = &args[i];
        i += 1;
        if after_terminator {
            c.start_urls.push(arg.clone());
            continue;
        }
        if arg == "--" {
            after_terminator = true;
            continue;
        }
        let (key, value) = if let Some((k, v)) = arg.split_once('=').filter(|(k, _)| k.starts_with("--")) {
            (k, v.to_string())
        } else if takes_value(arg) && i < args.len() {
            let v = args[i].clone();
            i += 1;
            (arg.as_str(), v)
        } else {
            if arg.starts_with('-') {
                c.extra_args.push(arg.clone());
            } else {
                c.start_urls.push(arg.clone());
            }
            continue;
        };

        match key {
            "--fingerprint" => {
                p.seed = value
                    .parse::<u32>()
                    .ok()
                    .filter(|s| (1..=SEED_MAX).contains(s))
                    .ok_or_else(|| format!("指纹种子不是有效数字：{value}"))?;
            }
            "--fingerprint-platform" => c.platform = value,
            "--fingerprint-platform-version" => c.platform_version = value,
            "--fingerprint-brand" => c.brand = value,
            "--fingerprint-brand-version" => c.brand_version = value,
            "--fingerprint-hardware-concurrency" => {
                c.hardware_concurrency = Some(
                    value
                        .parse()
                        .map_err(|_| format!("CPU 核数不是数字：{value}"))?,
                )
            }
            "--user-data-dir" => p.user_data_dir = value,
            "--lang" => c.lang = value,
            "--accept-lang" => c.accept_lang = value,
            "--timezone" => c.timezone = value,
            "--proxy-server" => c.proxy = value,
            "--disable-spoofing" => {
                c.disable_spoofing = value
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect()
            }
            _ => c.extra_args.push(format!("{key}={value}")),
        }
    }
    if p.seed == 0 {
        return Err("没有 --fingerprint 参数".into());
    }
    if p.user_data_dir.is_empty() {
        return Err("没有 --user-data-dir 参数，导入后会和别的环境混用目录".into());
    }
    Ok(p)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrphanDir {
    pub path: String,
    pub name: String,
    /// 目录名形如 `profile-<数字>` 时的种子。
    pub seed_hint: Option<u32>,
}

/// 根目录下像 Chromium 数据目录、但没有任何环境指向的文件夹。
pub fn find_orphans(root: &str, profiles: &[Profile]) -> Vec<OrphanDir> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let used: Vec<String> = profiles.iter().map(|p| norm_path(&p.user_data_dir)).collect();
    let mut out: Vec<OrphanDir> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir() && (p.join("Local State").exists() || p.join("Default").is_dir()))
        .filter(|p| !used.contains(&norm_path(&p.to_string_lossy())))
        .map(|p| {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            OrphanDir {
                seed_hint: name
                    .strip_prefix("profile-")
                    .and_then(|n| n.parse::<u32>().ok())
                    .filter(|s| (1..=SEED_MAX).contains(s)),
                path: p.to_string_lossy().into_owned(),
                name,
            }
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::random_u64;

    const BAT: &str = "@echo off\r\n\
rem C:\\Old\\chrome.exe --fingerprint=999 --user-data-dir=\"C:\\Old\\profile-999\"\r\n\
:: C:\\Old\\chrome.exe --fingerprint=888 --user-data-dir=\"C:\\Old\\profile-888\"\r\n\
\"C:\\Tools\\fingerprint-chromium\\chrome.exe\" --fingerprint=1002 --fingerprint-platform=windows --user-data-dir=\"C:\\Users\\demo\\AppData\\Local\\fingerprint-chromium\\profile-1002\" --lang=en-US --accept-lang=\"en-US,en\" --timezone=\"America/Los_Angeles\" --proxy-server=\"socks5://127.0.0.1:1080\" > nul 2>&1";

    #[test]
    fn imports_launcher_script_skipping_comments_and_redirections() {
        let args = launch_args_from_bat(BAT, Path::new(r"C:\Scripts")).expect("launch line");
        let p = profile_from_args("Demo Profile", &args).unwrap();
        assert_eq!(p.seed, 1002);
        assert_eq!(
            p.user_data_dir,
            r"C:\Users\demo\AppData\Local\fingerprint-chromium\profile-1002"
        );
        assert_eq!(p.launch.platform, "windows");
        assert_eq!(p.launch.lang, "en-US");
        assert_eq!(p.launch.accept_lang, "en-US,en");
        assert_eq!(p.launch.timezone, "America/Los_Angeles");
        assert_eq!(p.launch.proxy, "socks5://127.0.0.1:1080");
        assert!(p.launch.extra_args.is_empty());
        assert!(p.launch.start_urls.is_empty());
    }

    #[test]
    fn supports_space_separated_flags_and_expands_bat_dir() {
        let bat = "start \"\" \"%~dp0chrome.exe\" --fingerprint 5 --user-data-dir \"%~dp0data\" --no-first-run https://example.com & exit /b 0";
        let args = launch_args_from_bat(bat, Path::new(r"D:\b")).unwrap();
        let p = profile_from_args("x", &args).unwrap();
        assert_eq!(p.seed, 5);
        assert_eq!(p.user_data_dir, r"D:\b\data");
        assert_eq!(p.launch.extra_args, vec!["--no-first-run"]);
        assert_eq!(p.launch.start_urls, vec!["https://example.com"]);
    }

    #[test]
    fn rejects_script_without_user_data_dir() {
        let args = launch_args_from_bat("chrome.exe --fingerprint=9", Path::new("C:\\")).unwrap();
        assert!(profile_from_args("x", &args).is_err());
    }

    #[test]
    fn find_orphans_detects_unregistered_chromium_dirs_and_seed_hint() {
        let root = std::env::temp_dir().join(format!(
            "fp-manager-orphans-{}-{:x}",
            std::process::id(),
            random_u64()
        ));
        let p1 = root.join("profile-1001");
        let p2 = root.join("profile-2002");
        let ignored = root.join("not-chromium");
        fs::create_dir_all(p1.join("Default")).unwrap();
        fs::create_dir_all(&p2).unwrap();
        fs::write(p2.join("Local State"), "{}").unwrap();
        fs::create_dir_all(&ignored).unwrap();

        let registered = vec![Profile {
            user_data_dir: p1.to_string_lossy().into_owned(),
            ..Profile::default()
        }];
        let orphans = find_orphans(&root.to_string_lossy(), &registered);
        assert_eq!(orphans.len(), 1);
        assert_eq!(orphans[0].name, "profile-2002");
        assert_eq!(orphans[0].seed_hint, Some(2002));
        let _ = fs::remove_dir_all(&root);
    }
}
