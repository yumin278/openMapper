//! The asset browser, as Unity's Project window: floating or docked under the view, with the folders
//! of scenery objects and spline types on the left and their pictures in a grid on the
//! right. Search, a filter by kind, the size of the pictures; a click shows an asset's facts
//! and what can be done with it, a double click puts it to use, and a picture dragged into
//! the view places the object where it is let go.

use std::collections::{BTreeMap, HashMap};

use egui::{CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Vec2};

use crate::editor::{Editor, Sample, Tool};
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::library::{Asset, Category, Kind, Library};
use crate::render::Thumb;
use crate::ui::Action;
use crate::theme::pal;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Show {
    All,
    Objects,
    Splines,
    Textures,
}

/// What the panel works out from the library, the search and the folder, kept until one of
/// them changes (the library is thousands of assets: not to be sorted again every frame).
struct Cache {
    key: u64,
    /// Per kind: its folders, each with its asset count and its subfolders.
    tree: Vec<(Kind, Vec<(String, usize, Vec<(String, usize)>)>)>,
    /// The folders of the textures, the same way.
    tex_tree: Vec<(String, usize, Vec<(String, usize)>)>,
    /// The assets shown (indices into the library), or the textures shown (into the files).
    items: Vec<usize>,
}

/// A folder path as (its top folder, the rest).
fn split_folder(d: &str) -> (String, String) {
    d.split_once('\\').map(|(t, r)| (t.to_string(), r.to_string())).unwrap_or((d.to_string(), String::new()))
}

fn tree_of<'a>(dirs: impl Iterator<Item = &'a str>) -> Vec<(String, usize, Vec<(String, usize)>)> {
    let mut tree: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    for d in dirs {
        let (top, rest) = split_folder(d);
        *tree.entry(top).or_default().entry(rest).or_default() += 1;
    }
    tree.into_iter().map(|(t, subs)| (t, subs.values().sum(), subs.into_iter().filter(|(s, _)| !s.is_empty()).collect())).collect()
}

/// The folder a texture file lies in.
fn tex_dir(rel: &str) -> &str {
    rel.rsplit_once('\\').map(|r| r.0).unwrap_or("")
}

pub struct AssetBrowser {
    pub open: bool,
    layout: Option<crate::install::AssetsLayout>,
    search: String,
    show: Show,
    /// The folder shown: (objects or splines, its path below `Sceneryobjects` / `Splines`);
    /// None: everything.
    folder: Option<(Kind, String)>,
    size: f32,
    picked: Option<String>,
    /// A picture being dragged towards the view.
    pub dragging: Option<String>,
    confirm_delete: Option<String>,
    /// The name being typed for the picked object (its path, and the text so far): written
    /// only when the button is pressed or Enter is, never while it is typed.
    rename: Option<(String, String)>,
    /// The texture folder shown (None: all) and the texture picked.
    tex_folder: Option<String>,
    tex_picked: Option<String>,
    cache: Option<Cache>,
}

impl Default for AssetBrowser {
    fn default() -> Self {
        AssetBrowser { open: false, layout: None, search: String::new(), show: Show::All, folder: None, size: 88.0, picked: None, dragging: None, confirm_delete: None, rename: None, tex_folder: None, tex_picked: None, cache: None }
    }
}

/// Hiding a folder changes only catalogues, not the library or map data.
pub fn road_folder_visible(hidden: &[String], a: &Asset) -> bool {
    a.kind != Kind::Spline || !hidden.iter().any(|dir| dir.eq_ignore_ascii_case(&a.dir))
}

/// One checkbox per actual folder, shared by both road catalogues.
pub fn road_folder_controls(ui: &mut egui::Ui, ed: &mut Editor, lib: &Library) {
    let r = ui.button(icons::labelled(Icon::Folder, tr("Visible road folders", "Видимые папки дорог")));
    egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        let mut dirs: Vec<_> = lib.assets.iter().filter(|a| a.kind == Kind::Spline).map(|a| a.dir.as_str()).collect();
        dirs.sort_by_key(|d| d.to_ascii_lowercase());
        dirs.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        ui.horizontal(|ui| {
            if ui.button(tr("Show all", "Показать все")).clicked() {
                ed.hidden_road_folders.clear();
            }
            if ui.button(tr("Hide all", "Скрыть все")).clicked() {
                ed.hidden_road_folders = dirs.iter().map(|d| d.to_ascii_lowercase()).collect();
            }
        });
        ui.separator();
        egui::ScrollArea::vertical().id_salt("visible road folders").max_height(320.0).show(ui, |ui| {
            for dir in dirs {
                let mut visible = !ed.hidden_road_folders.iter().any(|d| d.eq_ignore_ascii_case(dir));
                let label = if dir.is_empty() { tr("(not in a folder)", "(вне папок)") } else { dir };
                if ui.checkbox(&mut visible, label).changed() {
                    ed.hidden_road_folders.retain(|d| !d.eq_ignore_ascii_case(dir));
                    if !visible {
                        ed.hidden_road_folders.push(dir.to_ascii_lowercase());
                    }
                }
            }
        });
    });
}

