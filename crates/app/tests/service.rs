//! End-to-end: requests a running mdp answers (launches, has, save, quit), and its state
//! surviving a new window. Spec: docs/spec/integrations.md, docs/spec/cli.md (With mdp already
//! running), and launches finding the one running mdp through its control socket.

mod common;

use common::{FakeClipboard, fixture, place, settle, start_gallery, wait_for};
use eframe::egui::{self, Key, Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use mdp::Launch;
use mdp::service::{Found, Reply, Request};
use mdp_core::config::{self, Config};
use mdp_core::edit::Edit;
use mdp_core::library::Library;
use std::path::{Path, PathBuf};

const LINK: &str = "https://example.com/view/wide";

/// Give the item named `name` in `root` the hosting URL `url`.
fn link(root: &Path, name: &str, url: &str) {
    let mut library = Library::open(root).unwrap();
    let i = library.items().iter().position(|i| i.name == name).unwrap();
    let edit = Edit {
        name: name.into(),
        tags: Vec::new(),
        url: Some(url.into()),
    };
    library.save(i, &edit).unwrap();
}

/// Galleries Memes (open; wide and tall, wide linked) and Cats (square, linked the same).
fn setup(tmp: &Path) -> PathBuf {
    let (memes, cats) = (tmp.join("memes"), tmp.join("cats"));
    place("wide.png", &memes.join("wide.png"));
    place("tall.gif", &memes.join("tall.gif"));
    place("square.jpg", &cats.join("square.jpg"));
    link(&memes, "wide", LINK);
    link(&cats, "square", LINK);
    let (memes, cats) = (config::folder_path(&memes), config::folder_path(&cats));
    let mut config = Config::default();
    config.add(&memes, "Memes");
    config.add(&cats, "Cats");
    config.last = Some(memes);
    let path = tmp.join("config.json");
    config::save(&path, &config).unwrap();
    path
}

fn start(config: PathBuf, launch: Launch) -> Harness<'static, mdp::App> {
    start_gallery(None, Some(config), FakeClipboard::default(), launch)
}

/// Hand `request` to the app, as the service does, and let it draw the result.
fn ask(harness: &mut Harness<mdp::App>, request: Request) -> Reply {
    let ctx = harness.ctx.clone();
    let reply = harness.state_mut().handle(&ctx, request);
    settle(harness);
    reply
}

fn launch(gallery: Option<&str>, launch: Launch) -> Request {
    Request::Launch {
        gallery: gallery.map(Into::into),
        launch,
        token: None,
    }
}

fn has(url: &str, gallery: Option<&str>) -> Request {
    Request::Has {
        url: url.into(),
        gallery: gallery.map(Into::into),
    }
}

fn value(harness: &Harness<mdp::App>, label: &str) -> String {
    harness.get_by_label(label).value().unwrap_or_default()
}

fn found(name: &str, gallery: &str) -> Reply {
    Reply::Found {
        items: vec![Found {
            name: name.into(),
            folder: String::new(),
            tags: Vec::new(),
            gallery: gallery.into(),
        }],
    }
}

