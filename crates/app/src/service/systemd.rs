//! On-demand start and the `mdp://` link handler (docs/spec/integrations.md#browser-integration-switch):
//! the systemd user units and the `.desktop` file the browser integration switch installs, and
//! the listeners systemd passes to an mdp it started. Design: Concept 7 in
//! docs/background-service/DESIGN.md.

use super::{control, http};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const SOCKET: &str = "mdp.socket";
const SERVICE: &str = "mdp.service";
const DESKTOP: &str = "mdp-link.desktop";

/// Runs a command (program and arguments); the error says what failed.
pub type Run = Box<dyn FnMut(&[&str]) -> Result<(), String>>;

/// Where the integration's files go, and how systemd and the link handler are told about them.
pub struct Install {
    /// `~/.config/systemd/user`
    units: PathBuf,
    /// `~/.local/share/applications`
    applications: PathBuf,
    /// The `mdp` binary the units and the link handler start.
    exe: PathBuf,
    run: Run,
}

impl Install {
    pub fn new(units: PathBuf, applications: PathBuf, exe: PathBuf, run: Run) -> Self {
        Self {
            units,
            applications,
            exe,
            run,
        }
    }

    /// The user's own folders and this binary; `None` without a home folder.
    pub fn system() -> Option<Self> {
        let dirs = directories::BaseDirs::new()?;
        Some(Self::new(
            dirs.config_dir().join("systemd/user"),
            dirs.data_dir().join("applications"),
            std::env::current_exe().ok()?,
            Box::new(command),
        ))
    }

    /// Write the units and the link handler, and enable them. The socket starts listening at the
    /// next login, or when the running mdp exits ([`Install::listen`]), not now: the running mdp
    /// holds its paths.
    pub fn on(&mut self) -> Result<(), String> {
        let exe = self.exe.to_str().ok_or("the mdp path isn't valid UTF-8")?;
        let write = |dir: &Path, name: &str, text: String| {
            fs::create_dir_all(dir)
                .and_then(|()| fs::write(dir.join(name), text))
                .map_err(|e| format!("{}: {e}", dir.join(name).display()))
        };
        write(&self.units, SOCKET, socket_unit())?;
        write(&self.units, SERVICE, service_unit(exe))?;
        write(&self.applications, DESKTOP, desktop_entry(exe))?;
        (self.run)(&["systemctl", "--user", "daemon-reload"])?;
        (self.run)(&["systemctl", "--user", "enable", SOCKET])?;
        (self.run)(&["xdg-mime", "default", DESKTOP, "x-scheme-handler/mdp"])
    }

    /// Stop and remove what [`Install::on`] wrote. The running mdp keeps its own listeners.
    pub fn off(&mut self) -> Result<(), String> {
        let disabled = match self.installed() {
            true => (self.run)(&["systemctl", "--user", "disable", "--now", SOCKET]),
            false => Ok(()),
        };
        for path in [
            self.units.join(SOCKET),
            self.units.join(SERVICE),
            self.applications.join(DESKTOP),
        ] {
            match fs::remove_file(&path) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => {
                    return Err(format!("{}: {e}", path.display()));
                }
                _ => {}
            }
        }
        (self.run)(&["systemctl", "--user", "daemon-reload"])?;
        disabled
    }

    pub fn installed(&self) -> bool {
        self.units.join(SOCKET).is_file()
    }

    /// Let systemd listen again, so the next launch or request starts mdp. Called after an mdp
    /// that systemd didn't start released the socket and the port.
    pub fn listen(&mut self) -> Result<(), String> {
        (self.run)(&["systemctl", "--user", "start", SOCKET])
    }
}

fn command(args: &[&str]) -> Result<(), String> {
    let shown = args.join(" ");
    let output = std::process::Command::new(args[0])
        .args(&args[1..])
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("{shown}: {e}"))?;
    match output.status.success() {
        true => Ok(()),
        false => Err(format!(
            "{shown}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )),
    }
}

const HEADER: &str = "# Written by mdp: Settings → Integrations → Browser integration. Switching it off removes this file.";

fn socket_unit() -> String {
    format!(
        "{HEADER}
[Unit]
Description=mdp (me-dio-picker) on-demand start

[Socket]
ListenStream=%t/mdp/{}
ListenStream={}
SocketMode=0600
DirectoryMode=0700

[Install]
WantedBy=sockets.target
",
        control::SOCKET,
        http::ADDRESS,
    )
}

fn service_unit(exe: &str) -> String {
    // systemd: quotes keep spaces; `%` and `$` would be expanded.
    let exe = exe
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%")
        .replace('$', "$$");
    format!(
        "{HEADER}
[Unit]
Description=mdp (me-dio-picker)

[Service]
ExecStart=\"{exe}\" --service
"
    )
}

fn desktop_entry(exe: &str) -> String {
    // Desktop Entry spec: escape for the quoted argument, then for the string value; `%` is a
    // field code.
    let mut quoted = String::new();
    for c in exe.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            quoted.push('\\');
        }
        quoted.push(c);
    }
    let exe = quoted.replace('\\', "\\\\").replace('%', "%%");
    format!(
        "{HEADER}
[Desktop Entry]
Type=Application
Name=mdp link handler
Comment=Opens mdp:// links in mdp
Exec=\"{exe}\" --link %u
Terminal=false
NoDisplay=true
MimeType=x-scheme-handler/mdp;
"
    )
}

