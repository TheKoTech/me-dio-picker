//! Top-level app state and views: the gallery (docs/spec/gallery.md), the Add dialog, and an
//! item's editor (docs/spec/editor.md), which replaces the gallery while open. Also routes
//! Ctrl+V, which eframe leaves to the app (see `main.rs`).

use crate::add::{Action, AddDialog, Job, Running};
use crate::editor::{Editor, Outcome};
use crate::gallery::Gallery;
use crate::{pixel, theme};
use eframe::egui::{self, Event, Id, Key, Modifiers};
use mdp_core::clipboard::{Clipboard, Content};
use mdp_core::import::{self, Staged};
use mdp_core::library::{self, Item};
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

enum Library {
    /// The startup scan runs on a background thread so the window shows at once.
    Scanning(mpsc::Receiver<std::io::Result<Vec<Item>>>),
    Ready(Box<Gallery>),
    Failed(String),
}

pub struct App {
    query: String,
    focus_search: bool,
    library_dir: Option<PathBuf>,
    cache_dir: Option<PathBuf>,
    clipboard: Box<dyn Clipboard>,
    library: Library,
    /// Open editor; the gallery keeps its state (query, scroll, previews) meanwhile.
    editor: Option<Editor>,
    add_dialog: Option<AddDialog>,
    /// One import at a time; its result opens the editor.
    import: Option<Running>,
    /// Why the last import outside the Add dialog failed.
    import_error: Option<String>,
}

