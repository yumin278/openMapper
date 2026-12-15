//! Roads read from OpenStreetMap as a road designer reads them: the ways into a street model
//! (`crate::street_model`: chains, divided roads from carriageways running side by side,
//! sidewalks taken into their street, slip roads as merges), each street's cross-section from
//! its tags (`lanes`, `lanes:forward/backward`, `width`), a LiDAR measure of its carriageway
//! where there is no tag, and the class's usual lanes where there is neither.

use std::collections::HashMap;

use glam::DVec2;

use super::{Evidence, Options};
use crate::street_model::{self, Network, RawWay};

/// Lane width (m) the cross-sections are made with.
pub const LANE: f64 = 3.4;

/// Where a street's width came from (shown in the window).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Tags,
    Lidar,
    Usual,
}

pub struct RoadPlan {
    pub net: Network,
    pub heights: Option<std::sync::Arc<street_model::Heights>>,
    pub structures: [usize;4],
    pub standalone_trams: Vec<i64>,
    /// Per street: lanes forward and back (a divided street's two carriageways), and where
    /// they came from.
    pub lanes: Vec<(u8, u8, Source)>,
    /// Railways and tram tracks (world polylines, their kind).
    pub tracks: Vec<(Vec<DVec2>, bool)>,
    /// Embedded tram ways deferred until their owning road is actually laid.
    pub embedded_tracks: Vec<(Vec<DVec2>, i64)>,
    pub notes: Vec<String>,
}

impl RoadPlan {
    /// What the roads take up: (axis, half width with sidewalks), for keeping buildings and
    /// trees off them.
    pub fn corridors(&self) -> Vec<(Vec<DVec2>, f64)> {
        self.net.streets.iter().enumerate().map(|(i, s)| (s.axis.clone(), self.net.corridor(i))).chain(self.tracks.iter().map(|t| (t.0.clone(), 3.0))).collect()
    }
}

/// The ways OSM has as the street model takes them (world metres; a way drawn against its
/// one-way direction, `oneway=-1`, turned round).
pub fn raw_ways(ev: &Evidence) -> Vec<RawWay> {
    let mut out = Vec::new();
    for w in ev.osm.ways.iter().filter(|w| !skipped(w) && (!w.tag("highway").is_empty() ||
        (w.tag("railway") == "tram" && !w.tag("cs1:lanes").is_empty()
            && w.tag("cs1:road").is_empty() && matches!(w.tag("embedded"), "" | "no")))) {
        let mut pts: Vec<DVec2> = w.pts.iter().map(|p| ev.world(*p)).collect();
        let mut nodes = w.nodes.clone();
        if nodes.len() != pts.len() || pts.len() < 2 {
            continue;
        }
        // (only what reaches into the area: a way far outside is left to its own map)
        if !pts.iter().any(|p| ev.inside(*p)) {
            continue;
        }
        let mut tags = w.tags.clone();
        if w.tag("oneway") == "-1" {
            pts.reverse();
            nodes.reverse();
            tags.insert("oneway".into(), "yes".into());
            // Preserve the original tag for diagnostics; the street model mirrors it exactly once.
            tags.insert(crate::street_model::cs1::REVERSED_TAG.into(), "yes".into());
            // (its lanes forward and back change places)
            let (f, b) = (tags.remove("lanes:forward"), tags.remove("lanes:backward"));
            if let Some(b) = b {
                tags.insert("lanes:forward".into(), b);
            }
            if let Some(f) = f {
                tags.insert("lanes:backward".into(), f);
            }
        }
        out.push(RawWay { id: w.id, tags, nodes, pts });
    }
    // service ways touching no other road (a car park's aisle mapped on its own, a yard): they
    // would stand on the map as loose strips of asphalt
    let mut uses: HashMap<i64, u32> = HashMap::new();
    for w in &out {
        for n in &w.nodes {
            *uses.entry(*n).or_default() += 1;
        }
    }
    out.retain(|w| {
        let service = matches!(w.tag("highway"), "service" | "track");
        !service || w.nodes.iter().any(|n| uses.get(n).copied().unwrap_or(0) > 1)
    });
    out
}

