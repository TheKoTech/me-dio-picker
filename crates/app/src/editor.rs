//! The editor: a full view with one item's media and its name, folder, tags and URL inputs;
//! save, delete and leave. Edits library items and new ones being added. Spec: docs/spec/editor.md.

use crate::anim::{Anim, Clock};
use crate::{pixel, theme};
use eframe::egui::{self, Align2, Id, Key, Modifiers, Rect, Sense, TextEdit, pos2, vec2};
use mdp_core::edit::{self, Edit};
use mdp_core::import::Staged;
use mdp_core::library::{Item, Library};
use mdp_core::preview::Previews;
use mdp_core::search;
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::SystemTime;

/// Room below the media for the inputs, messages and buttons.
const FORM_HEIGHT: f32 = 200.0;
/// Width of the label column in front of the inputs.
const LABEL_WIDTH: f32 = 60.0;
/// Extra space below each form row, on top of egui's item spacing.
const ROW_GAP: f32 = 4.0;
const MAX_SUGGESTIONS: usize = 8;
/// Height of one row in the suggestion list.
const SUGGESTION: f32 = 11.0;

/// What the app does after a frame of the editor.
pub enum Outcome {
    Stay,
    Back,
    /// The edited item was saved.
    Saved,
    /// A new item was saved into the library at this index.
    Added(usize),
    Deleted,
}

#[derive(Clone, Copy, PartialEq)]
enum Dialog {
    /// Unsaved changes: Save, Discard or Keep editing.
    Leave,
    /// Leaving a new item: Discard or Keep editing.
    Discard,
    Delete,
}

/// What a request (an integration's save) proposes for the inputs; `None` keeps them. The
/// editor still needs the user's Add or Update (spec: docs/spec/integrations.md#save).
#[derive(Default)]
pub struct Proposal {
    pub name: Option<String>,
    /// Replaces the tags; an empty list clears them.
    pub tags: Option<Vec<String>>,
    /// New items only: moving an existing item isn't supported yet.
    pub folder: Option<String>,
}

/// What the editor works on.
enum Target {
    /// Index of a library item.
    Existing(usize),
    /// Media being added; nothing is in the library until Save.
    New(Staged),
}

pub struct Editor {
    target: Target,
    /// The item as opened (for a new item: what the import suggests).
    original: Item,
    /// Shown above the inputs, e.g. "Already in the library".
    note: Option<&'static str>,
    name: String,
    /// Editable for new items only (spec: moving isn't supported yet).
    folder: String,
    tags: String,
    url: String,
    /// The inputs as opened, to tell unsaved changes.
    initial: [String; 3],
    /// Every tag in the library with its use count, for suggestions.
    library_tags: Vec<(String, usize)>,
    /// Suggestion picked with the arrow keys.
    picked: Option<usize>,
    /// Esc closed the suggestions; they return when the tags text changes.
    suggestions_hidden: bool,
    dialog: Option<Dialog>,
    /// Focus the dialog's safe button on the frame it opens.
    focus_dialog: bool,
    /// Save or delete failed.
    error: Option<String>,
    focus_first_input: bool,
    media: Media,
}

/// The item's media, decoded at the size it is shown.
struct Media {
    previews: Previews,
    /// Request id and pixel size of the latest decode.
    wanted: Option<(usize, [u32; 2])>,
    anim: Option<Anim>,
    failed: bool,
    clock: Clock,
}

impl Editor {
    /// Edit library item `item`, with an optional note above the inputs.
    pub fn new(
        ctx: &egui::Context,
        library: &Library,
        item: usize,
        note: Option<&'static str>,
        cache_dir: Option<PathBuf>,
    ) -> Self {
        let original = library.items()[item].clone();
        Self::build(
            ctx,
            library,
            Target::Existing(item),
            original,
            note,
            cache_dir,
        )
    }

