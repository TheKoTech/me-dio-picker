//! One mdp per user (docs/spec/integrations.md#one-mdp-per-user): a Unix socket that launches
//! hand their request to, and a lock file the owner holds for its life. Design: Concept 2 in
//! docs/background-service/DESIGN.md. One JSON line per request and per reply.

use super::{Incoming, Reply, Request};
use std::fs::{self, DirBuilder, File, TryLockError};
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

/// The control socket's name in [`dir`].
pub const SOCKET: &str = "control.sock";

/// How long a launch waits for another launch that is becoming the owner.
const WAIT: Duration = Duration::from_secs(2);

/// What a launch turned out to be.
pub enum Role {
    /// Another mdp runs: send it the request.
    Client(UnixStream),
    Owner(Owner),
}

/// Holds the socket and the lock. Dropping it removes the socket (unless systemd made it), then
/// releases the lock, so the next launch becomes the owner.
pub struct Owner {
    listener: UnixListener,
    socket: Option<PathBuf>,
    _lock: File,
}

/// `$XDG_RUNTIME_DIR/mdp`; without that variable mdp runs on its own, as before.
pub fn dir() -> Option<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty())?;
    Some(PathBuf::from(runtime).join("mdp"))
}

/// Connect to the running owner in `dir`, else become it. A launch that finds the lock held
/// while nothing answers yet waits for that owner to bind, up to [`WAIT`].
pub fn claim(dir: &Path) -> io::Result<Role> {
    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let socket = dir.join(SOCKET);
    let deadline = Instant::now() + WAIT;
    loop {
        if let Ok(stream) = UnixStream::connect(&socket) {
            return Ok(Role::Client(stream));
        }
        let lock = lock_file(dir)?;
        match lock.try_lock() {
            Ok(()) => {
                // Left by an owner that crashed: the lock was free.
                match fs::remove_file(&socket) {
                    Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                    _ => {}
                }
                let listener = UnixListener::bind(&socket)?;
                return Ok(Role::Owner(Owner {
                    listener,
                    socket: Some(socket),
                    _lock: lock,
                }));
            }
            Err(TryLockError::WouldBlock) => {}
            Err(TryLockError::Error(e)) => return Err(e),
        }
        if Instant::now() > deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "another mdp is starting but doesn't answer",
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Become the owner with the control socket systemd listened on and passed to this mdp
/// (docs/background-service/DESIGN.md, Concept 7). The socket file stays systemd's.
pub fn adopt(dir: &Path, listener: UnixListener) -> io::Result<Owner> {
    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let lock = lock_file(dir)?;
    match lock.try_lock() {
        Ok(()) => Ok(Owner {
            listener,
            socket: None,
            _lock: lock,
        }),
        Err(TryLockError::WouldBlock) => Err(io::Error::other("another mdp is running")),
        Err(TryLockError::Error(e)) => Err(e),
    }
}

fn lock_file(dir: &Path) -> io::Result<File> {
    File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("lock"))
}

impl Owner {
    /// Answer launches on background threads: each request goes to `requests` with a reply
    /// channel, then `wake` runs (to repaint the window).
    pub fn serve(
        &self,
        requests: Sender<Incoming>,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> io::Result<()> {
        let listener = self.listener.try_clone()?;
        let wake = Arc::new(wake);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (requests, wake) = (requests.clone(), wake.clone());
                std::thread::spawn(move || answer(stream, &requests, &*wake));
            }
        });
        Ok(())
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        if let Some(socket) = &self.socket {
            let _ = fs::remove_file(socket);
        }
    }
}

fn answer(stream: UnixStream, requests: &Sender<Incoming>, wake: &dyn Fn()) -> io::Result<()> {
    let mut line = String::new();
    BufReader::new(&stream).read_line(&mut line)?;
    let reply = match serde_json::from_str::<Request>(&line) {
        Ok(request) => {
            let (tx, rx) = mpsc::channel();
            let _ = requests.send((request, tx));
            wake();
            rx.recv().unwrap_or(Reply::Error {
                message: "mdp is exiting".into(),
            })
        }
        Err(e) => Reply::Error {
            message: format!("Bad request: {e}"),
        },
    };
    writeln!(&stream, "{}", serde_json::to_string(&reply)?)
}

/// Send `request` to the owner and wait for its reply.
pub fn send(mut stream: UnixStream, request: &Request) -> io::Result<Reply> {
    writeln!(stream, "{}", serde_json::to_string(request)?)?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line)?;
    if line.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "mdp closed the connection",
        ));
    }
    serde_json::from_str(&line).map_err(io::Error::other)
}
