//! Top-level app state and views: the open gallery (docs/spec/gallery.md, galleries.md), the
//! Add dialog, an item's editor (docs/spec/editor.md) and the settings (docs/spec/settings.md);
//! the last two replace the gallery while open. Also routes Ctrl+V, which eframe leaves to the
//! app (see `main.rs`).

use crate::add::{Action, AddDialog, Job, Running};
use crate::editor::{self, Editor};
use crate::galleries::{self, FormAction, NameForm, Picking, SwitcherAction};
use crate::gallery::Gallery;
use crate::header::{self, NameInput, Press};
use crate::settings::{self, Settings};
use crate::{pixel, theme};
use eframe::egui::{self, Event, Id, Key};
use mdp_core::clipboard::{Clipboard, Content};
use mdp_core::config::{self, Config, LibrarySettings};
use mdp_core::import::Staged;
use mdp_core::library::Library;
use std::path::{Path, PathBuf};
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

/// The open gallery's library.
enum Opening {
    /// No gallery listed: the first-start screen.
    None,
    /// The gallery's folder is gone; it is never recreated.
    Missing(PathBuf),
    /// The scan of this folder runs on a background thread so the window shows at once.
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
    /// The header's gallery name input.
    name: NameInput,
    query: String,
    /// Focus the search box (or Choose folder… on first start) next frame.
    focus_search: bool,
    cache_dir: Option<PathBuf>,
    clipboard: Box<dyn Clipboard>,
    library: Opening,
    view: View,
    /// Settings and the gallery list; `config.last` is the open gallery.
    config: Config,
    /// Where the config is saved; `None` keeps settings for this run only.
    config_path: Option<PathBuf>,
    /// Why the config couldn't be read or saved.
    config_error: Option<String>,
    add_dialog: Option<AddDialog>,
    /// The search syntax cheat sheet is open; true on the frame it opens (focus Close).
    help: Option<bool>,
    /// One import at a time; its result opens the editor.
    import: Option<Running>,
    /// Why the last import outside the Add dialog, or a gallery action, failed.
    error: Option<String>,
    /// The folder picker for a new gallery.
    picking: Option<Picking>,
    name_form: Option<NameForm>,
    /// "Remove from the list?" for this gallery; the flag focuses Cancel once.
    removing: Option<(PathBuf, bool)>,
    /// Item counts shown in the switcher.
    counts: galleries::Counts,
}

impl App {
    /// Opens `gallery` (a folder; it joins the list when it isn't in it), else the last opened
    /// gallery from the settings in `config_path` (`None`: defaults, not saved). `cache_dir`
    /// holds preview frames (`None` disables the cache); copy actions and pastes use `clipboard`.
    pub fn new(
        cc: &eframe::CreationContext,
        gallery: Option<PathBuf>,
        cache_dir: Option<PathBuf>,
        config_path: Option<PathBuf>,
        mut clipboard: Box<dyn Clipboard>,
        launch: Launch,
    ) -> Self {
        let ctx = &cc.egui_ctx;
        theme::apply(ctx);
        let (mut config, config_error) = match config_path.as_deref().map(config::load) {
            None => (Config::default(), None),
            Some(Ok(config)) => (config, None),
            // Not saved over until something changes, so a hand-edited file isn't lost.
            Some(Err(e)) => (
                Config::default(),
                Some(format!("Can't read the settings: {e}")),
            ),
        };
        let current = gallery
            .map(|p| config::folder_path(&p))
            .or(config.last.clone());
        if let Some(path) = &current
            && config.gallery(path).is_none()
        {
            let name = config::load_library(path).ok().flatten().map(|s| s.name);
            config.add(path, &name.unwrap_or_else(|| config::folder_name(path)));
        }
        let job = match launch {
            Launch::Gallery => None,
            Launch::Add(path) => Some(Job::File(path)),
            Launch::Pick => Some(Job::Pick),
            Launch::Clipboard => Some(Job::Clipboard(clipboard.read())),
        };
        let mut app = Self {
            name: NameInput::new(""),
            query: String::new(),
            focus_search: true,
            cache_dir,
            clipboard,
            library: Opening::None,
            view: View::Gallery,
            add_dialog: None,
            help: None,
            import: None,
            config,
            config_path,
            config_error,
            error: None,
            picking: None,
            name_form: None,
            removing: None,
            counts: galleries::Counts::default(),
        };
        app.open(ctx, current);
        app.import = job.map(|job| Running::start(ctx, job, app.config.allow_http));
        app
    }

