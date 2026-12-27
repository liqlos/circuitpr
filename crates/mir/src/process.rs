//! Run a trusted tool under the remaining wall-clock budget.
use std::io::{self, Read, Seek};
use std::process::{Command, ExitStatus, Output, Stdio};
use std::time::{Duration, Instant};

fn expired() -> io::Error {
    io::Error::new(io::ErrorKind::TimedOut, "Истекло время выполнения команды")
}

pub fn status_until(command: &mut Command, deadline: Instant) -> io::Result<ExitStatus> {
    if Instant::now() >= deadline {
        return Err(expired());
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command.stdin(Stdio::null()).spawn()?;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            // Cargo starts rustc and build scripts. Stop only the private group that
            // we created, while the group leader still owns its (unreaped) PID.
            #[cfg(unix)]
            unsafe {
                libc::killpg(child.id() as libc::pid_t, libc::SIGKILL);
            }
            let _ = child.kill();
            let _ = child.wait();
            return Err(expired());
        }
        std::thread::sleep(left.min(Duration::from_millis(5)));
    }
}

pub fn output_until(command: &mut Command, deadline: Option<Instant>) -> io::Result<Output> {
    let Some(end) = deadline else {
        return command.output();
    };
    if Instant::now() >= end {
        return Err(expired());
    }
    // File-backed output cannot block the child when a compiler diagnostic
    // exceeds pipe capacity, and a descendant cannot keep our reader waiting.
    let mut out = tempfile::tempfile()?;
    let mut err = tempfile::tempfile()?;
    let status = status_until(
        command.stdout(out.try_clone()?).stderr(err.try_clone()?),
        end,
    )?;
    let read = |file: &mut std::fs::File| -> io::Result<Vec<u8>> {
        file.rewind()?;
        let mut bytes = vec![];
        file.read_to_end(&mut bytes)?;
        Ok(bytes)
    };
    Ok(Output {
        status,
        stdout: read(&mut out)?,
        stderr: read(&mut err)?,
    })
}
