//! Light program templates: the lights, cycle, stops and jumps of a crossing, kept as a file
//! beside the map (`<map>\openMapper\light_templates\<name>.json`) so they can be loaded into
//! another crossing - or copied to another map's folder - and as one built-in program.

use std::path::{Path, PathBuf};

use omsi_scenery::{TrafficLight, TrafficLightPhase};
use serde::{Deserialize, Serialize};

use crate::crossing_edit::Crossing;

/// The built-in template's name.
pub const BUILTIN_NAME: &str = "2-roads basic intersection";

/// The file format's version.
const VERSION: u32 = 1;

/// A light program: what a template saves and a load replaces.
#[derive(Clone, Debug, PartialEq)]
pub struct Template {
    pub name: String,
    pub cycle: Option<f32>,
    pub lights: Vec<TrafficLight>,
    pub stops: Vec<[f32; 3]>,
    pub jumps: Vec<[f32; 4]>,
}

/// Where a template comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum Origin {
    Builtin,
    File(PathBuf),
}

impl Origin {
    pub fn describe(&self) -> String {
        match self {
            Origin::Builtin => "built-in".to_string(),
            Origin::File(p) => p.display().to_string(),
        }
    }
}

/// One entry of the template menu.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub template: Template,
    pub origin: Origin,
}

#[derive(Serialize, Deserialize)]
struct FilePhase {
    state: i32,
    duration: f32,
}

#[derive(Serialize, Deserialize)]
struct FileLight {
    name: String,
    approach_dist: Option<f32>,
    phases: Vec<FilePhase>,
}

#[derive(Serialize, Deserialize)]
struct FileTemplate {
    version: u32,
    name: String,
    cycle: Option<f32>,
    lights: Vec<FileLight>,
    stops: Vec<[f32; 3]>,
    jumps: Vec<[f32; 4]>,
}

impl Template {
    /// The template of what a crossing has now.
    pub fn of(crossing: &Crossing, name: &str) -> Template {
        Template { name: name.to_string(), cycle: crossing.cycle, lights: crossing.lights.clone(), stops: crossing.stops.clone(), jumps: crossing.jumps.clone() }
    }

    pub fn to_json(&self) -> String {
        let f = FileTemplate {
            version: VERSION,
            name: self.name.clone(),
            cycle: self.cycle,
            lights: self
                .lights
                .iter()
                .map(|l| FileLight { name: l.name.clone(), approach_dist: l.approach_dist, phases: l.phases.iter().map(|p| FilePhase { state: p.state, duration: p.duration }).collect() })
                .collect(),
            stops: self.stops.clone(),
            jumps: self.jumps.clone(),
        };
        serde_json::to_string_pretty(&f).unwrap_or_default()
    }

    /// Read a template; an error says why it cannot be (a damaged file, another version).
    pub fn from_json(text: &str) -> Result<Template, String> {
        let f: FileTemplate = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if f.version != VERSION {
            return Err(format!("version {} (only {VERSION} is read)", f.version));
        }
        Ok(Template {
            name: f.name,
            cycle: f.cycle,
            lights: f
                .lights
                .into_iter()
                .map(|l| TrafficLight { name: l.name, approach_dist: l.approach_dist, phases: l.phases.into_iter().map(|p| TrafficLightPhase { state: p.state, duration: p.duration }).collect() })
                .collect(),
            stops: f.stops,
            jumps: f.jumps,
        })
    }
}