    /// Edit media being added, prefilled with what the import suggests.
    pub fn new_item(
        ctx: &egui::Context,
        library: &Library,
        staged: Staged,
        cache_dir: Option<PathBuf>,
    ) -> Self {
        let original = Item {
            path: staged.path.clone(),
            name: staged.name.clone(),
            folder: PathBuf::new(),
            modified: SystemTime::now(),
            size: staged.size,
            tags: Vec::new(),
            url: staged.url.clone(),
            missing: false,
        };
        Self::build(ctx, library, Target::New(staged), original, None, cache_dir)
    }

    fn build(
        ctx: &egui::Context,
        library: &Library,
        target: Target,
        original: Item,
        note: Option<&'static str>,
        cache_dir: Option<PathBuf>,
    ) -> Self {
        let tags = original.tags.join(", ");
        let url = original.url.clone().unwrap_or_default();
        Self {
            target,
            note,
            name: original.name.clone(),
            folder: original.folder.to_string_lossy().into_owned(),
            initial: [original.name.clone(), tags.clone(), url.clone()],
            tags,
            url,
            original,
            library_tags: library.tag_counts(),
            picked: None,
            suggestions_hidden: false,
            dialog: None,
            focus_dialog: false,
            error: None,
            focus_first_input: true,
            media: Media::new(ctx, cache_dir),
        }
    }

    /// Fill in what a request proposes; the inputs differ from the item, so leaving asks first.
    pub fn propose(&mut self, proposal: Proposal) {
        if let Some(name) = proposal.name {
            self.name = name;
        }
        if let Some(tags) = proposal.tags {
            self.tags = tags.join(", ");
        }
        if let (Some(folder), Target::New(_)) = (proposal.folder, &self.target) {
            self.folder = folder;
        }
    }

    /// The window was reopened with `ctx`: textures of the old one are gone, so decode again.
    pub fn attach(&mut self, ctx: &egui::Context, cache_dir: Option<PathBuf>) {
        self.media = Media::new(ctx, cache_dir);
        self.focus_first_input = true;
    }

    /// Index of the edited library item; `None` for a new item.
    pub fn item(&self) -> Option<usize> {
        match self.target {
            Target::Existing(i) => Some(i),
            Target::New(_) => None,
        }
    }

    fn dirty(&self) -> bool {
        [&self.name, &self.tags, &self.url] != self.initial.each_ref()
    }

