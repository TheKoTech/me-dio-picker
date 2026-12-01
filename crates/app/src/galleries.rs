//! Gallery management UI (docs/spec/galleries.md): the first-start screen, the folder picker,
//! the Name dialog for a new gallery, and the switcher popup.

use crate::{pixel, theme};
use eframe::egui::{
    self, Id, Key, Popup, PopupCloseBehavior, Rect, Response, Sense, SetOpenCommand, TextEdit,
    pos2, vec2,
};
use mdp_core::config::{self, Config};
use mdp_core::library;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

/// Width of the switcher popup and its rows.
const LIST_WIDTH: f32 = 280.0;

/// First start: no galleries yet. Returns true when Choose folder… is pressed.
pub fn first_start(ui: &mut egui::Ui, focus: bool) -> bool {
    ui.label("Choose a folder for your gallery");
    ui.add_space(8.0);
    let button = pixel::button(ui, "Choose folder…", true);
    if focus {
        button.request_focus();
    }
    button.clicked()
}

/// The system folder picker on a background thread, so the window keeps drawing.
pub struct Picking(mpsc::Receiver<Option<PathBuf>>);

impl Picking {
    pub fn start(ctx: &egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(rfd::FileDialog::new().pick_folder());
            ctx.request_repaint();
        });
        Self(rx)
    }

    /// `Some(None)`: cancelled.
    pub fn poll(&self) -> Option<Option<PathBuf>> {
        match self.0.try_recv() {
            Ok(folder) => Some(folder),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(None),
        }
    }
}

/// The Name dialog for a folder without library settings (spec: Adding a gallery).
pub struct NameForm {
    pub folder: PathBuf,
    name: String,
    pub error: Option<String>,
    focus: bool,
}

pub enum FormAction {
    Create(String),
    Cancel,
}

impl NameForm {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            name: config::folder_name(&folder),
            folder,
            error: None,
            focus: true,
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, id: Id) -> Option<FormAction> {
        let mut action = None;
        let modal = pixel::modal(ctx, id).show(ctx, |ui| {
            ui.set_width(320.0);
            ui.label(egui::RichText::new("New gallery").font(theme::font(theme::L)));
            ui.add_space(4.0);
            ui.colored_label(theme::DIM, self.folder.display().to_string());
            ui.add_space(8.0);
            let name = config::clean_name(&self.name).map(str::to_owned);
            pixel::row(ui, |ui| {
                pixel::text(ui, "Name", theme::DIM);
                ui.add_space(6.0);
                let edit = TextEdit::singleline(&mut self.name).return_key(None);
                let input =
                    pixel::input(ui, edit, ui.available_width()).accessible_name("Gallery name");
                if std::mem::take(&mut self.focus) {
                    input.request_focus();
                }
                if input.has_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    action = name.clone().map(FormAction::Create);
                }
            });
            ui.add_space(8.0);
            pixel::row(ui, |ui| {
                if pixel::button(ui, "Create", name.is_some()).clicked() {
                    action = name.clone().map(FormAction::Create);
                }
                ui.add_space(4.0);
                if pixel::button(ui, "Cancel", true).clicked() {
                    action = Some(FormAction::Cancel);
                }
            });
            if let Some(e) = &self.error {
                ui.add_space(4.0);
                ui.colored_label(theme::ERROR, e);
            }
        });
        if action.is_none() && modal.should_close() {
            action = Some(FormAction::Cancel); // Esc or a click beside the dialog
        }
        action
    }
}

/// Item counts for the switcher, counted on a background thread each time it opens. The last
/// counts stay shown until new ones arrive.
#[derive(Default)]
pub struct Counts {
    known: HashMap<PathBuf, usize>,
    rx: Option<mpsc::Receiver<(PathBuf, usize)>>,
}

impl Counts {
    fn start(&mut self, ctx: &egui::Context, folders: Vec<PathBuf>) {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            for folder in folders.into_iter().filter(|f| f.is_dir()) {
                let n = library::count(&folder);
                if tx.send((folder, n)).is_err() {
                    return; // the switcher opened again; a newer count runs
                }
                ctx.request_repaint();
            }
        });
        self.rx = Some(rx);
    }

    fn poll(&mut self) {
        if let Some(rx) = &self.rx {
            self.known.extend(rx.try_iter());
        }
    }
}

pub enum SwitcherAction {
    Switch(PathBuf),
    /// × on a row: ask before removing it from the list.
    Remove(PathBuf),
    Add,
}

