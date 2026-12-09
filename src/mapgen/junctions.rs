//! The zebra crossings at junctions: OSM maps a crossing as a `highway=crossing` node or a
//! footway across the road; the junction it is near gets it. (No traffic lights are put by the
//! generator: a junction's lights are set up by hand in the crossing editor.)

use std::collections::HashMap;

use glam::DVec2;

use super::roads::RoadPlan;
use super::{Evidence, Options};

#[derive(Clone, Debug, Default)]
pub struct JunctionPlan {
    /// Where footways cross the roads near junctions (world).
    pub crossings: Vec<DVec2>,
}

/// How far from a junction's node OSM's crossing nodes are taken to be its own (m): they stand
/// on its approaches, before the stop line.
const REACH: f64 = 32.0;

/// The junctions' crossings.
pub fn plan(ev: &Evidence, opt: &Options, roads: &RoadPlan) -> JunctionPlan {
    let net = &roads.net;
    let mut out = JunctionPlan::default();
    let deg: Vec<usize> = (0..net.nodes.len()).map(|n| net.degree(n)).collect();
    let junctions: Vec<usize> = (0..net.nodes.len()).filter(|n| deg[*n] >= 3).collect();
    let nearest = |p: DVec2| junctions.iter().map(|n| (*n, (net.nodes[*n] - p).length())).filter(|(_, d)| *d < REACH).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(n, _)| n);
    if opt.crossings {
        let mut pts: Vec<DVec2> = net.crossings.iter().map(|c| c.1).collect();
        for p in &ev.osm.points {
            if p.tag("highway") == "crossing" && !matches!(p.tag("crossing"), "no" | "informal" | "unmarked") {
                pts.push(ev.world(p.at));
            }
        }
        // (near a junction, and each once: a crossing drawn as a node on a footway that crosses)
        let mut seen: HashMap<(i64, i64), ()> = HashMap::new();
        for c in pts {
            if nearest(c).is_none() {
                continue;
            }
            if seen.insert(((c.x / 3.0).round() as i64, (c.y / 3.0).round() as i64), ()).is_none() {
                out.crossings.push(c);
            }
        }
    }
    out
}