    pub fn show(&mut self, ui: &mut egui::Ui, library: &mut Library) -> Outcome {
        let ctx = ui.ctx().clone();
        let tags_id = ui.scope_id().with("tags");
        let suggestions = self.suggestions(&ctx, tags_id);
        // Keys first, so the text inputs don't see them.
        if self.dialog.is_none() {
            let mut save = ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S));
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                // Spec: Esc closes the topmost overlay first.
                if suggestions.is_empty() {
                    return self.leave();
                }
                self.suggestions_hidden = true;
            }
            self.suggestion_keys(&ctx, tags_id, &suggestions);
            // Spec: Enter in an input saves, like a web form (a picked suggestion took it above).
            save |= ctx.text_edit_focused() // not a button: Enter presses those
                && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
            // A blocked save still draws the form: a widget left undrawn loses its focus.
            if save {
                let outcome = self.save(library);
                if !matches!(outcome, Outcome::Stay) {
                    return outcome;
                }
            }
        }

        if pixel::button(ui, "Back", true).clicked() {
            return self.leave();
        }
        ui.add_space(8.0);
        let area = Rect::from_min_size(
            ui.cursor().min.round(),
            vec2(
                ui.available_width().floor(),
                (ui.available_height() - FORM_HEIGHT).max(32.0).floor(),
            ),
        );
        self.media.show(ui, &self.original, area);
        ui.advance_cursor_after_rect(area);
        ui.add_space(8.0);

        let mut outcome = self.form(ui, library, tags_id, &suggestions);
        if self.dialog.is_some() {
            outcome = self.dialog(&ctx, tags_id, library);
        }
        outcome
    }

    fn leave(&mut self) -> Outcome {
        // Spec: leaving a new item always asks, even without changes.
        let dialog = match self.target {
            Target::New(_) => Some(Dialog::Discard),
            Target::Existing(_) => self.dirty().then_some(Dialog::Leave),
        };
        if let Some(dialog) = dialog {
            self.dialog = Some(dialog);
            self.focus_dialog = true;
            Outcome::Stay
        } else {
            Outcome::Back
        }
    }

    /// Why the typed name can't be saved, if it can't.
    fn name_error(&self, library: &Library) -> Option<&'static str> {
        let name = self.name.trim();
        match self.target {
            Target::Existing(i) => (name != self.original.name)
                .then(|| library.name_error(name, &self.original.folder, Some(i)))
                .flatten(),
            Target::New(_) => {
                let folder = edit::folder_path(&self.folder);
                library.name_error(name, &folder, None)
            }
        }
    }

    fn folder_error(&self) -> Option<String> {
        match self.target {
            Target::New(_) => edit::folder_error(&self.folder),
            Target::Existing(_) => None,
        }
    }

    /// The edit as typed, or `None` while an input is invalid.
    fn edit(&self, library: &Library) -> Option<Edit> {
        let name_ok = self.name_error(library).is_none() && self.folder_error().is_none();
        Some(Edit {
            name: name_ok.then(|| self.name.trim().to_owned())?,
            tags: edit::parse_tags(&self.tags),
            url: edit::parse_url(&self.url).ok()?,
        })
    }

    fn save(&mut self, library: &mut Library) -> Outcome {
        let Some(edit) = self.edit(library) else {
            return Outcome::Stay; // the inputs already show why
        };
        let saved = match &self.target {
            Target::Existing(i) => library.save(*i, &edit).map(|()| Outcome::Saved),
            Target::New(staged) => library.add(staged, &self.folder, &edit).map(Outcome::Added),
        };
        match saved {
            Ok(outcome) => outcome,
            Err(e) => {
                self.error = Some(e);
                Outcome::Stay
            }
        }
    }

    fn form(
        &mut self,
        ui: &mut egui::Ui,
        library: &mut Library,
        tags_id: Id,
        suggestions: &[String],
    ) -> Outcome {
        let focus_first = std::mem::take(&mut self.focus_first_input);
        let missing = self.original.missing;
        let new = matches!(self.target, Target::New(_));
        // Spec: the heading says whether this adds a new item or edits an existing one.
        pixel::row(ui, |ui| {
            let title = if new { "Add media" } else { "Edit media" };
            ui.label(egui::RichText::new(title).font(theme::font(theme::L)));
            if let Some(note) = self.note {
                ui.add_space(8.0);
                ui.colored_label(theme::ACCENT, note);
            }
        });
        ui.add_space(4.0);

        let ext = self
            .original
            .path
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        row(ui, "Name", None, |ui| {
            let ext_width = ui
                .painter()
                .layout_no_wrap(ext.clone(), theme::font(theme::S), theme::DIM)
                .size()
                .x;
            let width = ui.available_width() - ext_width.ceil() - 4.0;
            // A missing file can't be renamed (spec).
            let resp = ui
                .add_enabled_ui(!missing, |ui| {
                    pixel::input(ui, single(&mut self.name), width)
                })
                .inner
                .accessible_name("Name");
            if focus_first && !missing {
                resp.request_focus();
            }
            ui.add_space(4.0);
            // Painted, so it lines up with the input's text.
            let (rect, _) =
                ui.allocate_exact_size(vec2(ext_width.ceil(), pixel::ROW), Sense::hover());
            let at = pos2(rect.min.x.round(), pixel::text_top(rect.round(), theme::S));
            ui.painter().text(
                at,
                Align2::LEFT_TOP,
                &ext,
                theme::font(theme::S),
                theme::DIM,
            );
        });
        if let Some(e) = self.name_error(library) {
            message(ui, e, theme::ERROR);
        }

        row(ui, "Folder", Some(pixel::folder_icon()), |ui| {
            // Spec: moving existing items isn't supported yet.
            ui.add_enabled_ui(new, |ui| {
                let edit = single(&mut self.folder).hint_text("Library root");
                pixel::input(ui, edit, ui.available_width()).accessible_name("Folder");
            });
        });
        match self.folder_error() {
            Some(e) => message(ui, &e, theme::ERROR),
            None if new
                && !library
                    .root()
                    .join(edit::folder_path(&self.folder))
                    .is_dir() =>
            {
                message(
                    ui,
                    "Folder doesn't exist. Will be created on save.",
                    theme::DIM,
                )
            }
            None => {}
        }

        let mut tags_rect = None;
        row(ui, "Tags", Some(pixel::tag_icon()), |ui| {
            let edit = single(&mut self.tags).id(tags_id).hint_text("cat, funny");
            let resp = pixel::input(ui, edit, ui.available_width()).accessible_name("Tags");
            if resp.changed() {
                self.suggestions_hidden = false;
                self.picked = None;
            }
            if focus_first && missing {
                resp.request_focus();
            }
            tags_rect = Some(resp.rect);
        });

        row(ui, "URL", None, |ui| {
            let edit = single(&mut self.url).hint_text("https://");
            pixel::input(ui, edit, ui.available_width()).accessible_name("URL");
        });
        if let Err(e) = edit::parse_url(&self.url) {
            message(ui, e, theme::ERROR);
        }
        if let Some(e) = &self.error {
            message(ui, e, theme::ERROR);
        }

        ui.add_space(4.0);
        let mut outcome = Outcome::Stay;
        pixel::row(ui, |ui| {
            let valid = self.edit(library).is_some();
            if pixel::button(ui, if new { "Add" } else { "Update" }, valid).clicked() {
                outcome = self.save(library);
            }
            ui.add_space(4.0);
            if !new && pixel::button(ui, "Delete", true).clicked() {
                self.dialog = Some(Dialog::Delete);
                self.focus_dialog = true;
            }
        });

        if let Some(rect) = tags_rect
            && !suggestions.is_empty()
            && let Some(tag) = self.suggestion_list(ui.ctx(), tags_id, rect, suggestions)
        {
            self.accept(ui.ctx(), tags_id, &tag);
        }
        outcome
    }

    /// Suggestions for the tag being typed (after the last comma), while the tags input has focus.
    fn suggestions(&self, ctx: &egui::Context, tags_id: Id) -> Vec<String> {
        if self.suggestions_hidden || !ctx.memory(|m| m.has_focus(tags_id)) {
            return Vec::new();
        }
        let (done, typing) = self.tags.rsplit_once(',').unwrap_or(("", &self.tags));
        let mut skip = edit::parse_tags(done);
        // Spec: tags already on the item aren't suggested; the one being typed may complete.
        let typed = edit::parse_tags(typing);
        skip.retain(|t| !typed.contains(t));
        search::suggest(typing, &self.library_tags, &skip, MAX_SUGGESTIONS)
    }

    /// Arrows pick a suggestion; Enter or Tab accepts the picked one.
    fn suggestion_keys(&mut self, ctx: &egui::Context, tags_id: Id, suggestions: &[String]) {
        if suggestions.is_empty() {
            self.picked = None;
            return;
        }
        let last = suggestions.len() - 1;
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
            self.picked = Some(self.picked.map_or(0, |p| (p + 1).min(last)));
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp)) {
            self.picked = self.picked.and_then(|p| p.checked_sub(1));
        }
        let Some(p) = self.picked.filter(|&p| p <= last) else {
            return;
        };
        let accept = ctx.input_mut(|i| {
            i.consume_key(Modifiers::NONE, Key::Enter) || i.consume_key(Modifiers::NONE, Key::Tab)
        });
        if accept {
            self.accept(ctx, tags_id, &suggestions[p]);
        }
    }

    /// Replace the tag being typed with `tag`, ready for the next one.
    fn accept(&mut self, ctx: &egui::Context, tags_id: Id, tag: &str) {
        let done = self.tags.rsplit_once(',').map_or("", |(done, _)| done);
        self.tags = if done.trim().is_empty() {
            format!("{tag}, ")
        } else {
            format!("{done}, {tag}, ")
        };
        self.picked = None;
        pixel::cursor_to_end(ctx, tags_id, &self.tags);
        ctx.memory_mut(|m| m.request_focus(tags_id));
    }

    /// The suggestion list under the tags input. Returns a clicked suggestion.
    fn suggestion_list(
        &self,
        ctx: &egui::Context,
        tags_id: Id,
        input: Rect,
        suggestions: &[String],
    ) -> Option<String> {
        let frame = Rect::from_min_size(
            pos2(input.min.x - 6.0, input.max.y + 4.0),
            vec2(
                input.width() + 12.0,
                SUGGESTION * suggestions.len() as f32 + 4.0,
            ),
        );
        let mut clicked = None;
        egui::Area::new(tags_id.with("suggestions"))
            .order(egui::Order::Foreground)
            .fixed_pos(frame.min)
            .show(ctx, |ui| {
                let p = ui.painter();
                pixel::stepped_fill(p, frame, 2.0, theme::BG);
                pixel::stepped_frame(p, frame, 2.0, theme::ACCENT);
                for (n, tag) in suggestions.iter().enumerate() {
                    let rect = Rect::from_min_size(
                        frame.min + vec2(2.0, 2.0 + SUGGESTION * n as f32),
                        vec2(frame.width() - 4.0, SUGGESTION),
                    );
                    let resp = ui.interact(rect, tags_id.with(n), Sense::CLICK);
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ListItem, true, tag));
                    let hot = resp.hovered() || self.picked == Some(n);
                    if hot {
                        ui.painter().rect_filled(rect, 0.0, theme::ACCENT);
                    }
                    let color = if hot { theme::BG } else { theme::ACCENT };
                    ui.painter().text(
                        pos2(rect.min.x + 4.0, pixel::text_top(rect, theme::M)),
                        Align2::LEFT_TOP,
                        tag,
                        theme::font(theme::M),
                        color,
                    );
                    if resp.clicked() {
                        clicked = Some(tag.clone());
                    }
                }
            });
        clicked
    }

    /// `id` is any id unique to the editor.
    fn dialog(&mut self, ctx: &egui::Context, id: Id, library: &mut Library) -> Outcome {
        let Some(dialog) = self.dialog else {
            return Outcome::Stay;
        };
        let focus = std::mem::take(&mut self.focus_dialog);
        let (text, buttons): (String, &[&str]) = match dialog {
            Dialog::Leave => (
                "Save changes before leaving?".into(),
                &["Save", "Discard", "Keep editing"],
            ),
            Dialog::Discard => (
                "Discard this new item?".into(),
                &["Discard", "Keep editing"],
            ),
            Dialog::Delete => (
                format!("Delete {} permanently?", self.original.name),
                &["Delete", "Cancel"],
            ),
        };
        // Spec: the safe choice (last) has focus, so a stray Enter changes nothing.
        let choice = pixel::confirm(ctx, id.with("dialog"), &text, buttons, focus);
        let Some(choice) = choice else {
            return Outcome::Stay;
        };
        self.dialog = None;
        match choice {
            "Save" => self.save(library),
            "Discard" => Outcome::Back,
            "Delete" => {
                let Target::Existing(i) = self.target else {
                    return Outcome::Stay; // new items have no Delete button
                };
                match library.delete(i) {
                    Ok(()) => Outcome::Deleted,
                    Err(e) => {
                        self.error = Some(e);
                        Outcome::Stay
                    }
                }
            }
            _ => Outcome::Stay,
        }
    }
}