/// Ways of the highway key that are not roads to build: a car park's aisles, driveways, ways
/// planned or being built, areas, platforms and corridors.
fn skipped(w: &super::osm::Way) -> bool {
    matches!(w.tag("highway"), "construction" | "proposed" | "planned" | "abandoned" | "razed" | "platform" | "corridor" | "elevator" | "raceway" | "bus_stop" | "services" | "rest_area")
        || matches!(w.tag("service"), "parking_aisle" | "driveway" | "drive-through" | "emergency_access")
        || w.tag("area") == "yes"
}

fn num(s: &str) -> Option<f64> {
    s.trim().trim_end_matches('m').trim().replace(',', ".").parse::<f64>().ok().filter(|v| *v > 0.0)
}

/// The lanes a way's tags give: (forward, back), None where they say nothing.
pub fn tagged_lanes(tags: &HashMap<String, String>, oneway: bool) -> Option<(u8, u8)> {
    let t = |k: &str| tags.get(k).and_then(|v| num(v)).map(|v| v.round() as u8);
    let (f, b, all) = (t("lanes:forward"), t("lanes:backward"), t("lanes"));
    if oneway {
        return all.or(f).map(|n| (n.max(1), 0));
    }
    match (f, b, all) {
        (Some(f), Some(b), _) => Some((f.max(1), b.max(1))),
        (Some(f), None, Some(a)) => Some((f.max(1), a.saturating_sub(f).max(1))),
        (None, Some(b), Some(a)) => Some((a.saturating_sub(b).max(1), b.max(1))),
        (None, None, Some(a)) => Some((a.div_ceil(2).max(1), (a / 2).max(1))),
        _ => None,
    }
}

/// The lanes a road of this kind usually has each way where nothing says (a divided road's
/// carriageway, or each way of an undivided one).
pub fn usual_lanes(highway: &str, divided: bool, oneway: bool) -> u8 {
    let h = highway.trim_end_matches("_link");
    let link = highway.ends_with("_link");
    if link {
        return 1;
    }
    match (h, divided || oneway) {
        ("motorway", _) => 2,
        ("trunk", true) => 2,
        ("primary", true) => 2,
        ("secondary", true) => 2,
        _ => 1,
    }
}

