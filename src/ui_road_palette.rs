//! A colour button whose popup also keeps colour bookmarks, for the road blocks' marking
//! colours and the hand drawing board's pen. The bookmarks live in the map's own
//! `openMapper\road_palette.json`, which anyone may edit by hand.
//!
//! The data half (`load`, `add`, `remove`) knows nothing of egui. Entries it cannot read are
//! left out of the list but are written back untouched, and a file that is not JSON at all
//! is never written over.

use std::hash::Hash;
use std::path::{Path, PathBuf};

use egui::color_picker::{color_picker_color32, Alpha};
use egui::{Color32, Sense, Stroke, Vec2};
use serde_json::{json, Value};

use crate::i18n::tr;

#[derive(Debug, Clone, PartialEq)]
pub struct Bookmark {
    pub name: String,
    pub color: [u8; 3],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddResult {
    Added,
    AlreadyThere,
}

/// The file as read: every entry of `bookmarks` as it stands, readable or not, and any other
/// key of the file, so a write puts back everything that was not changed.
#[derive(Debug, Clone, PartialEq)]
pub struct Palette {
    root: Value,
}

impl Default for Palette {
    fn default() -> Self {
        Palette { root: json!({ "bookmarks": [] }) }
    }
}

pub fn palette_path(map_dir: &Path) -> PathBuf {
    map_dir.join("openMapper").join("road_palette.json")
}

/// `#RRGGBB`, upper case.
pub fn hex(color: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", color[0], color[1], color[2])
}

/// `#rrggbb` or `RRGGBB`, either case.
pub fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let s = s.trim();
    let s = s.strip_prefix('#').unwrap_or(s);
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

fn entry_color(entry: &Value) -> Option<[u8; 3]> {
    parse_hex(entry.get("color")?.as_str()?)
}

impl Palette {
    fn entries(&self) -> &[Value] {
        self.root.get("bookmarks").and_then(Value::as_array).map_or(&[], Vec::as_slice)
    }

    fn entries_mut(&mut self) -> &mut Vec<Value> {
        let object = self.root.as_object_mut().expect("checked when read");
        let list = object.entry("bookmarks").or_insert_with(|| json!([]));
        list.as_array_mut().expect("checked when read")
    }

    /// The readable bookmarks, in the file's order.
    pub fn bookmarks(&self) -> Vec<Bookmark> {
        self.entries()
            .iter()
            .filter_map(|e| {
                let color = entry_color(e)?;
                let name = e.get("name").and_then(Value::as_str).map_or_else(|| hex(color), str::to_string);
                Some(Bookmark { name, color })
            })
            .collect()
    }
}

pub fn load(path: &Path) -> Result<Palette, String> {
    let text = match std::fs::read(path) {
        Ok(bytes) => String::from_utf8(bytes).map_err(|e| e.to_string())?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Palette::default()),
        Err(e) => return Err(e.to_string()),
    };
    let root: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    let Some(object) = root.as_object() else {
        return Err("the file is not a JSON object".into());
    };
    if object.get("bookmarks").is_some_and(|b| !b.is_array()) {
        return Err("\"bookmarks\" is not a list".into());
    }
    Ok(Palette { root })
}

fn save(path: &Path, palette: &Palette) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(&palette.root).map_err(|e| e.to_string())?;
    crate::doc::safe::write_atomic(path, text.as_bytes()).map_err(|e| e.to_string())
}

/// Bookmark `color` under its hex as name, unless a bookmark of that colour is there.
pub fn add(path: &Path, color: [u8; 3]) -> Result<AddResult, String> {
    let mut palette = load(path)?;
    if palette.entries().iter().any(|e| entry_color(e) == Some(color)) {
        return Ok(AddResult::AlreadyThere);
    }
    let name = hex(color);
    palette.entries_mut().push(json!({ "name": name, "color": name }));
    save(path, &palette)?;
    log::info!("road palette: added {name} ({name}) to {}", path.display());
    Ok(AddResult::Added)
}

/// Delete the bookmark of `color`; whether there was one.
pub fn remove(path: &Path, color: [u8; 3]) -> Result<bool, String> {
    let mut palette = load(path)?;
    let Some(at) = palette.entries().iter().position(|e| entry_color(e) == Some(color)) else {
        return Ok(false);
    };
    let gone = palette.entries_mut().remove(at);
    save(path, &palette)?;
    log::info!(
        "road palette: removed {} ({}) from {}",
        gone.get("name").and_then(Value::as_str).unwrap_or_default(),
        gone.get("color").and_then(Value::as_str).unwrap_or_default(),
        path.display()
    );
    Ok(true)
}

