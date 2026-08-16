//! Shell-script actions.
//!
//! The contract is PopClip's, so a config written for it migrates as-is: the
//! text arrives through `POPCLIP_*` environment variables, `stdin` is a
//! template expanded the same way a URL would be, and the script's standard
//! output becomes the result that `after: paste-result` / `show-result`
//! act on. `FLYCLIP_*` spell the same variables for configs written natively.
//!
//! The interpreter is named in the config (`interpreter: powershell`). A
//! script that names none gets PowerShell on Windows, for the same reason
//! PopClip's default is `sh`: it is the shell that is simply *there*.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use crate::Invocation;
use flyclip_ext::ScriptSource;

/// A script that produces no output in this long is abandoned. The user is
/// waiting with a bar in front of them; ten seconds is generosity.
const TIMEOUT: Duration = Duration::from_secs(10);

pub(super) fn run(
    source: &ScriptSource,
    interpreter: Option<&str>,
    stdin_template: Option<&str>,
    base: Option<&Path>,
    identifier: Option<&str>,
    inv: &Invocation<'_>,
) -> Result<Option<String>, crate::ExecError> {
    let (program, args, _script) = plan(source, interpreter, base)?;

    let mut command = Command::new(&program);
    command.args(args);

    // The variable set is PopClip's documented one, minus the values that
    // cannot exist here (HTML/RTF are macOS capture tiers). Present but empty
    // rather than absent, so a script's `[ -n "$POPCLIP_HTML" ]` behaves the
    // same way on both sides of the port.
    let mut vars: Vec<(String, String)> = vec![
        ("POPCLIP_TEXT".into(), inv.matched.into()),
        ("POPCLIP_FULLTEXT".into(), inv.full_text.into()),
        ("POPCLIP_HTML".into(), String::new()),
        ("POPCLIP_RTF".into(), String::new()),
        ("POPCLIP_MODIFIER_FLAGS".into(), modifier_flags(inv)),
        (
            "POPCLIP_ACTION_IDENTIFIER".into(),
            identifier.unwrap_or_default().into(),
        ),
        ("POPCLIP_BUNDLEIDENTIFIER".into(), inv.process.into()),
    ];
    if let Ok(encoded) = percent_encode(inv.matched) {
        vars.push(("POPCLIP_URLENCODED_TEXT".into(), encoded));
    }
    for (key, value) in &vars {
        // The native spellings mirror the ported ones, one-to-one.
        let native = key.replacen("POPCLIP", "FLYCLIP", 1);
        command.env(key, value);
        command.env(native, value);
    }
    // Options, PopClip-style: `POPCLIP_OPTION_<IDENTIFIER>`, uppercased.
    for (id, value) in inv.options {
        let name = format!("POPCLIP_OPTION_{}", id.to_ascii_uppercase());
        command.env(&name, value);
        command.env(name.replacen("POPCLIP", "FLYCLIP", 1), value);
    }

    command.stdin(std::process::Stdio::piped());
    command.stdout(std::process::Stdio::piped());
    command.stderr(std::process::Stdio::piped());

    let mut child = command.spawn().map_err(|e| crate::ExecError::Spawn {
        program: program.display().to_string(),
        detail: e.to_string(),
    })?;

    // The stdin pipe must be closed one way or the other before waiting: a
    // child that reads stdin would otherwise block against an open pipe we
    // never intend to write to, and the timeout below would kill it.
    if let Some(template) = stdin_template {
        let bytes = flyclip_ext::url::expand(
            template,
            inv.matched,
            inv.options,
            flyclip_ext::UrlFlags::default(),
        );
        if let Some(mut stdin) = child.stdin.take() {
            // Errors ignored on purpose: the script may exit without reading,
            // and a broken pipe at this point is not ours to report.
            let _ = stdin.write_all(bytes.as_bytes());
        }
    } else {
        drop(child.stdin.take());
    }

    let status = wait(&mut child)?;

    if !status.success() {
        return Err(crate::ExecError::ScriptStatus {
            code: status.code().unwrap_or(-1),
        });
    }

    // Drains the pipes now that the child has exited; the inner wait returns
    // immediately.
    let output = child
        .wait_with_output()
        .map_err(|e| crate::ExecError::Io(e.to_string()))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let trimmed = text.trim();
    Ok((!trimmed.is_empty()).then(|| trimmed.to_string()))
}