/// The plan of the roads.
pub fn plan(ev: &Evidence, opt: &Options) -> RoadPlan {
    let ways = raw_ways(ev);
    let ele: HashMap<i64,f64> = ev.osm.points.iter().filter_map(|p| {
        Some((p.id,p.tag("ele").trim().parse::<f64>().ok().filter(|z|z.is_finite())?))
    }).collect();
    let heights = street_model::Heights::cs1(&ways,&ele);
    let mut structures = [0;4];
    for w in ways.iter().filter(|w|!w.tag("cs1:lanes").is_empty()) {
        let index = match w.tag("cs1:structure") {
            "bridge"=>0, "tunnel"=>1, "portal"=>2, _=>continue,
        };
        structures[index]+=1;
        if w.nodes.iter().any(|id|!ele.contains_key(id)) { structures[3]+=1; }
        log::info!("CS1 way={} cs1:structure={} ele={:?}",w.id,w.tag("cs1:structure"),
            [w.nodes.first(),w.nodes.last()].map(|id|id.and_then(|id|ele.get(id))));
    }
    let by_id: HashMap<i64, &RawWay> = ways.iter().map(|w| (w.id, w)).collect();
    let mut net = street_model::network(&ways);
    let mut lanes = Vec::with_capacity(net.streets.len());
    let mut tagged = 0;
    let mut measured = 0;
    for (i, s) in net.streets.iter_mut().enumerate() {
        if let Some(section) = net.cs1_sections.get(&i) {
            let (f, b) = section.car_counts();
            s.width = section.carriageway_width();
            lanes.push((f, b, Source::Tags));
            tagged += 1;
            continue;
        }
        let divided = s.median > 0.0;
        let members: Vec<&RawWay> = s.ways.iter().filter_map(|id| by_id.get(id).copied()).collect();
        let highway = members.first().map(|w| w.tag("highway").to_string()).unwrap_or_default();
        // tags: a divided street's two carriageways each say their own (one-way) lanes
        let from_tags = if divided {
            let mut per: Vec<u8> = members.iter().filter_map(|w| tagged_lanes(&w.tags, true).map(|l| l.0)).collect();
            // (the narrower: a carriageway's extra lanes are turning lanes before a junction)
            per.sort_unstable();
            per.first().map(|n| (*n, *n))
        } else {
            members.iter().filter_map(|w| tagged_lanes(&w.tags, s.oneway)).max_by_key(|l| l.0 + l.1)
        };
        let width_tag = members.iter().filter_map(|w| num(w.tag("width"))).fold(None, |a: Option<f64>, b| Some(a.map_or(b, |a| a.max(b))));
        let (f, b, src) = if let Some((f, b)) = from_tags {
            tagged += 1;
            (f, b, Source::Tags)
        } else if let Some(w) = width_tag.filter(|_| !divided) {
            tagged += 1;
            let n = ((w / LANE).round() as u8).max(1);
            if s.oneway { (n, 0, Source::Tags) } else { (n.div_ceil(2), (n / 2).max(1), Source::Tags) }
        } else if let Some(m) = ev.lidar.as_ref().and_then(|l| measure(l, s)) {
            measured += 1;
            let n = ((m / LANE).round() as u8).max(1);
            if s.oneway { (n, 0, Source::Lidar) } else if divided { let k = n.div_ceil(2).max(1); (k, k, Source::Lidar) } else { (n.div_ceil(2), (n / 2).max(1), Source::Lidar) }
        } else {
            let n = usual_lanes(&highway, divided, s.oneway);
            if s.oneway { (n, 0, Source::Usual) } else { (n, n, Source::Usual) }
        };
        // the street's carriageway width from its lanes (a divided one: both carriageways)
        s.width = (f + b) as f64 * LANE;
        if divided {
            // (the axes are at least the carriageways apart: a median of 1 m at the least)
            s.median = s.median.max(s.width * 0.5 + 1.0);
        }
        lanes.push((f, b, src));
    }
    uniform_sections(&mut net, &mut lanes);
    street_model::smooth_joints(&mut net);
    net.settle_paths();
    if !opt.paths {
        net.paths.clear();
    }
    let embedded_owners: std::collections::HashSet<i64> = net.cs1_sections.iter()
        .filter(|(_, section)| section.has_tram())
        .flat_map(|(i, _)| net.streets[*i].ways.iter().copied()).collect();
    let mut standalone_trams = Vec::new();
    let mut tracks = Vec::new();
    let mut embedded_tracks = Vec::new();
    for w in ev.osm.ways.iter().filter(|w| matches!(w.tag("railway"), "rail" | "tram" | "light_rail" | "narrow_gauge") ) {
        if w.tag("railway") == "tram" && embedded_owners.contains(&w.id) {
            if w.tag("highway").is_empty() { standalone_trams.push(w.id); }
            continue;
        }
        if !matches!(w.tag("tunnel"), "" | "no") { continue; }
        let pts: Vec<_> = w.pts.iter().map(|p| ev.world(*p)).collect();
        if !pts.iter().any(|p| ev.inside(*p)) { continue; }
        let tram = w.tag("railway") == "tram";
        if let Some(owner) = w.tag("cs1:road").parse::<i64>().ok().filter(|id| tram && embedded_owners.contains(id)) {
            embedded_tracks.push((pts, owner));
        } else {
            tracks.push((pts, tram));
        }
    }
    let divided = net.streets.iter().filter(|s| s.median > 0.0).count();
    let mut notes = vec![format!(
        "{} {} {}, {divided} {}; {} {tagged}, {} {measured}",
        crate::i18n::tr("Roads:", "Дороги:"),
        net.streets.len(),
        crate::i18n::tr("streets", "улиц"),
        crate::i18n::tr("divided (two carriageways made one)", "с разделителем (две проезжие части — одна дорога)"),
        crate::i18n::tr("lanes from tags", "полосы из тегов"),
        crate::i18n::tr("measured on LiDAR", "измерены по LiDAR"),
    )];
    if !net.merges.is_empty() {
        notes.push(format!("{} {}", crate::i18n::tr("Slip roads merging:", "Съезды и въезды:"), net.merges.len()));
    }
    RoadPlan { net, heights, structures, standalone_trams, lanes, tracks, embedded_tracks, notes }
}

