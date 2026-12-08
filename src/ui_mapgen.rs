//! Map generator (Map menu): one window. The data (OpenStreetMap for the map's place, or a file;
//! the map's LiDAR surface when there is one), what to make, then a plan worked out in the
//! background and shown before anything is put on the map; Generate lays it as one undo step.

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

use glam::DVec2;

use crate::doc::{tile_origin, tile_size};
use crate::editor::Editor;
use crate::geo::Georef;
use crate::i18n::tr;
use crate::lidar::surface::{self, Surface};
use crate::mapgen::{self, catalogue, osm::OsmData, Options, Plan, Progress};

/// A plan worked out, with the surface it was made with.
pub struct Ready {
    pub plan: Plan,
    pub opt: Options,
    pub lidar: Option<Arc<Surface>>,
}

#[derive(Default)]
pub struct MapgenUi {
    /// The section is on screen (the catalogue is read only then).
    shown: bool,
    /// Asked for: the hand-made OSM import (roads by type, bus lines).
    pub manual: bool,
    opt: Options,
    osm: Option<Arc<OsmData>>,
    /// Where the data came from (shown).
    source: String,
    download: Option<Receiver<Result<OsmData, String>>>,
    reader: catalogue::Reader,
    cat_ready: bool,
    job: Option<(Arc<Progress>, Receiver<Ready>)>,
    ready: Option<Ready>,
    status: Option<(String, bool)>,
    /// Asked for: lay the plan (the app has the assets).
    pub go: Option<Ready>,
    pub cat: Option<catalogue::Catalogue>,
}

/// The map's tiles' box (world).
fn map_box(ed: &Editor) -> Option<(DVec2, DVec2)> {
    let doc = ed.doc.as_ref()?;
    let b = doc.tiles.keys().fold((DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)), |(a, b), k| (a.min(tile_origin(*k)), b.max(tile_origin(*k) + DVec2::splat(tile_size()))));
    (b.0.x < b.1.x).then_some(b)
}

