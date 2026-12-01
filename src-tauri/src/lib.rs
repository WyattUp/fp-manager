mod i18n;
mod import;
mod kernel;
mod launch;
mod shell;
mod store;

use i18n::Lang;
use launch::ProfileStatus;
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use store::{
    norm_path, now_ms, BackupBundle, History, Profile, Settings, Store, BACKUP_FORMAT,
    BACKUP_VERSION,
};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WindowEvent, Wry};

const TRAY_ID: &str = "main-tray";

type CmdResult<T> = Result<T, String>;

struct AppState {
    store: Mutex<Store>,
}

fn store(app: &AppHandle) -> MutexGuard<'_, Store> {
    app.state::<AppState>()
        .inner()
        .store
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

fn current_lang(app: &AppHandle) -> Lang {
    Lang::parse(&store(app).data.settings.language)
}

/// 命令里有进程扫描和文件读写，统一放到阻塞线程池，不卡界面。
async fn blocking<T, F>(app: AppHandle, f: F) -> CmdResult<T>
where
    T: Send + 'static,
    F: FnOnce(&AppHandle) -> CmdResult<T> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(move || f(&app))
        .await
        .map_err(|e| e.to_string())?
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Toast {
    kind: &'static str,
    text: String,
}

fn notify(app: &AppHandle, kind: &'static str, text: String) {
    let _ = app.emit("toast", Toast { kind, text });
}

// ---------- 快照与运行状态 ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    settings: Settings,
    profiles: Vec<Profile>,
    orphans: Vec<import::OrphanDir>,
    config_path: String,
    load_error: Option<String>,
    history: History,
    app_version: String,
}

