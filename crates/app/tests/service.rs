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
