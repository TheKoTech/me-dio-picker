//! The gallery header (docs/spec/gallery.md#header). Row 1: Folders, the gallery name input
//! with Save (docs/spec/galleries.md#header-name-input), the switcher and Settings; row 2: search,
//! `?` (the search syntax cheat sheet, docs/spec/gallery.md#search-syntax) and Add. Folders isn't built yet: disabled with a "Not yet" tooltip (disabled buttons aren't
//! focusable, so Tab skips it). Shortcuts: Ctrl+N Add, Ctrl+, Settings, Ctrl+O switcher.

use crate::{pixel, theme};
use eframe::egui::{self, Id, Key, Modifiers, Response, Ui};
use mdp_core::config;

const GAP: f32 = 4.0;
/// Widest the name input gets.
const NAME_WIDTH: f32 = 200.0;

pub enum Press {
    Add,
    /// The `?` button: open the cheat sheet.
    Help,
    Settings,
    /// Switcher button or Ctrl+O.
    Switcher,
    /// Save or Enter in the name input, with the new name (trimmed, not empty, changed).
    SaveName(String),
}

/// The name input group: the text as typed, reset to the saved name on Esc or when focus leaves
/// the group.
pub struct NameInput {
    pub text: String,
    had_focus: bool,
}

impl NameInput {
    pub fn new(name: &str) -> Self {
        Self {
            text: name.to_owned(),
            had_focus: false,
        }
    }
}

/// The open gallery's part of the header.
pub struct Gallery<'a> {
    pub name: &'a mut NameInput,
    /// The saved name, which Esc and focus loss bring back.
    pub saved_name: &'a str,
    pub query: &'a mut String,
    pub search_id: Id,
    pub focus_search: bool,
}

pub struct Out {
    pub press: Option<Press>,
    /// The switcher button, which its popup hangs from.
    pub switcher: Response,
}

/// Draw the header. Without a `gallery` (its folder is missing) only the switcher and Settings
/// show. `dialog_open` ignores the shortcuts while the Add dialog or the cheat sheet is open.
pub fn show(ui: &mut Ui, gallery: Option<Gallery>, dialog_open: bool) -> Out {
    let shortcut =
        |ui: &mut Ui, key| !dialog_open && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, key));
    let mut press = None;
    let mut gallery = gallery;
    let switcher = pixel::row(ui, |ui| {
        let right = GAP + pixel::button_width(ui, "▼") + GAP + pixel::button_width(ui, "Settings");
        if let Some(g) = &mut gallery {
            pixel::button(ui, "Folders", false).on_hover_text("Not yet");
            ui.add_space(GAP);
            let room = ui.available_width() - right - GAP - pixel::button_width(ui, "Save");
            press = name_group(ui, g.name, g.saved_name, room.min(NAME_WIDTH));
            ui.add_space(GAP);
        }
        let switcher = pixel::button(ui, "▼", true).on_hover_text("Galleries");
        if switcher.clicked() || shortcut(ui, Key::O) {
            press = Some(Press::Switcher);
        }
        ui.add_space(ui.available_width() - pixel::button_width(ui, "Settings"));
        if pixel::button(ui, "Settings", true).clicked() || shortcut(ui, Key::Comma) {
            press = Some(Press::Settings);
        }
        switcher
    })
    .inner;
    let Some(g) = gallery else {
        return Out { press, switcher };
    };
    ui.add_space(GAP);
    pixel::row(ui, |ui| {
        let buttons = pixel::button_width(ui, "?") + GAP + pixel::button_width(ui, "Add");
        let width = ui.available_width() - buttons - GAP;
        let edit = egui::TextEdit::singleline(g.query)
            .id(g.search_id)
            // Spec: Enter in the search box does nothing (egui would drop focus).
            .return_key(None)
            .hint_text(
                egui::RichText::new("Query")
                    .font(theme::font(theme::S))
                    .color(theme::DIM),
            );
        let search = pixel::input(ui, edit, width).accessible_name("Search");
        if g.focus_search {
            search.request_focus();
        }
        ui.add_space(GAP);
        let help = pixel::button(ui, "?", true)
            .on_hover_text("Search syntax")
            .accessible_name("Search syntax");
        if help.clicked() {
            press = Some(Press::Help);
        }
        ui.add_space(GAP);
        if pixel::button(ui, "Add", true).clicked() || shortcut(ui, Key::N) {
            press = Some(Press::Add);
        }
    });
    Out { press, switcher }
}

/// The name input and Save. Returns `SaveName` on Save or Enter.
fn name_group(ui: &mut Ui, name: &mut NameInput, saved: &str, width: f32) -> Option<Press> {
    let edit = egui::TextEdit::singleline(&mut name.text).return_key(None);
    let input = pixel::input(ui, edit, width).accessible_name("Gallery name");
    ui.add_space(GAP);
    let new_name = config::clean_name(&name.text)
        .filter(|n| *n != saved)
        .map(str::to_owned);
    let enter = input.has_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    let save = pixel::button(ui, "Save", new_name.is_some());
    let press = new_name
        .filter(|_| save.clicked() || enter)
        .map(Press::SaveName);
    // Spec: Esc anywhere in the group, or focus leaving it, resets the name. (The input drops
    // focus on Esc by itself.)
    let focused = input.has_focus() || save.has_focus();
    let esc = save.has_focus() && ui.input(|i| i.key_pressed(Key::Escape));
    if esc || (name.had_focus && !focused) {
        name.text = saved.to_owned();
    }
    name.had_focus = focused;
    press
}

/// The search syntax: one row per form, as in docs/spec/gallery.md#search-syntax.
const SYNTAX: &[(&str, &str)] = &[
    ("cat", "Name (typos allowed) or exact tag"),
    ("\"py da\"", "Exact text in the file name"),
    ("tag:cat", "Has the tag cat (or #cat)"),
    ("tag:*", "Has any tag"),
    ("name:cat", "Name only, typos allowed"),
    ("url:tenor", "Link contains tenor"),
    ("url:*", "Has a link"),
    ("https://tenor.com", "Link starts with it"),
    ("ext:gif", "Extension is gif"),
    ("type:video", "Video (or type:image)"),
    ("-cat", "Hide matches, no typos"),
    ("-tag:*", "Items without tags"),
    ("~ext:gif ~ext:mp4", "At least one of the ~ terms"),
];

/// The cheat sheet dialog. `focus` (the frame it opens) focuses Close. Returns true when it
/// closes: Close, Esc or a click beside it.
pub fn cheat_sheet(ctx: &egui::Context, id: Id, focus: bool) -> bool {
    let mut close = false;
    let modal = pixel::modal(ctx, id).show(ctx, |ui| {
        ui.label(egui::RichText::new("Search syntax").font(theme::font(theme::L)));
        ui.add_space(8.0);
        egui::Grid::new(id.with("rows"))
            .spacing([16.0, 4.0])
            .show(ui, |ui| {
                for (example, meaning) in SYNTAX {
                    ui.label(*example);
                    ui.colored_label(theme::DIM, *meaning);
                    ui.end_row();
                }
            });
        ui.add_space(8.0);
        let button = pixel::button(ui, "Close", true);
        if focus {
            button.request_focus();
        }
        close = button.clicked();
    });
    close || modal.should_close()
}
