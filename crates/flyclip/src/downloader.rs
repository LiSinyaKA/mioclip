//! Native Rust streaming downloader with real-time progress reporting.

use anyhow::{Context, Result};
use std::io::{Read, Write};
use std::path::Path;

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct DownloadProgress {
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub percent: Option<f32>,
    pub status: String,
}

/// Download a remote file with chunked streaming and progress callback.
pub fn download_file_streaming<F>(url: &str, dest: &Path, on_progress: F) -> Result<()>
where
    F: FnMut(DownloadProgress) + Send + 'static,
{
    download_limited(url, dest, u64::MAX, on_progress)
}

pub fn download_limited(
    url: &str,
    dest: &Path,
    max_size: u64,
    mut on_progress: impl FnMut(DownloadProgress),
) -> Result<()> {
    on_progress(DownloadProgress {
        downloaded_bytes: 0,
        total_bytes: None,
        percent: None,
        status: "正在建立安全连接...".to_string(),
    });

    let resp = flyclip_exec::http::agent(std::time::Duration::from_secs(30), true)
        .get(url)
        .call()
        .map_err(|e| anyhow::anyhow!("网络请求失败: {e}"))?;

    let total_bytes = resp
        .headers()
        .get("Content-Length")
        .and_then(|s| s.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok());

    anyhow::ensure!(
        total_bytes.is_none_or(|n| n <= max_size),
        "下载文件超出大小限制"
    );
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("could not create directory {}", parent.display()))?;
    }

    let temp_dest = dest.with_extension("part");
    let mut file = std::fs::File::create(&temp_dest)
        .with_context(|| format!("could not create temporary file {}", temp_dest.display()))?;

    let mut reader = resp.into_body().into_reader();
    let mut buffer = [0u8; 8192];
    let mut downloaded: u64 = 0;

    loop {
        let n = reader
            .read(&mut buffer)
            .context("failed to read download")?;
        if n == 0 {
            break;
        }
        anyhow::ensure!(downloaded + n as u64 <= max_size, "下载文件超出大小限制");
        file.write_all(&buffer[..n])
            .with_context(|| "failed writing chunk to disk")?;
        downloaded += n as u64;

        let percent = total_bytes.map(|t| (downloaded as f32 / t as f32).clamp(0.0, 1.0));
        let status = if let Some(t) = total_bytes {
            let dl_kb = downloaded / 1024;
            let tot_kb = t / 1024;
            let p_int = ((downloaded as f64 / t as f64) * 100.0).clamp(0.0, 100.0) as u32;
            format!("正在下载扩展包... {p_int}% ({dl_kb}/{tot_kb} KB)")
        } else {
            let dl_kb = downloaded / 1024;
            format!("正在下载扩展包... ({dl_kb} KB)")
        };

        on_progress(DownloadProgress {
            downloaded_bytes: downloaded,
            total_bytes,
            percent,
            status,
        });
    }

    anyhow::ensure!(
        total_bytes.is_none_or(|n| n == downloaded),
        "下载文件不完整"
    );
    file.flush()?;
    drop(file);

    if dest.exists() {
        let _ = std::fs::remove_file(dest);
    }
    std::fs::rename(&temp_dest, dest).with_context(|| {
        format!(
            "could not rename {} to {}",
            temp_dest.display(),
            dest.display()
        )
    })?;

    on_progress(DownloadProgress {
        downloaded_bytes: downloaded,
        total_bytes,
        percent: Some(1.0),
        status: "下载完成，正在解压并校验动作...".to_string(),
    });

    Ok(())
}
