//! 配置与环境列表：一个 JSON 文件，先写临时文件再替换，避免写坏。

use serde::{Deserialize, Serialize};
use std::collections::{hash_map::RandomState, BTreeMap};
use std::fs;
use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// `--fingerprint` 在内核里按有符号 32 位整数解析，种子限制在正数范围。
pub const SEED_MAX: u32 = i32::MAX as u32;
pub const SPOOFING_KINDS: [&str; 5] = ["font", "audio", "canvas", "clientrects", "gpu"];

/// 配置文件结构版本。2：增加输入历史，旧文件第一次读取时用已有的环境补一份。
const STORE_VERSION: u32 = 2;
/// 每个输入框最多记多少条历史。
const HISTORY_MAX: usize = 30;

pub const BACKUP_FORMAT: &str = "fp-manager-backup";
pub const BACKUP_VERSION: u32 = 1;

/// 输入框历史：字段名（camelCase，同 `LaunchConfig`）→ 最近用过的值，新的在前。
pub type History = BTreeMap<String, Vec<String>>;

/// 每个环境可调的启动参数；设置里的“新环境默认值”也用这个结构。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LaunchConfig {
    pub platform: String,
    pub platform_version: String,
    pub brand: String,
    pub brand_version: String,
    pub hardware_concurrency: Option<u32>,
    pub lang: String,
    pub accept_lang: String,
    pub timezone: String,
    pub proxy: String,
    pub disable_spoofing: Vec<String>,
    pub start_urls: Vec<String>,
    pub extra_args: Vec<String>,
}

