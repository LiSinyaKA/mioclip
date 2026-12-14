use super::*;
use std::io::Write;

#[test]
fn release_script_and_client_agree_on_artifacts() -> Result<()> {
    let dir = tempfile::tempdir()?;
    for suffix in ["setup.exe", "portable.zip"] {
        fs::write(
            dir.path()
                .join(format!("flyclip-v1.2.3-windows-x86_64-{suffix}")),
            suffix,
        )?;
    }
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/update-manifest.ps1");
    let status = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-File"])
        .arg(script)
        .args(["-Version", "1.2.3", "-Directory"])
        .arg(dir.path())
        .status()?;
    ensure!(status.success(), "release script failed");
    let json = fs::read(dir.path().join("latest.json"))?;
    for portable in [true, false] {
        let update = select(&json, "1.2.2", portable)?.unwrap();
        update.verify(&dir.path().join(update.package_name()))?;
    }
    Ok(())
}

#[test]
fn replaces_running_executable_in_temporary_folder() -> Result<()> {
    use std::process::Stdio;
    let dir = tempfile::tempdir()?;
    let exe = dir.path().join("flyclip.exe");
    fs::copy(
        Path::new(&std::env::var_os("SystemRoot").unwrap()).join("System32/cmd.exe"),
        &exe,
    )?;
    let package = dir.path().join("portable.zip");
    let mut zip = zip::ZipWriter::new(File::create(&package)?);
    zip.start_file("flyclip.exe", zip::write::SimpleFileOptions::default())?;
    io::copy(&mut File::open(&exe)?, &mut zip)?;
    zip.finish()?;
    let mut old = Command::new(&exe)
        .args(["/D", "/Q"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()?;
    let result = replace_portable(&package, &exe, |path| {
        ensure!(old.try_wait()?.is_none(), "original process exited early");
        ensure!(
            Command::new(path)
                .args(["/D", "/C", "exit 0"])
                .status()?
                .success(),
            "replacement failed"
        );
        Ok(())
    });
    drop(old.stdin.take());
    old.wait()?;
    result
}

fn manifest(version: &str) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({"version":version,"installer":{"size":3,"sha256":format!("{:x}",Sha256::digest(b"abc"))},"portable":{"size":4,"sha256":"b".repeat(64)}})).unwrap()
}

#[test]
fn selects_correct_package_and_rejects_bad_versions() {
    let data = manifest("1.10.0");
    for (portable, suffix, size) in [(false, "setup.exe", 3), (true, "portable.zip", 4)] {
        let u = select(&data, "1.9.9", portable).unwrap().unwrap();
        assert_eq!(
            u.package_name(),
            format!("flyclip-v1.10.0-windows-x86_64-{suffix}")
        );
        assert_eq!(u.asset.size, size);
    }
    assert!(select(&data, "1.10.0", false).unwrap().is_none());
    assert!(select(&data, "2.0.0", true).unwrap().is_none());
    for invalid in ["../other", "1.2", "2.0.0-beta.1"] {
        assert!(select(&manifest(invalid), "1.0.0", true).is_err());
    }
}

#[test]
fn verify_rejects_tampering_and_truncation() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sample");
    let update = select(&manifest("1.1.0"), "1.0.0", false).unwrap().unwrap();
    for bytes in [b"abc".as_slice(), b"xyz", b"a"] {
        fs::write(&path, bytes).unwrap();
        assert_eq!(update.verify(&path).is_ok(), bytes == b"abc");
    }
}

#[test]
fn portable_keeps_settings_and_rolls_back_on_launch_error() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let exe = dir.path().join("flyclip.exe");
    let settings = dir.path().join("settings.json");
    fs::write(&exe, b"old")?;
    fs::write(&settings, b"mine")?;
    let package = dir.path().join("package.zip");
    let mut zip = zip::ZipWriter::new(File::create(&package)?);
    for name in ["settings.json", "flyclip.exe"] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())?;
        zip.write_all(b"new")?;
    }
    zip.finish()?;
    assert!(replace_portable(&package, &exe, |_| anyhow::bail!("Launch failed")).is_err());
    assert_eq!(fs::read(&exe)?, b"old");
    replace_portable(&package, &exe, |path| {
        assert_eq!(fs::read(path)?, b"new");
        Ok(())
    })?;
    assert_eq!(fs::read(settings)?, b"mine");
    Ok(())
}