/// The built-in "2-roads basic intersection": 65 s, two roads and their pedestrians.
pub fn builtin() -> Template {
    let light = |name: &str, phases: &[(i32, f32)]| TrafficLight {
        name: name.to_string(),
        phases: phases.iter().map(|&(state, duration)| TrafficLightPhase { state, duration }).collect(),
        approach_dist: None,
    };
    // (the states are the game's: 0 red, 3 red-yellow, 6 green, 9 yellow)
    Template {
        name: BUILTIN_NAME.to_string(),
        cycle: Some(65.0),
        lights: vec![
            light("Road_1", &[(3, 2.0), (6, 25.0), (9, 3.0), (0, 5.0)]),
            light("Road_2", &[(0, 30.0), (3, 2.0), (6, 25.0), (9, 3.0), (0, 5.0)]),
            light("Road_1_PED", &[(0, 2.0), (6, 20.0), (0, 0.0)]),
            light("Road_2_PED", &[(0, 32.0), (6, 20.0), (0, 1.0)]),
        ],
        stops: Vec::new(),
        jumps: Vec::new(),
    }
}

/// The folder of a map's templates.
pub fn folder(map_dir: &Path) -> PathBuf {
    map_dir.join("openMapper").join("light_templates")
}

/// The file a template of this name is kept in.
pub fn file_of(map_dir: &Path, name: &str) -> PathBuf {
    folder(map_dir).join(format!("{}.json", crate::editable::safe_name(name)))
}

/// Whether `name` is the built-in's (any case).
pub fn is_builtin_name(name: &str) -> bool {
    name.trim().eq_ignore_ascii_case(BUILTIN_NAME)
}

/// The menu: the built-in first, then the map's own templates by name. A file that is not a
/// version 1 template is left out, with a warning.
pub fn list(map_dir: &Path) -> Vec<Entry> {
    let mut out = vec![Entry { template: builtin(), origin: Origin::Builtin }];
    let mut own: Vec<Entry> = Vec::new();
    if let Ok(dir) = std::fs::read_dir(folder(map_dir)) {
        for e in dir.flatten() {
            let path = e.path();
            if !path.extension().is_some_and(|x| x.eq_ignore_ascii_case("json")) {
                continue;
            }
            let read = std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| Template::from_json(&String::from_utf8_lossy(&b)));
            match read {
                Ok(t) => own.push(Entry { template: t, origin: Origin::File(path) }),
                Err(why) => log::warn!("light template {} is not listed: {why}", path.display()),
            }
        }
    }
    own.sort_by(|a, b| a.template.name.to_lowercase().cmp(&b.template.name.to_lowercase()).then_with(|| a.origin_path().cmp(&b.origin_path())));
    out.extend(own);
    out
}

impl Entry {
    fn origin_path(&self) -> Option<&Path> {
        match &self.origin {
            Origin::File(p) => Some(p),
            Origin::Builtin => None,
        }
    }
}

/// Write the template to the map's folder (a temporary file, then renamed over it). The path.
pub fn save(map_dir: &Path, t: &Template) -> Result<PathBuf, String> {
    let name = t.name.trim();
    if name.is_empty() {
        return Err("the name is empty".into());
    }
    if is_builtin_name(name) {
        return Err("that name is the built-in template's".into());
    }
    let path = file_of(map_dir, name);
    let text = t.to_json();
    let tmp = path.with_extension("json.tmp");
    std::fs::create_dir_all(folder(map_dir)).map_err(|e| format!("{}: {e}", folder(map_dir).display()))?;
    std::fs::write(&tmp, &text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("{}: {e}", path.display())
    })?;
    log::info!("light template saved: path={} json=\n{text}", path.display());
    Ok(path)
}

/// Delete a template's file.
pub fn delete(path: &Path) -> Result<(), String> {
    std::fs::remove_file(path).map_err(|e| format!("{}: {e}", path.display()))?;
    log::info!("light template deleted: {}", path.display());
    Ok(())
}

/// A light program in text, for the log: every light and all its phases, the cycle, the stops
/// and the jumps.
pub fn describe(lights: &[TrafficLight], cycle: Option<f32>, stops: &[[f32; 3]], jumps: &[[f32; 4]]) -> String {
    let mut out = format!("cycle={cycle:?} lights={}", lights.len());
    for (i, l) in lights.iter().enumerate() {
        let phases: Vec<String> = l.phases.iter().map(|p| format!("({}, {}s)", p.state, p.duration)).collect();
        out.push_str(&format!("\n  light {i} {:?} approach_dist={:?} phases=[{}]", l.name, l.approach_dist, phases.join(" ")));
    }
    out.push_str(&format!("\n  stops={stops:?} jumps={jumps:?}"));
    out
}