/// Move the app into a new window, as reopening it after a close does.
fn reopen(mut harness: Harness<'static, mdp::App>) -> Harness<'static, mdp::App> {
    let stand_in = mdp::App::new(
        &egui::Context::default(),
        None,
        None,
        None,
        Box::new(FakeClipboard::default()),
        Launch::Gallery,
    );
    let mut app = std::mem::replace(harness.state_mut(), stand_in);
    drop(harness);
    let mut harness = Harness::builder()
        .with_size([800.0, 600.0])
        .build_eframe(move |cc| {
            app.attach(&cc.egui_ctx);
            app
        });
    settle(&mut harness);
    harness
}

#[test]
fn requests_to_a_running_app_keep_what_the_user_typed() {
    let tmp = tempfile::tempdir().unwrap();
    let mut harness = start(setup(tmp.path()), Launch::Gallery);
    wait_for(&mut harness, "tall");
    harness.get_by_label("Search").type_text("wi");
    settle(&mut harness);

    // Section: a plain launch, or one for the open gallery, keeps the view
    assert_eq!(
        ask(&mut harness, launch(None, Launch::Gallery)),
        Reply::Opened
    );
    let reply = ask(&mut harness, launch(Some("Memes"), Launch::Gallery));
    assert_eq!(reply, Reply::Opened);
    assert_eq!(value(&harness, "Search"), "wi", "launch reset the search");
    let reply = ask(&mut harness, launch(Some("Dogs"), Launch::Gallery));
    let message = "No gallery named Dogs".into();
    assert_eq!(reply, Reply::Error { message }, "unknown gallery");

    // Section: has finds items by link in the open or another gallery, without touching the view
    assert_eq!(ask(&mut harness, has(LINK, None)), found("wide", "Memes"));
    assert_eq!(
        ask(&mut harness, has(LINK, Some("Cats"))),
        found("square", "Cats")
    );
    let reply = ask(&mut harness, has("https://example.com/other", None));
    assert_eq!(reply, Reply::NotFound, "has: unknown link");
    let reply = ask(&mut harness, has(LINK, Some("Dogs")));
    let message = "No gallery named Dogs".into();
    assert_eq!(reply, Reply::Error { message }, "has: unknown gallery");
    assert_eq!(value(&harness, "Search"), "wi", "has changed the search");
    assert!(
        harness.query_by_label("Tags").is_none(),
        "has opened an editor"
    );

    // Section: save with a known link opens that item's editor with the proposed name and tags
    let save = |name: &str| Request::Save {
        url: LINK.into(),
        media: None,
        name: Some(name.into()),
        tags: Some(vec!["sky".into(), "blue".into()]),
        folder: Some("ignored".into()),
        gallery: None,
    };
    assert_eq!(ask(&mut harness, save("panorama")), Reply::Opened);
    assert!(
        harness.query_by_label("Edit media").is_some(),
        "save did not open the existing item"
    );
    assert_eq!(value(&harness, "Name"), "panorama", "proposed name");
    assert_eq!(value(&harness, "Tags"), "sky, blue", "proposed tags");
    assert_eq!(
        value(&harness, "Folder"),
        "",
        "a known item's folder changed"
    );

    // Section: while the editor is open, requests that would replace it are busy and change nothing
    let add = Launch::Add(fixture("square.jpg"));
    assert_eq!(ask(&mut harness, launch(None, add)), Reply::Busy, "add");
    let reply = ask(&mut harness, launch(Some("Cats"), Launch::Gallery));
    assert_eq!(reply, Reply::Busy, "switching galleries");
    assert_eq!(ask(&mut harness, save("other")), Reply::Busy, "save");
    assert_eq!(
        value(&harness, "Name"),
        "panorama",
        "busy request lost input"
    );

    // Section: a new window keeps the editor's text and, behind it, the search
    let mut harness = reopen(harness);
    assert_eq!(
        value(&harness, "Name"),
        "panorama",
        "editor text after reopening"
    );
    harness.get_by_role_and_label(Role::Button, "Back").click();
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::Button, "Discard")
        .click();
    settle(&mut harness);
    assert_eq!(value(&harness, "Search"), "wi", "search after reopening");
    let memes = Library::open(&tmp.path().join("memes")).unwrap();
    assert!(
        memes.items().iter().all(|i| i.tags.is_empty()),
        "the proposal was saved without Update"
    );

    // Section: a launch for another gallery switches to it
    let reply = ask(&mut harness, launch(Some("Cats"), Launch::Gallery));
    assert_eq!(reply, Reply::Opened);
    wait_for(&mut harness, "square");
    assert_eq!(
        value(&harness, "Search"),
        "",
        "switching keeps the old search"
    );
}