impl App {
    /// `library_dir` is created when missing; `cache_dir` holds preview frames (`None` disables the cache);
    /// copy actions and pastes use `clipboard`.
    pub fn new(
        cc: &eframe::CreationContext,
        library_dir: Option<PathBuf>,
        cache_dir: Option<PathBuf>,
        mut clipboard: Box<dyn Clipboard>,
        launch: Launch,
    ) -> Self {
        let ctx = &cc.egui_ctx;
        theme::apply(ctx);
        let library = match &library_dir {
            None => Library::Failed("No pictures folder found".into()),
            Some(dir) => {
                let (tx, rx) = mpsc::channel();
                let (dir, ctx) = (dir.clone(), ctx.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(library::open(&dir));
                    ctx.request_repaint();
                });
                Library::Scanning(rx)
            }
        };
        let job = match launch {
            Launch::Gallery => None,
            Launch::Add(path) => Some(Job::File(path)),
            Launch::Pick => Some(Job::Pick),
            Launch::Clipboard => Some(Job::Clipboard(clipboard.read())),
        };
        Self {
            query: String::new(),
            focus_search: true,
            library_dir,
            cache_dir,
            clipboard,
            library,
            editor: None,
            add_dialog: None,
            import: job.map(|job| Running::start(ctx, job)),
            import_error: None,
        }
    }

    fn poll_scan(&mut self, ctx: &egui::Context) {
        let Library::Scanning(rx) = &self.library else {
            return;
        };
        self.library = match rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => return,
            Ok(Ok(items)) => {
                Library::Ready(Box::new(Gallery::new(ctx, items, self.cache_dir.clone())))
            }
            Ok(Err(e)) => Library::Failed(format!("Can't open the library: {e}")),
            Err(mpsc::TryRecvError::Disconnected) => Library::Failed("Library scan crashed".into()),
        };
    }

    fn start_import(&mut self, ctx: &egui::Context, job: Job) {
        if let Some(running) = self.import.take() {
            running.cancel();
        }
        self.import_error = None;
        self.import = Some(Running::start(ctx, job));
    }

    /// Open the editor for a finished import: the library item with the same content (spec:
    /// such imports are skipped), or the new item. Waits for the scan and for an open editor to
    /// close, so nothing typed there is replaced.
    fn poll_import(&mut self, ctx: &egui::Context) {
        let (Some(running), Library::Ready(gallery), None) =
            (&self.import, &self.library, &self.editor)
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
                self.editor = Some(self.editor_for(ctx, gallery.items(), staged));
            }
            Err(e) => match &mut self.add_dialog {
                Some(dialog) => dialog.error = Some(e),
                None => self.import_error = Some(e),
            },
        }
    }

    fn editor_for(&self, ctx: &egui::Context, items: &[Item], staged: Staged) -> Editor {
        let cache = self.cache_dir.clone();
        match import::find_duplicate(&staged, items) {
            Some(i) => Editor::new(ctx, items, i, Some("Already in the library"), cache),
            None => Editor::new_item(ctx, items, staged, cache),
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
        match self.clipboard.read() {
            // Editor: text into the focused input; media would replace what is being edited.
            Content::Text(text) if self.editor.is_some() || self.add_dialog.is_some() => {
                text_paste(text)
            }
            _ if self.editor.is_some() => {}
            Content::Empty => {}
            // Gallery: text always goes to the search box, its only input.
            Content::Text(text) => {
                if ctx.memory(|m| m.has_focus(search_id)) {
                    text_paste(text);
                } else {
                    self.query.push_str(&text.replace('\n', " "));
                    end_cursor(ctx, search_id, &self.query);
                    self.focus_search = true;
                }
            }
            content => self.start_import(ctx, Job::Clipboard(content)),
        }
    }

    /// Search input and the Add button (spec: Tab goes search, Add, grid; Ctrl+N presses Add).
    fn top_bar(&mut self, ui: &mut egui::Ui, search_id: Id) {
        pixel::row(ui, |ui| {
            let width = ui.available_width() - pixel::button_width(ui, "Add") - 4.0;
            let edit = egui::TextEdit::singleline(&mut self.query)
                .id(search_id)
                // Spec: Enter in the search box does nothing (egui would drop focus).
                .return_key(None)
                .hint_text(
                    egui::RichText::new("Query")
                        .font(theme::font(theme::S))
                        .color(theme::DIM),
                );
            let search = pixel::input(ui, edit, width).accessible_name("Search");
            // Spec: the search box is focused when the app starts.
            if std::mem::take(&mut self.focus_search) {
                search.request_focus();
            }
            ui.add_space(4.0);
            let add_key = self.add_dialog.is_none()
                && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::N));
            if pixel::button(ui, "Add", true).clicked() || add_key {
                self.add_dialog = Some(AddDialog::new());
            }
        });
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
        let (Some(editor), Library::Ready(gallery), Some(root)) =
            (&mut self.editor, &mut self.library, &self.library_dir)
        else {
            return;
        };
        let i = editor.item();
        match (editor.show(ui, gallery.items(), root), i) {
            (Outcome::Stay, _) => return,
            (Outcome::Back, Some(i)) => gallery.focus_item(i),
            (Outcome::Back, None) => {}
            (Outcome::Saved(item), Some(i)) => {
                gallery.update(i, item);
                gallery.focus_item(i);
            }
            (Outcome::Added(item), _) => {
                let i = gallery.insert(item);
                gallery.focus_item(i);
            }
            (Outcome::Deleted, Some(i)) => {
                gallery.remove(i);
                self.focus_search = true;
            }
            (Outcome::Saved(_) | Outcome::Deleted, None) => {} // only library items are saved or deleted
        }
        self.editor = None;
    }

    fn status(&self) -> Option<String> {
        let dir = || {
            self.library_dir
                .as_ref()
                .map_or(String::new(), |d| d.display().to_string())
        };
        if let Some(e) = &self.import_error {
            return Some(e.clone());
        }
        if self.import.is_some() && self.add_dialog.is_none() {
            return Some("Importing…".into());
        }
        match &self.library {
            Library::Scanning(_) => Some(format!("Scanning {}", dir())),
            Library::Ready(g) if g.is_empty() => Some(format!("Library is empty: {}", dir())),
            Library::Ready(g) if g.needs_ffmpeg() => Some("Install ffmpeg to play videos".into()),
            Library::Ready(_) => None,
            Library::Failed(msg) => Some(msg.clone()),
        }
    }
}

/// Put the text cursor of input `id` at the end of `text`.
fn end_cursor(ctx: &egui::Context, id: Id, text: &str) {
    let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    let end = egui::text::CCursor::new(text.chars().count());
    state
        .cursor
        .set_char_range(Some(egui::text_selection::CCursorRange::one(end)));
    state.store(ctx, id);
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
                if self.editor.is_some() {
                    return self.show_editor(ui);
                }
                self.top_bar(ui, search_id);
                ui.add_space(8.0);
                if let Some(status) = self.status() {
                    let color = if self.import_error.is_some() {
                        theme::ERROR
                    } else {
                        theme::DIM
                    };
                    ui.colored_label(color, status);
                }
                if let Library::Ready(gallery) = &mut self.library
                    && let Some(i) = gallery.show(ui, &self.query, self.clipboard.as_mut())
                {
                    let cache = self.cache_dir.clone();
                    self.editor = Some(Editor::new(ui.ctx(), gallery.items(), i, None, cache));
                }
            });
        if self.editor.is_none() {
            self.show_add_dialog(&ctx, search_id.with("add"));
        }
    }
}
