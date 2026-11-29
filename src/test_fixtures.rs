/// Writes a generated helper from a short-lived child process. A writable fd
/// opened in this multithreaded test binary can be inherited by a concurrent
/// fork before exec closes it, so executing the fixture fails with ETXTBSY.
pub(crate) fn write_executable_fixture(path: &std::path::Path, script: &str) {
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