#[test]
fn quitting_with_an_open_editor_asks_first() {
    let tmp = tempfile::tempdir().unwrap();
    let add = Launch::Add(fixture("square.jpg"));
    let mut harness = start(setup(tmp.path()), add);
    wait_for(&mut harness, "Add media");
    harness.get_by_label("Name").focus();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.get_by_label("Name").type_text("box");
    settle(&mut harness);

    // Section: quit asks; Cancel returns to the editor as left
    assert_eq!(ask(&mut harness, Request::Quit), Reply::Opened);
    let question = "Quit mdp? The open editor's changes are lost.";
    assert!(
        harness.query_by_label(question).is_some(),
        "no quit question"
    );
    harness
        .get_by_role_and_label(Role::Button, "Cancel")
        .click();
    settle(&mut harness);
    assert!(!harness.state().wants_quit(), "Cancel quit");
    assert_eq!(
        value(&harness, "Name"),
        "box",
        "Cancel lost the editor's text"
    );

    // Section: Quit confirms
    ask(&mut harness, Request::Quit);
    harness.get_by_role_and_label(Role::Button, "Quit").click();
    settle(&mut harness);
    assert!(harness.state().wants_quit(), "Quit did not quit");
}

/// Launches finding each other through the control socket, in a temporary runtime folder (never
/// the user's). The owner side is a stand-in that answers `Has` with not found, the rest with
/// opened.
#[cfg(unix)]
mod one_mdp_per_user {
    use super::{LINK, has};
    use mdp::service::control::{self, Role};
    use mdp::service::{Incoming, Reply, Request};
    use std::os::unix::net::UnixListener;
    use std::sync::{Arc, Barrier, mpsc};

    fn answer_everything(owner: &control::Owner) {
        let (tx, rx) = mpsc::channel::<Incoming>();
        owner.serve(tx, || {}).unwrap();
        std::thread::spawn(move || {
            for (request, reply) in rx {
                let answer = match request {
                    Request::Has { .. } => Reply::NotFound,
                    _ => Reply::Opened,
                };
                let _ = reply.send(answer);
            }
        });
    }

    fn client(dir: &std::path::Path) -> std::os::unix::net::UnixStream {
        match control::claim(dir).unwrap() {
            Role::Client(stream) => stream,
            Role::Owner(_) => panic!("a second owner started"),
        }
    }

    #[test]
    fn later_launches_hand_their_request_to_the_running_mdp() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("mdp");

        // Section: a socket left by a crashed mdp doesn't stop the next launch from owning
        std::fs::create_dir(&dir).unwrap();
        drop(UnixListener::bind(dir.join("control.sock")).unwrap());
        let Role::Owner(owner) = control::claim(&dir).unwrap() else {
            panic!("the stale socket was taken for a running mdp");
        };
        answer_everything(&owner);

        // Section: two later launches get the owner's replies
        let reply = control::send(client(&dir), &has(LINK, None)).unwrap();
        assert_eq!(reply, Reply::NotFound, "first client");
        let reply = control::send(client(&dir), &Request::Quit).unwrap();
        assert_eq!(reply, Reply::Opened, "second client");

        // Section: once the owner exits, the next launch owns
        drop(owner);
        let role = control::claim(&dir).unwrap();
        assert!(matches!(role, Role::Owner(_)), "no owner after exit");
    }

    #[test]
    fn simultaneous_first_launches_end_with_one_owner() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("mdp");
        let start = Arc::new(Barrier::new(8));
        let launches: Vec<_> = (0..8)
            .map(|_| {
                let (dir, start) = (dir.clone(), start.clone());
                std::thread::spawn(move || {
                    start.wait();
                    control::claim(&dir).unwrap()
                })
            })
            .collect();
        let roles: Vec<Role> = launches.into_iter().map(|l| l.join().unwrap()).collect();
        let owners = roles.iter().filter(|r| matches!(r, Role::Owner(_))).count();
        assert_eq!(owners, 1, "owners among simultaneous launches");
    }
}