/// What the open popup shows, read once when it opened.
#[derive(Clone)]
struct Open {
    palette: Result<Palette, String>,
    notice: Option<String>,
}

impl Default for Open {
    fn default() -> Self {
        Open { palette: Ok(Palette::default()), notice: None }
    }
}

fn read(path: Option<&Path>) -> Option<Result<Palette, String>> {
    let path = path?;
    let palette = load(path);
    if let Err(e) = &palette {
        log::warn!("road palette: {} cannot be read: {e}", path.display());
    }
    Some(palette)
}

/// A colour button for `color`. Its popup is egui's own colour picker, with the map's
/// bookmarks below it (none without a map: `map_dir` is `None`).
pub fn color_button(ui: &mut egui::Ui, id_salt: impl std::hash::Hash, color: &mut [u8; 3], map_dir: Option<&Path>) -> egui::Response {
    // (egui's own id salts must be Debug; any Hash will do here)
    let salt = {
        use std::hash::Hasher;
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        id_salt.hash(&mut hasher);
        hasher.finish()
    };
    let id = ui.make_persistent_id(salt);
    let popup_id = id.with("popup");
    let state_id = id.with("bookmarks");
    let open = egui::Popup::is_id_open(ui.ctx(), popup_id);

    let (rect, mut response) = ui.allocate_exact_size(ui.spacing().interact_size, Sense::click());
    if ui.is_rect_visible(rect) {
        let visuals = if open { &ui.visuals().widgets.open } else { ui.style().interact(&response) };
        let rect = rect.expand(visuals.expansion);
        ui.painter().rect_filled(rect.shrink(1.0), 0.0, Color32::from_rgb(color[0], color[1], color[2]));
        ui.painter().rect_stroke(rect, visuals.corner_radius.at_most(2), (1.0, visuals.bg_fill), egui::StrokeKind::Inside);
    }
    let path = map_dir.map(palette_path);
    let shown = egui::Popup::menu(&response)
        .id(popup_id)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.spacing_mut().slider_width = 275.0;
            let mut c = Color32::from_rgb(color[0], color[1], color[2]);
            if color_picker_color32(ui, &mut c, Alpha::Opaque) {
                *color = [c.r(), c.g(), c.b()];
                response.mark_changed();
            }
            ui.separator();
            // (read once, as the popup opens)
            let mut state = ui.data_mut(|d| d.get_temp::<Open>(state_id)).unwrap_or_else(|| Open {
                palette: read(path.as_deref()).unwrap_or_else(|| Ok(Palette::default())),
                notice: None,
            });
            if bookmarks_ui(ui, &mut state, path.as_deref(), color) {
                response.mark_changed();
            }
            ui.data_mut(|d| d.insert_temp(state_id, state));
        });
    if shown.is_none() {
        ui.data_mut(|d| d.remove_temp::<Open>(state_id));
    }
    response
}