/// A street's carriageway width measured on the LiDAR surface: across its axis every 10 m, the
/// paved band round the axis whose ground is level (within 6 cm of the axis's own, no kerb step)
/// and has nothing standing on it; the median of the samples. None where the surface does not
/// cover it or the samples disagree.
pub fn measure(l: &Surface, s: &street_model::Street) -> Option<f64> {
    let ax = &s.axis;
    let len: f64 = ax.windows(2).map(|w| (w[1] - w[0]).length()).sum();
    if len < 20.0 {
        return None;
    }
    let mut widths = Vec::new();
    let mut along = 5.0;
    let half = if s.median > 0.0 { s.median * 0.5 } else { 0.0 };
    while along < len - 5.0 {
        let (p, d) = point_at(ax, along);
        along += 10.0;
        let n = DVec2::new(d.y, -d.x);
        // a divided street: one carriageway, beside the axis
        let centre = p + n * half;
        let Some(z0) = l.ground_at(centre) else { continue };
        let reach = |sign: f64| -> Option<f64> {
            let mut last = 0.0;
            let mut x = 0.25;
            while x < 14.0 {
                let q = centre + n * (sign * x);
                let z = l.ground_at(q)?;
                let up = l.height_above_ground_at(q).unwrap_or(0.0);
                if (z - z0).abs() > 0.06 || up > 0.5 {
                    return Some(last);
                }
                last = x;
                x += 0.25;
            }
            Some(last)
        };
        if let (Some(a), Some(b)) = (reach(1.0), reach(-1.0)) {
            let w = a + b;
            if (2.5..30.0).contains(&w) {
                widths.push(w);
            }
        }
    }
    if widths.len() < 3 {
        return None;
    }
    widths.sort_by(|a, b| a.total_cmp(b));
    let m = widths[widths.len() / 2];
    // (they must agree: half of them within 15 % of the median)
    let close = widths.iter().filter(|w| (*w - m).abs() < m * 0.15).count();
    (close * 2 >= widths.len()).then(|| if s.median > 0.0 { m * 2.0 } else { m })
}

use crate::lidar::surface::Surface;

