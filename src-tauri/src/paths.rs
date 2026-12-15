//! 运行数据目录：统一到 `D:\Apps\bpmkeytools\data`（与软件安装目录规范一致）。
//!
//! 可用环境变量 `BPM_DATA_DIR` 覆盖（测试或便携场景）。
//!
//! 目录布局：
//! - `model-engine.json`：模型引擎配置（见 `model_engine.rs`）
//! - `webview\EBWebView\`：WebView2 用户数据（窗口本地存储、缓存等）
//! - `models\`：可选，模型权重与 `spec.json`（由配置里的 `modelsDir` 指向）
//!
//! 旧位置一次性接管：`%APPDATA%\BPM Key Tools\model-engine.json` 与
//! `%LOCALAPPDATA%\local.bpmkeytool.desktop\EBWebView` 在新位置缺失时复制过来，
//! 旧文件保留不删，便于回退。

use std::path::{Path, PathBuf};

/// 默认数据根目录。
pub const DEFAULT_DATA_DIR: &str = r"D:\Apps\bpmkeytools\data";

/// 旧版模型引擎配置所在目录（`%APPDATA%` 下）。
const LEGACY_CONFIG_DIR: &str = "BPM Key Tools";
/// 旧版 Tauri 标识符，也是 WebView2 默认数据目录名（`%LOCALAPPDATA%` 下）。
const LEGACY_WEBVIEW_ID: &str = "local.bpmkeytool.desktop";

/// 运行数据根目录：`BPM_DATA_DIR` > `D:\Apps\bpmkeytools\data`。
pub fn data_dir() -> PathBuf {
    if let Ok(p) = std::env::var("BPM_DATA_DIR") {
        let p = p.trim();
        if !p.is_empty() {
            return PathBuf::from(p);
        }
    }
    PathBuf::from(DEFAULT_DATA_DIR)
}

/// WebView2 用户数据根（WebView2 会在其下创建 `EBWebView\`）。
pub fn webview_data_dir() -> PathBuf {
    data_dir().join("webview")
}

/// 旧模型引擎配置路径（只用于一次性接管）。
pub fn legacy_model_config_path() -> PathBuf {
    let appdata = std::env::var("APPDATA").unwrap_or_default();
    PathBuf::from(appdata)
        .join(LEGACY_CONFIG_DIR)
        .join("model-engine.json")
}

/// 目标配置不存在、旧配置存在时复制一份到新位置；返回最终应读取的路径。
/// 复制失败则退回旧路径，保证旧配置仍可用。
pub fn adopt_model_config(target: &Path, legacy: &Path) -> PathBuf {
    if target.exists() {
        return target.to_path_buf();
    }
    if !legacy.is_file() {
        return target.to_path_buf();
    }
    if let Some(parent) = target.parent() {
        if std::fs::create_dir_all(parent).is_err() {
            return legacy.to_path_buf();
        }
    }
    if std::fs::copy(legacy, target).is_ok() {
        target.to_path_buf()
    } else {
        legacy.to_path_buf()
    }
}

/// 递归复制目录，跳过 WebView2 运行时锁文件与临时文件。
fn copy_dir_filtered(src: &Path, dst: &Path) {
    if std::fs::create_dir_all(dst).is_err() {
        return;
    }
    let Ok(entries) = std::fs::read_dir(src) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let lower = name.to_string_lossy().to_ascii_lowercase();
        if lower == "lock" || lower == "lockfile" || lower.ends_with(".tmp") {
            continue;
        }
        let from = entry.path();
        let to = dst.join(&name);
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_dir() {
            copy_dir_filtered(&from, &to);
        } else if ft.is_file() {
            let _ = std::fs::copy(&from, &to);
        }
    }
}

/// 旧 WebView2 用户数据根（`%LOCALAPPDATA%\local.bpmkeytool.desktop`）。
pub fn legacy_webview_root() -> PathBuf {
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
    PathBuf::from(local).join(LEGACY_WEBVIEW_ID)
}

/// 首次启动接管：新 `webview\EBWebView` 不存在而旧目录存在时复制一份。
/// 返回是否执行了复制。
pub fn adopt_legacy_webview(target_root: &Path, legacy_root: &Path) -> bool {
    let new_profile = target_root.join("EBWebView");
    let old_profile = legacy_root.join("EBWebView");
    if new_profile.exists() || !old_profile.is_dir() {
        return false;
    }
    copy_dir_filtered(&old_profile, &new_profile);
    new_profile.exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join("bpm-key-paths-tests").join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn adopts_legacy_model_config_once() {
        let dir = scratch("model");
        let legacy = dir.join("legacy-model-engine.json");
        let target = dir.join("data").join("model-engine.json");
        std::fs::write(&legacy, r#"{"exe":"cmd.exe"}"#).unwrap();

        // 新位置缺失 → 复制旧配置并返回新路径
        let picked = adopt_model_config(&target, &legacy);
        assert_eq!(picked, target);
        assert!(target.is_file());

        // 新位置已存在 → 不再被旧配置覆盖
        std::fs::write(&target, r#"{"exe":"new.exe"}"#).unwrap();
        let picked = adopt_model_config(&target, &legacy);
        assert_eq!(picked, target);
        assert!(std::fs::read_to_string(&target).unwrap().contains("new.exe"));
    }

    #[test]
    fn missing_legacy_config_returns_new_path() {
        let dir = scratch("model-missing");
        let target = dir.join("data").join("model-engine.json");
        let legacy = dir.join("legacy.json");
        assert_eq!(adopt_model_config(&target, &legacy), target);
        assert!(!target.exists());
    }

    #[test]
    fn adopts_legacy_webview_profile_skipping_locks() {
        let dir = scratch("webview");
        let legacy_root = dir.join("local.bpmkeytool.desktop");
        let old_profile = legacy_root.join("EBWebView");
        std::fs::create_dir_all(old_profile.join("Default").join("Local Storage")).unwrap();
        std::fs::write(old_profile.join("Local State"), "state").unwrap();
        std::fs::write(
            old_profile.join("Default").join("Local Storage").join("leveldb.ldb"),
            "data",
        )
        .unwrap();
        std::fs::write(old_profile.join("lockfile"), "locked").unwrap();

        let target_root = dir.join("data").join("webview");
        assert!(adopt_legacy_webview(&target_root, &legacy_root));
        let new_profile = target_root.join("EBWebView");
        assert_eq!(std::fs::read_to_string(new_profile.join("Local State")).unwrap(), "state");
        assert!(new_profile.join("Default").join("Local Storage").join("leveldb.ldb").is_file());
        assert!(!new_profile.join("lockfile").exists());

        // 已有新 profile 时不再覆盖
        std::fs::write(new_profile.join("Local State"), "new-state").unwrap();
        assert!(!adopt_legacy_webview(&target_root, &legacy_root));
        assert_eq!(std::fs::read_to_string(new_profile.join("Local State")).unwrap(), "new-state");
    }
}