impl Media {
    fn new(ctx: &egui::Context, cache_dir: Option<PathBuf>) -> Self {
        let ctx = ctx.clone();
        Self {
            previews: Previews::new(cache_dir, move || ctx.request_repaint()),
            wanted: None,
            anim: None,
            failed: false,
            clock: Clock::new(),
        }
    }

    /// Draw the media in `area`, scaled to fit and keeping its shape. Smaller media grows by
    /// whole steps, so pixels stay sharp.
    fn show(&mut self, ui: &egui::Ui, item: &Item, area: Rect) {
        let p = ui.painter();
        let placeholder = |text: &str| pixel::placeholder(p, area, 3.0, text);
        if item.missing {
            return placeholder("missing image");
        }
        let Some([w, h]) = item.size.filter(|[w, h]| *w > 0 && *h > 0) else {
            return placeholder("?");
        };
        let ppp = ui.ctx().pixels_per_point();
        let fit = (area.width() * ppp / w as f32).min(area.height() * ppp / h as f32);
        let (decode, shown) = if fit >= 1.0 {
            let k = fit.floor() as u32;
            ([w, h], [w * k, h * k])
        } else {
            let size = [
                ((w as f32 * fit) as u32).max(1),
                ((h as f32 * fit) as u32).max(1),
            ];
            (size, size)
        };
        if self.wanted.is_none_or(|(_, size)| size != decode) {
            let id = self.wanted.map_or(0, |(id, _)| id + 1);
            self.previews.set_wanted(HashSet::from([id]));
            self.previews
                .request(id, item.path.clone(), decode[0], decode[1]);
            self.wanted = Some((id, decode));
        }
        while let Some(loaded) = self.previews.try_recv() {
            if Some(loaded.id) == self.wanted.map(|(id, _)| id) {
                let frames = loaded.frames.filter(|f| !f.is_empty());
                self.failed = frames.is_none();
                self.anim = frames.map(|f| Anim::upload(ui.ctx(), "editor", f));
            }
        }
        if self.failed {
            return placeholder("?");
        }
        let size = vec2(shown[0] as f32, shown[1] as f32) / ppp;
        let rect = Rect::from_center_size(area.center(), size);
        let rect = Rect::from_min_size(rect.min.round(), size);
        let Some(anim) = &self.anim else {
            return pixel::stepped_frame(p, rect, 3.0, theme::DIM); // decoding
        };
        let (now, playing) = self.clock.tick(ui.input(|i| i.focused));
        let (texture, until_next) = anim.frame_at(now);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        p.image(texture.id(), rect, uv, egui::Color32::WHITE);
        if let Some(after) = until_next.filter(|_| playing) {
            ui.ctx().request_repaint_after(after);
        }
    }
}