/// An asset's folder path as the tree shows it.
fn folder_of(a: &Asset) -> &str {
    if a.dir.is_empty() { crate::i18n::tr("(not in a folder)", "(вне папок)") } else { &a.dir }
}

impl AssetBrowser {
    /// The panel; `view`: the 3D view's rectangle (a picture dropped there is placed).
    #[allow(clippy::too_many_arguments)]
    pub fn panel(&mut self, root: &mut egui::Ui, ed: &mut Editor, lib: &Library, thumbs: &HashMap<String, Option<Thumb>>, wanted: &mut Vec<(String, bool)>, favourites: &[String], textures: &[String], swatches: &HashMap<String, egui::TextureHandle>, wanted_swatches: &mut Vec<String>, prefs: &crate::install::Prefs, actions: &mut Vec<Action>) {
        let layout = *self.layout.get_or_insert(prefs.assets_layout);
        if !self.open {
            self.save_layout(root.ctx(), prefs, actions);
            return;
        }
        if let Some((rel, true)) = ed.reveal.clone() {
            if let Some(a) = lib.find(&rel) {
                let name = rel.rsplit(['\\', '/']).next().unwrap_or(&rel);
                self.search = name.rsplit_once('.').map(|(s, _)| s).unwrap_or(name).to_string();
                self.show = if a.kind == Kind::Spline { Show::Splines } else { Show::Objects };
                self.folder = None;
                self.picked = Some(a.rel.clone());
            }
        }
        // (worked out again only when the library, the search, the kind or the folder changed)
        let key = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (lib.assets.len(), lib.rev, textures.len(), self.search.trim().to_lowercase(), self.show as u8, &self.folder, &self.tex_folder, favourites, &ed.hidden_road_folders).hash(&mut h);
            h.finish()
        };
        let cache = match self.cache.take() {
            Some(c) if c.key == key => c,
            _ => self.build_cache(key, lib, favourites, textures, &ed.hidden_road_folders),
        };
        let frame = egui::Frame::new().fill(pal().panel).inner_margin(egui::Margin::same(6));
        if layout.docked {
            egui::Panel::bottom("assets").resizable(true).default_size(260.0).size_range(140.0..=600.0).frame(frame).show(root, |ui| {
                self.contents(ui, ed, lib, thumbs, wanted, favourites, textures, swatches, wanted_swatches, &cache, actions);
            });
        } else {
            let mut open = self.open;
            let mut window = egui::Window::new(tr("Assets", "Ассеты"))
                .id(egui::Id::new("assets window"))
                .open(&mut open).collapsible(true).resizable(true).movable(true)
                .min_size([480.0, 200.0]).constrain(true).frame(frame);
            window = match layout.window_rect() {
                Some(rect) => window.default_rect(rect),
                None => window.default_size([900.0, 320.0]),
            };
            if let Some(response) = window.show(root.ctx(), |ui| {
                // A child may overflow, but must not enlarge the resize area's desired size.
                // In particular the non-shrinking folder/grid scroll areas fill, not grow,
                // this frame's allotted body. Do not add an outer ScrollArea.
                let rect = ui.available_rect_before_wrap();
                let mut body = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                body.set_clip_rect(body.clip_rect().intersect(rect));
                self.contents(&mut body, ed, lib, thumbs, wanted, favourites, textures, swatches, wanted_swatches, &cache, actions);
                ui.allocate_space(rect.size());
            }) {
                let rect = response.response.rect;
                let saved = self.layout.as_mut().unwrap();
                let expanded = egui::collapsing_header::CollapsingState::load(root.ctx(), egui::Id::new("assets window").with("collapsing"))
                    .map(|state| state.is_open() && state.openness(root.ctx()) == 1.0).unwrap_or(true);
                if response.inner.is_some() && expanded {
                    saved.rect = Some([rect.left(), rect.top(), rect.width(), rect.height()]);
                } else if let Some(bounds) = saved.rect.as_mut() {
                    // Moving a collapsed title bar must not replace the expanded size.
                    bounds[0] = rect.left();
                    bounds[1] = rect.top();
                }
            }
            self.open = open;
        }
        self.save_layout(root.ctx(), prefs, actions);
        self.cache = Some(cache);
        if matches!(&ed.reveal, Some((_, true))) {
            ed.reveal = None;
        }
        // a picture let go over the view: placed there
        if let Some(rel) = self.dragging.clone() {
            if !root.ctx().input(|i| i.pointer.any_down()) {
                self.dragging = None;
                if ed.cursor_in_view {
                    actions.push(Action::PlaceAsset(rel));
                }
            } else if let Some(p) = root.ctx().pointer_latest_pos() {
                // (what is being dragged, under the hand)
                let painter = root.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("asset drag")));
                let name = lib.find(&rel).map(|a| a.name.clone()).unwrap_or(rel);
                crate::theme::view_label(&painter, p + Vec2::new(14.0, 4.0), name, 13.0);
            }
        }
        self.confirm(root.ctx(), lib, actions);
    }

    fn save_layout(&self, ctx: &egui::Context, prefs: &crate::install::Prefs, actions: &mut Vec<Action>) {
        let layout = self.layout.unwrap();
        if layout != prefs.assets_layout && !ctx.input(|i| i.pointer.any_down()) {
            actions.push(Action::SetAssetsLayout(layout));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn contents(&mut self, ui: &mut egui::Ui, ed: &mut Editor, lib: &Library, thumbs: &HashMap<String, Option<Thumb>>, wanted: &mut Vec<(String, bool)>, favourites: &[String], textures: &[String], swatches: &HashMap<String, egui::TextureHandle>, wanted_swatches: &mut Vec<String>, cache: &Cache, actions: &mut Vec<Action>) {
        let on_textures = self.show == Show::Textures;
        // the bar: search, kind, size, import, wrapped onto a second line in a narrow window
        // rather than cut off; docked, the close button stays in the top right corner (the
        // floating window has its own title bar's), and the dock/float switch is at its end
        let docked = self.layout.unwrap().docked;
        let reserved = if docked { 26.0 } else { 0.0 };
        let close = Rect::from_min_size(ui.max_rect().right_top() + Vec2::new(-20.0, 0.0), Vec2::splat(20.0));
        ui.scope(|ui| {
            ui.set_max_width(ui.available_width() - reserved);
            ui.horizontal_wrapped(|ui| {
                ui.label(icons::labelled(Icon::Objects, tr("Assets", "Ассеты")));
                ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(tr("Search", "Поиск")).desired_width(200.0));
                let armed = matches!(ed.sample, Some(Sample::Either));
                let tip = tr("Click an object or a spline in the view", "Щёлкните объект или сплайн в виде");
                if ui.add(egui::Button::new(Icon::Dropper.text(16.0)).selected(armed)).on_hover_text(tip).clicked() {
                    if armed {
                        ed.sample = None;
                    } else {
                        ed.sample = Some(Sample::Either);
                        ed.sample_browser = true;
                        ed.toast(tip);
                    }
                }
                for (s, label) in [(Show::All, tr("All", "Все")), (Show::Objects, tr("Objects", "Объекты")), (Show::Splines, tr("Roads and splines", "Дороги и сплайны")), (Show::Textures, tr("Textures", "Текстуры"))] {
                    if ui.selectable_label(self.show == s, label).clicked() {
                        self.show = s;
                        self.folder = None;
                        self.tex_folder = None;
                    }
                }
                if matches!(self.show, Show::All | Show::Splines) {
                    let before = ed.hidden_road_folders.clone();
                    road_folder_controls(ui, ed, lib);
                    if before != ed.hidden_road_folders && self.folder.as_ref().is_some_and(|(k, _)| *k == Kind::Spline) {
                        self.folder = None;
                    }
                }
                ui.separator();
                ui.add(egui::Slider::new(&mut self.size, 56.0..=160.0).show_value(false)).on_hover_text(tr("Picture size", "Размер картинок"));
                if ui.button(icons::labelled(Icon::Import, tr("Import…", "Импорт…"))).clicked() {
                    actions.push(Action::Import);
                }
                ui.menu_button(icons::labelled(Icon::Shapes, tr("Shapes…", "Фигуры…")), |ui| crate::ui_mesh::primitives_menu(ui, actions));
                let (label, tip) = if docked {
                    (tr("Float", "Отделить"), tr("Show Assets in a floating window", "Показать ассеты в плавающем окне"))
                } else {
                    (tr("Dock", "Закрепить"), tr("Dock Assets at the bottom", "Закрепить ассеты внизу"))
                };
                if ui.small_button(label).on_hover_text(tip).clicked() {
                    self.layout.as_mut().unwrap().docked = !docked;
                }
            });
        });
        if docked {
            let r = ui.interact(close, ui.id().with("assets close"), Sense::click());
            let fill = if r.is_pointer_button_down_on() { pal().pressed } else if r.hovered() { pal().hover } else { pal().widget };
            ui.painter().rect(close, CornerRadius::same(3), fill, Stroke::new(1.0, pal().widget_stroke), egui::StrokeKind::Inside);
            icons::paint(ui.painter(), Icon::Close, close.center(), 16.0, pal().text);
            if r.on_hover_text(format!("{}{}", tr("Close", "Закрыть"), crate::controls::key_hint(crate::controls::Cmd::Assets))).clicked() {
                self.open = false;
            }
        }
        ui.separator();
        let kinds: &[Kind] = match self.show {
            Show::All => &[Kind::Object, Kind::Spline],
            Show::Objects => &[Kind::Object],
            Show::Splines => &[Kind::Spline],
            Show::Textures => &[],
        };
        let height = ui.available_height().max(0.0);
        let folder_w = (ui.available_width() * 0.25).clamp(100.0, 220.0);
        ui.horizontal_top(|ui| {
            // the folders
            ui.vertical(|ui| {
                ui.set_width(folder_w);
                egui::ScrollArea::vertical().id_salt("asset folders").max_height(height).auto_shrink([false, false]).show(ui, |ui| {
                    let none = if on_textures { self.tex_folder.is_none() } else { self.folder.is_none() };
                    if ui.selectable_label(none, RichText::new(tr("Everything", "Всё")).strong()).clicked() {
                        self.folder = None;
                        self.tex_folder = None;
                    }
                    if on_textures {
                        for (top, n, subs) in &cache.tex_tree {
                            let on = self.tex_folder.as_deref() == Some(top.as_str());
                            let text = RichText::new(format!("{top} ({n})"));
                            let r = egui::CollapsingHeader::new(if on { text.color(pal().accent) } else { text }).id_salt(("tex top", top)).show(ui, |ui| {
                                for (sub, n) in subs {
                                    let path = format!("{top}\\{sub}");
                                    if ui.selectable_label(self.tex_folder.as_deref() == Some(path.as_str()), format!("{sub} ({n})")).clicked() {
                                        self.tex_folder = Some(path);
                                    }
                                }
                            });
                            if r.header_response.clicked() {
                                self.tex_folder = Some(top.clone());
                            }
                        }
                        return;
                    }
                    if !favourites.is_empty() && ui.selectable_label(self.folder.as_ref().map(|f| f.1 == "\u{2605}").unwrap_or(false), icons::labelled(Icon::Star, tr("Favourites", "Избранное"))).clicked() {
                        self.folder = Some((Kind::Object, "\u{2605}".into()));
                    }
                    for (kind, tops) in cache.tree.iter().filter(|(k, _)| kinds.contains(k)) {
                        let title = if *kind == Kind::Object { tr("Scenery objects", "Объекты") } else { tr("Splines (roads, tracks…)", "Сплайны (дороги, рельсы…)") };
                        egui::CollapsingHeader::new(RichText::new(title).strong()).id_salt(("asset kind", *kind == Kind::Spline)).default_open(true).show(ui, |ui| {
                            for (top, n, subs) in tops {
                                let on = self.folder.as_ref().map(|f| f.0 == *kind && f.1 == *top).unwrap_or(false);
                                let text = RichText::new(format!("{top} ({n})"));
                                let r = egui::CollapsingHeader::new(if on { text.color(pal().accent) } else { text }).id_salt(("asset top", *kind == Kind::Spline, top)).show(ui, |ui| {
                                    for (sub, n) in subs {
                                        let path = format!("{top}\\{sub}");
                                        let on = self.folder.as_ref().map(|f| f.0 == *kind && f.1 == path).unwrap_or(false);
                                        if ui.selectable_label(on, format!("{sub} ({n})")).clicked() {
                                            self.folder = Some((*kind, path));
                                        }
                                    }
                                });
                                if r.header_response.clicked() {
                                    self.folder = Some((*kind, top.clone()));
                                }
                            }
                        });
                    }
                });
            });
            ui.separator();
            // the pictures
            ui.vertical(|ui| {
                let picked = if on_textures { self.tex_picked.is_some() } else { self.picked.is_some() };
                let detail_w = if picked { (ui.available_width() * 0.35).clamp(100.0, 240.0) } else { 0.0 };
                ui.horizontal_top(|ui| {
                    let grid_w = (ui.available_width() - detail_w - 8.0).max(120.0);
                    ui.vertical(|ui| {
                        ui.set_width(grid_w);
                        ui.label(RichText::new(format!("{} {}", cache.items.len(), tr("items", "шт."))).small().color(pal().text_dim));
                        let cell = Vec2::new(self.size + 8.0, self.size + 30.0);
                        let per_row = ((grid_w / cell.x).floor() as usize).max(1);
                        // (only the rows in view are drawn, and only those ask for pictures)
                        egui::ScrollArea::vertical().id_salt(("asset grid", on_textures)).max_height((height - 20.0).max(0.0)).auto_shrink([false, false]).show_rows(ui, cell.y, cache.items.len().div_ceil(per_row), |ui, rows| {
                            for r in rows {
                                ui.horizontal(|ui| {
                                    for &i in cache.items.iter().skip(r * per_row).take(per_row) {
                                        if on_textures {
                                            self.texture_cell(ui, &textures[i], cell, swatches, wanted_swatches);
                                        } else {
                                            self.cell(ui, &lib.assets[i], cell, ed, thumbs, wanted, actions);
                                        }
                                    }
                                });
                            }
                        });
                    });
                    if on_textures {
                        if let Some(rel) = self.tex_picked.clone() {
                            ui.separator();
                            ui.vertical(|ui| {
                                ui.set_width(detail_w);
                                egui::ScrollArea::vertical().id_salt("asset texture details").max_height(height).show(ui, |ui| {
                                    self.texture_details(ui, &rel, swatches, actions);
                                });
                            });
                        }
                    } else if let Some(rel) = self.picked.clone() {
                        if let Some(a) = lib.find(&rel) {
                            ui.separator();
                            ui.vertical(|ui| {
                                ui.set_width(detail_w);
                                egui::ScrollArea::vertical().id_salt("asset details").max_height(height).show(ui, |ui| {
                                    self.details(ui, a, ed, thumbs, favourites, actions);
                                });
                            });
                        }
                    }
                });
            });
        });
    }

    fn build_cache(&self, key: u64, lib: &Library, favourites: &[String], textures: &[String], hidden: &[String]) -> Cache {
        let q = self.search.trim().to_lowercase();
        let tree = [Kind::Object, Kind::Spline].into_iter().map(|k| (k, tree_of(lib.assets.iter().filter(|a| a.kind == k && road_folder_visible(hidden, a)).map(folder_of)))).collect();
        let tex_tree = tree_of(textures.iter().map(|t| tex_dir(t)));
        let items: Vec<usize> = if self.show == Show::Textures {
            let f = self.tex_folder.clone();
            textures
                .iter()
                .enumerate()
                .filter(|(_, t)| q.is_empty() || t.to_lowercase().contains(&q))
                .filter(|(_, t)| f.as_ref().map(|f| tex_dir(t) == f || tex_dir(t).starts_with(&format!("{f}\\"))).unwrap_or(true))
                .map(|(i, _)| i)
                .collect()
        } else {
            let kinds: &[Kind] = if self.show == Show::Objects { &[Kind::Object] } else if self.show == Show::Splines { &[Kind::Spline] } else { &[Kind::Object, Kind::Spline] };
            let fav = self.folder.as_ref().map(|f| f.1 == "\u{2605}").unwrap_or(false);
            lib.assets
                .iter()
                .enumerate()
                .filter(|(_, a)| kinds.contains(&a.kind) && road_folder_visible(hidden, a))
                .filter(|(_, a)| q.is_empty() || a.haystack.contains(&q))
                .filter(|(_, a)| match &self.folder {
                    None => true,
                    Some(_) if fav => favourites.iter().any(|f| f.eq_ignore_ascii_case(&a.rel)),
                    Some((k, f)) => a.kind == *k && (folder_of(a) == f || folder_of(a).starts_with(&format!("{f}\\"))),
                })
                .map(|(i, _)| i)
                .collect()
        };
        Cache { key, tree, tex_tree, items }
    }

    fn texture_cell(&mut self, ui: &mut egui::Ui, rel: &str, cell: Vec2, swatches: &HashMap<String, egui::TextureHandle>, wanted: &mut Vec<String>) {
        let (rect, resp) = ui.allocate_exact_size(cell, Sense::click());
        let on = self.tex_picked.as_deref() == Some(rel);
        let bg = if on { pal().selection } else if resp.hovered() { pal().hover } else { pal().field };
        ui.painter().rect_filled(rect.shrink(2.0), CornerRadius::same(4), bg);
        let img = Rect::from_min_size(rect.min + Vec2::new(4.0, 4.0), Vec2::splat(self.size));
        match swatches.get(&rel.to_lowercase()) {
            Some(h) => {
                egui::Image::new((h.id(), img.size())).paint_at(ui, img);
            }
            None => {
                wanted.push(rel.to_string());
                ui.painter().rect_filled(img.shrink(self.size * 0.3), CornerRadius::same(3), pal().thumb);
            }
        }
        let name = rel.rsplit('\\').next().unwrap_or(rel);
        let text_rect = Rect::from_min_max(Pos2::new(rect.left() + 4.0, img.bottom() + 2.0), rect.right_bottom() - Vec2::new(4.0, 2.0));
        let galley = ui.painter().layout(name.to_string(), egui::FontId::proportional(11.0), pal().row_text(on), text_rect.width());
        ui.painter().with_clip_rect(text_rect).galley(text_rect.min, galley, pal().row_text(on));
        if resp.on_hover_text(rel).clicked() {
            self.tex_picked = Some(rel.to_string());
        }
    }

    fn texture_details(&mut self, ui: &mut egui::Ui, rel: &str, swatches: &HashMap<String, egui::TextureHandle>, actions: &mut Vec<Action>) {
        if let Some(h) = swatches.get(&rel.to_lowercase()) {
            ui.add(egui::Image::new((h.id(), Vec2::splat(150.0))));
        }
        ui.label(RichText::new(rel.rsplit('\\').next().unwrap_or(rel)).strong().color(pal().text_strong));
        ui.label(RichText::new(rel).small().color(pal().text_dim));
        ui.add_space(4.0);
        if ui.button(icons::labelled(Icon::Paint, tr("Add as a ground texture", "Добавить как текстуру земли"))).clicked() {
            actions.push(Action::AddGroundTexture(rel.to_string()));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn cell(&mut self, ui: &mut egui::Ui, a: &Asset, cell: Vec2, ed: &mut Editor, thumbs: &HashMap<String, Option<Thumb>>, wanted: &mut Vec<(String, bool)>, actions: &mut Vec<Action>) {
        let (rect, resp) = ui.allocate_exact_size(cell, Sense::click_and_drag());
        let in_mix = ed.tool == Tool::Objects && ed.plant_brush && a.kind == Kind::Object && ed.plant_mix.iter().any(|m| m.eq_ignore_ascii_case(&a.rel));
        let on = in_mix || self.picked.as_deref().map(|p| p.eq_ignore_ascii_case(&a.rel)).unwrap_or(false);
        let bg = if on { pal().selection } else if resp.hovered() { pal().hover } else { pal().field };
        ui.painter().rect_filled(rect.shrink(2.0), CornerRadius::same(4), bg);
        let img = Rect::from_min_size(rect.min + Vec2::new(4.0, 4.0), Vec2::splat(self.size));
        match thumbs.get(&a.rel.to_lowercase()) {
            Some(Some(t)) => {
                egui::Image::new((t.id, img.size())).paint_at(ui, img);
            }
            Some(None) => icons::paint(ui.painter(), a.category.icon(), img.center(), self.size * 0.4, pal().text_off),
            None => {
                wanted.push((a.rel.clone(), a.kind == Kind::Spline));
                ui.painter().rect_filled(img.shrink(self.size * 0.3), CornerRadius::same(3), pal().thumb);
            }
        }
        if a.from_content {
            ui.painter().circle_filled(img.right_top() + Vec2::new(-6.0, 6.0), 4.0, pal().accent);
        }
        let text_rect = Rect::from_min_max(Pos2::new(rect.left() + 4.0, img.bottom() + 2.0), rect.right_bottom() - Vec2::new(4.0, 2.0));
        let galley = ui.painter().layout(a.name.clone(), egui::FontId::proportional(11.0), pal().row_text(on), text_rect.width());
        ui.painter().with_clip_rect(text_rect).galley(text_rect.min, galley, pal().row_text(on));
        let resp = resp.on_hover_text(format!("{}\n{}", a.name, a.rel));
        if let Some((rel, true)) = &ed.reveal {
            if rel.eq_ignore_ascii_case(&a.rel) {
                ui.scroll_to_rect(rect, Some(egui::Align::Center));
            }
        }
        if resp.clicked() {
            // fork change (upstream: "choosing is using", a click also calls `use_asset`): a click
            // picks, a double click uses. The first click of a double click picks too, which is
            // harmless to repeat; the button in the details stays for re-arming.
            self.picked = Some(a.rel.clone());
            if ed.tool == Tool::Objects && ed.plant_brush && a.kind == Kind::Object {
                ed.road_pick_active = false;
                if ui.input(|i| i.modifiers.shift) {
                    ed.toggle_plant_mix(&a.rel);
                } else {
                    ed.plant_mix.clear();
                    ed.plant_mix.push(a.rel.clone());
                    ed.object_type = Some(a.rel.clone());
                }
            } else {
                pick_asset(ed, a);
            }
        }
        if resp.double_clicked() && !(ed.tool == Tool::Objects && ed.plant_brush && a.kind == Kind::Object) {
            use_asset(ed, a);
        }
        if resp.drag_started() && a.kind == Kind::Object {
            self.dragging = Some(a.rel.clone());
        }
        resp.context_menu(|ui| {
            if ui.button(icons::labelled(Icon::Star, tr("Favourite on / off", "Избранное вкл / выкл"))).clicked() {
                actions.push(Action::ToggleFavourite(a.rel.clone()));
                ui.close();
            }
            if a.kind == Kind::Object {
                if ui.button(icons::labelled(Icon::Brush, tr("Spray it with the brush", "Распылять кистью"))).on_hover_text(tr("Paint it over the map with the mouse held down, scattered and turned at random (the Objects tool's spray brush)", "Рисуйте им по карте с зажатой кнопкой мыши: разбрасывается и поворачивается случайно (кисть-распылитель инструмента «Объекты»)")).clicked() {
                    ed.spray_with(&a.rel, false);
                    ui.close();
                }
                if ui.button(icons::labelled(Icon::Add, tr("Add to the spray mix", "Добавить в смесь распылителя"))).clicked() {
                    ed.spray_with(&a.rel, true);
                    ui.close();
                }
                if ui.button(icons::labelled(Icon::Image, tr("Textures and looks…", "Текстуры и образы…"))).clicked() {
                    actions.push(Action::Retexture(Some(a.rel.clone())));
                    ui.close();
                }
            }
            if ui.button(icons::labelled(Icon::Folder, tr("Show in the file manager", "Показать в файловом менеджере"))).clicked() {
                actions.push(Action::RevealAsset(a.rel.clone()));
                ui.close();
            }
        });
    }

    fn details(&mut self, ui: &mut egui::Ui, a: &Asset, ed: &mut Editor, thumbs: &HashMap<String, Option<Thumb>>, favourites: &[String], actions: &mut Vec<Action>) {
        if let Some(Some(t)) = thumbs.get(&a.rel.to_lowercase()) {
            ui.add(egui::Image::new((t.id, Vec2::splat(150.0))));
        }
        ui.label(RichText::new(&a.name).strong().color(pal().text_strong));
        ui.label(RichText::new(&a.rel).small().color(pal().text_dim));
        ui.label(RichText::new(format!("{} · {}", a.category.label(), if a.from_content { tr("content folder (mod, import, own)", "папка контента (мод, импорт, своё)") } else { tr("OMSI 2", "OMSI 2") })).small());
        if a.kind == Kind::Object {
            // (the name being typed for this object: another one picked starts from its name)
            if self.rename.as_ref().map(|(rel, _)| rel != &a.rel).unwrap_or(true) {
                self.rename = Some((a.rel.clone(), a.name.clone()));
            }
            if let Some((_, text)) = self.rename.as_mut() {
                ui.add_space(4.0);
                let mut entered = false;
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr("Name", "Название")).small());
                    let edit = ui.add(egui::TextEdit::singleline(text).desired_width(f32::INFINITY));
                    // (written on the button or Enter only: a file is not written per keystroke)
                    entered = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                });
                // (the pane puts its actions under the text, one button a row, so this one too)
                let clicked = ui.button(icons::labelled(Icon::Save, tr("Save the name", "Сохранить название"))).clicked();
                if entered || clicked {
                    actions.push(Action::RenameAsset(a.rel.clone(), text.clone()));
                }
            }
        }
        if a.kind == Kind::Spline && a.half_width > 0.0 {
            ui.label(RichText::new(format!("{} {:.1} m", tr("width", "ширина"), a.half_width * 2.0)).small());
        }
        if a.kind == Kind::Spline && a.category == Category::Roads
            && ui.button(tr("Create Road Maker settings from this SLI", "Создать настройки конструктора дороги из этого SLI")).clicked()
        {
            actions.push(Action::ImportRoadSpec(a.rel.clone(), a.name.clone()));
        }
        ui.add_space(4.0);
        let use_label = if a.kind == Kind::Spline { tr("Build with it", "Строить им") } else { tr("Place it", "Поставить") };
        if ui.button(icons::labelled(if a.kind == Kind::Spline { Icon::Road } else { Icon::Objects }, use_label)).clicked() {
            use_asset(ed, a);
        }
        if a.kind == Kind::Object && ui.button(icons::labelled(Icon::Brush, tr("Spray it with the brush", "Распылять кистью"))).on_hover_text(tr("Shift+click more assets in the grid to spray a mix", "Shift+клик по другим ассетам в сетке — распылять смесь")).clicked() {
            ed.spray_with(&a.rel, false);
        }
        let starred = favourites.iter().any(|f| f.eq_ignore_ascii_case(&a.rel));
        if ui.button(icons::labelled(Icon::Star, if starred { tr("Remove from favourites", "Убрать из избранного") } else { tr("Add to favourites", "В избранное") })).clicked() {
            actions.push(Action::ToggleFavourite(a.rel.clone()));
        }
        if ui.button(icons::labelled(Icon::Texture, tr("PBR material…", "PBR-материал…"))).clicked() {
            actions.push(if a.kind == Kind::Spline { Action::PbrForSpline(a.rel.clone()) } else { Action::PbrForObject(a.rel.clone()) });
        }
        if ui.button(icons::labelled(Icon::Folder, tr("Show in the file manager", "Показать в файловом менеджере"))).clicked() {
            actions.push(Action::RevealAsset(a.rel.clone()));
        }
        if a.from_content && ui.button(icons::labelled(Icon::Delete, tr("Delete…", "Удалить…"))).clicked() {
            self.confirm_delete = Some(a.rel.clone());
        }
        if matches!(a.category, Category::Technical) {
            ui.label(RichText::new(tr("Not seen in the game (a helper).", "В игре не видно (служебный).")).small().color(pal().text_dim));
        }
    }

    fn confirm(&mut self, ctx: &egui::Context, lib: &Library, actions: &mut Vec<Action>) {
        let Some(rel) = self.confirm_delete.clone() else { return };
        let name = lib.find(&rel).map(|a| a.name.clone()).unwrap_or_else(|| rel.clone());
        let mut close = false;
        egui::Window::new(icons::labelled(Icon::Delete, tr("Delete the asset?", "Удалить ассет?"))).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
            ui.label(format!("{name}\n{rel}"));
            ui.label(RichText::new(tr("Its folder goes into openMapper's bin in the content folder (openMapper\\bin), from where it can be put back by hand. Maps that use it show it missing.", "Его папка переносится в корзину openMapper в папке контента (openMapper\\bin), откуда её можно вернуть вручную. Карты, где он стоит, покажут его отсутствующим.")).small());
            ui.horizontal(|ui| {
                if ui.button(icons::labelled(Icon::Delete, tr("Delete", "Удалить"))).clicked() {
                    actions.push(Action::DeleteAsset(rel.clone()));
                    self.picked = None;
                    close = true;
                }
                if ui.button(tr("Cancel", "Отмена")).clicked() {
                    close = true;
                }
            });
        });
        if close {
            self.confirm_delete = None;
        }
        let _ = Stroke::NONE;
    }
}