/// What a load cleared, for the message and the log.
#[derive(Debug, Default, PartialEq)]
pub struct Dropped {
    /// Each path that had a light: (path index, the light it named).
    pub paths: Vec<(usize, i32)>,
    /// Each signal head position removed: (index, the light it showed).
    pub signals: Vec<(usize, usize)>,
}

/// Replace the crossing's light program by the template: lights, cycle, stops and jumps.
/// What named a light by its number is cleared, whatever the number: the template's lights
/// may be other lights in another order, so every path's light and every signal head position
/// is set again.
pub fn apply(crossing: &mut Crossing, t: &Template, origin: &Origin) -> Dropped {
    log::info!(
        "light template load: name={:?} from={}\nbefore: {}\nafter: {}",
        t.name,
        origin.describe(),
        describe(&crossing.lights, crossing.cycle, &crossing.stops, &crossing.jumps),
        describe(&t.lights, t.cycle, &t.stops, &t.jumps)
    );
    // (the old lights' names, before they are replaced)
    let old_name = |l: i64| usize::try_from(l).ok().and_then(|i| crossing.lights.get(i)).map(|l| l.name.clone()).unwrap_or_else(|| "no such light".to_string());
    let mut dropped = Dropped::default();
    let mut said: Vec<String> = Vec::new();
    for (i, p) in crossing.paths.iter().enumerate() {
        if let Some(l) = p.light {
            said.push(format!("light template load: path {i} light {l} ({}) cleared", old_name(l as i64)));
            dropped.paths.push((i, l));
        }
    }
    for (n, s) in crossing.signals.iter().enumerate() {
        said.push(format!("light template load: signal head #{n} removed (light={} ({}) x={} fwd={} up={} heading={})", s.light, old_name(s.light as i64), s.x, s.fwd, s.up, s.heading));
        dropped.signals.push((n, s.light));
    }
    for line in &said {
        log::info!("{line}");
    }
    crossing.lights = t.lights.clone();
    crossing.cycle = t.cycle;
    crossing.stops = t.stops.clone();
    crossing.jumps = t.jumps.clone();
    for p in &mut crossing.paths {
        p.light = None;
    }
    crossing.signals.clear();
    dropped
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crossing_config::SignalPoint;
    use crate::crossing_edit::Path as CPath;

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("openmapper-light-template-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn sample() -> Crossing {
        let mut c = Crossing::default();
        c.lights = vec![
            TrafficLight { name: "A".into(), phases: vec![TrafficLightPhase { state: 6, duration: 12.5 }, TrafficLightPhase { state: 0, duration: 0.0 }], approach_dist: Some(30.0) },
            TrafficLight { name: "B".into(), phases: vec![TrafficLightPhase { state: 9, duration: 3.0 }], approach_dist: None },
        ];
        c.cycle = Some(40.0);
        c.stops = vec![[0.0, 10.0, 1.0]];
        c.jumps = vec![[1.0, 20.0, 1.0, 5.0]];
        c
    }

    #[test]
    fn light_template_save_and_read_back() {
        let dir = temp("save");
        let c = sample();
        let t = Template::of(&c, "My plan");
        let path = save(&dir, &t).unwrap();
        assert!(path.starts_with(folder(&dir)));
        let all = list(&dir);
        assert_eq!(all[0].origin, Origin::Builtin, "the built-in comes first");
        assert_eq!(all.len(), 2);
        let got = &all[1].template;
        assert_eq!(got.lights, c.lights);
        assert_eq!(got.cycle, c.cycle);
        assert_eq!(got.stops, c.stops);
        assert_eq!(got.jumps, c.jumps);
        // (a cycle of null is a program with no group line)
        let mut none = t.clone();
        none.name = "No cycle".into();
        none.cycle = None;
        assert_eq!(Template::from_json(&none.to_json()).unwrap().cycle, None);
        assert!(save(&dir, &Template::of(&c, "  ")).is_err(), "no empty name");
        assert!(save(&dir, &Template::of(&c, "2-ROADS basic intersection")).is_err(), "not the built-in's name");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn bound_crossing() -> Crossing {
        let mut c = sample();
        c.lights[0].name = "BRT".into();
        c.lights[1].name = "Side".into();
        c.paths = vec![CPath { light: Some(0), ..CPath::default() }, CPath { light: Some(1), ..CPath::default() }, CPath::default()];
        c.signals = vec![SignalPoint { light: 0, ..Default::default() }, SignalPoint { light: 1, ..Default::default() }];
        c
    }

    #[test]
    fn light_template_load_clears_every_binding_even_for_the_same_count() {
        let mut c = bound_crossing();
        // (the same two lights, the other way round: a binding kept by number would swap)
        let t = Template { name: "Swapped".into(), cycle: Some(30.0), lights: vec![c.lights[1].clone(), c.lights[0].clone()], stops: vec![], jumps: vec![] };
        let d = apply(&mut c, &t, &Origin::Builtin);
        assert!(c.paths.iter().all(|p| p.light.is_none()));
        assert!(c.signals.is_empty());
        assert_eq!(d.paths, vec![(0, 0), (1, 1)]);
        assert_eq!(d.signals, vec![(0, 0), (1, 1)]);
        assert_eq!((c.lights.clone(), c.cycle, c.stops.clone(), c.jumps.clone()), (t.lights, t.cycle, t.stops, t.jumps));
    }

    #[test]
    fn light_template_load_of_a_longer_or_shorter_program_clears_everything_too() {
        for count in [1usize, 4] {
            let mut c = bound_crossing();
            let one = c.lights[0].clone();
            let t = Template { name: "N".into(), cycle: None, lights: vec![one; count], stops: vec![], jumps: vec![] };
            let d = apply(&mut c, &t, &Origin::Builtin);
            assert!(c.paths.iter().all(|p| p.light.is_none()) && c.signals.is_empty(), "{count} lights");
            assert_eq!((d.paths.len(), d.signals.len()), (2, 2));
            assert_eq!(c.lights.len(), count);
        }
    }

    #[test]
    fn light_template_builtin_runs_as_the_plan_says() {
        let mut c = Crossing::default();
        apply(&mut c, &builtin(), &Origin::Builtin);
        assert_eq!(c.cycle_len(), 65.0);
        assert_eq!(c.cycle, Some(65.0));
        let road = |c: &Crossing, name: &str, t: f32| {
            let i = c.lights.iter().position(|l| l.name == name).unwrap();
            let p = c.phase_at(i, t).unwrap();
            c.lights[i].phases[p].state
        };
        assert_eq!(road(&c, "Road_1", 1.0), 3, "red-yellow");
        assert_eq!(road(&c, "Road_1", 10.0), 6, "green");
        assert_eq!(road(&c, "Road_2", 10.0), 0, "red");
        assert_eq!(road(&c, "Road_2", 40.0), 6, "green");
        // (the last red holds to the cycle's end)
        assert_eq!(road(&c, "Road_1", 64.0), 0);
    }

    #[test]
    fn light_template_other_versions_and_damaged_files_are_not_listed() {
        let dir = temp("versions");
        let t = Template::of(&sample(), "Good");
        save(&dir, &t).unwrap();
        let f = folder(&dir);
        std::fs::write(f.join("v2.json"), t.to_json().replace("\"version\": 1", "\"version\": 2")).unwrap();
        std::fs::write(f.join("broken.json"), "{ not json").unwrap();
        let names: Vec<String> = list(&dir).into_iter().map(|e| e.template.name).collect();
        assert_eq!(names, vec![BUILTIN_NAME.to_string(), "Good".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