/// The local endpoint on a free port (never the real one), answered by the app as the open
/// window answers it.
mod endpoint {
    use super::{LINK, found, setup, start, value};
    use crate::common::{settle, wait_for};
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use mdp::Launch;
    use mdp::service::http::Endpoint;
    use mdp::service::{Incoming, Reply};
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::mpsc::{self, Receiver};
    use std::time::Duration;

    /// A raw HTTP POST; the status and body of the answer.
    pub(crate) fn post(port: u16, path: &str, host: &str, key: &str, body: &str) -> (u16, String) {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(
            stream,
            "POST {path} HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {key}\r\n\
             Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        let status = response[9..12].parse().unwrap();
        let (_, body) = response.split_once("\r\n\r\n").unwrap();
        (status, body.to_owned())
    }

    /// Run `send` on another thread while the app answers what arrives, then let it draw.
    fn call(
        harness: &mut Harness<mdp::App>,
        requests: &Receiver<Incoming>,
        send: impl FnOnce() -> (u16, String) + Send + 'static,
    ) -> (u16, String) {
        let client = std::thread::spawn(send);
        while !client.is_finished() {
            if let Ok((request, reply)) = requests.try_recv() {
                let ctx = harness.ctx.clone();
                let _ = reply.send(harness.state_mut().handle(&ctx, request));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        settle(harness);
        client.join().unwrap()
    }

    fn reply(answer: (u16, String)) -> Reply {
        assert_eq!(answer.0, 200, "status of {}", answer.1);
        serde_json::from_str(&answer.1).unwrap()
    }

    #[test]
    fn integrations_reach_the_app_only_with_the_key_and_a_local_host() {
        let tmp = tempfile::tempdir().unwrap();
        let mut harness = start(setup(tmp.path()), Launch::Gallery);
        wait_for(&mut harness, "tall");
        harness.get_by_label("Search").type_text("wi");
        settle(&mut harness);
        let (tx, rx) = mpsc::channel();
        let endpoint = Endpoint::start(
            TcpListener::bind("127.0.0.1:0").unwrap(),
            "secret",
            tx,
            || {},
        )
        .unwrap();
        let port = endpoint.port();
        let host = format!("127.0.0.1:{port}");
        let has = format!(r#"{{"url": "{LINK}"}}"#);
        let mut ask = |path: &'static str, host: &str, key: &'static str, body: &str| {
            let (host, body) = (host.to_owned(), body.to_owned());
            call(&mut harness, &rx, move || {
                post(port, path, &host, key, &body)
            })
        };

        // Section: refused without the key, with a wrong key, from another host, elsewhere
        assert_eq!(ask("/v1/has", &host, "", &has).0, 401, "no key");
        assert_eq!(ask("/v1/has", &host, "secreT", &has).0, 401, "wrong key");
        let rebound = format!("evil.example:{port}");
        assert_eq!(ask("/v1/has", &rebound, "secret", &has).0, 403, "host");
        assert_eq!(ask("/v1/quit", &host, "secret", "{}").0, 404, "path");
        assert_eq!(ask("/v1/has", &host, "secret", "{").0, 400, "bad JSON");

        // Section: has answers found or not found; the path decides what is done
        assert_eq!(
            reply(ask("/v1/has", &host, "secret", &has)),
            found("wide", "Memes")
        );
        let localhost = format!("localhost:{port}");
        let other = r#"{"url": "https://example.com/other", "op": "quit"}"#;
        assert_eq!(
            reply(ask("/v1/has", &localhost, "secret", other)),
            Reply::NotFound
        );

        // Section: save opens the editor; another save meanwhile is busy and changes nothing
        let save = |name: &str| format!(r#"{{"url": "{LINK}", "name": "{name}"}}"#);
        let opened = reply(ask("/v1/save", &host, "secret", &save("panorama")));
        assert_eq!(opened, Reply::Opened);
        let busy = reply(ask("/v1/save", &host, "secret", &save("other")));
        assert_eq!(busy, Reply::Busy);

        // Section: a new key makes the old one invalid
        endpoint.set_key("fresh");
        assert_eq!(ask("/v1/has", &host, "secret", &has).0, 401, "old key");
        assert_eq!(ask("/v1/has", &host, "fresh", &has).0, 200, "new key");

        assert_eq!(value(&harness, "Name"), "panorama", "busy save lost input");
        assert!(!harness.state().wants_quit(), "an op in the body quit");
    }
}

/// An mdp that systemd starts on demand takes the sockets it is passed. `systemd-socket-activate`
/// (part of systemd) stands in for the user's systemd: nothing is installed or started in the
/// user's session, and every folder mdp uses is temporary.
#[cfg(target_os = "linux")]
mod started_by_systemd {
    use super::endpoint::post;
    use super::{LINK, found, setup};
    use mdp::service::Reply;
    use mdp_core::config;
    use std::net::TcpListener;
    use std::path::Path;
    use std::process::{Child, Command, ExitStatus};
    use std::time::{Duration, Instant};

    /// `program` with only the temporary folders as its environment (no display, no session bus).
    fn isolated(program: &str, home: &Path) -> Command {
        let mut command = Command::new(program);
        command
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("HOME", home)
            .env("XDG_RUNTIME_DIR", home.join("run"))
            .env("XDG_CONFIG_HOME", home.join("config"))
            .env("XDG_CACHE_HOME", home.join("cache"))
            .env("XDG_DATA_HOME", home.join("data"));
        command
    }

    fn wait(child: &mut Child) -> ExitStatus {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                return status;
            }
            if Instant::now() > deadline {
                child.kill().unwrap();
                panic!("mdp didn't exit");
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn mdp_started_on_demand_answers_on_the_sockets_systemd_passed() {
        if Command::new("systemd-socket-activate")
            .arg("--version")
            .output()
            .is_err()
        {
            eprintln!("skipped: systemd-socket-activate isn't installed");
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let mut config = config::load(&setup(home)).unwrap();
        config.integration = true;
        config.integration_key = "secret".into();
        config::save(&home.join("config/mdp/config.json"), &config).unwrap();
        let socket = home.join("run/mdp/control.sock");
        std::fs::create_dir_all(socket.parent().unwrap()).unwrap();
        // A free port, never the real one.
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();

        // Section: the first request starts mdp, which answers it on the passed port
        let mut service = isolated("systemd-socket-activate", home)
            .arg(format!("--listen={}", socket.display()))
            .arg(format!("--listen=127.0.0.1:{port}"))
            .args([
                "-E",
                "HOME",
                "-E",
                "XDG_RUNTIME_DIR",
                "-E",
                "XDG_CONFIG_HOME",
            ])
            .args(["-E", "XDG_CACHE_HOME", "-E", "XDG_DATA_HOME"])
            .args([env!("CARGO_BIN_EXE_mdp"), "--service"])
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
            assert!(Instant::now() < deadline, "nothing listens on the port");
            std::thread::sleep(Duration::from_millis(20));
        }
        let host = format!("127.0.0.1:{port}");
        let has = format!(r#"{{"url": "{LINK}"}}"#);
        let (status, body) = post(port, "/v1/has", &host, "secret", &has);
        assert_eq!(status, 200, "{body}");
        let reply: Reply = serde_json::from_str(&body).unwrap();
        assert_eq!(reply, found("wide", "Memes"));

        // Section: a launch reaches it on the passed control socket
        let mut quit = isolated(env!("CARGO_BIN_EXE_mdp"), home)
            .arg("--quit")
            .spawn()
            .unwrap();
        let quit = wait(&mut quit);
        assert!(quit.success(), "--quit: {quit}");
        assert!(wait(&mut service).success(), "service exit");
        // The socket file is systemd's: mdp leaves it for the next start.
        assert!(socket.exists(), "mdp removed systemd's socket");
    }
}
