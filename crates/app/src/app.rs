//! Top-level app state and views: the gallery (docs/spec/gallery.md), the Add dialog, an item's
//! editor (docs/spec/editor.md) and the settings (docs/spec/settings.md); the last two replace
//! the gallery while open. Also routes Ctrl+V, which eframe leaves to the app (see `main.rs`).

use crate::add::{Action, AddDialog, Job, Running};
use crate::editor::{self, Editor};
use crate::gallery::Gallery;
use crate::header::Press;
use crate::settings::{self, Settings};
use crate::{header, pixel, theme};
use eframe::egui::{self, Event, Id, Key};
use mdp_core::clipboard::{Clipboard, Content};
use mdp_core::config::{self, Config};
use mdp_core::import::Staged;
use mdp_core::library::Library;
use std::path::PathBuf;
use std::sync::mpsc;

/// What the app does on start (spec: docs/spec/cli.md).
pub enum Launch {
    Gallery,
    /// `mdp --add <file>`
    Add(PathBuf),
    /// `mdp --add`: file picker first; cancelling opens the gallery.
    Pick,
    /// `mdp --import-from-clipboard`
    Clipboard,
}

enum Opening {
    /// The startup scan of this folder runs on a background thread so the window shows at once.
    Scanning(PathBuf, mpsc::Receiver<std::io::Result<Library>>),
    Ready(Box<Gallery>),
    Failed(String),
}

/// What replaces the gallery, if anything. The gallery keeps its state (query, scroll,
/// previews) meanwhile.
enum View {
    Gallery,
    Editor(Box<Editor>),
    Settings(Settings),
}

pub struct App {
    /// Gallery name in the header: the library folder name until galleries have names.
    name: String,
    query: String,
    focus_search: bool,
    cache_dir: Option<PathBuf>,
    clipboard: Box<dyn Clipboard>,
    library: Opening,
    view: View,
    config: Config,
    /// Where the config is saved; `None` keeps settings for this run only.
    config_path: Option<PathBuf>,
    /// Why the config couldn't be read or saved.
    config_error: Option<String>,
    add_dialog: Option<AddDialog>,
    /// One import at a time; its result opens the editor.
    import: Option<Running>,
    /// Why the last import outside the Add dialog failed.
    import_error: Option<String>,
}

