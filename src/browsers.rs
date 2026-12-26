use std::io::{self, BufRead, Write};

#[cfg(target_os = "linux")]
fn run(tool: &str) -> io::Result<bool> {
    use std::{os::unix::fs::MetadataExt, process::Command};

    let uid = std::fs::metadata("/proc/self")?.uid();
    let output = Command::new(tool)
        .args([
            "-u",
            &uid.to_string(),
            "-x",
            "firefox|firefox-bin|firefox-esr|chrome|google-chrome",
        ])
        .output()
        .map_err(|err| io::Error::other(format!("cannot run {tool}: {err}")))?;
    match output.status.code() {
        Some(0) => Ok(true),
        Some(1) if output.stderr.is_empty() => Ok(false),
        _ => Err(io::Error::other(format!(
            "{tool} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ))),
    }
}

#[cfg(not(target_os = "linux"))]
fn run(_: &str) -> io::Result<bool> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "--block-browsers requires Linux",
    ))
}

pub fn prepare() -> io::Result<()> {
    prompt(io::stdin().lock(), io::stderr().lock(), || run("pgrep"))
}

fn prompt(
    mut input: impl BufRead,
    mut output: impl Write,
    mut running: impl FnMut() -> io::Result<bool>,
) -> io::Result<()> {
    while running()? {
        write!(output, "Close Firefox and Chrome, then press Enter to recheck (q to cancel). They will be closed if reopened during the timer. ")?;
        output.flush()?;
        let mut line = String::new();
        if input.read_line(&mut line)? == 0 || line.trim().eq_ignore_ascii_case("q") {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "timer cancelled",
            ));
        }
    }
    Ok(())
}

pub fn enforce() -> io::Result<()> {
    run("pkill").map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_until_browsers_are_closed() {
        let mut checks = [true, true, false].into_iter();
        let mut output = Vec::new();
        prompt(&b"\n\n"[..], &mut output, || Ok(checks.next().unwrap())).unwrap();
        assert_eq!(
            String::from_utf8(output)
                .unwrap()
                .matches("press Enter")
                .count(),
            2
        );
    }

    #[test]
    fn cancels_on_quit_or_eof() {
        for input in ["q\n", ""] {
            assert!(prompt(input.as_bytes(), io::sink(), || Ok(true)).is_err());
        }
    }
}