/// Resolve interpreter, arguments and script path.
///
/// Inline scripts are written to a temporary file — passing them via `-Command`
/// or stdin would re-quote them through yet another layer of syntax, and
/// quoting through two shells is how scripts break only on Tuesdays.
fn plan(
    source: &ScriptSource,
    interpreter: Option<&str>,
    base: Option<&Path>,
) -> Result<(PathBuf, Vec<String>, PathBuf), crate::ExecError> {
    let script = match source {
        ScriptSource::Inline(code) => {
            let suffix = match interpreter.unwrap_or_default().to_ascii_lowercase().as_str() {
                "python" | "python3" => ".py",
                "node" => ".js",
                "cmd" => ".cmd",
                _ => ".ps1",
            };
            let path = std::env::temp_dir().join(format!("flyclip-{}-{suffix}", unique_name()));
            std::fs::write(&path, code).map_err(|e| crate::ExecError::Io(e.to_string()))?;
            path
        }
        ScriptSource::File(name) => {
            let path = base
                .map(|base| base.join(name))
                .ok_or_else(|| crate::ExecError::MissingBase)?;
            if !path.is_file() {
                return Err(crate::ExecError::MissingScript {
                    name: name.to_string(),
                });
            }
            path
        }
    };

    let named = interpreter.unwrap_or("powershell").to_ascii_lowercase();
    let (program, extra): (&str, Vec<&str>) = match named.as_str() {
        "powershell" | "powershell.exe" => (
            "powershell.exe",
            vec!["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"],
        ),
        "pwsh" | "pwsh.exe" => (
            "pwsh.exe",
            vec!["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"],
        ),
        "cmd" | "cmd.exe" => ("cmd.exe", vec!["/c"]),
        "python" | "python3" => ("python.exe", vec![]),
        "node" => ("node.exe", vec![]),
        other => (other, vec![]),
    };
    let args = extra
        .into_iter()
        .map(String::from)
        .chain([script.to_string_lossy().into_owned()])
        .collect();
    Ok((PathBuf::from(program), args, script))
}

/// Wait for the child, with a timeout enforced by polling — the standard
/// library has no blocking wait with a deadline, and a script that hangs must
/// not hang the action thread with it.
fn wait(child: &mut std::process::Child) -> Result<std::process::ExitStatus, crate::ExecError> {
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) => {
                if started.elapsed() > TIMEOUT {
                    let _ = child.kill();
                    return Err(crate::ExecError::ScriptTimeout);
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(e) => return Err(crate::ExecError::Io(e.to_string())),
        }
    }
}

/// A per-process counter for temp-file names — unique without being
/// predictable enough to matter.
fn unique_name() -> u32 {
    use std::sync::atomic::{AtomicU32, Ordering};
    static COUNTER: AtomicU32 = AtomicU32::new(1);
    std::process::id() ^ COUNTER.fetch_add(1, Ordering::Relaxed)
}

fn modifier_flags(inv: &Invocation<'_>) -> String {
    // PopClip packs these into a Carbon-style mask; only the one bit scripts
    // branch on (option/Alt) is meaningful here.
    if inv.modifiers.alt { "1" } else { "0" }.to_string()
}

/// Percent-encode for `POPCLIP_URLENCODED_TEXT`, using the same rules as the
/// URL tier's query encoding.
fn percent_encode(text: &str) -> Result<String, ()> {
    let mut out = String::with_capacity(text.len());
    for byte in text.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    Ok(out)
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn invocation<'a>(matched: &'a str, options: &'a HashMap<String, String>) -> Invocation<'a> {
        Invocation {
            full_text: matched,
            matched,
            options,
            modifiers: flyclip_ext::keycombo::Modifiers::default(),
            can_paste: false,
            process: "tests.exe",
        }
    }

    #[test]
    fn an_inline_powershell_script_sees_the_text_and_returns_its_output() {
        let source = ScriptSource::Inline(
            "Write-Output (\"[$env:POPCLIP_TEXT] from \" + $env:POPCLIP_BUNDLEIDENTIFIER + \" alt=\" + $env:POPCLIP_MODIFIER_FLAGS)".into(),
        );
        let options = HashMap::new();
        let inv = invocation("hello", &options);
        let result = run(&source, None, None, None, Some("test-id"), &inv)
            .expect("the script runs");
        assert_eq!(result.as_deref(), Some("[hello] from tests.exe alt=0"));
    }

    #[test]
    fn a_script_file_resolves_against_the_package_root() {
        let dir = std::env::temp_dir().join("flyclip_exec_script_test");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("echo.ps1"), "Write-Output $env:FLYCLIP_TEXT").unwrap();

        let source = ScriptSource::File("echo.ps1".into());
        let options = HashMap::new();
        let inv = invocation("from-file", &options);
        let result = run(&source, None, None, Some(&dir), None, &inv).expect("the script runs");
        assert_eq!(result.as_deref(), Some("from-file"));
    }

    #[test]
    fn a_failing_script_reports_its_status() {
        let source = ScriptSource::Inline("exit 3".into());
        let options = HashMap::new();
        let err =
            run(&source, None, None, None, None, &invocation("x", &options)).unwrap_err();
        assert!(matches!(err, crate::ExecError::ScriptStatus { code: 3 }));
    }
}