impl App {
    /// `library_dir` is created when missing; `cache_dir` holds preview frames (`None` disables the cache);
    /// `config_path` holds the settings (`None`: defaults, not saved); copy actions and pastes
    /// use `clipboard`.
    pub fn new(
        cc: &eframe::CreationContext,
        library_dir: Option<PathBuf>,
        cache_dir: Option<PathBuf>,
        config_path: Option<PathBuf>,
        mut clipboard: Box<dyn Clipboard>,
        launch: Launch,
    ) -> Self {
        let ctx = &cc.egui_ctx;
        theme::apply(ctx);
        let library = match &library_dir {
            None => Opening::Failed("No pictures folder found".into()),
            Some(dir) => {
                let (tx, rx) = mpsc::channel();
                let ctx = ctx.clone();
                let root = dir.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(Library::open(&root));
                    ctx.request_repaint();
                });
                Opening::Scanning(dir.clone(), rx)
            }
        };
        let (config, config_error) = match config_path.as_deref().map(config::load) {
            None => (Config::default(), None),
            Some(Ok(config)) => (config, None),
            // Not saved over until a setting changes, so a hand-edited file isn't lost.
            Some(Err(e)) => (
                Config::default(),
                Some(format!("Can't read the settings: {e}")),
            ),
        };
        let job = match launch {
            Launch::Gallery => None,
            Launch::Add(path) => Some(Job::File(path)),
            Launch::Pick => Some(Job::Pick),
            Launch::Clipboard => Some(Job::Clipboard(clipboard.read())),
        };
        let name = library_dir
            .as_deref()
            .and_then(|dir| dir.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        Self {
            name,
            query: String::new(),
            focus_search: true,
            cache_dir,
            clipboard,
            library,
            view: View::Gallery,
            add_dialog: None,
            import: job.map(|job| Running::start(ctx, job, config.allow_http)),
            config,
            config_path,
            config_error,
            import_error: None,
        }
    }

    fn poll_scan(&mut self, ctx: &egui::Context) {
        let Opening::Scanning(_, rx) = &self.library else {
            return;
        };
        self.library = match rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => return,
            Ok(Ok(library)) => {
                Opening::Ready(Box::new(Gallery::new(ctx, library, self.cache_dir.clone())))
            }
            Ok(Err(e)) => Opening::Failed(format!("Can't open the library: {e}")),
            Err(mpsc::TryRecvError::Disconnected) => Opening::Failed("Library scan crashed".into()),
        };
    }

    fn start_import(&mut self, ctx: &egui::Context, job: Job) {
        if let Some(running) = self.import.take() {
            running.cancel();
        }
        self.import_error = None;
        self.import = Some(Running::start(ctx, job, self.config.allow_http));
    }

    /// Open the editor for a finished import: the library item with the same content (spec:
    /// such imports are skipped), or the new item. Waits for the scan and for the gallery view, so
    /// nothing typed in the editor is replaced.
    fn poll_import(&mut self, ctx: &egui::Context) {
        let (Some(running), Opening::Ready(gallery), View::Gallery) =
            (&self.import, &self.library, &self.view)
        else {
            return;
        };
        let Some(result) = running.poll() else {
            return;
        };
        self.import = None;
        match result {
            Ok(None) => {} // file picker cancelled
            Ok(Some(staged)) => {
                self.add_dialog = None;
                self.view = View::Editor(Box::new(self.editor_for(ctx, gallery.library(), staged)));
            }
            Err(e) => match &mut self.add_dialog {
                Some(dialog) => dialog.error = Some(e),
                None => self.import_error = Some(e),
            },
        }
    }

    fn editor_for(&self, ctx: &egui::Context, library: &Library, staged: Staged) -> Editor {
        let cache = self.cache_dir.clone();
        match library.find_duplicate(&staged) {
            Some(i) => Editor::new(ctx, library, i, Some("Already in the library"), cache),
            None => Editor::new_item(ctx, library, staged, cache),
        }
    }

    /// eframe's clipboard shortcuts are off, so Ctrl+V can bring files and images, not only
    /// text. Copy and cut go back to egui's text inputs; Ctrl+V follows the spec per view.
    fn clipboard_keys(&mut self, ctx: &egui::Context, search_id: Id) {
        let mut paste = false;
        ctx.input_mut(|i| {
            i.events.retain_mut(|event| {
                let Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } = event
                else {
                    return true;
                };
                if !modifiers.command {
                    return true;
                }
                match key {
                    Key::C => *event = Event::Copy,
                    Key::X => *event = Event::Cut,
                    Key::V => {
                        paste = true;
                        return false; // handled below
                    }
                    _ => {}
                }
                true
            })
        });
        if !paste {
            return;
        }
        let text_paste = |text: String| ctx.input_mut(|i| i.events.push(Event::Paste(text)));
        let gallery = matches!(self.view, View::Gallery);
        match self.clipboard.read() {
            // Editor and settings: text into the focused input; media would replace what is
            // being edited.
            Content::Text(text) if !gallery || self.add_dialog.is_some() => text_paste(text),
            _ if !gallery => {}
            Content::Empty => {}
            // Gallery: text always goes to the search box, its only input.
            Content::Text(text) => {
                if ctx.memory(|m| m.has_focus(search_id)) {
                    text_paste(text);
                } else {
                    self.query.push_str(&text.replace('\n', " "));
                    pixel::cursor_to_end(ctx, search_id, &self.query);
                    self.focus_search = true;
                }
            }
            content => self.start_import(ctx, Job::Clipboard(content)),
        }
    }

    fn show_add_dialog(&mut self, ctx: &egui::Context, id: Id) {
        let Some(dialog) = &mut self.add_dialog else {
            return;
        };
        match dialog.show(ctx, id, self.import.as_ref()) {
            None => {}
            Some(Action::Start(job)) => self.start_import(ctx, job),
            Some(Action::FromClipboard) => {
                let content = self.clipboard.read();
                self.start_import(ctx, Job::Clipboard(content));
            }
            Some(Action::Cancel) => {
                if let Some(running) = self.import.take() {
                    running.cancel();
                }
            }
            Some(Action::Close) => {
                if let Some(running) = self.import.take() {
                    running.cancel();
                }
                self.add_dialog = None;
            }
        }
    }

    fn show_editor(&mut self, ui: &mut egui::Ui) {
        use editor::Outcome;
        let (View::Editor(editor), Opening::Ready(gallery)) = (&mut self.view, &mut self.library)
        else {
            return;
        };
        let i = editor.item();
        match (editor.show(ui, gallery.library_mut()), i) {
            (Outcome::Stay, _) => return,
            (Outcome::Back, Some(i)) => gallery.focus_item(i),
            (Outcome::Back, None) => {}
            (Outcome::Saved, Some(i)) => {
                gallery.item_changed(i);
                gallery.focus_item(i);
            }
            (Outcome::Added(i), _) => {
                gallery.items_shifted();
                gallery.focus_item(i);
            }
            (Outcome::Deleted, _) => {
                gallery.items_shifted();
                self.focus_search = true;
            }
            (Outcome::Saved, None) => {} // only library items are saved
        }
        self.view = View::Gallery;
    }

    fn show_settings(&mut self, ui: &mut egui::Ui) {
        let View::Settings(view) = &mut self.view else {
            return;
        };
        match view.show(ui, &mut self.config) {
            settings::Outcome::Stay => {}
            settings::Outcome::Changed => {
                let saved = self
                    .config_path
                    .as_deref()
                    .map(|p| config::save(p, &self.config));
                self.config_error = match saved {
                    Some(Err(e)) => Some(format!("Can't save the settings: {e}")),
                    _ => None,
                };
            }
            settings::Outcome::Back => {
                self.view = View::Gallery;
                self.focus_search = true;
            }
        }
    }

    fn status(&self) -> Option<String> {
        if let Some(e) = self.import_error.as_ref().or(self.config_error.as_ref()) {
            return Some(e.clone());
        }
        if self.import.is_some() && self.add_dialog.is_none() {
            return Some("Importing…".into());
        }
        match &self.library {
            Opening::Scanning(dir, _) => Some(format!("Scanning {}", dir.display())),
            Opening::Ready(g) if g.library().items().is_empty() => Some(format!(
                "Library is empty: {}",
                g.library().root().display()
            )),
            Opening::Ready(g) if g.needs_ffmpeg() => Some("Install ffmpeg to play videos".into()),
            Opening::Ready(_) => None,
            Opening::Failed(msg) => Some(msg.clone()),
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root.ctx().clone();
        let search_id = root.scope_id().with("search");
        self.poll_scan(&ctx);
        self.clipboard_keys(&ctx, search_id);
        self.poll_import(&ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(theme::BG).inner_margin(8))
            .show(root, |ui| {
                match self.view {
                    View::Editor(_) => return self.show_editor(ui),
                    View::Settings(_) => {
                        self.show_settings(ui);
                        if let Some(e) = &self.config_error {
                            ui.add_space(8.0);
                            ui.colored_label(theme::ERROR, e);
                        }
                        return;
                    }
                    View::Gallery => {}
                }
                let focus = std::mem::take(&mut self.focus_search);
                let add_open = self.add_dialog.is_some();
                match header::show(ui, &self.name, &mut self.query, search_id, focus, add_open) {
                    Some(Press::Add) => self.add_dialog = Some(AddDialog::new()),
                    Some(Press::Settings) => {
                        self.view = View::Settings(Settings::new(&self.config));
                        return;
                    }
                    None => {}
                }
                ui.add_space(8.0);
                if let Some(status) = self.status() {
                    let color = if self.import_error.is_some() || self.config_error.is_some() {
                        theme::ERROR
                    } else {
                        theme::DIM
                    };
                    ui.colored_label(color, status);
                }
                if let Opening::Ready(gallery) = &mut self.library
                    && let Some(i) = gallery.show(
                        ui,
                        &self.query,
                        self.config.min_column_width as f32,
                        self.clipboard.as_mut(),
                    )
                {
                    let cache = self.cache_dir.clone();
                    self.view = View::Editor(Box::new(Editor::new(
                        ui.ctx(),
                        gallery.library(),
                        i,
                        None,
                        cache,
                    )));
                }
            });
        if matches!(self.view, View::Gallery) {
            self.show_add_dialog(&ctx, search_id.with("add"));
        }
    }
}
