//! The gallery header (docs/spec/gallery.md#header). Row 1: Folders, the gallery name input
//! with Save (docs/spec/galleries.md#header-name-input), the switcher and Settings; row 2: search,
//! `?` (the search syntax cheat sheet, docs/spec/gallery.md#search-syntax) and Add. Folders isn't built yet: disabled with a "Not yet" tooltip (disabled buttons aren't
//! focusable, so Tab skips it). Shortcuts: Ctrl+N Add, Ctrl+, Settings, Ctrl+O switcher.
//! The search box suggests tags for a `#` or `tag:` term (docs/spec/gallery.md#tag-suggestions).

use crate::suggest::{self, Suggestions};
use crate::{pixel, theme};
use eframe::egui::{self, Id, Key, Modifiers, Response, Ui};
use mdp_core::{config, search};
use std::ops::Range;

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
    pub suggestions: &'a mut Suggestions,
    /// Every library tag with its use count; called only while a tag term is being typed.
    pub tags: &'a dyn Fn() -> Vec<(String, usize)>,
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
        let (range, mut list) = tag_suggestions(ui.ctx(), &g);
        // Keys first, so the input doesn't see them.
        if let Some(tag) = g.suggestions.keys(ui.ctx(), &list).map(str::to_owned) {
            accept(ui.ctx(), g.search_id, g.query, range.clone(), &tag);
            list.clear();
        }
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
        if search.changed() {
            g.suggestions.changed();
        }
        if g.focus_search {
            search.request_focus();
        }
        if !list.is_empty()
            && let Some(tag) = g
                .suggestions
                .show(ui.ctx(), g.search_id, search.rect, &list)
        {
            accept(ui.ctx(), g.search_id, g.query, range, &tag);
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

/// While the search box has focus, the tag term at its cursor (its tag text's byte range) and
/// the suggestions for it.
fn tag_suggestions(ctx: &egui::Context, g: &Gallery) -> (Range<usize>, Vec<String>) {
    if g.suggestions.hidden() || !ctx.memory(|m| m.has_focus(g.search_id)) {
        return Default::default();
    }
    pixel::cursor(ctx, g.search_id, g.query)
        .and_then(|cursor| search::suggest_in_query(g.query, cursor, &(g.tags)(), suggest::MAX))
        .unwrap_or_default()
}

/// Replace the tag text at `range` of the query with `tag` and a space; the cursor goes after them.
fn accept(ctx: &egui::Context, id: Id, query: &mut String, range: Range<usize>, tag: &str) {
    let space = if query[range.end..].starts_with(char::is_whitespace) {
        ""
    } else {
        " "
    };
    query.replace_range(range.clone(), &format!("{tag}{space}"));
    let after = range.start + tag.len();
    let after = after + query[after..].chars().next().map_or(0, char::len_utf8);
    pixel::cursor_to(ctx, id, query, after);
    ctx.memory_mut(|m| m.request_focus(id));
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
