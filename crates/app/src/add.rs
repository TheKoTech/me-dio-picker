//! Adding media: the Add dialog and the background jobs that get a file, clipboard content or a
//! download ready for the editor. Spec: docs/spec/editor.md#add-dialog.

use crate::editor::Proposal;
use crate::{pixel, theme};
use eframe::egui::{self, Id};
use mdp_core::clipboard::Content;
use mdp_core::import::{self, Staged};
use mdp_core::media;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};

pub enum Job {
    File(PathBuf),
    /// Ask with the system file picker first.
    Pick,
    Clipboard(Content),
    /// Download `media`, else what the `url` page shows; the item keeps `url` as its link.
    Download {
        media: Option<String>,
        url: String,
    },
}

/// An import on a background thread. `Ok(None)`: the file picker was cancelled.
pub struct Running {
    rx: mpsc::Receiver<Result<Option<Staged>, String>>,
    cancel: Arc<AtomicBool>,
    pub downloading: bool,
    /// What a request proposes for the editor this import opens.
    pub proposal: Option<Proposal>,
}

impl Running {
    /// `allow_http`: the setting of that name, for downloads.
    pub fn start(ctx: &egui::Context, job: Job, allow_http: bool) -> Self {
        let (tx, rx) = mpsc::channel();
        let cancel = import::cancel_flag();
        let downloading = matches!(job, Job::Download { .. });
        let (flag, ctx) = (cancel.clone(), ctx.clone());
        std::thread::spawn(move || {
            let result = match job {
                Job::File(path) => import::from_file(&path).map(Some),
                Job::Pick => pick().map(|p| import::from_file(&p)).transpose(),
                Job::Clipboard(content) => {
                    import::from_clipboard(content, allow_http, &flag).map(Some)
                }
                Job::Download { media: None, url } => {
                    import::download(&url, allow_http, &flag).map(Some)
                }
                Job::Download {
                    media: Some(media),
                    url,
                } => import::download_as(&media, &url, allow_http, &flag).map(Some),
            };
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        Self {
            rx,
            cancel,
            downloading,
            proposal: None,
        }
    }

    /// The result, once there is one.
    pub fn poll(&self) -> Option<Result<Option<Staged>, String>> {
        match self.rx.try_recv() {
            Ok(result) => Some(result),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Err("Import crashed".into())),
        }
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// The system file picker: one supported file (spec), with an "All files" choice.
fn pick() -> Option<PathBuf> {
    let extensions: Vec<&str> = media::EXTENSIONS.iter().map(|(e, _)| *e).collect();
    rfd::FileDialog::new()
        .add_filter("GIFs, images and videos", &extensions)
        .add_filter("All files", &["*"])
        .pick_file()
}

/// What the dialog asks the app to do.
pub enum Action {
    Start(Job),
    /// "From clipboard": the app reads the clipboard and starts the job.
    FromClipboard,
    Cancel,
    Close,
}

/// The Add dialog: every import method in one place (spec: nothing hidden).
pub struct AddDialog {
    url: String,
    pub error: Option<String>,
    focus_first: bool,
}

impl AddDialog {
    pub fn new() -> Self {
        Self {
            url: String::new(),
            error: None,
            focus_first: true,
        }
    }

    /// Draw the dialog. `running` is the import it started, if any.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        id: Id,
        running: Option<&Running>,
    ) -> Option<Action> {
        let mut action = None;
        let busy = running.is_some();
        let modal = pixel::modal(ctx, id).show(ctx, |ui| {
            ui.set_width(320.0);
            ui.label(egui::RichText::new("Add media").font(theme::font(theme::L)));
            ui.add_space(8.0);
            pixel::row(ui, |ui| {
                if pixel::button(ui, "Choose file…", !busy).clicked() {
                    action = Some(Action::Start(Job::Pick));
                }
                ui.add_space(4.0);
                if pixel::button(ui, "From clipboard", !busy).clicked() {
                    action = Some(Action::FromClipboard);
                }
            });
            ui.add_space(4.0);
            pixel::row(ui, |ui| {
                let download_width = pixel::button_width(ui, "Download");
                let width = ui.available_width() - download_width - 4.0;
                let edit = egui::TextEdit::singleline(&mut self.url)
                    .return_key(None)
                    .hint_text("https://");
                let input = ui
                    .add_enabled_ui(!busy, |ui| pixel::input(ui, edit, width))
                    .inner
                    .accessible_name("URL");
                if std::mem::take(&mut self.focus_first) {
                    input.request_focus();
                }
                ui.add_space(4.0);
                let enter = input.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let ready = !busy && !self.url.trim().is_empty();
                if (pixel::button(ui, "Download", ready).clicked() || enter) && ready {
                    let url = self.url.trim().to_owned();
                    action = Some(Action::Start(Job::Download { media: None, url }));
                }
            });
            if let Some(running) = running {
                ui.add_space(4.0);
                pixel::row(ui, |ui| {
                    let text = if running.downloading {
                        "Downloading…"
                    } else {
                        "Importing…"
                    };
                    ui.colored_label(theme::DIM, text);
                    ui.add_space(4.0);
                    if pixel::button(ui, "Cancel", true).clicked() {
                        action = Some(Action::Cancel);
                    }
                });
            }
            if let Some(e) = &self.error {
                ui.add_space(4.0);
                ui.colored_label(theme::ERROR, e);
            }
        });
        if action.is_none() && modal.should_close() {
            action = Some(Action::Close); // Esc or a click beside the dialog
        }
        if matches!(action, Some(Action::Start(_) | Action::FromClipboard)) {
            self.error = None;
        }
        action
    }
}