#[tauri::command]
async fn get_snapshot(app: AppHandle) -> CmdResult<Snapshot> {
    blocking(app, |app| {
        let s = store(app);
        Ok(Snapshot {
            orphans: import::find_orphans(&s.data.settings.profiles_root, &s.data.profiles),
            settings: s.data.settings.clone(),
            profiles: s.data.profiles.clone(),
            config_path: s.path.display().to_string(),
            load_error: s.load_error.clone(),
            history: s.data.history.clone(),
            app_version: app.package_info().version.to_string(),
        })
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Runtime {
    statuses: HashMap<String, ProfileStatus>,
    kernel: kernel::KernelInfo,
}

#[tauri::command]
async fn get_runtime(app: AppHandle) -> CmdResult<Runtime> {
    blocking(app, move |app| {
        let (settings, profiles) = {
            let s = store(app);
            (s.data.settings.clone(), s.data.profiles.clone())
        };
        let procs = launch::scan_browsers();
        let statuses = profiles
            .iter()
            .map(|p| (p.id.clone(), launch::status_of(p, &settings.kernel_for(p), &procs)))
            .collect();
        Ok(Runtime {
            statuses,
            kernel: kernel::info(&settings.kernel_path),
        })
    })
    .await
}

// ---------- 启动、切换、关闭 ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum LaunchOutcome {
    Launched,
    Focused,
    NewWindow,
}

fn launch_or_focus(app: &AppHandle, id: &str) -> CmdResult<LaunchOutcome> {
    let (settings, profile) = {
        let s = store(app);
        (s.data.settings.clone(), s.profile(id)?.clone())
    };
    let lang = Lang::parse(&settings.language);
    let kernel = settings.kernel_for(&profile);
    if kernel.is_empty() {
        return Err(lang
            .pick(
                "还没设置内核，去设置里选内核目录里的 chrome.exe",
                "Kernel is not configured. Select chrome.exe in Settings first.",
            )
            .into());
    }
    if !Path::new(&kernel).is_file() {
        return Err(if lang.is_en() {
            format!("Kernel executable not found: {kernel}")
        } else {
            format!("内核不存在：{kernel}")
        });
    }
    match launch::status_of(&profile, &kernel, &launch::scan_browsers()) {
        ProfileStatus::Running { pid } => {
            if launch::focus(pid) {
                return Ok(LaunchOutcome::Focused);
            }
            // 进程还在但没有窗口：把数据目录交给它，内核会在原实例里开一个新窗口。
            launch::spawn_browser(
                &kernel,
                &[format!("--user-data-dir={}", profile.user_data_dir.trim())],
            )?;
            return Ok(LaunchOutcome::NewWindow);
        }
        ProfileStatus::Foreign { pid, exe } => {
            return Err(if lang.is_en() {
                format!(
                    "Data directory is in use by another executable ({exe}, PID {pid}). Close it first so launch flags take effect."
                )
            } else {
                format!(
                    "数据目录正被另一个程序占用（{exe}，PID {pid}），这时启动参数不会生效。先关掉它"
                )
            })
        }
        ProfileStatus::Stopped => {}
    }
    launch::spawn_browser(&kernel, &launch::build_args(&profile))?;
    // 浏览器已经起来了；记录时间失败（配置文件损坏时）不算启动失败，界面顶部会提示配置问题。
    let mut s = store(app);
    let _ = s.try_update(|data| {
        if let Some(p) = data.profiles.iter_mut().find(|p| p.id == id) {
            p.last_launched_at = Some(now_ms());
        }
        Ok(())
    });
    Ok(LaunchOutcome::Launched)
}

/// 托盘和快捷方式触发的启动：失败时把主窗口叫出来显示原因。
fn launch_in_background(app: &AppHandle, id: String) {
    let app = app.clone();
    std::thread::spawn(move || match launch_or_focus(&app, &id) {
        Ok(_) => {
            let _ = app.emit("store-changed", ());
        }
        Err(e) => {
            show_main(&app);
            notify(&app, "error", e);
        }
    });
}

#[tauri::command]
async fn launch_profile(app: AppHandle, id: String) -> CmdResult<LaunchOutcome> {
    blocking(app, move |app| launch_or_focus(app, &id)).await
}

fn running_info(app: &AppHandle, id: &str) -> CmdResult<(u32, String)> {
    let (settings, profile) = {
        let s = store(app);
        (s.data.settings.clone(), s.profile(id)?.clone())
    };
    let dir_key = norm_path(&profile.user_data_dir);
    match launch::status_of(&profile, &settings.kernel_for(&profile), &launch::scan_browsers()) {
        ProfileStatus::Running { pid } | ProfileStatus::Foreign { pid, .. } => Ok((pid, dir_key)),
        ProfileStatus::Stopped => Err("这个环境没有在运行".into()),
    }
}

#[tauri::command]
async fn close_profile(app: AppHandle, id: String) -> CmdResult<()> {
    blocking(app, move |app| {
        let lang = current_lang(app);
        let (pid, _) = running_info(app, &id)?;
        if launch::close(pid) > 0 {
            Ok(())
        } else {
            Err(lang
                .pick(
                    "没有可关闭的窗口，浏览器可能在后台驻留或无响应；可在「更多」菜单里强制结束进程",
                    "No visible browser window to close. Use Force Kill in the More menu if the process is stuck.",
                )
                .into())
        }
    })
    .await
}

#[tauri::command]
async fn force_close_profile(app: AppHandle, id: String) -> CmdResult<()> {
    blocking(app, move |app| {
        let (pid, dir_key) = running_info(app, &id)?;
        launch::force_kill(pid, &dir_key)
    })
    .await
}

// ---------- 环境增删改 ----------

#[tauri::command]
async fn new_draft(app: AppHandle) -> CmdResult<Profile> {
    blocking(app, |app| {
        let s = store(app);
        let lang = Lang::parse(&s.data.settings.language);
        Ok(s.draft(lang.default_new_name().into(), s.data.settings.defaults.clone()))
    })
    .await
}

#[tauri::command]
async fn clone_draft(app: AppHandle, id: String) -> CmdResult<Profile> {
    blocking(app, move |app| {
        let s = store(app);
        let lang = Lang::parse(&s.data.settings.language);
        let src = s.profile(&id)?.clone();
        let mut d = s.draft(lang.clone_name(&src.name), src.launch.clone());
        d.group = src.group;
        d.notes = src.notes;
        d.kernel_path = src.kernel_path;
        Ok(d)
    })
    .await
}

/// 把没登记的数据目录做成草稿：目录名是 `profile-<数字>` 且没被占用时沿用这个种子，指纹不变。
#[tauri::command]
async fn adopt_draft(app: AppHandle, path: String) -> CmdResult<Profile> {
    blocking(app, move |app| {
        let s = store(app);
        let orphan = import::find_orphans(&s.data.settings.profiles_root, &s.data.profiles)
            .into_iter()
            .find(|o| o.path == path)
            .ok_or("这个目录已经登记过，或已不存在")?;
        let seed = orphan
            .seed_hint
            .filter(|h| !s.data.profiles.iter().any(|p| p.seed == *h))
            .unwrap_or_else(|| s.unused_seed());
        Ok(Profile {
            name: orphan.name,
            seed,
            user_data_dir: orphan.path,
            launch: s.data.settings.defaults.clone(),
            ..Profile::default()
        })
    })
    .await
}

#[tauri::command]
async fn random_seed(app: AppHandle) -> CmdResult<u32> {
    blocking(app, |app| Ok(store(app).unused_seed())).await
}

#[tauri::command]
async fn save_profile(app: AppHandle, profile: Profile) -> CmdResult<Profile> {
    let saved = blocking(app.clone(), move |app| {
        let mut s = store(app);
        let mut p = profile.trimmed();
        s.try_update(|data| {
            data.validate(&p)?;
            match data
                .profiles
                .iter()
                .position(|o| o.id == p.id && !p.id.is_empty())
            {
                Some(i) => {
                    let old = &data.profiles[i];
                    p.created_at = old.created_at;
                    p.last_launched_at = old.last_launched_at;
                    data.profiles[i] = p.clone();
                }
                None => {
                    p.id = store::new_id();
                    p.created_at = now_ms();
                    p.last_launched_at = None;
                    data.profiles.push(p.clone());
                }
            }
            data.remember(&p.launch);
            Ok(p)
        })
    })
    .await?;
    refresh_tray(&app);
    Ok(saved)
}

#[tauri::command]
async fn delete_profile(app: AppHandle, id: String, delete_data: bool) -> CmdResult<()> {
    blocking(app.clone(), move |app| {
        if running_info(app, &id).is_ok() {
            return Err("环境正在运行，先关闭它".into());
        }
        let mut s = store(app);
        s.ensure_writable()?;
        let dir = s.profile(&id)?.user_data_dir.clone();
        if delete_data && Path::new(&dir).exists() {
            trash::delete(&dir).map_err(|e| format!("把数据目录移到回收站失败：{e}"))?;
        }
        s.try_update(|data| {
            data.profiles.retain(|p| p.id != id);
            Ok(())
        })
    })
    .await?;
    refresh_tray(&app);
    Ok(())
}

#[tauri::command]
async fn preview_command(app: AppHandle, profile: Profile) -> CmdResult<String> {
    blocking(app, move |app| {
        let s = store(app);
        let lang = Lang::parse(&s.data.settings.language);
        let kernel = s.data.settings.kernel_for(&profile);
        Ok(launch::preview(
            if kernel.is_empty() {
                lang.preview_no_kernel()
            } else {
                &kernel
            },
            &launch::build_args(&profile),
        ))
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Skipped {
    file: String,
    reason: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportReport {
    imported: Vec<String>,
    skipped: Vec<Skipped>,
}

#[tauri::command]
async fn import_bats(app: AppHandle, paths: Vec<String>) -> CmdResult<ImportReport> {
    let report = blocking(app.clone(), move |app| {
        let mut s = store(app);
        s.ensure_writable()?;
        let mut report = ImportReport {
            imported: Vec::new(),
            skipped: Vec::new(),
        };
        let mut candidates = Vec::new();
        for path in paths {
            let file = Path::new(&path);
            let name = file
                .file_stem()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let parsed = import::read_bat(file).and_then(|text| {
                let args = import::launch_args_from_bat(&text, file.parent().unwrap_or(Path::new("")))
                    .ok_or("没找到带 --fingerprint 的启动命令")?;
                import::profile_from_args(&name, &args)
            });
            match parsed {
                Ok(p) => candidates.push((path, p.trimmed())),
                Err(reason) => report.skipped.push(Skipped { file: path, reason }),
            }
        }
        if candidates.is_empty() {
            return Ok(report);
        }
        s.try_update(|data| {
            let mut imported = Vec::new();
            let mut skipped = Vec::new();
            for (path, mut p) in candidates {
                match data.validate(&p) {
                    Ok(()) => {
                        p.id = store::new_id();
                        p.created_at = now_ms();
                        data.remember(&p.launch);
                        imported.push(p.name.clone());
                        data.profiles.push(p);
                    }
                    Err(reason) => skipped.push(Skipped { file: path, reason }),
                }
            }
            report.imported.extend(imported);
            report.skipped.extend(skipped);
            Ok(())
        })?;
        Ok(report)
    })
    .await?;
    refresh_tray(&app);
    Ok(report)
}

// ---------- 配置备份导出 / 导入 ----------

#[tauri::command]
async fn export_backup(app: AppHandle, path: String) -> CmdResult<usize> {
    blocking(app, move |app| {
        let bundle = store(app).data.to_backup();
        let count = bundle.profiles.len();
        let json = serde_json::to_vec_pretty(&bundle).map_err(|e| e.to_string())?;
        fs::write(&path, json).map_err(|e| format!("写入备份文件失败：{e}"))?;
        Ok(count)
    })
    .await
}

#[tauri::command]
async fn import_backup(app: AppHandle, path: String) -> CmdResult<ImportReport> {
    let report = blocking(app.clone(), move |app| {
        let bytes = fs::read(&path).map_err(|e| format!("读取备份文件失败：{e}"))?;
        let bundle: BackupBundle =
            serde_json::from_slice(&bytes).map_err(|e| format!("备份文件格式无效：{e}"))?;
        if bundle.format != BACKUP_FORMAT || bundle.version == 0 || bundle.version > BACKUP_VERSION {
            return Err("不支持的备份文件格式或版本".into());
        }
        let mut s = store(app);
        let report = s.try_update(|data| {
            let mut report = ImportReport {
                imported: Vec::new(),
                skipped: Vec::new(),
            };
            for raw in bundle.profiles {
                let mut p = raw.trimmed();
                p.id.clear();
                let label = if p.name.is_empty() {
                    format!("seed-{}", p.seed)
                } else {
                    p.name.clone()
                };
                match data.validate(&p) {
                    Ok(()) => {
                        p.id = store::new_id();
                        if p.created_at == 0 {
                            p.created_at = now_ms();
                        }
                        data.remember(&p.launch);
                        report.imported.push(p.name.clone());
                        data.profiles.push(p);
                    }
                    Err(reason) => report.skipped.push(Skipped {
                        file: label,
                        reason,
                    }),
                }
            }
            for (field, values) in bundle.history {
                let target = data.history.entry(field).or_default();
                for v in values {
                    let v = v.trim();
                    if !v.is_empty() && !target.iter().any(|existing| existing == v) {
                        target.push(v.to_string());
                    }
                }
                target.truncate(30);
            }
            Ok(report)
        })?;
        Ok(report)
    })
    .await?;
    refresh_tray(&app);
    Ok(report)
}

// ---------- 设置、目录、快捷方式、外链 ----------

#[tauri::command]
async fn save_settings(app: AppHandle, settings: Settings) -> CmdResult<Settings> {
    let saved = blocking(app.clone(), move |app| {
        let lang = Lang::parse(&settings.language);
        let kernel = settings.kernel_path.trim().to_string();
        if !kernel.is_empty() && !Path::new(&kernel).is_file() {
            return Err(if lang.is_en() {
                format!("Kernel executable not found: {kernel}")
            } else {
                format!("内核文件不存在：{kernel}")
            });
        }
        let profiles_root = settings.profiles_root.trim().to_string();
        if profiles_root.is_empty() || !Path::new(&profiles_root).is_absolute() {
            return Err(lang
                .pick("环境根目录要填绝对路径", "Profiles root must be an absolute path")
                .into());
        }
        let defaults = settings.defaults.trimmed();
        defaults.validate("默认 ")?;
        let cleaned = Settings {
            kernel_path: kernel,
            profiles_root,
            close_to_tray: settings.close_to_tray,
            language: lang.code().to_string(),
            defaults,
        };
        let mut s = store(app);
        s.try_update(|data| {
            data.settings = cleaned;
            let defs = data.settings.defaults.clone();
            data.remember(&defs);
            Ok(data.settings.clone())
        })
    })
    .await?;
    apply_shell_locale(&app);
    Ok(saved)
}

#[tauri::command]
async fn set_language(app: AppHandle, language: String) -> CmdResult<Settings> {
    let saved = blocking(app.clone(), move |app| {
        let code = Lang::parse(&language).code().to_string();
        let mut s = store(app);
        s.try_update(|data| {
            data.settings.language = code;
            Ok(data.settings.clone())
        })
    })
    .await?;
    apply_shell_locale(&app);
    Ok(saved)
}

#[tauri::command]
async fn forget_history(app: AppHandle, field: String, value: String) -> CmdResult<History> {
    blocking(app, move |app| {
        let mut s = store(app);
        s.try_update(|data| {
            data.forget(&field, &value);
            Ok(data.history.clone())
        })
    })
    .await
}

#[tauri::command]
async fn open_path(app: AppHandle, target: String, id: Option<String>) -> CmdResult<()> {
    blocking(app, move |app| {
        let s = store(app);
        match target.as_str() {
            "kernel" => {
                let k = &s.data.settings.kernel_path;
                if k.is_empty() {
                    return Err("还没设置内核".into());
                }
                shell::reveal(k, true)
            }
            "profilesRoot" => shell::reveal(&s.data.settings.profiles_root, false),
            "config" => {
                if s.path.exists() {
                    shell::reveal(&s.path.to_string_lossy(), true)
                } else {
                    Err("配置文件还没生成，保存一次设置或环境后就有了".into())
                }
            }
            "profile" => {
                let p = s.profile(id.as_deref().unwrap_or_default())?;
                if !Path::new(&p.user_data_dir).exists() {
                    return Err("数据目录还不存在，第一次启动后才会创建".into());
                }
                shell::reveal(&p.user_data_dir, false)
            }
            other => Err(format!("未知目标：{other}")),
        }
    })
    .await
}

#[tauri::command]
async fn open_external(url: String) -> CmdResult<()> {
    shell::open_external_url(&url)
}

#[tauri::command]
async fn create_shortcut(app: AppHandle, id: String) -> CmdResult<String> {
    blocking(app, move |app| {
        let (profile, kernel, lang) = {
            let s = store(app);
            let p = s.profile(&id)?.clone();
            let k = s.data.settings.kernel_for(&p);
            (p, k, Lang::parse(&s.data.settings.language))
        };
        let desktop = app.path().desktop_dir().map_err(|e| e.to_string())?;
        let lnk = desktop.join(format!("{}.lnk", shell::safe_file_name(&profile.name)));
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let icon = Path::new(&kernel).is_file().then(|| Path::new(&kernel));
        shell::create_shortcut(
            &lnk,
            &exe,
            &format!("--launch \"{}\"", profile.id),
            icon,
            &lang.shortcut_desc(&profile.name),
        )?;
        Ok(lnk.display().to_string())
    })
    .await
}

// ---------- 窗口与托盘 ----------

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn apply_shell_locale(app: &AppHandle) {
    let lang = current_lang(app);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_title(lang.app_title());
    }
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(lang.app_title()));
        if let Ok(menu) = build_tray_menu(app) {
            let _ = tray.set_menu(Some(menu));
        }
    }
}

fn build_tray_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let (mut profiles, lang) = {
        let s = store(app);
        (s.data.profiles.clone(), Lang::parse(&s.data.settings.language))
    };
    profiles.sort_by(|a, b| (&a.group, &a.name).cmp(&(&b.group, &b.name)));
    let menu = Menu::new(app)?;
    if profiles.is_empty() {
        menu.append(&MenuItem::with_id(app, "none", lang.tray_empty(), false, None::<&str>)?)?;
    }
    for p in &profiles {
        let label = if p.group.is_empty() {
            p.name.clone()
        } else {
            format!("{} · {}", p.group, p.name)
        };
        // Windows 菜单把 & 当助记符，要写成 &&。
        let label = label.replace('&', "&&");
        menu.append(&MenuItem::with_id(
            app,
            format!("launch:{}", p.id),
            label,
            true,
            None::<&str>,
        )?)?;
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(app, "show", lang.tray_show(), true, None::<&str>)?)?;
    menu.append(&MenuItem::with_id(app, "quit", lang.tray_quit(), true, None::<&str>)?)?;
    Ok(menu)
}

fn refresh_tray(app: &AppHandle) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id(TRAY_ID), build_tray_menu(app)) {
        let _ = tray.set_menu(Some(menu));
    }
}

