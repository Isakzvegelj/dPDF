//! Passwords travel in process memory / private stdin pipes, never command arguments.
use anyhow::{Context, Result, bail};
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
use std::{
    io::{Read, Write},
    process::Stdio,
};
use std::{
    process::Command,
    sync::{Arc, atomic::AtomicBool},
};

pub fn validate_password(password: &str) -> Result<()> {
    if password.len() > 4096 || password.chars().any(|c| matches!(c, '\0' | '\r' | '\n')) {
        bail!("Use a single-line password of at most 4096 UTF-8 bytes");
    }
    Ok(())
}

pub(crate) fn decrypt_cancellable(
    bytes: &[u8],
    password: &str,
    cancel: Option<&AtomicBool>,
) -> Result<Arc<Vec<u8>>> {
    decrypt_bounded(bytes, password, cancel, 256 * 1024 * 1024)
}

pub(crate) fn decrypt_bounded(
    bytes: &[u8],
    password: &str,
    cancel: Option<&AtomicBool>,
    max_output: usize,
) -> Result<Arc<Vec<u8>>> {
    decrypt_with_limit(
        bytes,
        password,
        &crate::assembly::qpdf_executable(),
        cancel,
        max_output,
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PasswordState {
    Required,
    Unencrypted,
    Accepted,
}

/// Inspect a private snapshot, never the selected path. Exit 0 from this qpdf
/// query means a password is REQUIRED; it is not ordinary command success.
pub(crate) fn password_state(
    bytes: &[u8],
    password: &str,
    cancel: Option<&AtomicBool>,
) -> Result<PasswordState> {
    password_state_with(bytes, password, &crate::assembly::qpdf_executable(), cancel)
}

fn password_state_with(
    bytes: &[u8],
    password: &str,
    executable: &std::path::Path,
    cancel: Option<&AtomicBool>,
) -> Result<PasswordState> {
    crate::background_jobs::check_cancelled(cancel)?;
    validate_password(password)?;
    let scratch = tempfile::tempdir().context("Create private password-probe workspace")?;
    let input = scratch.path().join("snapshot.pdf");
    std::fs::write(&input, bytes)?;
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    {
        let mut private_input = password.as_bytes().to_vec();
        private_input.push(b'\n');
        let result = crate::helper_process::run(
            Command::new(executable)
                .arg("--password-file=-")
                .arg("--requires-password")
                .arg(crate::assembly::path_string(&input)?.as_ref()),
            &private_input,
            crate::helper_process::Limits {
                timeout: std::time::Duration::from_secs(30),
                stdout: 0,
                stderr: 0,
            },
            cancel,
        )?;
        crate::background_jobs::check_cancelled(cancel)?;
        match result.status.code() {
            Some(0) => Ok(PasswordState::Required),
            Some(2) => Ok(PasswordState::Unencrypted),
            Some(3) => Ok(PasswordState::Accepted),
            _ => {
                bail!("Could not inspect secondary PDF password requirements; originals preserved")
            }
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = executable;
        bail!("Secondary password preparation requires a supported supervised helper")
    }
}
#[cfg(all(test, unix))]
fn decrypt_with(
    bytes: &[u8],
    password: &str,
    executable: &std::path::Path,
) -> Result<Arc<Vec<u8>>> {
    decrypt_with_cancel(bytes, password, executable, None)
}
#[cfg(all(test, unix))]
fn decrypt_with_cancel(
    bytes: &[u8],
    password: &str,
    executable: &std::path::Path,
    cancel: Option<&AtomicBool>,
) -> Result<Arc<Vec<u8>>> {
    decrypt_with_limit(bytes, password, executable, cancel, 256 * 1024 * 1024)
}
fn decrypt_with_limit(
    bytes: &[u8],
    password: &str,
    executable: &std::path::Path,
    cancel: Option<&AtomicBool>,
    max_output: usize,
) -> Result<Arc<Vec<u8>>> {
    crate::background_jobs::check_cancelled(cancel)?;
    validate_password(password)?;
    if bytes.len() > 256 * 1024 * 1024 {
        bail!("Encrypted editing/printing supports PDF snapshots up to 256 MiB");
    }
    let max_output = max_output.min(256 * 1024 * 1024);
    if max_output == 0 {
        bail!("No remaining snapshot budget for an unlocked secondary PDF");
    }
    let scratch = tempfile::tempdir().context("Create private encrypted-PDF workspace")?;
    let input = scratch.path().join("encrypted.pdf");
    std::fs::write(&input, bytes)?;
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    let (data, status) = {
        let mut private_input = password.as_bytes().to_vec();
        private_input.push(b'\n');
        let result = crate::helper_process::run(
            Command::new(executable)
                .arg("--password-file=-")
                .arg("--decrypt")
                .arg("--stream-data=preserve")
                .arg(crate::assembly::path_string(&input)?.as_ref())
                .arg("-"),
            &private_input,
            crate::helper_process::Limits {
                timeout: std::time::Duration::from_secs(30),
                stdout: max_output,
                stderr: 0,
            },
            cancel,
        )?;
        (result.stdout, result.status)
    };
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    let (data, status) = {
        let mut child = Command::new(executable)
            .arg("--password-file=-")
            .arg("--decrypt")
            .arg("--stream-data=preserve")
            .arg(crate::assembly::path_string(&input)?.as_ref())
            .arg("-")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context("Start qpdf for encrypted editing/printing")?;
        let written = (|| -> Result<()> {
            let mut stdin = child.stdin.take().context("Open private password pipe")?;
            stdin.write_all(password.as_bytes())?;
            stdin.write_all(b"\n")?;
            Ok(())
        })();
        if let Err(error) = written {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error).context("Write private password pipe");
        }
        let mut data = Vec::new();
        let read = child
            .stdout
            .take()
            .context("Open unlocked-PDF pipe")?
            .take(max_output as u64 + 1)
            .read_to_end(&mut data);
        if read.is_err() || data.len() > max_output {
            let _ = child.kill();
            let _ = child.wait();
            read?;
            bail!("Unlocked PDF exceeds its snapshot budget");
        }
        let status = child.wait()?;
        (data, status)
    };
    if !status.success() {
        // Child diagnostics are discarded: a helper must never echo a password into status/logs.
        bail!("qpdf could not prepare this unlocked PDF (exit {status}); original preserved");
    }
    if data.is_empty() {
        bail!("qpdf returned an empty unlocked PDF");
    }
    crate::background_jobs::check_cancelled(cancel)?;
    Ok(Arc::new(data))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "linux")]
    #[test]
    fn password_probe_distinguishes_required_unencrypted_and_accepted_without_echo() {
        let folder = tempfile::tempdir().unwrap();
        let helper = folder.path().join("password-probe");
        let password = "generated probe value čšž";
        for (code, expected) in [
            (0, PasswordState::Required),
            (2, PasswordState::Unencrypted),
            (3, PasswordState::Accepted),
        ] {
            write_executable_fixture(&helper, &format!("#!/bin/sh\ncat >&2\nexit {code}\n"));
            assert_eq!(
                password_state_with(b"snapshot", password, &helper, None).unwrap(),
                expected
            );
        }
        write_executable_fixture(&helper, "#!/bin/sh\ncat >&2\nexit 1\n");
        let error = password_state_with(b"snapshot", password, &helper, None).unwrap_err();
        assert!(!format!("{error:#}").contains(password));
        let cancel = AtomicBool::new(true);
        assert!(password_state_with(b"snapshot", password, &helper, Some(&cancel)).is_err());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn unlocked_output_is_bounded_by_remaining_operation_budget() {
        let folder = tempfile::tempdir().unwrap();
        let helper = folder.path().join("bounded-unlock");
        write_executable_fixture(&helper, "#!/bin/sh\ncat >/dev/null\nprintf '123456789'\n");
        assert!(decrypt_with_limit(b"snapshot", "generated password", &helper, None, 8).is_err());
        assert_eq!(
            decrypt_with_limit(b"snapshot", "generated password", &helper, None, 9)
                .unwrap()
                .as_slice(),
            b"123456789"
        );
        assert!(decrypt_with_limit(b"snapshot", "generated password", &helper, None, 0).is_err());
    }
    /// Writes a generated helper from a short-lived child process. A writable fd
    /// opened in this multithreaded test binary can be inherited by a concurrent
    /// fork before exec closes it, so executing the fixture fails with ETXTBSY.
    #[cfg(unix)]
    fn write_executable_fixture(path: &std::path::Path, script: &str) {
        use std::io::Write;
        let mut child = std::process::Command::new("/bin/sh")
            .args(["-c", "cat > \"$1\" && chmod 700 \"$1\"", "sh"])
            .arg(path)
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(script.as_bytes())
            .unwrap();
        assert!(child.wait().unwrap().success());
    }
    #[cfg(unix)]
    #[test]
    fn helper_receives_password_only_on_stdin_and_cannot_echo_it_into_errors() {
        let folder = tempfile::tempdir().unwrap();
        let helper = folder.path().join("qpdf-fixture");
        let args = folder.path().join("args");
        let stdin = folder.path().join("stdin");
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\ncat > '{}'\ncat \"$4\"\n",
            args.display(),
            stdin.display()
        );
        write_executable_fixture(&helper, &script);
        let password = "  synthetic secret čšž  ";
        let original = b"%PDF fixture bytes";
        assert_eq!(
            decrypt_with(original, password, &helper)
                .unwrap()
                .as_slice(),
            original
        );
        assert_eq!(
            std::fs::read_to_string(&stdin).unwrap(),
            format!("{password}\n")
        );
        assert!(!std::fs::read_to_string(&args).unwrap().contains(password));
        write_executable_fixture(&helper, "#!/bin/sh\ncat >&2\nexit 1\n");
        let error = decrypt_with(original, password, &helper)
            .unwrap_err()
            .to_string();
        assert!(!error.contains(password));
    }
    // Characterize the baseline stall before changing process supervision. The
    // fixture releases cooperatively and has its own finite fallback lifetime.
    #[cfg(unix)]
    #[test]
    fn stalled_helper_holds_decryption_until_fixture_release() {
        use std::{
            sync::mpsc,
            thread,
            time::{Duration, Instant},
        };
        let folder = tempfile::tempdir().unwrap();
        let helper = folder.path().join("qpdf-stall-fixture");
        let ready = folder.path().join("ready");
        let release = folder.path().join("release");
        let script = format!(
            "#!/bin/sh\ncat >/dev/null\nprintf ready > '{}'\ni=0\nwhile [ ! -e '{}' ] && [ \"$i\" -lt 100 ]; do sleep 0.05; i=$((i+1)); done\ncat \"$4\"\n",
            ready.display(),
            release.display()
        );
        write_executable_fixture(&helper, &script);
        let original = b"%PDF generated stalled-helper snapshot";
        let (tx, rx) = mpsc::channel();
        let worker = thread::spawn(move || {
            let result = decrypt_with(original, "generated password", &helper)
                .map_err(|error| format!("{error:#}"));
            let _ = tx.send(result);
        });
        let startup = Instant::now();
        while !ready.exists() && startup.elapsed() < Duration::from_secs(5) {
            thread::sleep(Duration::from_millis(10));
        }
        let started = ready.exists();
        let startup_elapsed = startup.elapsed();
        let observation = rx.recv_timeout(Duration::from_millis(250));
        let stalled = matches!(&observation, Err(mpsc::RecvTimeoutError::Timeout));
        // Release before assertions so a failed observation still cleans up.
        std::fs::write(&release, b"release").unwrap();
        // Preserve early completion, especially a spawn/pipe error. A second
        // receive would discard that evidence and report only Disconnected.
        let result = match observation {
            Ok(result) => Ok(result),
            Err(mpsc::RecvTimeoutError::Timeout) => rx.recv_timeout(Duration::from_secs(10)),
            Err(error) => Err(error),
        };
        worker.join().unwrap();
        // Only byte counts and sanitized errors: never print password or PDF
        // contents, even when the generated fixture fails before its handshake.
        let outcome = result
            .as_ref()
            .map(|value| value.as_ref().map(|bytes| bytes.len()));
        assert!(
            started,
            "Generated helper did not reach its controlled stall after {startup_elapsed:?}; \
             stalled={stalled}; completion={outcome:?}"
        );
        assert!(
            stalled,
            "Decryption unexpectedly completed before fixture release: {outcome:?}"
        );
        assert_eq!(result.unwrap().unwrap().as_slice(), original);
    }

    #[test]
    fn password_validation_preserves_spaces_and_unicode_without_echoing_rejected_input() {
        assert!(validate_password("  Žig čšž \"$`  ").is_ok());
        assert!(validate_password("").is_ok());
        for password in [
            "private\nvalue".to_string(),
            "private\0value".to_string(),
            "x".repeat(4097),
        ] {
            let error = validate_password(&password).unwrap_err().to_string();
            assert!(!error.contains(&password));
        }
    }
}