/// The listeners systemd passed to this process (`sd_listen_fds(3)`): the control socket and
/// the endpoint's port, told apart by address family.
#[cfg(unix)]
#[derive(Default)]
pub struct Listeners {
    pub control: Option<std::os::unix::net::UnixListener>,
    pub http: Option<std::net::TcpListener>,
}

#[cfg(unix)]
pub fn listeners() -> Listeners {
    use std::os::fd::{FromRawFd, IntoRawFd};
    let var = |name| std::env::var(name).ok().and_then(|v| v.parse::<u32>().ok());
    let mut found = Listeners::default();
    if var("LISTEN_PID") != Some(std::process::id()) {
        return found;
    }
    let first = 3; // SD_LISTEN_FDS_START
    for fd in first..first + var("LISTEN_FDS").unwrap_or(0).min(16) as i32 {
        // SAFETY: systemd passes fds 3 and up to this process (LISTEN_PID) for it to own; each
        // is taken once. `try_clone` duplicates them close-on-exec, so programs mdp runs
        // (ffmpeg, systemctl) don't inherit the listeners; the originals close on drop.
        let tcp = unsafe { std::net::TcpListener::from_raw_fd(fd) };
        if tcp.local_addr().is_ok() {
            found.http = tcp.try_clone().ok();
        } else {
            let unix = unsafe { std::os::unix::net::UnixListener::from_raw_fd(tcp.into_raw_fd()) };
            found.control = unix.try_clone().ok();
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn the_switch_installs_and_removes_the_units_and_the_link_handler() {
        let tmp = tempfile::tempdir().unwrap();
        let (units, apps) = (tmp.path().join("systemd/user"), tmp.path().join("apps"));
        let ran = Arc::new(Mutex::new(Vec::<String>::new()));
        let log = ran.clone();
        let mut install = Install::new(
            units.clone(),
            apps.clone(),
            "/opt/my apps/100%/mdp".into(),
            Box::new(move |args| {
                log.lock().unwrap().push(args.join(" "));
                Ok(())
            }),
        );
        let read = |path: PathBuf| fs::read_to_string(path).unwrap();
        let take = || std::mem::take(&mut *ran.lock().unwrap());

        install.on().unwrap();
        assert!(install.installed());
        let socket = read(units.join("mdp.socket"));
        assert!(
            socket.contains("ListenStream=%t/mdp/control.sock\nListenStream=127.0.0.1:47281\n")
        );
        assert!(socket.contains("WantedBy=sockets.target"));
        assert!(
            read(units.join("mdp.service"))
                .contains("\nExecStart=\"/opt/my apps/100%%/mdp\" --service\n")
        );
        let desktop = read(apps.join("mdp-link.desktop"));
        assert!(desktop.contains("\nExec=\"/opt/my apps/100%%/mdp\" --link %u\n"));
        assert!(desktop.contains("\nMimeType=x-scheme-handler/mdp;\n"));
        assert_eq!(
            take(),
            [
                "systemctl --user daemon-reload",
                "systemctl --user enable mdp.socket",
                "xdg-mime default mdp-link.desktop x-scheme-handler/mdp",
            ]
        );

        install.off().unwrap();
        assert!(!install.installed());
        assert!(!units.join("mdp.service").exists() && !apps.join("mdp-link.desktop").exists());
        assert_eq!(
            take(),
            [
                "systemctl --user disable --now mdp.socket",
                "systemctl --user daemon-reload"
            ]
        );

        // Section: switching off what isn't installed only reloads
        install.off().unwrap();
        assert_eq!(take(), ["systemctl --user daemon-reload"]);
    }

    #[test]
    fn exe_paths_are_quoted_for_systemd_and_desktop_files() {
        let exe = r#"/a "b"/c\d$e"#;
        assert!(service_unit(exe).contains(r#"ExecStart="/a \"b\"/c\\d$$e" --service"#));
        assert!(desktop_entry(exe).contains(r#"Exec="/a \\"b\\"/c\\\\d\\$e" --link %u"#));
    }
}
