//! Top-level app state and views: the gallery (docs/spec/gallery.md) or an item's editor
//! (docs/spec/editor.md), which replaces it while open.

use crate::editor::{Editor, Outcome};
use crate::gallery::Gallery;
use crate::{pixel, theme};
use eframe::egui;
use mdp_core::clipboard::Clipboard;
use mdp_core::library::{self, Item};
use std::path::PathBuf;
use std::sync::mpsc;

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
}

impl App {
    /// `library_dir` is created when missing; `cache_dir` holds preview frames (`None` disables the cache);
    /// copy actions go to `clipboard`.
    pub fn new(
        cc: &eframe::CreationContext,
        library_dir: Option<PathBuf>,
        cache_dir: Option<PathBuf>,
        clipboard: Box<dyn Clipboard>,
    ) -> Self {
        theme::apply(&cc.egui_ctx);
        let library = match &library_dir {
            None => Library::Failed("No pictures folder found".into()),
            Some(dir) => {
                let (tx, rx) = mpsc::channel();
                let (dir, ctx) = (dir.clone(), cc.egui_ctx.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(library::open(&dir));
                    ctx.request_repaint();
                });
                Library::Scanning(rx)
            }
        };
        Self {
            query: String::new(),
            focus_search: true,
            library_dir,
            cache_dir,
            clipboard,
            library,
            editor: None,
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

    fn search_box(&mut self, ui: &mut egui::Ui) {
        let edit = egui::TextEdit::singleline(&mut self.query)
            // Spec: Enter in the search box does nothing (egui would drop focus).
            .return_key(None)
            .hint_text(egui::RichText::new("Query").color(theme::DIM));
        let search = pixel::input(ui, edit, ui.available_width()).accessible_name("Search");
        // Spec: the search box is focused when the app starts.
        if std::mem::take(&mut self.focus_search) {
            search.request_focus();
        }
    }

    fn show_editor(&mut self, ui: &mut egui::Ui) {
        let (Some(editor), Library::Ready(gallery), Some(root)) =
            (&mut self.editor, &mut self.library, &self.library_dir)
        else {
            return;
        };
        let i = editor.item();
        match editor.show(ui, gallery.items(), root) {
            Outcome::Stay => return,
            Outcome::Back => gallery.focus_item(i),
            Outcome::Saved(item) => {
                gallery.update(i, item);
                gallery.focus_item(i);
            }
            Outcome::Deleted => {
                gallery.remove(i);
                self.focus_search = true;
            }
        }
        self.editor = None;
    }

    fn status(&self) -> Option<String> {
        let dir = || {
            self.library_dir
                .as_ref()
                .map_or(String::new(), |d| d.display().to_string())
        };
        match &self.library {
            Library::Scanning(_) => Some(format!("Scanning {}", dir())),
            Library::Ready(g) if g.is_empty() => Some(format!("Library is empty: {}", dir())),
            Library::Ready(g) if g.needs_ffmpeg() => Some("Install ffmpeg to play videos".into()),
            Library::Ready(_) => None,
            Library::Failed(msg) => Some(msg.clone()),
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll_scan(root.ctx());
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(theme::BG).inner_margin(8))
            .show(root, |ui| {
                if self.editor.is_some() {
                    return self.show_editor(ui);
                }
                self.search_box(ui);
                ui.add_space(8.0);
                if let Some(status) = self.status() {
                    ui.colored_label(theme::DIM, status);
                }
                if let Library::Ready(gallery) = &mut self.library
                    && let Some(i) = gallery.show(ui, &self.query, self.clipboard.as_mut())
                {
                    let editor = Editor::new(ui.ctx(), gallery.items(), i, self.cache_dir.clone());
                    self.editor = Some(editor);
                }
            });
    }
}