/// The switcher popup under `button`; `toggle` opens or closes it (button click or Ctrl+O).
/// `current` is the open gallery's folder. egui moves focus with the arrow keys (spec: arrows
/// move through the list).
pub fn switcher(
    button: &Response,
    toggle: bool,
    config: &Config,
    current: Option<&Path>,
    counts: &mut Counts,
) -> Option<SwitcherAction> {
    let ctx = &button.ctx;
    let id = Popup::default_response_id(button);
    let opening = toggle && !Popup::is_id_open(ctx, id);
    if opening {
        let folders = config.galleries.iter().map(|g| g.path.clone()).collect();
        counts.start(ctx, folders);
    }
    counts.poll();
    let mut action = None;
    Popup::from_response(button)
        .id(id)
        .open_memory(toggle.then_some(SetOpenCommand::Toggle))
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .width(LIST_WIDTH)
        .show(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for gallery in &config.galleries {
                let is_current = current == Some(gallery.path.as_path());
                let found = gallery.path.is_dir();
                pixel::row(ui, |ui| {
                    let x_width = if is_current { 0.0 } else { pixel::ROW };
                    let row = list_row(
                        ui,
                        &gallery.name,
                        &gallery.path,
                        counts.known.get(&gallery.path).copied(),
                        is_current,
                        found,
                        LIST_WIDTH - x_width,
                    );
                    if opening && (is_current || current.is_none()) {
                        row.request_focus();
                    }
                    if row.clicked() && !is_current {
                        action = Some(SwitcherAction::Switch(gallery.path.clone()));
                    }
                    // Spec: not available for the current gallery.
                    let remove = format!("Remove {} from the list", gallery.name);
                    if !is_current && bare_button(ui, "×", &remove).clicked() {
                        action = Some(SwitcherAction::Remove(gallery.path.clone()));
                    }
                });
            }
            ui.add_space(4.0);
            let add = pixel::button(ui, "Add gallery…", true);
            if opening && config.galleries.is_empty() {
                add.request_focus();
            }
            if add.clicked() {
                action = Some(SwitcherAction::Add);
            }
        });
    if action.is_some() {
        Popup::close_id(ctx, id);
    }
    action
}

/// Height of a gallery row: a name line and a path line.
fn row_height() -> f32 {
    4.0 + pixel::line_height(theme::M) + pixel::line_height(theme::XS) + 4.0
}

/// One gallery in the list: its name (marked when current), then its folder and item `count`
/// (once counted) in dim text, or "Folder not found" for a missing folder, which can't be opened.
fn list_row(
    ui: &mut egui::Ui,
    name: &str,
    path: &Path,
    count: Option<usize>,
    current: bool,
    found: bool,
    width: f32,
) -> Response {
    let height = row_height();
    let sense = if found {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(width.floor(), height), sense);
    let rect = rect.round();
    let label = if current {
        format!("{name} (current)")
    } else {
        name.to_owned()
    };
    resp.widget_info(|| {
        let name = if found {
            label.clone()
        } else {
            format!("{label} (Folder not found)")
        };
        egui::WidgetInfo::labeled(egui::Role::Button, found, name)
    });
    let p = ui.painter();
    let hot = found && (resp.hovered() || resp.has_focus());
    let (ink, dim) = match (hot, found) {
        (true, _) => (theme::BG, theme::BG),
        (false, true) => (theme::ACCENT, theme::DIM),
        (false, false) => (theme::DIM, theme::DIM),
    };
    if hot {
        pixel::stepped_fill(p, rect, 3.0, theme::ACCENT);
    }
    let (second, count) = match (found, count) {
        (false, _) => ("Folder not found".to_owned(), String::new()),
        (true, None) => (path.display().to_string(), String::new()),
        (true, Some(1)) => (path.display().to_string(), " · 1 item".to_owned()),
        (true, Some(n)) => (path.display().to_string(), format!(" · {n} items")),
    };
    let text_width = rect.width() - 12.0;
    let first = pixel::truncated(ui, &label, theme::M, ink, text_width);
    // A long path is cut so the count stays visible.
    let count = pixel::truncated(ui, &count, theme::XS, dim, text_width);
    let second = pixel::truncated(ui, &second, theme::XS, dim, text_width - count.size().x);
    let x = rect.min.x + 6.0;
    let y = rect.min.y + 4.0;
    let y2 = y + pixel::line_height(theme::M);
    p.galley(pos2(x, y), first, ink);
    let count_x = x + second.size().x;
    p.galley(pos2(x, y2), second, dim);
    p.galley(pos2(count_x, y2), count, dim);
    if resp.has_focus() {
        pixel::brackets(p, rect, 4.0, theme::ACCENT);
    }
    resp
}

/// A borderless text button (`×`) named `label` for screen readers and in its tooltip, inverted
/// on hover and focus. As tall as the row, so Up and Down move between rows, not onto it.
fn bare_button(ui: &mut egui::Ui, text: &str, label: &str) -> Response {
    let size = vec2(pixel::ROW, row_height());
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let rect = Rect::from_min_size(rect.min.round(), rect.size());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let hot = resp.hovered() || resp.has_focus();
    let p = ui.painter();
    if hot {
        pixel::stepped_fill(p, rect, 3.0, theme::ACCENT);
    }
    p.text(
        pos2(rect.center().x, pixel::text_top(rect, theme::M)),
        egui::Align2::CENTER_TOP,
        text,
        theme::font(theme::M),
        if hot { theme::BG } else { theme::DIM },
    );
    if resp.has_focus() {
        pixel::brackets(p, rect, 4.0, theme::ACCENT);
    }
    resp.on_hover_text(label)
}