/// Choose an asset's type without changing the tool: the type is what the Objects / Roads /
/// Game logic tools take when they are next used, and what the properties offer to replace a
/// selected object or curve with. Safe to repeat.
pub fn pick_asset(ed: &mut Editor, a: &Asset) {
    ed.road_pick_active = a.kind == Kind::Spline && !(a.category == Category::Technical && (a.lanes.0 > 0 || a.lanes.1 > 0));
    match a.kind {
        Kind::Object => {
            ed.object_type = Some(a.rel.clone());
            ed.place_heading = 0.0;
        }
        Kind::Spline if a.category == Category::Technical && (a.lanes.0 > 0 || a.lanes.1 > 0) => ed.set_path_type(a.rel.clone()),
        Kind::Spline => ed.road_type = Some(a.rel.clone()),
    }
}

/// Put an asset to use: objects go to the Objects tool, splines to the Roads tool (AI paths
/// to Game logic).
pub fn use_asset(ed: &mut Editor, a: &Asset) {
    ed.road_pick_active = a.kind == Kind::Spline && !(a.category == Category::Technical && (a.lanes.0 > 0 || a.lanes.1 > 0));
    match a.kind {
        Kind::Object => {
            ed.set_tool(Tool::Objects);
            ed.object_type = Some(a.rel.clone());
            ed.place_heading = 0.0;
        }
        Kind::Spline if a.category == Category::Technical && (a.lanes.0 > 0 || a.lanes.1 > 0) => {
            ed.set_tool(Tool::Logic);
            ed.set_logic(crate::editor::LogicMode::Paths);
            ed.path_edit = false;
            ed.set_path_type(a.rel.clone());
        }
        Kind::Spline => {
            ed.set_tool(Tool::Roads);
            ed.road_type = Some(a.rel.clone());
        }
    }
}

#[cfg(test)]
#[path = "ui_assets_tests.rs"]
mod tests;
