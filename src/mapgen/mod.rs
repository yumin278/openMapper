//! The map generator (docs/mapgen.md): a whole map made from OpenStreetMap, LiDAR and terrain
//! data. The sources are read as evidence into one [`Plan`] on a worker thread (plain data, no
//! editor state, the same sources giving the same plan), the plan is shown, and [`lay`] puts it
//! on the map.

pub mod buildings;
pub mod catalogue;
pub mod green;
pub mod osm;
pub mod roads;

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

use glam::DVec2;

use crate::geo::Georef;
use crate::lidar::surface::Surface;

/// What the generator makes, and how.
#[derive(Clone, Debug)]
pub struct Options {
    pub roads: bool,
    /// Footways and paths (not sidewalks: those are part of the roads).
    pub paths: bool,
    pub buildings: bool,
    pub vegetation: bool,
    pub water: bool,
    pub stops: bool,
    /// The ground made from LiDAR (or left as it is).
    pub terrain: bool,
    /// Traffic keeps left (road markings, stops' sides).
    pub left_hand: bool,
    /// Buildings: the catalogue's models are used where one fits this well (0 none fits ever:
    /// every building made; 1 anything goes).
    pub model_fit: f64,
    /// Buildings no model fits are made (extruded footprints with roofs), else left out.
    pub make_buildings: bool,
    /// Trees: how dense woods are sown where LiDAR does not give the trees (trees a hectare).
    pub forest_density: f64,
    /// The randomness of the choices (models, turns), so a run can be made again exactly.
    pub seed: u64,
}

impl Default for Options {
    fn default() -> Options {
        Options { roads: true, paths: true, buildings: true, vegetation: true, water: true, stops: true, terrain: true, left_hand: false, model_fit: 0.0, make_buildings: true, forest_density: 400.0, seed: 1 }
    }
}

/// What the generator reads.
pub struct Evidence {
    pub osm: osm::OsmData,
    pub georef: Georef,
    /// The area made (world metres, the map's tiles that are there or will be).
    pub clip: (DVec2, DVec2),
    pub lidar: Option<Arc<Surface>>,
}

impl Evidence {
    pub fn world(&self, p: osm::LatLon) -> DVec2 {
        self.georef.world(p.0, p.1)
    }

    pub fn inside(&self, p: DVec2) -> bool {
        p.x >= self.clip.0.x && p.y >= self.clip.0.y && p.x <= self.clip.1.x && p.y <= self.clip.1.y
    }
}

/// How far the plan has come (0..1000) and what it is on; cancelled from the window.
#[derive(Default)]
pub struct Progress {
    pub permille: AtomicU32,
    pub step: std::sync::Mutex<String>,
    pub cancel: AtomicBool,
}