fn bookmarks_ui(ui: &mut egui::Ui, state: &mut Open, path: Option<&Path>, color: &mut [u8; 3]) -> bool {
    let mut changed = false;
    let Some(path) = path else {
        ui.label(tr("Bookmarks are available with a map open", "Закладки доступны при открытой карте"));
        return false;
    };
    let writable = state.palette.is_ok();
    if let Err(e) = &state.palette {
        ui.colored_label(Color32::RED, tr("road_palette.json cannot be read: {}", "road_palette.json не читается: {}").replace("{}", e));
    }
    if ui.add_enabled(writable, egui::Button::new(tr("Bookmark this colour", "В закладки"))).clicked() {
        match add(path, *color) {
            Ok(AddResult::Added) => state.notice = None,
            Ok(AddResult::AlreadyThere) => state.notice = Some(tr("Already bookmarked", "Уже в закладках").into()),
            Err(e) => state.palette = Err(e),
        }
        // (the file may also have changed outside: show it as it is now)
        state.palette = load(path);
    }
    if let Some(notice) = &state.notice {
        ui.label(egui::RichText::new(notice).small());
    }
    let Ok(palette) = &state.palette else { return false };
    let mut delete = None;
    ui.horizontal_wrapped(|ui| {
        for bookmark in palette.bookmarks() {
            let c = bookmark.color;
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
            ui.painter().rect_filled(r, 3.0, Color32::from_rgb(c[0], c[1], c[2]));
            if *color == c {
                ui.painter().rect_stroke(r, 3.0, Stroke::new(2.0, Color32::WHITE), egui::StrokeKind::Outside);
            }
            let label = if bookmark.name == hex(c) { bookmark.name.clone() } else { format!("{} ({})", bookmark.name, hex(c)) };
            let resp = resp.on_hover_text(label);
            if resp.clicked() {
                *color = c;
                changed = true;
            } else if resp.secondary_clicked() {
                delete = Some(c);
            }
        }
    });
    if let Some(c) = delete {
        if let Err(e) = remove(path, c) {
            state.palette = Err(e);
        } else {
            state.palette = load(path);
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("om-road-palette-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    const GREY: [u8; 3] = [0xC4, 0xC5, 0xC6];

    #[test]
    fn a_missing_file_is_empty_and_the_first_add_makes_it() {
        let map = dir("first");
        let path = palette_path(&map);
        assert_eq!(load(&path).unwrap().bookmarks(), vec![]);
        assert!(!map.join("openMapper").exists());
        assert_eq!(add(&path, GREY), Ok(AddResult::Added));
        let value: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(value, json!({ "bookmarks": [{ "name": "#C4C5C6", "color": "#C4C5C6" }] }));
    }

    #[test]
    fn adding_the_same_colour_changes_nothing() {
        let map = dir("again");
        let path = palette_path(&map);
        add(&path, GREY).unwrap();
        let named = std::fs::read_to_string(&path).unwrap().replacen("\"name\": \"#C4C5C6\"", "\"name\": \"車道線白\"", 1);
        std::fs::write(&path, &named).unwrap();
        assert_eq!(add(&path, GREY), Ok(AddResult::AlreadyThere));
        assert_eq!(std::fs::read(&path).unwrap(), named.as_bytes());
        // (the hex in another case is the same colour)
        std::fs::write(&path, named.replace("#C4C5C6", "#c4c5c6")).unwrap();
        let before = std::fs::read(&path).unwrap();
        assert_eq!(add(&path, GREY), Ok(AddResult::AlreadyThere));
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }

    #[test]
    fn a_name_edited_outside_is_read_back() {
        let map = dir("rename");
        let path = palette_path(&map);
        add(&path, [255, 255, 255]).unwrap();
        let text = std::fs::read_to_string(&path).unwrap().replacen("\"name\": \"#FFFFFF\"", "\"name\": \"車道線白\"", 1);
        std::fs::write(&path, text).unwrap();
        assert_eq!(load(&path).unwrap().bookmarks(), vec![Bookmark { name: "車道線白".into(), color: [255, 255, 255] }]);
    }

    #[test]
    fn remove_takes_out_only_that_colour() {
        let map = dir("remove");
        let path = palette_path(&map);
        for c in [[1, 2, 3], GREY, [9, 9, 9]] {
            add(&path, c).unwrap();
        }
        assert_eq!(remove(&path, GREY), Ok(true));
        assert_eq!(remove(&path, GREY), Ok(false));
        let colors: Vec<_> = load(&path).unwrap().bookmarks().into_iter().map(|b| b.color).collect();
        assert_eq!(colors, vec![[1, 2, 3], [9, 9, 9]]);
    }

    #[test]
    fn an_unreadable_entry_is_hidden_but_kept() {
        let map = dir("keep");
        let path = palette_path(&map);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r##"{"bookmarks":[{"name":"odd","color":"not a colour"}],"note":"mine"}"##).unwrap();
        assert_eq!(load(&path).unwrap().bookmarks(), vec![]);
        add(&path, GREY).unwrap();
        let value: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(value["bookmarks"][0], json!({ "name": "odd", "color": "not a colour" }));
        assert_eq!(value["bookmarks"][1]["color"], "#C4C5C6");
        assert_eq!(value["note"], "mine");
        assert_eq!(remove(&path, GREY), Ok(true));
        let value: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(value["bookmarks"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn a_broken_file_is_never_written_over() {
        let map = dir("broken");
        let path = palette_path(&map);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        for text in ["{ \"bookmarks\": [", "[1, 2]", "{\"bookmarks\": 3}"] {
            std::fs::write(&path, text).unwrap();
            assert!(load(&path).is_err(), "{text}");
            assert!(add(&path, GREY).is_err());
            assert!(remove(&path, GREY).is_err());
            assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        }
    }

    #[test]
    fn hex_is_read_in_either_case_and_checked() {
        assert_eq!(parse_hex("#c4c5c6"), Some(GREY));
        assert_eq!(parse_hex("C4C5C6"), Some(GREY));
        assert_eq!(parse_hex("#C4C5"), None);
        assert_eq!(parse_hex("#GGGGGG"), None);
        assert_eq!(hex(GREY), "#C4C5C6");
    }
}