/// The point and direction `s` metres along a polyline.
fn point_at(line: &[DVec2], s: f64) -> (DVec2, DVec2) {
    let mut left = s;
    for w in line.windows(2) {
        let l = (w[1] - w[0]).length();
        if left <= l || l <= 0.0 {
            let d = (w[1] - w[0]).normalize_or_zero();
            return (w[0] + d * left.min(l), d);
        }
        left -= l;
    }
    let n = line.len();
    (line[n - 1], (line[n - 1] - line[n - 2]).normalize_or_zero())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(v: &[(&str, &str)]) -> HashMap<String, String> {
        v.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn lanes_from_tags() {
        assert_eq!(tagged_lanes(&tags(&[("lanes", "4")]), false), Some((2, 2)));
        assert_eq!(tagged_lanes(&tags(&[("lanes", "3"), ("lanes:forward", "2")]), false), Some((2, 1)));
        assert_eq!(tagged_lanes(&tags(&[("lanes", "3")]), true), Some((3, 0)));
        assert_eq!(tagged_lanes(&tags(&[("highway", "primary")]), false), None);
        assert_eq!(usual_lanes("trunk", true, false), 2);
        assert_eq!(usual_lanes("residential", false, false), 1);
        assert_eq!(usual_lanes("primary_link", false, true), 1);
    }

    fn ev(ways: Vec<super::super::osm::Way>) -> Evidence {
        // (a local georef round 0,0: 1 degree of latitude is about 111 km)
        Evidence { osm: super::super::osm::OsmData { ways, ..Default::default() }, georef: crate::geo::Georef::Local { at: DVec2::ZERO, lat: 0.0, lon: 0.0, rot: 0.0 }, clip: (DVec2::splat(-10_000.0), DVec2::splat(10_000.0)), lidar: None }
    }

    fn way(id: i64, t: &[(&str, &str)], pts: &[(f64, f64)], nodes: &[i64]) -> super::super::osm::Way {
        // (metres east and north to degrees near 0,0)
        let k = 1.0 / 111_320.0;
        super::super::osm::Way { id, tags: tags(t), nodes: nodes.to_vec(), pts: pts.iter().map(|p| (p.1 * k, p.0 * k)).collect() }
    }

    #[test]
    fn cs1_embedded_tram_owners_are_deferred_but_independent_rails_remain() {
        let profile = "Vehicle/Car, Tram/F/-1.5/3;Vehicle/Car/B/1.5/3";
        let e = ev(vec![
            way(11, &[("highway", "primary"), ("cs1:type", "Tram Road"), ("cs1:lanes", profile)], &[(0.0, 0.0), (0.0, 150.0)], &[1, 2]),
            way(12, &[("highway", "primary"), ("cs1:type", "Plain Road"), ("cs1:lanes", "Vehicle/Car/F/-1.5/3;Vehicle/Car/B/1.5/3")], &[(100.0, 0.0), (100.0, 150.0)], &[3, 4]),
            way(21, &[("railway", "tram"), ("embedded", "yes"), ("cs1:road", "11")], &[(-1.5, 0.0), (-1.5, 150.0)], &[5, 6]),
            way(22, &[("railway", "tram"), ("cs1:road", "12")], &[(98.5, 0.0), (98.5, 150.0)], &[7, 8]),
            way(23, &[("railway", "tram")], &[(200.0, 0.0), (200.0, 150.0)], &[9, 10]),
            way(24, &[("railway", "rail")], &[(300.0, 0.0), (300.0, 150.0)], &[11, 12]),
        ]);
        let p = plan(&e, &Options::default());
        assert_eq!(p.embedded_tracks.len(), 1);
        assert_eq!(p.embedded_tracks[0].1, 11);
        assert_eq!(p.tracks.len(), 3);
        assert_eq!(p.tracks.iter().filter(|t| t.1).count(), 2);
        assert_eq!(p.net.cs1_sections.len(), 2);
    }

    #[test]
    fn cs1_standalone_tram_meets_road_without_library_duplicate() {
        let e=ev(vec![
            way(40,&[("highway","residential"),("cs1:type","Small Tram Road with Median"),("cs1:lanes",street_model::cs1::tests::MEDIUM)],&[(0.,0.),(0.,100.)],&[1,2]),
            way(41,&[("railway","tram"),("cs1:type","Tram Track"),("cs1:lanes",street_model::cs1::tests::TRAM)],&[(0.,100.),(0.,200.)],&[2,3]),
        ]);
        let p=plan(&e,&Options::default());
        assert!(p.tracks.is_empty() && p.embedded_tracks.is_empty());
        assert_eq!(p.standalone_trams,[41]);
        assert_eq!(p.net.cs1_sections.len(),2);
        assert!(p.net.streets[0].ends.iter().any(|n|p.net.streets[1].ends.contains(n)));
        let root=std::env::temp_dir().join(format!("openmapper-cs1-track-joint-{}",std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let tex=root.join("paved.png");
        image::RgbaImage::from_pixel(8,8,image::Rgba([90,90,90,255])).save(&tex).unwrap();
        for section in p.net.cs1_sections.values() {
            let spec=section.road_spec(&tex,&tex,&Default::default(),false);
            let file=spec.write_generated_type(&root,&root.join("maps").join("Tram"),false).unwrap();
            let path=crate::doc::safe::own_path(&root,&file);
            let spline=omsi_scenery::Spline::load(&path).unwrap();
            assert_eq!(spline.paths.iter().filter(|p|p.kind==2).count(),2);
            assert!(path.with_extension("road.json").is_file());
        }
        let _=std::fs::remove_dir_all(root);
    }

    #[test]
    fn cs1_oneway_minus_one_mirrors_source_lanes_once() {
        let raw = "Vehicle/Car, Tram/B/2/3;Vehicle/Car/B/-2/3";
        let e = ev(vec![way(11, &[("highway", "primary"), ("oneway", "-1"), ("cs1:type", "Asymmetric"), ("cs1:lanes", raw)], &[(0.0,0.0),(0.0,150.0)], &[1,2])]);
        let p = plan(&e, &Options::default());
        let s = &p.net.cs1_sections[&0];
        assert!(s.inputs[0].reversed);
        assert_eq!(s.inputs[0].raw, raw);
        let spec = s.road_spec(std::path::Path::new("road.bmp"), std::path::Path::new("paving.bmp"), &Default::default(), true);
        use crate::road_maker::{Direction, Strip};
        assert!(matches!(&spec.strips[0], Strip::Lane { dir: Direction::Fwd, track: Some(_), .. }));
        // The two 3 m lanes at ±2 m leave exactly 1 m for a painted median.
        assert!(matches!(&spec.strips[1], Strip::Median { raised: false, width, .. } if *width == 1.0));
        assert!(matches!(&spec.strips[2], Strip::Lane { dir: Direction::Fwd, track: None, .. }));
    }

    #[test]
    fn two_carriageways_tagged_two_lanes_each_are_one_four_lane_road() {
        let e = ev(vec![
            way(1, &[("highway", "primary"), ("oneway", "yes"), ("lanes", "2")], &[(0.0, 0.0), (300.0, 0.0)], &[1, 2]),
            way(2, &[("highway", "primary"), ("oneway", "-1"), ("lanes", "2")], &[(0.0, 16.0), (300.0, 16.0)], &[3, 4]),
        ]);
        let p = plan(&e, &Options::default());
        assert_eq!(p.net.streets.len(), 1, "{:?}", p.net.streets.iter().map(|s| (s.median, s.oneway)).collect::<Vec<_>>());
        assert_eq!((p.lanes[0].0, p.lanes[0].1, p.lanes[0].2), (2, 2, Source::Tags));
        assert!(p.net.streets[0].median > 0.0);
        assert!((p.net.streets[0].width - 4.0 * LANE).abs() < 1e-9);
    }

    #[test]
    fn an_untagged_trunk_pair_gets_two_lanes_each_way() {
        let e = ev(vec![
            way(1, &[("highway", "trunk"), ("oneway", "yes")], &[(0.0, 0.0), (300.0, 0.0)], &[1, 2]),
            way(2, &[("highway", "trunk"), ("oneway", "yes")], &[(300.0, 20.0), (0.0, 20.0)], &[3, 4]),
            way(3, &[("highway", "residential")], &[(0.0, 200.0), (300.0, 200.0)], &[5, 6]),
        ]);
        let p = plan(&e, &Options::default());
        let i = p.net.streets.iter().position(|s| s.median > 0.0).expect("divided");
        assert_eq!((p.lanes[i].0, p.lanes[i].1, p.lanes[i].2), (2, 2, Source::Usual));
        let j = p.net.streets.iter().position(|s| s.median == 0.0).unwrap();
        assert_eq!((p.lanes[j].0, p.lanes[j].1), (1, 1));
    }
}

/// One cross-section along a whole street: the pieces of a street of one name and class take
/// the lanes, median width and sidewalks most of its length has (rounded to half metres), so
/// its pieces are made with one road type and the median and footways run on unbroken instead
/// of stepping where the carriageways happen to be drawn a little further apart, and a turn
/// lane mapped before a junction does not put a junction plate (with stop lines) mid-street.
pub fn uniform_sections(net: &mut street_model::Network, lanes: &mut [(u8, u8, Source)]) {
    fn round_half(x: f64) -> f64 {
        (x * 2.0).round() / 2.0
    }
    fn weighted_median(mut v: Vec<(f64, f64)>) -> Option<f64> {
        v.retain(|(x, w)| x.is_finite() && *w > 0.0);
        if v.is_empty() {
            return None;
        }
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        let half = v.iter().map(|x| x.1).sum::<f64>() * 0.5;
        let mut acc = 0.0;
        for (x, w) in &v {
            acc += w;
            if acc >= half {
                return Some(*x);
            }
        }
        v.last().map(|x| x.0)
    }
    let len = |s: &street_model::Street| s.axis.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>().max(0.1);
    let mut groups: HashMap<(String, u8, bool, bool, i64), Vec<usize>> = HashMap::new();
    for (i, s) in net.streets.iter().enumerate() {
        if net.cs1_sections.contains_key(&i) { continue; }
        let key = (s.name.to_lowercase(), s.class, s.oneway, s.median > 0.0, 0i64);
        // (streets with no name are not known to be one street)
        let key = if s.name.trim().is_empty() { (format!("#{i}"), key.1, key.2, key.3, key.4) } else { key };
        groups.entry(key).or_default().push(i);
    }
    for idx in groups.into_values() {
        // the lanes most of its length has
        let mut by_lanes: HashMap<(u8, u8), f64> = HashMap::new();
        for &i in &idx {
            if let Some(l) = lanes.get(i) {
                *by_lanes.entry((l.0, l.1)).or_default() += len(&net.streets[i]);
            }
        }
        if let Some(((f, b), _)) = by_lanes.into_iter().max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0))) {
            for &i in &idx {
                if let Some(l) = lanes.get_mut(i) {
                    l.0 = f;
                    l.1 = b;
                }
                let s = &mut net.streets[i];
                let half_gap = s.median - s.width * 0.5;
                s.width = (f + b) as f64 * LANE;
                if s.median > 0.0 {
                    s.median = s.width * 0.5 + half_gap.max(1.0);
                }
            }
        }
        let gap = weighted_median(idx.iter().filter(|&&i| net.streets[i].median > 0.0).map(|&i| (net.streets[i].median - net.streets[i].width * 0.5, len(&net.streets[i]))).collect());
        // (one width for both sides: the pieces of a street are not all drawn the same way round)
        let walk = weighted_median(idx.iter().flat_map(|&i| net.streets[i].sidewalk.iter().flatten().map(move |x| (*x, i))).map(|(x, i)| (x, len(&net.streets[i]))).collect());
        for &i in &idx {
            let s = &mut net.streets[i];
            if let Some(g) = gap.filter(|_| s.median > 0.0) {
                s.median = s.width * 0.5 + round_half(g).max(1.0);
            }
            if let Some(w) = walk {
                for k in 0..2 {
                    if s.sidewalk[k].is_some() || s.class < 2 {
                        s.sidewalk[k] = Some(round_half(w));
                    }
                }
            }
        }
    }
}