    /// Start showing the gallery in `folder` (`None`: the first-start screen). Spec: switching
    /// resets the gallery view. Doesn't save the config; see [`Self::switch`].
    fn open(&mut self, ctx: &egui::Context, folder: Option<PathBuf>) {
        if let Some(running) = self.import.take() {
            running.cancel();
        }
        self.add_dialog = None;
        self.view = View::Gallery;
        self.query.clear();
        self.focus_search = true;
        self.error = None;
        self.config.last = folder.clone();
        self.name = NameInput::new(&self.saved_name());
        self.library = match folder {
            None => Opening::None,
            Some(dir) if !dir.is_dir() => Opening::Missing(dir),
            Some(dir) => {
                let (tx, rx) = mpsc::channel();
                let ctx = ctx.clone();
                let root = dir.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(Library::open(&root));
                    ctx.request_repaint();
                });
                Opening::Scanning(dir, rx)
            }
        };
    }

    /// Open the listed gallery in `folder` and remember it as the last one.
    fn switch(&mut self, ctx: &egui::Context, folder: PathBuf) {
        self.open(ctx, Some(folder));
        self.save_config();
    }

    fn current(&self) -> Option<&Path> {
        self.config.last.as_deref()
    }

    /// The open gallery's name as saved.
    fn saved_name(&self) -> String {
        self.current()
            .and_then(|p| self.config.gallery(p))
            .map(|g| g.name.clone())
            .unwrap_or_default()
    }

    fn save_config(&mut self) {
        let saved = self
            .config_path
            .as_deref()
            .map(|p| config::save(p, &self.config));
        self.config_error = match saved {
            Some(Err(e)) => Some(format!("Can't save the settings: {e}")),
            _ => None,
        };
    }

    /// Add the gallery in `folder`, picked with the folder picker (spec: Adding a gallery): a
    /// listed folder opens; one with library settings joins the list and opens; otherwise the
    /// Name dialog asks first. Public so the tests can stand in for the system picker.
    #[doc(hidden)]
    pub fn add_gallery_folder(&mut self, ctx: &egui::Context, folder: &Path) {
        let path = config::folder_path(folder);
        if self.config.gallery(&path).is_some() {
            return self.switch(ctx, path);
        }
        match config::load_library(&path) {
            Ok(Some(settings)) => {
                self.config.add(&path, &settings.name);
                self.switch(ctx, path);
            }
            Ok(None) => self.name_form = Some(NameForm::new(path)),
            Err(e) => self.error = Some(format!("Can't read the gallery settings: {e}")),
        }
    }

    /// Write the gallery name into the gallery's folder and the device list.
    fn set_name(&mut self, folder: &Path, name: &str) -> Result<(), String> {
        let settings = LibrarySettings {
            name: name.to_owned(),
        };
        config::save_library(folder, &settings)
            .map_err(|e| format!("Can't save the gallery name: {e}"))?;
        self.config.add(folder, name);
        self.save_config();
        Ok(())
    }

    fn poll_scan(&mut self, ctx: &egui::Context) {
        let Opening::Scanning(dir, rx) = &self.library else {
            return;
        };
        self.library = match rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => return,
            Ok(Ok(library)) => {
                // The name may have changed on another device (spec: it lives in the folder).
                if let Ok(Some(settings)) = config::load_library(library.root())
                    && settings.name != self.saved_name()
                {
                    self.config.add(library.root(), &settings.name);
                    self.name = NameInput::new(&settings.name);
                    self.save_config();
                }
                Opening::Ready(Box::new(Gallery::new(ctx, library, self.cache_dir.clone())))
            }
            Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => Opening::Missing(dir.clone()),
            Ok(Err(e)) => Opening::Failed(format!("Can't open the library: {e}")),
            Err(mpsc::TryRecvError::Disconnected) => Opening::Failed("Library scan crashed".into()),
        };
    }

    fn poll_pick(&mut self, ctx: &egui::Context) {
        let Some(folder) = self.picking.as_ref().and_then(Picking::poll) else {
            return;
        };
        self.picking = None;
        if let Some(folder) = folder {
            self.add_gallery_folder(ctx, &folder);
        }
    }

    fn pick_folder(&mut self, ctx: &egui::Context) {
        if self.picking.is_none() {
            self.picking = Some(Picking::start(ctx));
        }
    }

    fn start_import(&mut self, ctx: &egui::Context, job: Job) {
        if let Some(running) = self.import.take() {
            running.cancel();
        }
        self.error = None;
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
                None => self.error = Some(e),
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
        let has_gallery = matches!(self.library, Opening::Scanning(..) | Opening::Ready(_));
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
        if !paste || self.help.is_some() {
            return; // the cheat sheet has nothing to paste into
        }
        let text_paste = |text: String| ctx.input_mut(|i| i.events.push(Event::Paste(text)));
        let gallery = matches!(self.view, View::Gallery);
        match self.clipboard.read() {
            // Editor and settings: text into the focused input; media would replace what is
            // being edited.
            Content::Text(text) if !gallery || self.add_dialog.is_some() => text_paste(text),
            _ if !gallery || !has_gallery => {}
            Content::Empty => {}
            // Gallery: text goes to the focused input (search or the gallery name), else to the
            // search box.
            Content::Text(text) => {
                if ctx.text_edit_focused() {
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

    /// Spec: closing the cheat sheet returns to the search box with its text kept.
    fn show_help(&mut self, ctx: &egui::Context, id: Id) {
        let Some(focus) = &mut self.help else {
            return;
        };
        if header::cheat_sheet(ctx, id, std::mem::take(focus)) {
            self.help = None;
            self.focus_search = true;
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
            settings::Outcome::Changed => self.save_config(),
            settings::Outcome::Back => {
                self.view = View::Gallery;
                self.focus_search = true;
            }
        }
    }

    fn status(&self) -> Option<String> {
        if let Some(e) = self.error.as_ref().or(self.config_error.as_ref()) {
            return Some(e.clone());
        }
        if self.import.is_some() && self.add_dialog.is_none() {
            return Some("Importing…".into());
        }
        match &self.library {
            Opening::None => None,
            Opening::Missing(dir) => Some(format!("Folder not found: {}", dir.display())),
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

    /// The gallery view: the first-start screen, or the header with the grid under it.
    fn show_gallery(&mut self, ui: &mut egui::Ui, search_id: Id) {
        let focus = std::mem::take(&mut self.focus_search);
        if let Opening::None = self.library {
            if galleries::first_start(ui, focus) {
                self.pick_folder(ui.ctx());
            }
            if let Some(e) = self.error.as_ref().or(self.config_error.as_ref()) {
                ui.add_space(8.0);
                ui.colored_label(theme::ERROR, e);
            }
            return;
        }
        let saved = self.saved_name();
        let gallery = (!matches!(self.library, Opening::Missing(_))).then(|| header::Gallery {
            name: &mut self.name,
            saved_name: &saved,
            query: &mut self.query,
            search_id,
            focus_search: focus,
        });
        let dialog_open = self.add_dialog.is_some() || self.help.is_some();
        let out = header::show(ui, gallery, dialog_open);
        let mut toggle = false;
        match out.press {
            Some(Press::Add) => self.add_dialog = Some(AddDialog::new()),
            Some(Press::Help) => self.help = Some(true),
            Some(Press::Settings) => {
                self.view = View::Settings(Settings::new(&self.config));
                return;
            }
            Some(Press::Switcher) => toggle = true,
            Some(Press::SaveName(name)) => {
                if let Some(folder) = self.current().map(Path::to_owned) {
                    match self.set_name(&folder, &name) {
                        Ok(()) => self.name = NameInput::new(&name),
                        Err(e) => self.error = Some(e),
                    }
                }
            }
            None => {}
        }
        let current = self.config.last.as_deref();
        match galleries::switcher(
            &out.switcher,
            toggle,
            &self.config,
            current,
            &mut self.counts,
        ) {
            Some(SwitcherAction::Switch(folder)) => return self.switch(ui.ctx(), folder),
            Some(SwitcherAction::Remove(folder)) => self.removing = Some((folder, true)),
            Some(SwitcherAction::Add) => self.pick_folder(ui.ctx()),
            None => {}
        }
        ui.add_space(8.0);
        if let Some(status) = self.status() {
            let color = if self.error.is_some() || self.config_error.is_some() {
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
            let editor = Editor::new(ui.ctx(), gallery.library(), i, None, cache);
            self.view = View::Editor(Box::new(editor));
        }
    }

    fn show_name_form(&mut self, ctx: &egui::Context, id: Id) {
        let Some(form) = &mut self.name_form else {
            return;
        };
        match form.show(ctx, id) {
            None => {}
            Some(FormAction::Cancel) => self.name_form = None,
            Some(FormAction::Create(name)) => {
                let folder = form.folder.clone();
                match self.set_name(&folder, &name) {
                    Ok(()) => {
                        self.name_form = None;
                        self.switch(ctx, folder);
                    }
                    Err(e) => {
                        if let Some(form) = &mut self.name_form {
                            form.error = Some(e);
                        }
                    }
                }
            }
        }
    }

    /// Spec: "Remove *name* from the list? Files stay on disk." with Cancel focused.
    fn show_remove(&mut self, ctx: &egui::Context, id: Id) {
        let Some((folder, focus)) = &mut self.removing else {
            return;
        };
        let name = self
            .config
            .gallery(folder)
            .map(|g| g.name.clone())
            .unwrap_or_default();
        let text = format!("Remove {name} from the list? Files stay on disk.");
        let choice = pixel::confirm(ctx, id, &text, &["Remove", "Cancel"], std::mem::take(focus));
        match choice {
            None => {}
            Some("Remove") => {
                let folder = folder.clone();
                self.config.remove(&folder);
                self.save_config();
                self.removing = None;
            }
            Some(_) => self.removing = None,
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root.ctx().clone();
        let search_id = root.scope_id().with("search");
        self.poll_scan(&ctx);
        self.poll_pick(&ctx);
        self.clipboard_keys(&ctx, search_id);
        self.poll_import(&ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(theme::BG).inner_margin(8))
            .show(root, |ui| match self.view {
                View::Editor(_) => self.show_editor(ui),
                View::Settings(_) => {
                    self.show_settings(ui);
                    if let Some(e) = &self.config_error {
                        ui.add_space(8.0);
                        ui.colored_label(theme::ERROR, e);
                    }
                }
                View::Gallery => self.show_gallery(ui, search_id),
            });
        if matches!(self.view, View::Gallery) {
            self.show_add_dialog(&ctx, search_id.with("add"));
            self.show_help(&ctx, search_id.with("help"));
            self.show_name_form(&ctx, search_id.with("name form"));
            self.show_remove(&ctx, search_id.with("remove"));
        }
    }
}