impl LaunchConfig {
    /// 会进输入历史的单行文本字段。
    fn history_fields(&self) -> [(&'static str, &str); 6] {
        [
            ("lang", &self.lang),
            ("acceptLang", &self.accept_lang),
            ("timezone", &self.timezone),
            ("proxy", &self.proxy),
            ("platformVersion", &self.platform_version),
            ("brandVersion", &self.brand_version),
        ]
    }

    /// 统一去掉首尾空白和空行，避免脏空白落盘。
    pub fn trimmed(&self) -> Self {
        let clean_vec = |items: &[String]| -> Vec<String> {
            items
                .iter()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect()
        };
        Self {
            platform: self.platform.trim().to_string(),
            platform_version: self.platform_version.trim().to_string(),
            brand: self.brand.trim().to_string(),
            brand_version: self.brand_version.trim().to_string(),
            hardware_concurrency: self.hardware_concurrency,
            lang: self.lang.trim().to_string(),
            accept_lang: self.accept_lang.trim().to_string(),
            timezone: self.timezone.trim().to_string(),
            proxy: self.proxy.trim().to_string(),
            disable_spoofing: clean_vec(&self.disable_spoofing),
            start_urls: clean_vec(&self.start_urls),
            extra_args: clean_vec(&self.extra_args),
        }
    }

    pub fn validate(&self, label_prefix: &str) -> Result<(), String> {
        if let Some(n) = self.hardware_concurrency {
            if !(1..=128).contains(&n) {
                return Err(format!("{label_prefix}CPU 核数要在 1 到 128 之间，或留空"));
            }
        }
        if let Some(bad) = self
            .disable_spoofing
            .iter()
            .find(|k| !SPOOFING_KINDS.contains(&k.as_str()))
        {
            return Err(format!("不认识的关闭伪装项：{bad}"));
        }
        if let Some(bad) = self.start_urls.iter().find(|u| u.trim().starts_with('-')) {
            return Err(format!(
                "启动网址不能以 - 开头（{bad}）；浏览器参数请填到「额外启动参数」"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub group: String,
    pub notes: String,
    pub seed: u32,
    pub user_data_dir: String,
    /// 为空时用设置里的内核。
    pub kernel_path: String,
    #[serde(flatten)]
    pub launch: LaunchConfig,
    pub created_at: u64,
    pub last_launched_at: Option<u64>,
}

impl Profile {
    pub fn trimmed(&self) -> Self {
        Self {
            id: self.id.trim().to_string(),
            name: self.name.trim().to_string(),
            group: self.group.trim().to_string(),
            notes: self.notes.clone(),
            seed: self.seed,
            user_data_dir: self.user_data_dir.trim().to_string(),
            kernel_path: self.kernel_path.trim().to_string(),
            launch: self.launch.trimmed(),
            created_at: self.created_at,
            last_launched_at: self.last_launched_at,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub kernel_path: String,
    pub profiles_root: String,
    pub close_to_tray: bool,
    pub language: String,
    pub defaults: LaunchConfig,
}

impl Settings {
    /// 环境自己填了内核就用它，否则用全局内核。
    pub fn kernel_for(&self, profile: &Profile) -> String {
        let own = profile.kernel_path.trim();
        if own.is_empty() {
            self.kernel_path.trim()
        } else {
            own
        }
        .to_string()
    }

    pub fn with_default_root(default_root: Option<PathBuf>) -> Self {
        let mut s = Self::default();
        if let Some(root) = default_root {
            if !root.as_os_str().is_empty() {
                s.profiles_root = root.to_string_lossy().into_owned();
            }
        }
        s
    }
}

impl Default for Settings {
    fn default() -> Self {
        let default_root = std::env::var_os("LOCALAPPDATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .map(|p| p.join("fingerprint-chromium"))
            .unwrap_or_default();
        Self {
            kernel_path: String::new(),
            profiles_root: default_root.to_string_lossy().into_owned(),
            close_to_tray: true,
            language: "zh-CN".into(),
            defaults: LaunchConfig {
                platform: if cfg!(windows) {
                    "windows".into()
                } else if cfg!(target_os = "macos") {
                    "macos".into()
                } else {
                    "linux".into()
                },
                ..LaunchConfig::default()
            },
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StoreData {
    pub version: u32,
    pub settings: Settings,
    pub profiles: Vec<Profile>,
    pub history: History,
}

impl StoreData {
    pub fn profile(&self, id: &str) -> Result<&Profile, String> {
        self.profiles
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| "找不到这个环境，列表可能已过期，刷新一下".to_string())
    }

    /// 把这组参数里的文本值记进输入历史：新的排最前，重复的合并，超出上限的丢掉最旧的。
    pub fn remember(&mut self, launch: &LaunchConfig) {
        for (field, value) in launch.history_fields() {
            let value = value.trim();
            if value.is_empty() {
                continue;
            }
            let list = self.history.entry(field.to_string()).or_default();
            list.retain(|v| v != value);
            list.insert(0, value.to_string());
            list.truncate(HISTORY_MAX);
        }
    }

    pub fn forget(&mut self, field: &str, value: &str) {
        let emptied = self.history.get_mut(field).is_some_and(|list| {
            list.retain(|v| v != value);
            list.is_empty()
        });
        if emptied {
            self.history.remove(field);
        }
    }

    pub fn unused_seed(&self) -> u32 {
        loop {
            let seed = (random_u64() % SEED_MAX as u64) as u32 + 1;
            if !self.profiles.iter().any(|p| p.seed == seed) {
                return seed;
            }
        }
    }

    /// 新环境草稿：默认参数、未占用的种子、`<根目录>\profile-<种子>`。不落盘。
    pub fn draft(&self, name: String, launch: LaunchConfig) -> Profile {
        let seed = self.unused_seed();
        let dir = Path::new(&self.settings.profiles_root).join(format!("profile-{seed}"));
        Profile {
            name,
            seed,
            user_data_dir: dir.to_string_lossy().into_owned(),
            launch,
            ..Profile::default()
        }
    }

    pub fn validate(&self, p: &Profile) -> Result<(), String> {
        if p.name.trim().is_empty() {
            return Err("名称不能为空".into());
        }
        if p.seed == 0 || p.seed > SEED_MAX {
            return Err(format!("指纹种子要在 1 到 {SEED_MAX} 之间"));
        }
        let dir = p.user_data_dir.trim();
        if dir.is_empty() || !Path::new(dir).is_absolute() {
            return Err("数据目录要填绝对路径".into());
        }
        let own_kernel = p.kernel_path.trim();
        if !own_kernel.is_empty() && !Path::new(own_kernel).is_file() {
            return Err(format!("单独指定的内核文件不存在：{own_kernel}"));
        }
        p.launch.validate("")?;
        let dir_key = norm_path(dir);
        for other in self.profiles.iter().filter(|o| o.id != p.id) {
            if other.seed == p.seed {
                return Err(format!(
                    "种子 {} 已被「{}」使用，两个环境会是同一个指纹",
                    p.seed, other.name
                ));
            }
            if norm_path(&other.user_data_dir) == dir_key {
                return Err(format!("数据目录已被「{}」使用", other.name));
            }
        }
        Ok(())
    }

    pub fn to_backup(&self) -> BackupBundle {
        BackupBundle {
            format: BACKUP_FORMAT.into(),
            version: BACKUP_VERSION,
            exported_at: now_ms(),
            defaults: self.settings.defaults.clone(),
            profiles: self.profiles.clone(),
            history: self.history.clone(),
        }
    }
}

/// 导出/导入备份包：不含机器专属的全局内核路径与根目录，便于跨机迁移。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupBundle {
    pub format: String,
    pub version: u32,
    #[serde(default)]
    pub exported_at: u64,
    #[serde(default)]
    pub defaults: LaunchConfig,
    #[serde(default)]
    pub profiles: Vec<Profile>,
    #[serde(default)]
    pub history: History,
}

pub struct Store {
    pub path: PathBuf,
    pub data: StoreData,
    /// 配置文件存在但解析失败时不再写回，免得把用户的文件覆盖掉。
    pub load_error: Option<String>,
}

impl Store {
    #[allow(dead_code)]
    pub fn load(path: PathBuf) -> Self {
        Self::load_with_default_root(path, None)
    }

    pub fn load_with_default_root(path: PathBuf, default_profiles_root: Option<PathBuf>) -> Self {
        let make_default = || StoreData {
            version: STORE_VERSION,
            settings: Settings::with_default_root(default_profiles_root.clone()),
            ..StoreData::default()
        };
        let (mut data, load_error) = match fs::read(&path) {
            Ok(bytes) => match serde_json::from_slice::<StoreData>(&bytes) {
                Ok(data) => (data, None),
                Err(e) => (
                    make_default(),
                    Some(format!("配置文件 {} 解析失败：{e}", path.display())),
                ),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (make_default(), None),
            Err(e) => (
                make_default(),
                Some(format!("读取配置文件 {} 失败：{e}", path.display())),
            ),
        };
        if data.settings.profiles_root.trim().is_empty() {
            if let Some(root) = default_profiles_root {
                data.settings.profiles_root = root.to_string_lossy().into_owned();
            }
        }
        let mut store = Self {
            path,
            data,
            load_error,
        };
        store.migrate();
        store
    }

    pub fn ensure_writable(&self) -> Result<(), String> {
        if let Some(err) = &self.load_error {
            return Err(format!("{err}。为保护原文件，修改没有保存。"));
        }
        Ok(())
    }

    fn write_data(&self, data: &StoreData) -> Result<(), String> {
        self.ensure_writable()?;
        if let Some(dir) = self.path.parent() {
            if !dir.as_os_str().is_empty() {
                fs::create_dir_all(dir).map_err(|e| format!("创建配置目录失败：{e}"))?;
            }
        }
        let json = serde_json::to_vec_pretty(data).map_err(|e| e.to_string())?;
        let tmp = self.path.with_extension(format!(
            "json.{}.{:x}.tmp",
            std::process::id(),
            random_u64() & 0xffff_ffff
        ));
        fs::write(&tmp, json).map_err(|e| format!("写入配置失败：{e}"))?;
        if let Err(e) = fs::rename(&tmp, &self.path) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("替换配置文件失败：{e}"));
        }
        Ok(())
    }

    /// 事务式更新：先在副本上变更并落盘成功，再提交到内存，避免失败时污染内存状态。
    pub fn try_update<R>(
        &mut self,
        f: impl FnOnce(&mut StoreData) -> Result<R, String>,
    ) -> Result<R, String> {
        self.ensure_writable()?;
        let mut next = self.data.clone();
        let out = f(&mut next)?;
        self.write_data(&next)?;
        self.data = next;
        Ok(out)
    }

    pub fn profile(&self, id: &str) -> Result<&Profile, String> {
        self.data.profile(id)
    }

    pub fn unused_seed(&self) -> u32 {
        self.data.unused_seed()
    }

    pub fn draft(&self, name: String, launch: LaunchConfig) -> Profile {
        self.data.draft(name, launch)
    }

    /// 旧配置没有输入历史：用已有的默认值和环境补一份，之后只靠保存时累积。
    fn migrate(&mut self) {
        if self.load_error.is_some() || self.data.version >= STORE_VERSION {
            return;
        }
        let launches: Vec<LaunchConfig> = std::iter::once(self.data.settings.defaults.clone())
            .chain(self.data.profiles.iter().map(|p| p.launch.clone()))
            .collect();
        for launch in &launches {
            self.data.remember(launch);
        }
        self.data.version = STORE_VERSION;
    }
}

/// 比较路径用：去引号、统一分隔符、去掉结尾分隔符、在 Windows 下忽略大小写。
pub fn norm_path(s: &str) -> String {
    let s = s.trim().trim_matches('"');
    #[cfg(windows)]
    {
        let s = s.replace('/', "\\");
        let trimmed = s.trim_end_matches('\\');
        let s = if trimmed.ends_with(':') {
            s.as_str()
        } else {
            trimmed
        };
        s.to_lowercase()
    }
    #[cfg(not(windows))]
    {
        let trimmed = s.trim_end_matches('/');
        if trimmed.is_empty() && s.starts_with('/') {
            "/".to_string()
        } else {
            trimmed.to_string()
        }
    }
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn random_u64() -> u64 {
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let mut h = RandomState::new().build_hasher();
    h.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
    h.write_u128(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0),
    );
    h.finish()
}

pub fn new_id() -> String {
    format!("{:012x}", random_u64() & 0xffff_ffff_ffff)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store_path(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "fp-manager-test-{label}-{}-{:x}.json",
            std::process::id(),
            random_u64()
        ))
    }

    fn store() -> Store {
        Store {
            path: temp_store_path("mem"),
            data: StoreData::default(),
            load_error: None,
        }
    }

    fn launch(lang: &str, timezone: &str) -> LaunchConfig {
        LaunchConfig {
            lang: lang.into(),
            timezone: timezone.into(),
            ..LaunchConfig::default()
        }
    }

    #[test]
    fn remember_puts_repeats_first_and_skips_blank() {
        let mut s = store();
        s.data.remember(&launch("en-US", "Asia/Shanghai"));
        s.data.remember(&launch("zh-CN", ""));
        s.data.remember(&launch(" en-US ", "Asia/Shanghai"));
        assert_eq!(s.data.history["lang"], ["en-US", "zh-CN"]);
        assert_eq!(s.data.history["timezone"], ["Asia/Shanghai"]);
        assert!(!s.data.history.contains_key("proxy"));
    }

    #[test]
    fn remember_drops_oldest_and_forget_removes_one() {
        let mut s = store();
        for i in 0..HISTORY_MAX + 5 {
            s.data.remember(&launch(&format!("lang-{i}"), ""));
        }
        let list = &s.data.history["lang"];
        assert_eq!(list.len(), HISTORY_MAX);
        assert_eq!(list[0], format!("lang-{}", HISTORY_MAX + 4));
        assert!(!list.contains(&"lang-0".to_string()));

        s.data.forget("lang", "lang-10");
        assert_eq!(s.data.history["lang"].len(), HISTORY_MAX - 1);
        assert!(!s.data.history["lang"].contains(&"lang-10".to_string()));
    }

    #[test]
    fn old_config_gets_history_from_profiles_only_once() {
        let mut s = store();
        s.data.version = 1;
        s.data.profiles.push(Profile {
            launch: launch("zh-CN", "Asia/Shanghai"),
            ..Profile::default()
        });
        s.migrate();
        assert_eq!(s.data.history["lang"], ["zh-CN"]);
        assert_eq!(s.data.version, STORE_VERSION);

        s.data.forget("lang", "zh-CN");
        s.migrate();
        assert!(
            !s.data.history.contains_key("lang"),
            "删掉的历史不能在下次读取时又补回来"
        );
    }

    #[test]
    fn validate_checks_uniqueness_and_fields() {
        let mut data = StoreData::default();
        let p1 = Profile {
            id: "aaa".into(),
            name: "Alpha".into(),
            seed: 100,
            user_data_dir: r"C:\Profiles\alpha".into(),
            ..Profile::default()
        };
        assert!(data.validate(&p1).is_ok());
        data.profiles.push(p1.clone());

        // 自身编辑允许保持同种子与同目录
        assert!(data.validate(&p1).is_ok());

        // 不同环境禁止同种子
        let dup_seed = Profile {
            id: "bbb".into(),
            name: "Beta".into(),
            seed: 100,
            user_data_dir: r"C:\Profiles\beta".into(),
            ..Profile::default()
        };
        assert!(data.validate(&dup_seed).is_err());

        // 不同环境禁止同目录（大小写/斜杠归一）
        let dup_dir = Profile {
            id: "bbb".into(),
            name: "Beta".into(),
            seed: 200,
            user_data_dir: r"c:/profiles/ALPHA/".into(),
            ..Profile::default()
        };
        assert!(data.validate(&dup_dir).is_err());

        // 启动网址不能以 - 开头
        let bad_url = Profile {
            id: "bbb".into(),
            name: "Beta".into(),
            seed: 200,
            user_data_dir: r"C:\Profiles\beta".into(),
            launch: LaunchConfig {
                start_urls: vec!["--disable-web-security".into()],
                ..LaunchConfig::default()
            },
            ..Profile::default()
        };
        assert!(data.validate(&bad_url).is_err());

        // 独立内核路径不存在时拒绝
        let bad_kernel = Profile {
            id: "bbb".into(),
            name: "Beta".into(),
            seed: 200,
            user_data_dir: r"C:\Profiles\beta".into(),
            kernel_path: r"C:\NoSuchDir\missing-chrome.exe".into(),
            ..Profile::default()
        };
        assert!(data.validate(&bad_kernel).is_err());
    }

    #[test]
    fn try_update_rolls_back_on_error_and_protects_corrupt_file() {
        let path = temp_store_path("corrupt");
        fs::write(&path, "{ invalid json").unwrap();

        let mut s = Store::load(path.clone());
        assert!(s.load_error.is_some());
        let res = s.try_update(|d| {
            d.profiles.push(Profile {
                id: "x".into(),
                name: "Test".into(),
                seed: 1,
                user_data_dir: r"C:\Data\1".into(),
                ..Profile::default()
            });
            Ok(())
        });
        assert!(res.is_err());
        assert!(s.data.profiles.is_empty(), "只读保护生效时不能污染内存状态");
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ invalid json");
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn save_and_reload_round_trip() {
        let path = temp_store_path("roundtrip");
        let mut s = Store::load_with_default_root(path.clone(), Some(PathBuf::from(r"C:\Root")));
        assert_eq!(s.data.settings.profiles_root, r"C:\Root");
        s.try_update(|d| {
            d.profiles.push(Profile {
                id: "abc".into(),
                name: "Work".into(),
                seed: 42,
                user_data_dir: r"C:\Root\profile-42".into(),
                ..Profile::default()
            });
            Ok(())
        })
        .unwrap();

        let reloaded = Store::load(path.clone());
        assert!(reloaded.load_error.is_none());
        assert_eq!(reloaded.data.profiles.len(), 1);
        assert_eq!(reloaded.data.profiles[0].seed, 42);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn norm_path_handles_quotes_slashes_and_case() {
        #[cfg(windows)]
        {
            assert_eq!(norm_path(r#" "C:/Data/Profile-1/" "#), r"c:\data\profile-1");
            assert_eq!(norm_path(r"C:\"), r"c:\");
        }
    }
}