/// A form row: icon and label, then the input `add` draws.
fn row(
    ui: &mut egui::Ui,
    label: &str,
    icon: Option<egui::ImageSource<'static>>,
    add: impl FnOnce(&mut egui::Ui),
) {
    pixel::row(ui, |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(LABEL_WIDTH, pixel::ROW), Sense::hover());
        let rect = rect.round();
        let y = pixel::text_top(rect, theme::M);
        if let Some(icon) = icon {
            let icon_rect = Rect::from_min_size(
                pos2(rect.min.x, pixel::icon_top(y, theme::M)),
                vec2(pixel::ICON, pixel::ICON),
            );
            pixel::icon(ui, icon, icon_rect, theme::DIM);
        }
        ui.painter().text(
            pos2(rect.min.x + 11.0, y),
            Align2::LEFT_TOP,
            label,
            theme::font(theme::M),
            theme::DIM,
        );
        add(ui);
    });
    ui.add_space(ROW_GAP);
}

/// Inline message under an input: validation errors, failures, notes.
/// Moves into the gap `row` leaves below its input, so the message sits closer to its own input
/// than to the next row (spacing rule, docs/spec/README.md#general-ui-rules).
fn message(ui: &mut egui::Ui, text: &str, color: egui::Color32) {
    ui.add_space(-ROW_GAP);
    pixel::row(ui, |ui| {
        ui.add_space(LABEL_WIDTH);
        ui.colored_label(color, text);
    });
    ui.add_space(ROW_GAP);
}

fn single(text: &mut String) -> TextEdit<'_> {
    // Enter would drop focus; the editor handles it (save, or accept a suggestion).
    TextEdit::singleline(text).return_key(None)
}
