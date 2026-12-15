//! Independent fork road-block editor.
use std::path::{Path, PathBuf};
mod strip_panel;
mod strip_preview;
mod texture_choices;
use texture_choices::TextureChoices;
mod default_footway;
#[cfg(test)]
mod scroll_tests;
#[cfg(test)]
mod texture_tests;
#[cfg(test)]
mod tests;

use egui::{Color32, Pos2, RichText, Sense, Stroke, Vec2};
use crate::editor::Editor;
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::install::Roots;
use crate::road_maker::{MakerTarget, MarkStyle, Marking, RoadSpec};
use crate::ui::Action;
use crate::ui_tex::TexCache;
use crate::theme::pal;

#[derive(Default)]
pub struct RoadBlocks {
    pub open: bool,
    search: String,
    maker: Option<RoadSpec>,
    maker_target: Option<MakerTarget>,
    textures: Option<Vec<PathBuf>>,
    tex_search: [String; 4],
    pics: TexCache,
    error: Option<String>,
    success: Option<String>,
    canvas: crate::ui_markpaint::MarkCanvas,
}

fn blocks_only(mut spec: RoadSpec, left_hand: bool) -> RoadSpec {
    let left_hand = spec.left_hand.unwrap_or(left_hand);
    if spec.strips.is_empty() { spec.rebuild_strips(left_hand); }
    spec.left_hand = Some(left_hand);
    spec.advanced = true;
    spec.mode_error = None;
    spec
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default()
}

/// Imported JSON-only road designs are selectable before the maker creates an SLI.
fn imported_drafts(content: &Path, map_left_hand: bool) -> Vec<(String, RoadSpec, MakerTarget)> {
    let folder = crate::doc::safe::own_path(content, "Splines\\openMapper");
    let Ok(entries) = std::fs::read_dir(&folder) else { return Vec::new() };
    let mut files = Vec::new();
    for entry in entries.flatten() {
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            if let Ok(children) = std::fs::read_dir(entry.path()) {
                files.extend(children.flatten().map(|child| child.path()));
            }
        } else {
            files.push(entry.path());
        }
    }
    let mut drafts = Vec::new();
    for json in files {
        let Some(stem) = json.file_name().and_then(|name| name.to_str())
            .and_then(|name| name.strip_suffix(".road.json")) else { continue };
        let sli = json.with_file_name(format!("{stem}.sli"));
        let Ok(relative) = sli.strip_prefix(&folder) else { continue };
        let rel = format!("Splines\\openMapper\\{}", relative.to_string_lossy().replace('/', "\\"));
        if let (Some(spec), Some(target)) = (
            RoadSpec::of_with_traffic(&sli, map_left_hand),
            MakerTarget::open(rel.clone(), sli),
        ) {
            drafts.push((rel, blocks_only(spec, map_left_hand), target));
        }
    }
    drafts.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    drafts
}

/// The road seen from above, a stretch of it running up the picture: footways and kerbs, the
/// roadway with its lane lines (dashed between lanes of one way, solid at the middle), the
/// middle strip, the pocket, and arrows for the ways the lanes go.
fn plan(ui: &mut egui::Ui, s: &RoadSpec, tex: &mut TexCache, _left_hand: bool) {
    strip_preview::draw(ui, s, tex, true);
}

/// The spline seen from above or across it (the choice is kept while the maker is open).
fn preview(ui: &mut egui::Ui, s: &RoadSpec, tex: &mut TexCache, left_hand: bool) {
    let key = egui::Id::new("road maker view");
    let mut top: bool = ui.data_mut(|d| *d.get_temp_mut_or_insert_with(key, || true));
    ui.horizontal(|ui| {
        ui.selectable_value(&mut top, true, icons::labelled(Icon::Map, tr("Top view", "Вид сверху")));
        ui.selectable_value(&mut top, false, icons::labelled(Icon::SideView, tr("Side view", "Вид сбоку")));
    });
    ui.data_mut(|d| d.insert_temp(key, top));
    if top { plan(ui, s, tex, left_hand) } else { section(ui, s, tex) }
}