impl MapgenUi {
    /// Each frame: the download and the plan polled, the catalogue read while the section is
    /// shown (the models load on the assets' threads).
    pub fn tick(&mut self, ctx: &egui::Context, lib: &crate::library::Library, roots: Option<&crate::install::Roots>, assets: Option<&mut crate::assets::Assets>) {
        self.poll(ctx);
        let shown = std::mem::take(&mut self.shown);
        if !shown {
            return;
        }
        if let (Some(r), Some(a)) = (roots, assets) {
            if !self.reader.started() {
                self.reader.start(lib, &r.omsi);
            }
            if !self.cat_ready && self.reader.poll(a) {
                self.cat_ready = true;
            }
            if !self.cat_ready {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
    }

    /// The generator's section (in the Satellite, terrain and OSM window).
    pub fn contents(&mut self, ui: &mut egui::Ui, ed: &Editor, georef: Option<Georef>) {
        self.shown = true;
        let ctx = ui.ctx().clone();
        let ctx = &ctx;
        {
            let Some(doc) = ed.doc.as_ref() else { return };
            ui.label(tr(
                "Reads OpenStreetMap (and LiDAR, when the map has it) the way a mapper would: two one-way roads side by side are one divided road, lanes and widths from tags or the scan, building heights from tags or LiDAR, trees where the scan sees crowns.",
                "Читает OpenStreetMap (и LiDAR, если он есть у карты) как маппер: две односторонние дороги рядом — одна дорога с разделителем, полосы и ширина по тегам или скану, высота домов по тегам или LiDAR, деревья там, где скан видит кроны.",
            ));
            ui.separator();
            // 1. the data
            ui.strong(tr("Data", "Данные"));
            ui.horizontal(|ui| {
                let busy = self.download.is_some();
                let can = georef.is_some() && !busy;
                if ui.add_enabled(can, egui::Button::new(tr("Download OSM for the map's area", "Скачать OSM для области карты"))).on_disabled_hover_text(tr("Find the map's place above first", "Сначала найдите место карты выше")).clicked() {
                    if let Some(bbox) = georef.as_ref().and_then(|g| crate::ui_osm::bbox(ed, g)) {
                        let (tx, rx) = channel();
                        let q = mapgen::osm::query(bbox);
                        let c = ctx.clone();
                        std::thread::spawn(move || {
                            let r = crate::geo::fetch::overpass(&q).map_err(|e| e.to_string()).and_then(|b| mapgen::osm::parse_json(&b));
                            let _ = tx.send(r);
                            c.request_repaint();
                        });
                        self.download = Some(rx);
                        self.status = Some((tr("Downloading…", "Скачивание…").into(), false));
                    }
                }
                if busy {
                    ui.spinner();
                }
                if ui.button(tr("Open a file (.osm, .json)…", "Открыть файл (.osm, .json)…")).clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("OpenStreetMap", &["osm", "xml", "json"]).pick_file() {
                        self.load_file(p);
                    }
                }
            });
            if let Some(o) = &self.osm {
                ui.label(format!("{} · {} {}, {} {}, {} {}", self.source, o.ways.len(), tr("ways", "линий"), o.areas.len(), tr("areas", "областей"), o.points.len(), tr("points", "точек")));
            }
            let lidar = surface::path_of(&doc.dir);
            if lidar.exists() {
                ui.label(format!("LiDAR: {}", tr("the map's surface is used (heights of ground, buildings and trees)", "используется поверхность карты (высоты земли, домов и деревьев)")));
            } else {
                ui.weak(tr("LiDAR: none for this map (Map → LiDAR… imports it); OSM alone is used", "LiDAR: у карты нет (Карта → LiDAR… импортирует); используется только OSM"));
            }
            if !self.cat_ready {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!("{} {}/{}", tr("Reading the installation's models", "Читаю модели установки"), self.reader.total - self.reader.left(), self.reader.total));
                });
            } else {
                let c = &self.reader.cat;
                ui.weak(format!("{} {} · {} {} · {}", c.buildings.len(), tr("building models", "моделей зданий"), c.trees.len(), tr("tree models", "моделей деревьев"), if c.asphalt.is_some() { tr("asphalt found", "асфальт найден") } else { tr("no asphalt texture", "нет текстуры асфальта") }));
            }
            ui.separator();
            // 2. what to make
            ui.strong(tr("What to make", "Что строить"));
            let o = &mut self.opt;
            let before = format!("{o:?}");
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut o.roads, tr("Roads and junctions", "Дороги и перекрёстки"));
                ui.checkbox(&mut o.paths, tr("Footpaths", "Тротуары/дорожки"));
                ui.checkbox(&mut o.buildings, tr("Buildings", "Здания"));
                ui.checkbox(&mut o.vegetation, tr("Trees and woods", "Деревья и леса"));
                ui.checkbox(&mut o.water, tr("Water", "Вода"));
                ui.checkbox(&mut o.stops, tr("Stops", "Остановки"));
                ui.add_enabled(lidar.exists(), egui::Checkbox::new(&mut o.terrain, tr("Ground from LiDAR", "Рельеф по LiDAR")));
            });
            ui.collapsing(tr("More", "Ещё"), |ui| {
                ui.checkbox(&mut o.left_hand, tr("Left-hand traffic", "Левостороннее движение"));
                ui.add(egui::Slider::new(&mut o.model_fit, 0.0..=1.0).text(tr("Use library models where they fit (0 = off, only made buildings)", "Брать модели из библиотеки, где подходят (0 = нет, только сгенерированные)")));
                ui.checkbox(&mut o.make_buildings, tr("Make 3D buildings from OSM (untextured, for your own texturing)", "Генерировать 3D-здания по OSM (без текстур, под свои текстуры)"));
                ui.add(egui::Slider::new(&mut o.forest_density, 50.0..=1200.0).text(tr("Trees a hectare in woods (without LiDAR)", "Деревьев на гектар в лесу (без LiDAR)")));
                ui.add(egui::DragValue::new(&mut o.seed).prefix(tr("Variation ", "Вариант ")));
            });
            if format!("{:?}", self.opt) != before {
                // (what is shown is made with what is ticked)
                self.ready = None;
            }
            ui.separator();
            // 3. the plan
            ui.strong(tr("Plan, then generate", "План, потом генерация"));
            if let Some((p, _)) = &self.job {
                let done = p.permille.load(Ordering::Relaxed) as f32 / 1000.0;
                let step = p.step.lock().map(|s| s.clone()).unwrap_or_default();
                ui.add(egui::ProgressBar::new(done).text(step).show_percentage());
                if ui.button(tr("Cancel", "Отмена")).clicked() {
                    p.cancel.store(true, Ordering::Relaxed);
                }
            } else {
                let can = self.osm.is_some() && self.cat_ready;
                if ui.add_enabled(can, egui::Button::new(tr("Work out the plan", "Составить план"))).clicked() {
                    if let (Some(g), Some(clip)) = (georef.clone(), map_box(ed)) {
                        self.start(ctx, g, clip, doc.dir.clone());
                    }
                }
            }
            if let Some(r) = &self.ready {
                ui.label(r.plan.summary());
                if !r.plan.notes.is_empty() {
                    egui::CollapsingHeader::new(format!("{} ({})", tr("How it was read", "Как это прочитано"), r.plan.notes.len())).show(ui, |ui| {
                        egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                            for n in &r.plan.notes {
                                ui.label(n);
                            }
                        });
                    });
                }
                if ui.button(egui::RichText::new(tr("Generate (one undo step)", "Сгенерировать (один шаг отмены)")).strong()).clicked() {
                    self.go = self.ready.take();
                    self.cat = Some(self.reader.cat.clone());
                }
            }
            if let Some((s, bad)) = &self.status {
                if *bad {
                    ui.colored_label(egui::Color32::from_rgb(220, 90, 80), s);
                } else {
                    ui.weak(s);
                }
            }
            if ui.small_button(tr("Import roads by hand instead (types per road class, bus lines)…", "Импорт дорог вручную (типы по классам дорог, автобусные линии)…")).clicked() {
                self.manual = true;
            }
        }
    }

    fn load_file(&mut self, p: PathBuf) {
        match mapgen::osm::parse_file(&p) {
            Ok(d) => {
                self.source = p.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
                self.osm = Some(Arc::new(d));
                self.ready = None;
                self.status = None;
            }
            Err(e) => self.status = Some((e, true)),
        }
    }

    /// The download and the plan, when they come.
    fn poll(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.download {
            if let Ok(r) = rx.try_recv() {
                self.download = None;
                match r {
                    Ok(d) => {
                        self.source = "OpenStreetMap".into();
                        self.osm = Some(Arc::new(d));
                        self.ready = None;
                        self.status = None;
                    }
                    Err(e) => self.status = Some((format!("{} {e}", tr("Download failed:", "Скачать не удалось:")), true)),
                }
            }
        }
        if let Some((p, rx)) = &self.job {
            match rx.try_recv() {
                Ok(r) => {
                    let cancelled = p.cancelled();
                    self.job = None;
                    if cancelled {
                        self.status = Some((tr("Cancelled", "Отменено").into(), false));
                    } else {
                        self.status = None;
                        self.ready = Some(r);
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.job = None;
                    self.status = Some((tr("The plan could not be made (see the log)", "План составить не удалось (см. журнал)").into(), true));
                }
                Err(_) => ctx.request_repaint_after(std::time::Duration::from_millis(100)),
            }
        }
    }

    fn start(&mut self, ctx: &egui::Context, georef: Georef, clip: (DVec2, DVec2), dir: PathBuf) {
        let Some(osm) = self.osm.clone() else { return };
        let progress = Arc::new(Progress::default());
        let (tx, rx) = channel();
        let (opt, cat, p, c) = (self.opt.clone(), self.reader.cat.clone(), progress.clone(), ctx.clone());
        std::thread::spawn(move || {
            p.set(10, tr("LiDAR", "LiDAR"));
            let path = surface::path_of(&dir);
            let lidar = path.exists().then(|| Surface::load(&path)).and_then(|r| r.map_err(|e| log::warn!("LiDAR surface {}: {e}", path.display())).ok()).map(Arc::new);
            let ev = mapgen::Evidence { osm: (*osm).clone(), georef, clip, lidar: lidar.clone() };
            let plan = mapgen::interpret(&ev, &opt, &cat, &p);
            let _ = tx.send(Ready { plan, lidar, opt });
            c.request_repaint();
        });
        self.job = Some((progress, rx));
        self.ready = None;
        self.status = None;
    }
}
