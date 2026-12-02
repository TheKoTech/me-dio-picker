//! The resident mdp process (docs/spec/integrations.md, design: docs/background-service/DESIGN.md,
//! Concept 1, 8): one owner per user holds the [`App`] for its whole life, opens a window per
//! request that needs one and exits after a while without one. Also the requests every source
//! (command line, `mdp://` links, the local endpoint) sends, and the replies; `App::handle`
//! answers them.

#[cfg(unix)]
pub mod control;
pub mod http;
pub mod link;
#[cfg(unix)]
pub mod systemd;

use crate::{App, Launch};
use eframe::egui;
use mdp_core::config;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long mdp waits, window closed and no request, before it exits on its own.
pub const IDLE: Duration = Duration::from_secs(15 * 60);
/// How often a closed mdp checks whether it may exit (the clipboard can change any time).
const TICK: Duration = Duration::from_secs(30);

/// A request and where its reply goes.
pub type Incoming = (Request, Sender<Reply>);

/// The open window's context, so other threads can wake it.
type Slot = Arc<Mutex<Option<egui::Context>>>;

/// What the command line asks for (spec: docs/spec/cli.md).
pub enum Command {
    Launch {
        gallery: Option<String>,
        launch: Launch,
    },
    /// `mdp --quit`
    Quit,
    /// `mdp --service`: start without a window.
    Service,
    /// `mdp --link <uri>`: an `mdp://` link, as [`link::parse`] read it.
    Link(Request),
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Request {
    /// A command-line launch or `mdp://open`. `token`: the launcher's `XDG_ACTIVATION_TOKEN`.
    Launch {
        gallery: Option<String>,
        launch: Launch,
        token: Option<String>,
    },
    /// Which items in the gallery have exactly this link. Never touches the window.
    Has {
        url: String,
        gallery: Option<String>,
    },
    /// Open the editor for the item with this link, or download it as a new item.
    Save {
        url: String,
        media: Option<String>,
        name: Option<String>,
        tags: Option<Vec<String>>,
        folder: Option<String>,
        gallery: Option<String>,
    },
    Quit,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Reply {
    Ok,
    Opened,
    Busy,
    Found { items: Vec<Found> },
    NotFound,
    Error { message: String },
}

/// An item a `Has` found.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Found {
    pub name: String,
    pub folder: String,
    pub tags: Vec<String>,
    pub gallery: String,
}

/// Hand `command` to the running mdp, or become it.
pub fn run(command: Command) -> ExitCode {
    #[cfg(unix)]
    if let Some(dir) = control::dir() {
        // Started by systemd (the browser integration's socket): it already listens for us.
        let passed = systemd::listeners();
        let role = match passed.control {
            Some(listener) => control::adopt(&dir, listener).map(control::Role::Owner),
            None => control::claim(&dir),
        };
        return match role {
            Ok(control::Role::Client(stream)) => client(stream, command),
            Ok(control::Role::Owner(owner)) => {
                let (tx, rx) = mpsc::channel();
                let slot = Slot::default();
                let waking = slot.clone();
                if let Err(e) = owner.serve(tx.clone(), move || wake(&waking)) {
                    return fail(format!("Can't listen for other launches: {e}"));
                }
                let integration = Integration {
                    requests: tx,
                    slot: slot.clone(),
                    endpoint: None,
                    failed: false,
                    passed: passed.http,
                    install: systemd::Install::system(),
                    on: None,
                };
                let (code, integration_on) = own(command, rx, slot, Some(integration));
                drop(owner);
                if integration_on {
                    hand_back();
                }
                code
            }
            Err(e) => fail(format!("Can't reach mdp: {e}")),
        };
    }
    // Nothing can reach this mdp: it exits when its window closes, as before, and doesn't listen
    // for integrations either.
    own(command, mpsc::channel().1, Slot::default(), None).0
}

/// With the browser integration on, systemd listens again once this mdp released the socket and
/// the port, so the next launch or request starts mdp (a no-op when systemd started this one).
#[cfg(unix)]
fn hand_back() {
    let Some(mut install) = systemd::Install::system().filter(systemd::Install::installed) else {
        return;
    };
    if let Err(e) = install.listen() {
        eprintln!("Can't hand the browser integration back to systemd: {e}");
    }
}

fn fail(message: impl std::fmt::Display) -> ExitCode {
    eprintln!("{message}");
    ExitCode::FAILURE
}

#[cfg(unix)]
fn client(stream: std::os::unix::net::UnixStream, command: Command) -> ExitCode {
    let request = match command {
        Command::Service => return ExitCode::SUCCESS, // already running
        Command::Quit => Request::Quit,
        Command::Link(mut request) => {
            if let Request::Launch { token, .. } = &mut request {
                *token = std::env::var("XDG_ACTIVATION_TOKEN").ok();
            }
            request
        }
        Command::Launch { gallery, launch } => Request::Launch {
            gallery: gallery.map(listed),
            launch: match launch {
                Launch::Add(file) => Launch::Add(std::path::absolute(&file).unwrap_or(file)),
                launch => launch,
            },
            token: std::env::var("XDG_ACTIVATION_TOKEN").ok(),
        },
    };
    match control::send(stream, &request) {
        Ok(Reply::Busy) => fail("mdp is busy: finish the open editor first"),
        Ok(Reply::Error { message }) => fail(message),
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => fail(format!("Can't reach mdp: {e}")),
    }
}

/// A `--gallery` argument as the running mdp needs it: a listed gallery goes as its folder, so a
/// relative path means the same there (the owner runs elsewhere); anything else goes as typed.
#[cfg(unix)]
fn listed(arg: String) -> String {
    let config = config::default_path().and_then(|p| config::load(&p).ok());
    match config.map(|c| c.find(&arg)) {
        Some(Ok(path)) => path.to_string_lossy().into_owned(),
        _ => arg,
    }
}

/// Become the owner: start the app as `command` asks, then serve `requests`. Also says whether
/// the browser integration was on when this mdp exited.
fn own(
    command: Command,
    requests: Receiver<Incoming>,
    slot: Slot,
    integration: Option<Integration>,
) -> (ExitCode, bool) {
    let config_path = config::default_path();
    let (gallery, launch, window, link) = match command {
        Command::Quit => return (ExitCode::SUCCESS, false), // nothing runs
        Command::Service => (None, Launch::Gallery, false, None),
        Command::Link(request) => (None, Launch::Gallery, false, Some(request)),
        Command::Launch { gallery, launch } => {
            match start_gallery(gallery.as_deref(), &launch, config_path.as_deref()) {
                Ok(gallery) => (gallery, launch, true, None),
                Err(e) => return (fail(e), false),
            }
        }
    };
    // No window yet: background work wakes whichever window is open when it finishes.
    let ctx = egui::Context::default();
    forward(&ctx, &slot);
    let app = App::new(
        &ctx,
        gallery,
        mdp_core::preview::default_cache_dir(),
        config_path,
        Box::new(mdp_core::clipboard::System::new()),
        launch,
    );
    let mut resident = Resident {
        app,
        ctx,
        requests,
        slot,
        integration,
    };
    let mut window = window.then(Opening::default);
    if let Some(request) = link {
        // As if the link had reached a running mdp: errors print, as a launch's do.
        let (tx, rx) = mpsc::channel();
        window = resident.handle(request, tx);
        if let Ok(Reply::Error { message }) = rx.try_recv() {
            return (fail(message), false);
        }
    }
    let code = resident.serve(window);
    (code, resident.app.integration_key().is_some())
}

/// The gallery to open instead of the last one, checked before any window opens (spec: errors
/// for `--gallery`, `--add` and `--import-from-clipboard` print and exit).
fn start_gallery(
    arg: Option<&str>,
    launch: &Launch,
    config_path: Option<&Path>,
) -> Result<Option<PathBuf>, String> {
    let importing = !matches!(launch, Launch::Gallery);
    if arg.is_none() && !importing {
        return Ok(None); // the app reports a damaged config itself
    }
    let config = match config_path {
        Some(path) => config::load(path).map_err(|e| format!("Can't read the settings: {e}"))?,
        None => config::Config::default(),
    };
    let gallery = match arg {
        Some(arg) => Some(config.find(arg)?),
        None => config.last.clone(),
    };
    if importing {
        match &gallery {
            None => return Err("No gallery available".into()),
            Some(path) if !path.is_dir() => {
                return Err(format!("Folder not found: {}", path.display()));
            }
            Some(_) => {}
        }
    }
    Ok(gallery)
}

/// What exiting on its own depends on (spec: docs/spec/integrations.md#background-service).
/// Only asked while the window is closed.
pub struct Idle {
    /// Since the window closed or the last request arrived, whichever is later.
    pub since: Duration,
    /// Unsaved input or work is open ([`App::busy`]).
    pub busy: bool,
    pub owns_clipboard: bool,
}

pub fn should_exit(idle: Idle) -> bool {
    idle.since >= IDLE && !idle.busy && !idle.owns_clipboard
}

/// Wake the open window, if any.
fn wake(slot: &Slot) {
    if let Some(ctx) = slot.lock().unwrap().as_ref() {
        ctx.request_repaint();
    }
}

/// Background threads keep the context they started with; once its window is gone, their
/// repaint requests wake the open window instead.
fn forward(old: &egui::Context, slot: &Slot) {
    old.set_request_repaint_callback(|_| {});
    let slot = slot.clone();
    old.set_repaint_observer(move |_| wake(&slot));
}

/// A window to open, and the reply to send once it shows.
#[derive(Default)]
struct Opening {
    reply: Option<(Reply, Sender<Reply>)>,
    /// The launcher's activation token, so the compositor lets the new window take focus.
    token: Option<String>,
}

/// The local endpoint, kept in step with the app's browser integration switch and key.
struct Integration {
    requests: Sender<Incoming>,
    slot: Slot,
    endpoint: Option<http::Endpoint>,
    /// Listening failed; not retried until the switch is turned off and on.
    failed: bool,
    /// The port systemd listened on for this mdp, used when the endpoint starts.
    passed: Option<std::net::TcpListener>,
    /// Installs the units and the link handler when the switch changes; `None` without a home.
    #[cfg(unix)]
    install: Option<systemd::Install>,
    /// The switch as last seen (`None`: not yet).
    on: Option<bool>,
}

impl Integration {
    fn sync(&mut self, app: &mut App) {
        let on = app.integration_key().is_some();
        if self.on.replace(on).is_some_and(|was| was != on) {
            #[cfg(unix)]
            if let Some(install) = &mut self.install {
                let (done, verb) = match on {
                    true => (install.on(), "install"),
                    false => (install.off(), "remove"),
                };
                if let Err(e) = done {
                    app.integration_failed(format!("Can't {verb} the browser integration: {e}"));
                }
            }
        }
        let Some(key) = app.integration_key() else {
            self.endpoint = None;
            self.failed = false;
            return;
        };
        if let Some(endpoint) = &self.endpoint {
            return endpoint.set_key(&key);
        }
        if self.failed {
            return;
        }
        let slot = self.slot.clone();
        let requests = self.requests.clone();
        let listener = match self.passed.take() {
            Some(listener) => Ok(listener),
            None => std::net::TcpListener::bind(http::ADDRESS),
        };
        match listener.and_then(|l| http::Endpoint::start(l, &key, requests, move || wake(&slot))) {
            Ok(endpoint) => self.endpoint = Some(endpoint),
            Err(e) => {
                self.failed = true;
                app.integration_failed(format!("Can't listen on {}: {e}", http::ADDRESS));
            }
        }
    }
}

struct Resident {
    app: App,
    /// The last window's context (or the first, headless one): requests answered while no
    /// window is open use it.
    ctx: egui::Context,
    requests: Receiver<Incoming>,
    slot: Slot,
    /// `None` when nothing can reach this mdp (no control socket).
    integration: Option<Integration>,
}

impl Resident {
    fn serve(&mut self, mut window: Option<Opening>) -> ExitCode {
        let mut since = Instant::now();
        loop {
            if let Some(integration) = &mut self.integration {
                integration.sync(&mut self.app);
            }
            if let Some(opening) = window.take() {
                if let Err(e) = self.show(opening) {
                    return fail(format!("Can't open the window: {e}"));
                }
                since = Instant::now();
                if self.app.wants_quit() {
                    return ExitCode::SUCCESS;
                }
            }
            match self.requests.recv_timeout(TICK) {
                Ok((request, reply)) => {
                    since = Instant::now();
                    window = self.handle(request, reply);
                    if window.is_none() && self.app.wants_quit() {
                        return ExitCode::SUCCESS;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    let idle = Idle {
                        since: since.elapsed(),
                        busy: self.app.busy(),
                        owns_clipboard: self.app.owns_clipboard(),
                    };
                    if should_exit(idle) {
                        return ExitCode::SUCCESS;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return ExitCode::SUCCESS,
            }
        }
    }

    /// Answer a request that arrived with the window closed; the window opens for everything
    /// but `Has`, errors and quitting.
    fn handle(&mut self, request: Request, reply: Sender<Reply>) -> Option<Opening> {
        let token = match &request {
            Request::Launch { token, .. } => token.clone(),
            _ => None,
        };
        let opens = !matches!(request, Request::Has { .. });
        let answer = self.app.handle(&self.ctx, request);
        if !opens || matches!(answer, Reply::Error { .. }) || self.app.wants_quit() {
            let _ = reply.send(answer);
            return None;
        }
        Some(Opening {
            reply: Some((answer, reply)),
            token,
        })
    }

    /// Show the app in a new window until it closes.
    fn show(&mut self, opening: Opening) -> eframe::Result {
        if let Some(token) = &opening.token {
            // SAFETY: as egui-winit's own `reset_activation_token_env`, which reads and clears it
            // on this thread when it creates the window. mdp's other threads only read the
            // environment when a clipboard copy connects to the display.
            unsafe { std::env::set_var("XDG_ACTIVATION_TOKEN", token) };
        }
        let (app, requests, slot) = (&mut self.app, &self.requests, &self.slot);
        let integration = &mut self.integration;
        let reply = opening.reply;
        eframe::run_native(
            "me-dio-picker",
            options(),
            Box::new(move |cc| {
                app.attach(&cc.egui_ctx);
                *slot.lock().unwrap() = Some(cc.egui_ctx.clone());
                Ok(Box::new(Window {
                    app,
                    requests,
                    reply,
                    integration,
                }))
            }),
        )?;
        let closed = self.slot.lock().unwrap().take();
        if let Some(ctx) = closed {
            forward(&ctx, &self.slot);
            self.ctx = ctx;
        }
        Ok(())
    }
}

fn options() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("me-dio-picker")
            .with_title("me-dio-picker")
            .with_inner_size([1280.0, 800.0]),
        // The app reads the clipboard itself, so Ctrl+V can bring files and images (app.rs).
        clipboard_shortcuts: false,
        ..Default::default()
    }
}

/// The app in an open window, answering requests as they arrive.
struct Window<'a> {
    app: &'a mut App,
    requests: &'a Receiver<Incoming>,
    /// For the request that opened the window: sent once it shows.
    reply: Option<(Reply, Sender<Reply>)>,
    integration: &'a mut Option<Integration>,
}

impl eframe::App for Window<'_> {
    fn ui(&mut self, root: &mut egui::Ui, frame: &mut eframe::Frame) {
        if let Some((reply, tx)) = self.reply.take() {
            let _ = tx.send(reply);
        }
        let ctx = root.ctx().clone();
        while let Ok((request, tx)) = self.requests.try_recv() {
            let _ = tx.send(self.app.handle(&ctx, request));
        }
        eframe::App::ui(self.app, root, frame);
        // Settings may have switched the integration or made a new key.
        if let Some(integration) = self.integration {
            integration.sync(self.app);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mdp_exits_alone_only_after_a_quiet_while_with_nothing_held() {
        let quiet = IDLE;
        let recent = IDLE - Duration::from_secs(1);
        let cases = [
            (quiet, false, false, true),
            (recent, false, false, false),
            (quiet, true, false, false),
            (quiet, false, true, false),
        ];
        for (since, busy, owns_clipboard, exits) in cases {
            let idle = Idle {
                since,
                busy,
                owns_clipboard,
            };
            assert_eq!(
                should_exit(idle),
                exits,
                "idle {since:?}, busy {busy}, clipboard {owns_clipboard}"
            );
        }
    }

    #[test]
    fn imports_need_an_existing_gallery_and_names_must_be_listed() {
        let tmp = tempfile::tempdir().unwrap();
        let config_path = tmp.path().join("config.json");
        let add = Launch::Add("x.gif".into());
        let check = |arg, launch: &Launch| start_gallery(arg, launch, Some(&config_path));

        // Section: nothing listed
        assert_eq!(check(None, &Launch::Gallery), Ok(None));
        assert_eq!(check(None, &add).unwrap_err(), "No gallery available");

        // Section: the last gallery's folder is gone
        let memes = tmp.path().join("memes");
        let mut config = config::Config::default();
        config.add(&memes, "Memes");
        config.last = Some(memes.clone());
        config::save(&config_path, &config).unwrap();
        assert_eq!(
            check(None, &add).unwrap_err(),
            format!("Folder not found: {}", memes.display())
        );

        // Section: --gallery by name, unknown names refused; plain start leaves the rest to the app
        std::fs::create_dir(&memes).unwrap();
        assert_eq!(check(Some("Memes"), &add), Ok(Some(memes)));
        assert_eq!(
            check(Some("Dogs"), &Launch::Gallery).unwrap_err(),
            "No gallery named Dogs"
        );
    }
}
