// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
use serde::Serialize;
use std::path::{Path, PathBuf};

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

/// Outcome of finalizing an extraction result. Output policy (unique naming,
/// copy next to the video, fallback) lives here in the app shell so OCR
/// backends stay thin: a backend only writes its SRT to the path it is given.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FinalizeOutputResult {
    wrote_file: bool,
    output_path: Option<String>,
    intended_output_path: String,
    used_fallback: bool,
}

/// Picks a unique destination: if `desired` exists, appends a counter postfix
/// before the extension (`clip.srt` -> `clip-2.srt`, `clip-3.srt`, ...).
/// The first free name wins; the existing file is never opened for writing.
fn resolve_unique_path(desired: &Path) -> PathBuf {
    if !desired.exists() {
        return desired.to_path_buf();
    }
    let stem = desired
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    let ext = desired.extension().and_then(|e| e.to_str());
    let mut counter = 2;
    loop {
        let name = match ext {
            Some(e) => format!("{stem}-{counter}.{e}"),
            None => format!("{stem}-{counter}"),
        };
        let candidate = desired.with_file_name(name);
        if !candidate.exists() {
            return candidate;
        }
        counter += 1;
    }
}

/// Finalizes an extraction result after the backend wrote its SRT to
/// `temp_path`. When `desired_path` equals `temp_path` (auto-save off) no copy
/// happens. Otherwise the temp file is copied next to the video under a unique
/// name; if that copy fails (read-only volume, permissions) the temp copy is
/// kept and reported as the result with `used_fallback`.
///
/// The policy is enforced here rather than via broad webview fs scopes: the
/// temp file must live in the system temp directory, and the destination must
/// be in the loaded video's directory. (App commands are not ACL-gated unless
/// the app defines an ACL manifest, which this app does not.)
#[tauri::command]
fn finalize_output(
    temp_path: String,
    desired_path: String,
    video_path: String,
) -> Result<FinalizeOutputResult, String> {
    let temp = Path::new(&temp_path);
    let desired = Path::new(&desired_path);
    let video = Path::new(&video_path);

    if !temp.exists() {
        // The backend wrote nothing — no subtitles were detected.
        return Ok(FinalizeOutputResult {
            wrote_file: false,
            output_path: None,
            intended_output_path: desired_path,
            used_fallback: false,
        });
    }

    let temp_dir = std::env::temp_dir();
    let temp_canon = temp
        .canonicalize()
        .map_err(|e| format!("temp path {temp_path}: {e}"))?;
    let temp_dir_canon = temp_dir
        .canonicalize()
        .map_err(|e| format!("temp dir: {e}"))?;
    if !temp_canon.starts_with(&temp_dir_canon) {
        return Err(format!(
            "refusing to finalize from outside the temp directory: {temp_path}"
        ));
    }

    if desired == temp {
        // Auto-save off: the temp file is the result, nothing to copy.
        return Ok(FinalizeOutputResult {
            wrote_file: true,
            output_path: Some(temp_path),
            intended_output_path: desired_path,
            used_fallback: false,
        });
    }

    let desired_parent = desired
        .parent()
        .ok_or_else(|| format!("destination has no parent directory: {desired_path}"))?;
    let video_parent = video
        .parent()
        .ok_or_else(|| format!("video path has no parent directory: {video_path}"))?;
    let desired_parent = desired_parent
        .canonicalize()
        .map_err(|e| format!("destination directory: {e}"))?;
    let video_parent = video_parent
        .canonicalize()
        .map_err(|e| format!("video directory: {e}"))?;
    if desired_parent != video_parent {
        return Err(format!(
            "refusing to write outside the video's directory: {desired_path}"
        ));
    }

    let resolved = resolve_unique_path(desired);
    match std::fs::copy(temp, &resolved) {
        Ok(_) => Ok(FinalizeOutputResult {
            wrote_file: true,
            output_path: Some(resolved.to_string_lossy().into_owned()),
            intended_output_path: desired_path,
            used_fallback: false,
        }),
        Err(e) => {
            eprintln!(
                "finalize_output: copy to {} failed: {e}; keeping temp copy at {temp_path}",
                resolved.display()
            );
            Ok(FinalizeOutputResult {
                wrote_file: true,
                output_path: Some(temp_path),
                intended_output_path: desired_path,
                used_fallback: true,
            })
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![greet, finalize_output])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vse-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn s(p: &Path) -> String {
        p.to_string_lossy().into_owned()
    }

    #[test]
    fn unique_path_returns_desired_when_free() {
        let dir = test_dir("free");
        let desired = dir.join("clip.srt");
        assert_eq!(resolve_unique_path(&desired), desired);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn unique_path_appends_counter_postfix() {
        let dir = test_dir("postfix");
        let desired = dir.join("clip.srt");
        fs::write(&desired, "original").unwrap();
        assert_eq!(resolve_unique_path(&desired), dir.join("clip-2.srt"));
        fs::write(dir.join("clip-2.srt"), "x").unwrap();
        assert_eq!(resolve_unique_path(&desired), dir.join("clip-3.srt"));
        // The existing file is never modified.
        assert_eq!(fs::read_to_string(&desired).unwrap(), "original");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn unique_path_handles_missing_extension() {
        let dir = test_dir("noext");
        let desired = dir.join("video");
        fs::write(&desired, "x").unwrap();
        assert_eq!(resolve_unique_path(&desired), dir.join("video-2"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn finalize_reports_no_subtitles_when_temp_missing() {
        let dir = test_dir("finalize-empty");
        let video = dir.join("clip.mp4");
        fs::write(&video, "x").unwrap();
        let res = finalize_output(
            s(&dir.join("output-missing.srt")),
            s(&dir.join("clip.srt")),
            s(&video),
        )
        .unwrap();
        assert!(!res.wrote_file);
        assert!(res.output_path.is_none());
        assert!(!res.used_fallback);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn finalize_copies_next_to_video_with_unique_name() {
        let dir = test_dir("finalize-copy");
        let temp = dir.join("output-1.srt");
        fs::write(&temp, "srt-content").unwrap();
        let video = dir.join("clip.mp4");
        fs::write(&video, "x").unwrap();
        let desired = dir.join("clip.srt");
        fs::write(&desired, "old").unwrap(); // force the postfix path

        let res = finalize_output(s(&temp), s(&desired), s(&video)).unwrap();
        assert!(res.wrote_file);
        assert!(!res.used_fallback);
        assert_eq!(res.output_path.as_deref(), Some(s(&dir.join("clip-2.srt")).as_str()));
        assert_eq!(fs::read_to_string(dir.join("clip-2.srt")).unwrap(), "srt-content");
        assert_eq!(fs::read_to_string(&desired).unwrap(), "old");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn finalize_auto_save_off_keeps_temp() {
        let dir = test_dir("finalize-off");
        let other = test_dir("finalize-off-video");
        let temp = dir.join("output-1.srt");
        fs::write(&temp, "srt-content").unwrap();
        // Video in a DIFFERENT directory: without the desired == temp
        // short-circuit, the parent-directory validation would reject this.
        let video = other.join("clip.mp4");
        fs::write(&video, "x").unwrap();

        let res = finalize_output(s(&temp), s(&temp), s(&video)).unwrap();
        assert!(res.wrote_file);
        assert!(!res.used_fallback);
        assert_eq!(res.output_path.as_deref(), Some(s(&temp).as_str()));
        fs::remove_dir_all(&dir).unwrap();
        fs::remove_dir_all(&other).unwrap();
    }

    #[test]
    fn finalize_refuses_destination_outside_video_dir() {
        let dir = test_dir("finalize-scope");
        let other = test_dir("finalize-scope-other");
        let temp = dir.join("output-1.srt");
        fs::write(&temp, "srt-content").unwrap();
        let video = dir.join("clip.mp4");
        fs::write(&video, "x").unwrap();
        let desired = other.join("clip.srt");

        let res = finalize_output(s(&temp), s(&desired), s(&video));
        assert!(res.is_err());
        fs::remove_dir_all(&dir).unwrap();
        fs::remove_dir_all(&other).unwrap();
    }

    #[test]
    fn finalize_refuses_temp_outside_temp_dir() {
        let dir = test_dir("finalize-tempscope");
        let video = dir.join("clip.mp4");
        fs::write(&video, "x").unwrap();
        // A temp path that exists but is not inside std::env::temp_dir():
        // use the crate directory itself.
        let outside = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let res = finalize_output(s(&outside), s(&dir.join("clip.srt")), s(&video));
        assert!(res.is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
}
