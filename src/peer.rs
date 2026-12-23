//! A child process that answers one request at a time: the original program, or the Blood library's host.

use std::io::{self, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub struct Peer<T> {
    child: Child,
    stdin: Option<ChildStdin>,
    answers: Receiver<io::Result<T>>,
    stderr: Arc<Mutex<Vec<u8>>>,
    /// Ends when the child closes its standard error.
    quiet: std::thread::JoinHandle<()>,
    started: bool,
}

/// Starting a program can take seconds on a busy machine. That is not the function being slow.
pub const START: Duration = Duration::from_secs(30);
/// Shown when a child dies; the rest of what it wrote is only for `listen`.
const STDERR_SHOWN: usize = 4000;
const STDERR_KEPT: usize = 16 << 20;

impl<T: Send + 'static> Peer<T> {
    /// `read` takes one answer off the child's output.
    pub fn start(mut cmd: Command, read: fn(&mut BufReader<ChildStdout>) -> io::Result<T>) -> io::Result<Peer<T>> {
        let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        let missing = || io::Error::other("the child has no pipe");
        let stdin = child.stdin.take().ok_or_else(missing)?;
        let mut stdout = BufReader::new(child.stdout.take().ok_or_else(missing)?);
        let mut err = child.stderr.take().ok_or_else(missing)?;
        let (tx, answers) = channel();
        std::thread::spawn(move || {
            loop {
                let answer = read(&mut stdout);
                let last = answer.is_err();
                if tx.send(answer).is_err() || last {
                    return;
                }
            }
        });
        let stderr = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&stderr);
        let quiet = std::thread::spawn(move || {
            let mut buf = [0; 1024];
            while let Ok(n) = err.read(&mut buf) {
                if n == 0 {
                    return;
                }
                if let Ok(mut kept) = kept.lock() {
                    let room = STDERR_KEPT.saturating_sub(kept.len()).min(n);
                    kept.extend_from_slice(&buf[..room]);
                }
            }
        });
        Ok(Peer { child, stdin: Some(stdin), answers, stderr, quiet, started: false })
    }

    /// Sends a request and waits; the first answer may take the start-up time longer. After an error the child is dead and the peer must be started again.
    pub fn ask(&mut self, request: &[u8], limit: Duration) -> Result<T, String> {
        let limit = if self.started { limit } else { limit + START };
        self.started = true;
        let sent = self.stdin.as_mut().map_or(Err(io::ErrorKind::BrokenPipe.into()), |s| s.write_all(request).and_then(|()| s.flush()));
        let answer = if sent.is_ok() { self.answers.recv_timeout(limit) } else { Err(RecvTimeoutError::Disconnected) };
        match answer {
            Ok(Ok(a)) => Ok(a),
            Err(RecvTimeoutError::Timeout) => {
                self.stop();
                Err(format!("gave no answer within {} s", limit.as_secs_f32()))
            }
            Ok(Err(e)) if e.kind() == io::ErrorKind::InvalidData => {
                self.stop();
                Err(e.to_string())
            }
            _ => Err(self.how_it_ended()),
        }
    }

    /// Lets the child end by itself and returns everything it wrote to standard error.
    pub fn listen(mut self) -> String {
        self.stdin = None;
        for _ in 0..500 {
            if self.quiet.is_finished() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        self.stderr.lock().map(|e| String::from_utf8_lossy(&e).into_owned()).unwrap_or_default()
    }

    fn stop(&mut self) {
        // It may already be gone; either way nothing is left running.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    fn how_it_ended(&mut self) -> String {
        // The pipe can close a moment before the process is reaped, and a child that only closed its output must not hang us.
        let mut status = None;
        for _ in 0..100 {
            status = self.child.try_wait().ok().flatten();
            if status.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        self.stop();
        let status = status.map_or("closed its output".into(), |s| format!("ended: {s}"));
        let text = self.stderr.lock().map(|e| String::from_utf8_lossy(&e[..e.len().min(STDERR_SHOWN)]).trim().to_string()).unwrap_or_default();
        if text.is_empty() { status } else { format!("{status}: {text}") }
    }
}

impl<T> Drop for Peer<T> {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