impl Progress {
    pub fn set(&self, permille: u32, step: &str) {
        self.permille.store(permille.min(1000), Ordering::Relaxed);
        if let Ok(mut s) = self.step.lock() {
            *s = step.to_string();
        }
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

/// An area of water (world rings) with its islands.
#[derive(Clone, Debug)]
pub struct WaterPlan {
    pub outer: Vec<DVec2>,
    pub islands: Vec<Vec<DVec2>>,
}

/// A stop as OSM has it.
#[derive(Clone, Debug)]
pub struct StopPlan {
    pub at: DVec2,
    pub name: String,
    pub tram: bool,
}

/// The map to be made.
#[derive(Default)]
pub struct Plan {
    pub roads: Option<roads::RoadPlan>,
    pub buildings: Vec<buildings::BuildingPlan>,
    pub trees: Vec<green::TreePlan>,
    pub water: Vec<WaterPlan>,
    pub stops: Vec<StopPlan>,
    /// What was read and how (said in the window before anything is laid).
    pub notes: Vec<String>,
}

impl Plan {
    /// One line of what it holds.
    pub fn summary(&self) -> String {
        use crate::i18n::tr;
        let (streets, divided) = self.roads.as_ref().map(|r| (r.net.streets.len(), r.net.streets.iter().filter(|s| s.median > 0.0).count())).unwrap_or((0, 0));
        let made = self.buildings.iter().filter(|b| b.model.is_none()).count();
        format!(
            "{streets} {} ({divided} {}), {} {} ({made} {}), {} {}, {} {}, {} {}",
            tr("roads", "дорог"),
            tr("divided", "с разделителем"),
            self.buildings.len(),
            tr("buildings", "зданий"),
            tr("made", "сгенерировано"),
            self.trees.len(),
            tr("trees", "деревьев"),
            self.water.len(),
            tr("water areas", "водоёмов"),
            self.stops.len(),
            tr("stops", "остановок"),
        )
    }
}

/// The plan made from the evidence (pure: a worker thread runs it).
pub fn interpret(ev: &Evidence, opt: &Options, cat: &catalogue::Catalogue, progress: &Progress) -> Plan {
    let mut plan = Plan::default();
    if opt.roads {
        progress.set(50, crate::i18n::tr("Roads", "Дороги"));
        let r = roads::plan(ev, opt);
        plan.notes.extend(r.notes.iter().cloned());
        plan.roads = Some(r);
    }
    if progress.cancelled() {
        return plan;
    }
    // (what the roads take up: nothing else goes there)
    let corridors = plan.roads.as_ref().map(|r| r.corridors()).unwrap_or_default();
    if opt.buildings {
        progress.set(350, crate::i18n::tr("Buildings", "Здания"));
        plan.buildings = buildings::plan(ev, opt, cat, &corridors);
    }
    if progress.cancelled() {
        return plan;
    }
    if opt.water {
        progress.set(550, crate::i18n::tr("Water", "Вода"));
        plan.water = water(ev);
    }
    if opt.vegetation {
        progress.set(650, crate::i18n::tr("Vegetation", "Растительность"));
        let footprints: Vec<Vec<DVec2>> = plan.buildings.iter().map(|b| b.outline.clone()).collect();
        let water: Vec<Vec<DVec2>> = plan.water.iter().map(|w| w.outer.clone()).collect();
        plan.trees = green::plan(ev, opt, cat, &green::Keep { corridors: &corridors, buildings: &footprints, water: &water });
    }
    if opt.stops {
        plan.stops = stops(ev);
    }
    progress.set(1000, crate::i18n::tr("Plan ready", "План готов"));
    plan
}

/// Water areas: `natural=water`, `water=*`, `waterway=riverbank`, `landuse=reservoir|basin`.
fn water(ev: &Evidence) -> Vec<WaterPlan> {
    let w = |p: &osm::LatLon| ev.world(*p);
    ev.osm
        .areas
        .iter()
        .filter(|a| a.tag("natural") == "water" || !a.tag("water").is_empty() || a.tag("waterway") == "riverbank" || matches!(a.tag("landuse"), "reservoir" | "basin"))
        .flat_map(|a| {
            let islands: Vec<Vec<DVec2>> = a.inner.iter().map(|r| r.iter().map(w).collect()).collect();
            a.outer.iter().map(move |r| WaterPlan { outer: r.iter().map(w).collect(), islands: islands.clone() }).collect::<Vec<_>>()
        })
        .filter(|p| p.outer.iter().any(|q| ev.inside(*q)))
        .collect()
}

/// Bus, trolleybus and tram stops (a platform and its stop position count once).
fn stops(ev: &Evidence) -> Vec<StopPlan> {
    let mut out: Vec<StopPlan> = Vec::new();
    for p in &ev.osm.points {
        let bus = p.tag("highway") == "bus_stop" || (p.tag("public_transport") == "platform" && (p.tag("bus") == "yes" || p.tag("trolleybus") == "yes"));
        let tram = p.tag("railway") == "tram_stop" || (p.tag("public_transport") == "platform" && p.tag("tram") == "yes");
        if !bus && !tram {
            continue;
        }
        let at = ev.world(p.at);
        if !ev.inside(at) {
            continue;
        }
        let name = p.tag("name").to_string();
        // (the same stop drawn twice, as a node and as a platform)
        if out.iter().any(|s| (s.at - at).length() < 15.0 && s.name == name) {
            continue;
        }
        out.push(StopPlan { at, name, tram });
    }
    out
}

/// What laying the plan made.
#[derive(Debug, Default, Clone)]
pub struct Report {
    pub roads: usize,
    pub junctions: usize,
    pub buildings: usize,
    pub made_models: usize,
    pub trees: usize,
    pub water: usize,
    pub stops: usize,
    /// Rails and tram tracks laid (pieces).
    pub tracks: usize,
    pub tiles_added: usize,
    pub problems: Vec<String>,
}

pub use lay::lay;

mod lay;
