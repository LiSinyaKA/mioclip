//! Minimal cross-platform UTF-8 text file operations for JS extensions (`mioclip.fs`).

use std::io::Write;
use std::path::{Path, PathBuf};

/// Safety limit on read/write/append text file size (2 MiB).
pub const MAX_TEXT_FILE_BYTES: usize = 2 * 1024 * 1024;

fn resolve_path(raw: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("path must not be empty".into());
    }
    if trimmed.contains('\0') {
        return Err("path must not contain NUL bytes".into());
    }
    let expanded = mioclip_core::detect::expand_env_vars(trimmed);
    if expanded.trim().is_empty() {
        return Err("expanded path is empty".into());
    }
    Ok(PathBuf::from(expanded))
}

fn ensure_parent_dir(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create parent directory: {e}"))?;
    }
    Ok(())
}

/// Returns whether a file or directory exists at `raw_path` after `~`/env expansion.
pub fn exists(raw_path: &str) -> Result<bool, String> {
    let path = resolve_path(raw_path)?;
    Ok(path.exists())
}

/// Reads a UTF-8 text file up to [`MAX_TEXT_FILE_BYTES`].
pub fn read_text(raw_path: &str) -> Result<String, String> {
    let path = resolve_path(raw_path)?;
    let meta = std::fs::metadata(&path).map_err(|e| format!("failed to stat file: {e}"))?;
    if !meta.is_file() {
        return Err("target path is not a regular file".into());
    }
    if meta.len() > MAX_TEXT_FILE_BYTES as u64 {
        return Err(format!(
            "file exceeds {MAX_TEXT_FILE_BYTES} bytes limit ({} bytes)",
            meta.len()
        ));
    }
    std::fs::read_to_string(&path).map_err(|e| format!("failed to read text file: {e}"))
}

/// Atomically writes UTF-8 text up to [`MAX_TEXT_FILE_BYTES`], creating parent directories.
pub fn write_text(raw_path: &str, content: &str) -> Result<(), String> {
    if content.len() > MAX_TEXT_FILE_BYTES {
        return Err(format!(
            "content exceeds {MAX_TEXT_FILE_BYTES} bytes limit ({} bytes)",
            content.len()
        ));
    }
    let path = resolve_path(raw_path)?;
    ensure_parent_dir(&path)?;
    tracing::info!(bytes = content.len(), "mioclip.fs.writeText");

    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("mioclip");
    let tmp_name = format!(".{file_name}.mioclip-tmp-{}", std::process::id());
    let tmp_path = path.with_file_name(tmp_name);
    if std::fs::write(&tmp_path, content.as_bytes()).is_ok() {
        if std::fs::rename(&tmp_path, &path).is_ok() {
            return Ok(());
        }
        let _ = std::fs::remove_file(&tmp_path);
    }
    std::fs::write(&path, content.as_bytes()).map_err(|e| format!("failed to write file: {e}"))
}

/// Appends UTF-8 text to a file (creating it and parent directories if missing),
/// enforcing [`MAX_TEXT_FILE_BYTES`] on the resulting file size.
pub fn append_text(raw_path: &str, content: &str) -> Result<(), String> {
    if content.len() > MAX_TEXT_FILE_BYTES {
        return Err(format!(
            "content exceeds {MAX_TEXT_FILE_BYTES} bytes limit ({} bytes)",
            content.len()
        ));
    }
    let path = resolve_path(raw_path)?;
    let current_len = match std::fs::metadata(&path) {
        Ok(m) => {
            if !m.is_file() {
                return Err("target path is not a regular file".into());
            }
            m.len()
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => 0,
        Err(e) => return Err(format!("failed to stat file: {e}")),
    };
    if current_len.saturating_add(content.len() as u64) > MAX_TEXT_FILE_BYTES as u64 {
        return Err(format!(
            "resulting file would exceed {MAX_TEXT_FILE_BYTES} bytes limit"
        ));
    }
    ensure_parent_dir(&path)?;
    tracing::info!(bytes = content.len(), "mioclip.fs.appendText");

    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| format!("failed to open file for append: {e}"))?;
    file.write_all(content.as_bytes())
        .map_err(|e| format!("failed to append to file: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exists_write_append_read_and_size_limit() {
        let root = std::env::temp_dir().join(format!("mioclip_fs_ops_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let file = root.join("nested").join("note.md");
        let file_str = file.to_string_lossy().into_owned();

        assert!(!exists(&file_str).unwrap());
        write_text(&file_str, "# 日记\n第一行\n").unwrap();
        assert!(exists(&file_str).unwrap());
        append_text(&file_str, "第二行\n").unwrap();
        assert_eq!(read_text(&file_str).unwrap(), "# 日记\n第一行\n第二行\n");

        let var_name = format!("MIOCLIP_FS_TEST_DIR_{}", std::process::id());
        // SAFETY: unique process-scoped env var.
        unsafe { std::env::set_var(&var_name, root.to_string_lossy().as_ref()) };
        assert_eq!(
            read_text(&format!("${{{var_name}}}/nested/note.md")).unwrap(),
            "# 日记\n第一行\n第二行\n"
        );
        unsafe { std::env::remove_var(&var_name) };

        let oversized = "a".repeat(MAX_TEXT_FILE_BYTES + 1);
        assert!(write_text(&file_str, &oversized).is_err());
        assert!(append_text(&file_str, &oversized).is_err());

        let _ = std::fs::remove_dir_all(&root);
    }
}