/// The road's cross-section, drawn as one looks along it.
fn section(ui: &mut egui::Ui, s: &RoadSpec, tex: &mut TexCache) {
    strip_preview::draw(ui, s, tex, false);
}

impl RoadBlocks {
    pub fn open_maker(&mut self, left_hand: bool) {
        self.open = true;
        self.maker_target = None;
        self.error = None;
        self.success = None;
        self.maker = Some(blocks_only(RoadSpec { name: tr("My road", "Моя дорога").into(), advanced: true, ..Default::default() }, left_hand));
    }

    pub fn open_import(&mut self, json: &Path, left_hand: bool) {
        self.open = true;
        self.success = None;
        let Some(stem) = json.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".road.json")) else { return; };
        let sli = json.with_file_name(format!("{stem}.sli"));
        let rel = format!("Splines\\openMapper\\{stem}.sli");
        match (RoadSpec::of_with_traffic(&sli, left_hand), MakerTarget::open(rel, sli)) {
            (Some(spec), Some(target)) => {
                self.maker = Some(blocks_only(spec, left_hand));
                self.maker_target = Some(target);
                self.error = None;
            }
            _ => self.error = Some(format!("{}: {}", tr("Could not open road settings", "Не удалось открыть настройки дороги"), json.display())),
        }
    }

    pub fn window(&mut self, ctx: &egui::Context, ed: &mut Editor, roots: Option<&Roots>, actions: &mut Vec<Action>) {
        if !self.open { return; }
        let Some(roots) = roots else { return; };
        let left_hand = ed.doc.as_ref().is_some_and(|doc| doc.global.left_hand_traffic);
        let map_dir = ed.doc.as_ref().map(|doc| doc.dir.clone());
        let mut open = self.open;
        egui::Window::new(icons::labelled(Icon::Road, tr("Road blocks", "Дорожные блоки"))).open(&mut open).default_size(Vec2::new(760.0, 520.0)).constrain(true).max_height((ctx.content_rect().height() - 48.0).max(0.0)).show(ctx, |ui| {
            if let Some(e) = &self.error { ui.colored_label(Color32::RED, e); }
            if let Some(s) = &self.success { ui.label(s); }
            let columns_height = ui.available_height();
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(260.0);
                    if ui.button(icons::labelled(Icon::Add, tr("New road", "Новая дорога"))).clicked() { self.open_maker(left_hand); }
                    ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(tr("Search", "Поиск")));
                    egui::ScrollArea::vertical().id_salt("road blocks list").max_height(ui.available_height()).auto_shrink([false, false]).show(ui, |ui| {
                        let query = self.search.to_lowercase();
                        for (rel, draft, target) in imported_drafts(&roots.content, left_hand) {
                            if !query.is_empty() && !draft.name.to_lowercase().contains(&query) && !rel.to_lowercase().contains(&query) { continue; }
                            let on = self.maker_target.as_ref().is_some_and(|t| t.rel().eq_ignore_ascii_case(&rel));
                            if ui.selectable_label(on, &draft.name).on_hover_text(&rel).clicked() {
                                self.maker = Some(draft);
                                self.maker_target = Some(target);
                                self.error = None;
                                self.success = None;
                            }
                        }
                    });
                });
                ui.separator();
                ui.vertical(|ui| {
                    ui.set_height(columns_height);
                    let mut cancel = false;
                    if let Some(spec) = &mut self.maker {
                        egui::Panel::bottom("road blocks footer").frame(egui::Frame::NONE).show(ui, |ui| {
                            let renamed = spec.maker_name_changed(self.maker_target.as_ref());
                            if let Some(warning) = spec.maker_filename_warning(if renamed { None } else { self.maker_target.as_ref() }) { ui.colored_label(Color32::YELLOW, warning); }
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                let new_rel = spec.maker_new_filename(self.maker_target.as_ref());
                                let original_rel = self.maker_target.as_ref().map(|t| t.rel().to_string());
                                let save_as_label = tr("Save as a new road type: {file}", "Сохранить как новый тип дороги: {file}").replace("{file}", &new_rel);
                                let overwrite_label = tr("Overwrite: {file}", "Перезаписать: {file}").replace("{file}", original_rel.as_deref().unwrap_or_default());
                                let save_as = renamed && ui.button(icons::labelled(Icon::CheckCircle, &save_as_label)).clicked();
                                let overwrite = renamed && ui.button(icons::labelled(Icon::CheckCircle, &overwrite_label)).clicked();
                                let create = !renamed && ui.button(icons::labelled(Icon::CheckCircle, tr("Create the road type", "Создать тип дороги"))).clicked();
                                if save_as || overwrite || create {
                                    let result = if save_as { spec.write_in_maker_as_new(&roots.content, left_hand, self.maker_target.as_ref().unwrap()) }
                                        else { spec.write_in_maker(&roots.content, left_hand, self.maker_target.as_ref()) };
                                    match result {
                                        Ok(rel) => {
                                            let path = crate::doc::safe::own_path(&roots.content, &rel);
                                            log::info!("road blocks: saved {}, file {}, strips {}", path.display(), rel, spec.strips.len());
                                            self.maker_target = MakerTarget::open(rel.clone(), path);
                                            ed.road_type = Some(rel.clone());
                                            ed.set_tool(crate::editor::Tool::Roads);
                                            self.error = None;
                                            let message = format!("{}: {rel}", tr("Saved road", "Дорога сохранена"));
                                            self.success = Some(message.clone());
                                            actions.push(Action::ReloadContent(message));
                                        }
                                        Err(e) => {
                                            log::error!("road blocks: save failed in {}, file {}, strips {}: {e}", roots.content.display(), new_rel, spec.strips.len());
                                            self.error = Some(e.to_string());
                                            self.success = None;
                                        }
                                    }
                                }
                                if ui.button(tr("Cancel", "Отмена")).clicked() { cancel = true; }
                            });
                        });
                        egui::ScrollArea::vertical().id_salt("road blocks editor").auto_shrink([false, false]).max_height(ui.available_height()).show(ui, |ui| {
                            Self::maker_ui(ui, spec, &mut self.textures, &mut self.tex_search, roots, &mut self.pics, &mut self.canvas.open, left_hand, self.maker_target.as_ref(), map_dir.as_deref());
                        });
                    } else { ui.label(tr("Pick a road or make a new one.", "Выберите дорогу или создайте новую.")); }
                    if cancel { self.maker = None; self.maker_target = None; }
                });
            });
        });
        match &mut self.maker {
            Some(spec) => self.canvas.window(ctx, spec, map_dir.as_deref()),
            None => self.canvas.open = false,
        }
        self.open = open;
    }

    fn maker_ui(ui: &mut egui::Ui, s: &mut RoadSpec, textures: &mut Option<Vec<PathBuf>>, search: &mut [String; 4], roots: &Roots, tex: &mut TexCache, canvas: &mut bool, left_hand: bool, edit: Option<&MakerTarget>, map_dir: Option<&Path>) {
        default_footway::apply(s, roots, edit.is_none());
        ui.label(RichText::new(tr("Road maker", "Конструктор дороги")).strong().color(Color32::WHITE));
        let map_left_hand = left_hand;
        let left_hand = s.left_hand.unwrap_or(map_left_hand);
        if left_hand != map_left_hand {
            ui.colored_label(Color32::YELLOW, if left_hand { crate::i18n::tr("This road was made for left-hand traffic", "Эта дорога создана для левостороннего движения") } else { crate::i18n::tr("This road was made for right-hand traffic", "Эта дорога создана для правостороннего движения") });
        }

        if let Some(error) = &s.mode_error { ui.colored_label(Color32::YELLOW, error); }
        let list = textures.get_or_insert_with(|| crate::assets::spline_textures(roots));
        let choices = TextureChoices::new(roots, list.as_slice());
        strip_panel::panel(ui, s, &choices);
        strip_panel::structures_panel(ui, s, &choices);
        if let Err(error) = s.validate() { ui.colored_label(Color32::RED, error); }
        for warning in s.warnings() {
            ui.colored_label(Color32::YELLOW, warning);
        }
        if !s.marked && s.unequal_lane_widths() {
            ui.colored_label(Color32::YELLOW, crate::i18n::tr("Built-in multi-lane texture markings may not align with these lanes", "Разметка многополосной текстуры может не совпадать с полосами"));
        }
        preview(ui, s, tex, left_hand);
        s.use_default_roadway_texture(list.as_slice());
        ui.horizontal(|ui| {
            ui.label(tr("Roadway texture", "Текстура проезжей части"));
            let cur = &mut s.roadway_tex;
            egui::ComboBox::from_id_salt("road tex").width(260.0).selected_text(file_name(cur)).show_ui(ui, |ui| {
                ui.add(egui::TextEdit::singleline(&mut search[0]).hint_text(tr("Search", "Поиск")));
                let q = search[0].to_lowercase();
                for p in choices.entries().iter().filter(|p| q.is_empty() || file_name(p).to_lowercase().contains(&q)).take(300) {
                    if ui.selectable_label(p == cur, file_name(p)).clicked() { *cur = p.clone(); }
                }
            });
            if ui.small_button(icons::labelled(Icon::Open, tr("Own…", "Своя…"))).clicked() {
                if let Some(f) = rfd::FileDialog::new().add_filter(tr("Pictures", "Картинки"), &["png", "jpg", "bmp", "tga", "dds"]).pick_file() { *cur = f; }
            }
        });
        if s.roadway_tex.as_os_str().is_empty() {
            ui.colored_label(Color32::YELLOW, tr("The default roadway texture str_asphdrk.bmp was not found; choose a roadway texture from the list", "Стандартная текстура проезжей части str_asphdrk.bmp не найдена; выберите текстуру проезжей части из списка"));
        }
        if s.strips.iter().any(|strip| matches!(strip, crate::road_maker::Strip::BusBay { .. })) && ui.button(tr("Reset bay texture", "Сбросить текстуру кармана")).clicked() {
            match s.reset_bay_texture_in_maker(&roots.content, edit) {
                Ok(()) => { s.mode_error = Some(tr("Bay texture reset", "Текстура кармана сброшена").into()); }
                Err(error) => { s.mode_error = Some(format!("{}: {error}", tr("Could not reset bay texture", "Не удалось сбросить текстуру кармана"))); }
            }
        }
        ui.horizontal(|ui| {
            ui.label(tr("Overall X offset", "Общее смещение по X"));
            ui.add(egui::DragValue::new(&mut s.x_offset).speed(0.05).fixed_decimals(3).suffix(" m"));
        });
        egui::CollapsingHeader::new(RichText::new(tr("Road markings", "Дорожная разметка")).strong().color(Color32::WHITE)).id_salt("road markings").default_open(s.marked).show(ui, |ui| {
            ui.checkbox(&mut s.marked, tr("Paint my own markings", "Нарисовать свою разметку")).on_hover_text(tr("The maker paints the lines onto the roadway texture: pick a plain asphalt texture, or its own lines show too", "Конструктор рисует линии на текстуре проезжей части: берите гладкий асфальт, иначе проступят и его собственные линии"));
            if !s.marked {
                return;
            }
            ui.horizontal(|ui| {
                if ui.button(icons::labelled(Icon::AutoFix, tr("Standard for these lanes", "Типовая для этих полос"))).clicked() {
                    s.markings = s.standard_markings();
                }
                if ui.button(icons::labelled(Icon::Add, tr("Add a line", "Добавить линию"))).clicked() {
                    s.markings.push(Marking::default());
                }
                if ui.button(icons::labelled(Icon::Eraser, tr("Clear", "Очистить"))).clicked() {
                    s.markings.clear();
                }
            });
            ui.horizontal(|ui| {
                if ui.button(icons::labelled(Icon::Paint, tr("Draw by hand…", "Рисовать вручную…"))).on_hover_text(tr("A drawing board with a pen, lines, arrows and an eraser: what you draw goes onto the roadway", "Холст с кистью, линиями, стрелками и ластиком: нарисованное ложится на проезжую часть")).clicked() {
                    *canvas = true;
                    s.marked = true;
                }
                if s.hand.as_ref().map(|h| !h.is_empty()).unwrap_or(false) {
                    ui.label(RichText::new(tr("a drawing is on the road", "на дороге есть рисунок")).small().color(pal().text_dim));
                }
            });
            let half = s.roadway_width() / 2.0;
            let mut remove = None;
            for (i, m) in s.markings.iter_mut().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::DragValue::new(&mut m.x).speed(0.05).range(-half..=half).fixed_decimals(2).suffix(" m")).on_hover_text(tr("Across the roadway from its middle (right of the road's way is plus)", "Поперёк проезжей части от середины (справа по ходу дороги: плюс)"));
                    egui::ComboBox::from_id_salt(("mark style", i)).width(110.0).selected_text(match m.style {
                        MarkStyle::Solid => tr("Solid", "Сплошная"),
                        MarkStyle::Dashed => tr("Dashed", "Прерывистая"),
                        MarkStyle::Double => tr("Double solid", "Двойная сплошная"),
                        MarkStyle::SolidDashed => tr("Solid and dashed", "Сплошная и прерывистая"),
                    }).show_ui(ui, |ui| {
                        for (st, label) in [(MarkStyle::Solid, tr("Solid", "Сплошная")), (MarkStyle::Dashed, tr("Dashed", "Прерывистая")), (MarkStyle::Double, tr("Double solid", "Двойная сплошная")), (MarkStyle::SolidDashed, tr("Solid and dashed", "Сплошная и прерывистая"))] {
                            ui.selectable_value(&mut m.style, st, label);
                        }
                    });
                    crate::ui_road_palette::color_button(ui, ("mark colour", i), &mut m.color, map_dir);
                    ui.add(egui::DragValue::new(&mut m.width).speed(0.01).range(0.05..=0.6).fixed_decimals(2).suffix(" m")).on_hover_text(tr("The line's width", "Ширина линии"));
                    if matches!(m.style, MarkStyle::Dashed | MarkStyle::SolidDashed) {
                        ui.add(egui::DragValue::new(&mut m.dash).speed(0.1).range(0.5..=12.0).fixed_decimals(1).suffix(" m")).on_hover_text(tr("Dash length", "Длина штриха"));
                        ui.add(egui::DragValue::new(&mut m.gap).speed(0.1).range(0.5..=20.0).fixed_decimals(1).suffix(" m")).on_hover_text(tr("Gap between dashes", "Промежуток между штрихами"));
                    }
                    if icons::small(ui, Icon::Delete, tr("Delete", "Удалить")).clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                s.markings.remove(i);
            }
        });
        ui.label(RichText::new(tr("The roadway texture is laid once across all its lanes (as OMSI 2's lane textures are painted: pick one with as many lanes); the footway texture's right end is the kerb.", "Текстура проезжей части ложится один раз поперёк всех полос (как нарисованы полосные текстуры OMSI 2: берите с тем же числом полос); правый край текстуры тротуара: бордюр.")).small().color(pal().text_dim));
        // Leave room for the last line's pixel rounding at the scroll area's clip edge.
        ui.add_space(ui.spacing().item_spacing.y);
    }
}


fn quad(painter: &egui::Painter, tex: Option<egui::TextureId>, corners: [Pos2; 4], uvs: [Pos2; 4], fallback: Color32) {
    let mut mesh = match tex {
        Some(t) => egui::epaint::Mesh::with_texture(t),
        None => egui::epaint::Mesh::default(),
    };
    let col = if tex.is_some() { Color32::WHITE } else { fallback };
    for (p, uv) in corners.iter().zip(uvs) {
        mesh.vertices.push(egui::epaint::Vertex { pos: *p, uv: if tex.is_some() { uv } else { egui::epaint::WHITE_UV }, color: col });
    }
    mesh.indices.extend([0, 1, 2, 0, 2, 3]);
    painter.add(egui::Shape::mesh(mesh));
}
