//! 内核信息：文件是否存在、版本号。

use serde::Serialize;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KernelInfo {
    pub path: String,
    pub exists: bool,
    pub version: Option<String>,
}

pub fn info(path: &str) -> KernelInfo {
    let exe = Path::new(path);
    let exists = !path.is_empty() && exe.is_file();
    KernelInfo {
        path: path.to_string(),
        exists,
        version: exe.parent().filter(|_| exists).and_then(version_of),
    }
}

/// Windows 版 Chromium 目录里有 `<版本>.manifest`。
fn version_of(dir: &Path) -> Option<String> {
    let mut versions: Vec<String> = fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let v = name.strip_suffix(".manifest")?.to_string();
            (v.split('.').count() == 4 && v.split('.').all(|p| p.parse::<u32>().is_ok()))
                .then_some(v)
        })
        .collect();
    versions.sort_by_key(|v| {
        v.split('.')
            .map(|p| p.parse::<u32>().unwrap_or(0))
            .collect::<Vec<_>>()
    });
    versions.pop()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::random_u64;

    #[test]
    fn picks_highest_numeric_manifest_version() {
        let dir = std::env::temp_dir().join(format!(
            "fp-manager-kernel-{}-{:x}",
            std::process::id(),
            random_u64()
        ));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("140.0.2.1.manifest"), "").unwrap();
        fs::write(dir.join("140.0.10.0.manifest"), "").unwrap();
        fs::write(dir.join("chrome.exe.manifest"), "").unwrap();

        assert_eq!(version_of(&dir), Some("140.0.10.0".to_string()));
        let _ = fs::remove_dir_all(&dir);
    }
}