fn launch_arg(args: &[String]) -> Option<String> {
    let i = args.iter().position(|a| a == "--launch")?;
    args.get(i + 1).cloned().filter(|v| !v.is_empty())
}

#[cfg(windows)]
fn allow_foreground_for_launch() {
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};
        AllowSetForegroundWindow(ASFW_ANY);
    }
}

#[cfg(not(windows))]
fn allow_foreground_for_launch() {}

#[cfg(windows)]
fn message_box(text: &str, title: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide(title));
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(windows))]
fn message_box(text: &str, title: &str) {
    eprintln!("{title}: {text}");
}

pub fn run() {
    let cli_args: Vec<String> = std::env::args().collect();
    if launch_arg(&cli_args).is_some() {
        // 快捷方式启动时，本进程刚由用户点击产生、有前台权限；放开它，让浏览器和已运行的管理器能把窗口切到前台。
        allow_foreground_for_launch();
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| match launch_arg(&argv) {
            Some(id) => launch_in_background(app, id),
            None => show_main(app),
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let path = app.path().app_config_dir()?.join("store.json");
            let default_root = app
                .path()
                .local_data_dir()
                .ok()
                .map(|d| d.join("fingerprint-chromium"));
            app.manage(AppState {
                store: Mutex::new(Store::load_with_default_root(path, default_root)),
            });
            let handle = app.handle().clone();
            if let Some(id) = launch_arg(&std::env::args().collect::<Vec<_>>()) {
                // 快捷方式启动且管理器没在运行：只拉起环境，不留后台进程。
                let lang = current_lang(&handle);
                let code = match launch_or_focus(&handle, &id) {
                    Ok(_) => 0,
                    Err(e) => {
                        message_box(&e, lang.app_title());
                        1
                    }
                };
                std::process::exit(code);
            }
            let init_lang = current_lang(&handle);
            let menu = build_tray_menu(&handle)?;
            let mut tray = TrayIconBuilder::with_id(TRAY_ID)
                .tooltip(init_lang.app_title())
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "show" => show_main(app),
                    "quit" => app.exit(0),
                    id => {
                        if let Some(id) = id.strip_prefix("launch:") {
                            launch_in_background(app, id.to_string());
                        }
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;
            if let Some(w) = handle.get_webview_window("main") {
                let _ = w.set_title(init_lang.app_title());
            }
            show_main(&handle);
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if store(window.app_handle()).data.settings.close_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            get_runtime,
            launch_profile,
            close_profile,
            force_close_profile,
            new_draft,
            clone_draft,
            adopt_draft,
            random_seed,
            save_profile,
            delete_profile,
            preview_command,
            import_bats,
            export_backup,
            import_backup,
            save_settings,
            set_language,
            forget_history,
            open_path,
            open_external,
            create_shortcut,
        ])
        .run(tauri::generate_context!())
        .expect("启动指纹环境管理失败");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_launch_cli_arg() {
        assert_eq!(
            launch_arg(&["fp-manager.exe".into(), "--launch".into(), "abc123".into()]),
            Some("abc123".into())
        );
        assert_eq!(launch_arg(&["fp-manager.exe".into(), "--launch".into()]), None);
        assert_eq!(launch_arg(&["fp-manager.exe".into()]), None);
    }
}
