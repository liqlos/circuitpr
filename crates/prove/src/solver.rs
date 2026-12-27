use super::*;
use std::{
    io::{self, BufRead, BufReader},
    process::Child,
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
};

/// One solver per pair of models. Only declarations and immutable terms
/// survive each push/pop. The caller can stop even during a blocked pipe write.
pub(super) struct Solver {
    child: Child,
    send: Sender<String>,
    receive: Receiver<io::Result<String>>,
    pub sent: usize,
}

impl Solver {
    pub fn start(program: &str, values: String) -> io::Result<Self> {
        let mut child = Command::new(program)
            .args(["-in", "-smt2"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let mut input = child.stdin.take().unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let (send, requests) = mpsc::channel::<String>();
        let (replies, receive) = mpsc::channel();
        let solver = Self {
            child,
            send,
            receive,
            sent: 0,
        };
        std::thread::Builder::new()
            .name("circuit-z3".into())
            .spawn(move || {
                for request in requests {
                    let reply = exchange(&mut input, &mut output, &request, &values);
                    let failed = reply.is_err();
                    if replies.send(reply).is_err() || failed {
                        break;
                    }
                }
            })?;
        Ok(solver)
    }

    pub fn ask(
        &self,
        request: String,
        deadline: Instant,
        cancel: Option<&AtomicBool>,
    ) -> Result<String, String> {
        self.send
            .send(request)
            .map_err(|_| "solver closed its input")?;
        loop {
            let mut wait = deadline.saturating_duration_since(Instant::now());
            if wait.is_zero() || cancel.is_some_and(|x| x.load(Ordering::Relaxed)) {
                return Err("solver timed out or cancelled".into());
            }
            if cancel.is_some() {
                wait = wait.min(Duration::from_millis(5));
            }
            match self.receive.recv_timeout(wait) {
                Ok(result) => return result.map_err(|e| format!("solver: {e}")),
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => {
                    return Err("solver closed its output".into());
                }
            }
        }
    }
}

impl Drop for Solver {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn exchange(
    input: &mut impl Write,
    output: &mut impl BufRead,
    request: &str,
    values: &str,
) -> io::Result<String> {
    input.write_all(request.as_bytes())?;
    input.flush()?;
    let mut reply = String::new();
    output.read_line(&mut reply)?;
    let sat = match reply.trim() {
        "sat" => true,
        "unsat" | "unknown" => false,
        other => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("expected solver status, got {other:?}"),
            ));
        }
    };
    if sat {
        input.write_all(values.as_bytes())?;
    }
    input.write_all(b"(pop 1)\n(echo \"circuit-end\")\n")?;
    input.flush()?;
    // Do not accept even an unsat answer before the solver has acknowledged
    // the pop. Otherwise a failed pop could constrain the next query.
    loop {
        let mark = reply.len();
        if output.read_line(&mut reply)? == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "incomplete solver reply",
            ));
        }
        let line = reply[mark..].trim();
        if line == "circuit-end" {
            reply.truncate(mark);
            return Ok(reply);
        }
        if !sat || values.is_empty() || line.starts_with("(error") {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("unexpected solver output {line:?}"),
            ));
        }
    }
}
