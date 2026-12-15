//! Level the complete splines at a junction, not the roads leading to them.

use super::*;
use crate::junction::Arm;
use std::collections::{BTreeMap, BTreeSet};

const HEIGHT_TOLERANCE: f64 = 0.01;
type Road = (TileKey, i64);

#[derive(Debug, Clone)]
pub struct LevelConflict {
    pub junctions: [i64; 2],
    pub heights: [f64; 2],
    pub splines: Vec<i64>,
}

#[derive(Debug, Default)]
pub struct LevelReport {
    pub map: std::path::PathBuf,
    pub processed: Vec<i64>,
    pub changed_splines: usize,
    pub conflicts: Vec<LevelConflict>,
    pub skipped: BTreeSet<i64>,
    pub too_few: Vec<i64>,
    pub protected: Vec<i64>,
}

#[derive(Debug)]
struct Plan {
    height: f64,
    arms: Vec<Arm>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Profile {
    z: [f64; 2],
    grade: [f64; 2],
    is_h: bool,
    delta_h: Option<f64>,
}

fn profile(doc: &Document, road: Road) -> Option<Profile> {
    let s = doc.spline(road.0, road.1)?;
    let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(road.0));
    Some(Profile { z: [c.point_at(0.0).z, c.end_point().z], grade: [s.grad_start, s.grad_end], is_h: s.is_h, delta_h: s.delta_h })
}

/// The same reciprocal link and end as reshape::set_end, on the arm's outside.
fn outside(doc: &Document, arm: Arm) -> Option<(Road, bool)> {
    let s = doc.spline(arm.key, arm.id)?;
    let link = if arm.at_end { s.prev_id } else { s.next_id };
    let (k, n) = doc.find_spline(link)?;
    let at_end = if n.prev_id == arm.id { false } else if n.next_id == arm.id { true } else { return None };
    Some(((k, n.id), at_end))
}

fn edge(edges: &mut BTreeMap<(i64, i64), BTreeSet<i64>>, a: i64, b: i64, roads: &[i64]) {
    if a != b {
        edges.entry((a.min(b), a.max(b))).or_default().extend(roads.iter().copied());
    }
}

/// Index physical arm splines, then find the two sorts of shared joints. No document writes.
fn connections(doc: &Document, plans: &BTreeMap<i64, Plan>) -> BTreeMap<(i64, i64), BTreeSet<i64>> {
    let mut owners: BTreeMap<Road, Vec<(i64, bool)>> = BTreeMap::new();
    for (&id, p) in plans {
        for a in &p.arms {
            owners.entry((a.key, a.id)).or_default().push((id, a.at_end));
        }
    }
    let mut edges = BTreeMap::new();
    for (&id, p) in plans {
        for &a in &p.arms {
            for &(other, end) in &owners[&(a.key, a.id)] {
                if end != a.at_end {
                    edge(&mut edges, id, other, &[a.id]);
                }
            }
            if let Some((road, end)) = outside(doc, a) {
                for &(other, other_end) in owners.get(&road).into_iter().flatten() {
                    if other_end != end {
                        edge(&mut edges, id, other, &[a.id, road.1]);
                    }
                }
            }
        }
    }
    edges
}

fn different(a: f64, b: f64) -> bool {
    (a - b).abs() > HEIGHT_TOLERANCE + 1e-9
}

/// A shared arm or joint has one physical height. Within the allowed tolerance use the
/// lowest of the connected selected heights, deterministically, without averaging.
/// Never resolve a real conflict this way.
fn targets(
    plans: &BTreeMap<i64, Plan>, requested: &BTreeSet<i64>,
    edges: &BTreeMap<(i64, i64), BTreeSet<i64>>, report: &mut LevelReport,
) -> BTreeMap<i64, f64> {
    for (&(a, b), roads) in edges {
        if (requested.contains(&a) || requested.contains(&b)) && different(plans[&a].height, plans[&b].height) {
            report.conflicts.push(LevelConflict { junctions: [a, b], heights: [plans[&a].height, plans[&b].height], splines: roads.iter().copied().collect() });
            report.skipped.extend([a, b]);
        }
    }

    // A selected neighbour must not change any arm of a skipped junction via set_end.
    // Propagate that protection only through junctions that would themselves be edited.
    loop {
        let mut add = BTreeSet::new();
        for &(a, b) in edges.keys() {
            for (from, to) in [(a, b), (b, a)] {
                if report.skipped.contains(&from) && requested.contains(&to) && !report.skipped.contains(&to) {
                    add.insert(to);
                }
            }
        }
        if add.is_empty() { break; }
        report.protected.extend(add.iter().copied());
        report.skipped.extend(add);
    }

    let mut remaining: BTreeSet<i64> = requested.iter().filter(|&&id| !report.skipped.contains(&id) && plans.get(&id).is_some_and(|p| p.arms.len() >= 2)).copied().collect();
    let mut result = BTreeMap::new();
    while let Some(&root) = remaining.iter().next() {
        let mut group = BTreeSet::from([root]);
        let mut stack = vec![root];
        remaining.remove(&root);
        while let Some(id) = stack.pop() {
            for &(a, b) in edges.keys() {
                let other = if a == id { b } else if b == id { a } else { continue };
                if remaining.remove(&other) {
                    group.insert(other);
                    stack.push(other);
                }
            }
        }
        let low = group.iter().map(|id| plans[id].height).fold(f64::INFINITY, f64::min);
        let high = group.iter().map(|id| plans[id].height).fold(f64::NEG_INFINITY, f64::max);
        // Pairwise near-equality is not transitive. Do not silently move a distant member
        // beyond the allowed tolerance just because the intervening joints are near-equal.
        if different(low, high) {
            for &(a, b) in edges.keys().filter(|(a,b)| group.contains(a) && group.contains(b)) {
                report.conflicts.push(LevelConflict { junctions: [a,b], heights: [plans[&a].height, plans[&b].height], splines: edges[&(a,b)].iter().copied().collect() });
            }
            report.skipped.extend(group);
        } else {
            result.extend(group.into_iter().map(|id| (id, low)));
        }
    }
    result
}

impl Editor {
    pub fn all_junction_ids(&self) -> Vec<i64> {
        let Some(doc) = self.doc.as_ref() else { return Vec::new() };
        let mut ids: Vec<i64> = doc.tiles.values().flat_map(|t| t.tile.objects.iter().filter(|o| is_own_junction(&o.file)).map(|o| o.id)).collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    pub fn selected_junction_ids(&self) -> Vec<i64> {
        let Some(doc) = self.doc.as_ref() else { return Vec::new() };
        self.selection().into_iter().filter_map(|s| match s {
            Sel::Object(k, id) if doc.object(k, id).is_some_and(|o| is_own_junction(&o.file)) => Some(id),
            _ => None,
        }).collect()
    }

    /// Plan the whole operation against the unchanged map. Rebuilds are part of the same
    /// history step at the next editor tick, just like remake_all_junctions.
    pub fn level_junction_arms(&mut self, assets: &mut Assets, ids: &[i64]) -> LevelReport {
        let Some(doc) = self.doc.as_ref() else { return LevelReport::default() };
        let mut report = LevelReport { map: doc.dir.clone(), ..Default::default() };
        let Some(content) = self.content_dir.as_ref() else { return report };
        let requested: BTreeSet<i64> = ids.iter().copied().collect();
        if requested.is_empty() { return report; }
        // Include neighbouring unselected junctions in the preflight: levelling one arm
        // must not accidentally change a junction at the other end of the same road.
        let mut plans = BTreeMap::new();
        for id in self.all_junction_ids() {
            let Some((jk, o)) = selection::object_by_id(doc, id) else { continue };
            let Some(arms) = self.junction_arm_splines(assets, id) else { continue };
            let abs = plate_helpers(content, assets, &o.file).map(|(abs, _)| abs).unwrap_or(true);
            let height = doc.object_world(jk, o, abs).z;
            plans.insert(id, Plan { height, arms });
        }
        report.too_few = requested.iter().filter(|&&id| plans.get(&id).is_none_or(|p| p.arms.len() < 2)).copied().collect();
        let edges = connections(doc, &plans);
        let targets = targets(&plans, &requested, &edges, &mut report);

        // Record original data before the first write, including every propagated endpoint.
        let mut before = BTreeMap::new();
        let mut externals = BTreeMap::new();
        for (&id, p) in &plans {
            if !requested.contains(&id) { continue; }
            for &a in &p.arms {
                let road = (a.key, a.id);
                before.entry(road).or_insert_with(|| profile(doc, road));
                if let Some((other, end)) = outside(doc, a) {
                    before.entry(other).or_insert_with(|| profile(doc, other));
                    externals.insert((id, road, a.at_end), (other, end));
                }
            }
        }
        if !targets.is_empty() {
            self.history.begin(tr("Level the junctions' arms", "Выровнять ветви перекрёстков"));
            let doc = self.doc.as_mut().unwrap();
            let mut written = BTreeSet::new();
            for (&id, &h) in &targets {
                for &a in &plans[&id].arms {
                    if written.insert((a.key, a.id)) {
                        selection::touch_spline(&mut self.history, doc, a.key, a.id);
                        reshape::set_end(doc, a.key, a.id, false, Some(h), Some(0.0));
                        reshape::set_end(doc, a.key, a.id, true, Some(h), Some(0.0));
                    }
                }
                self.pending_rebuild.push(id);
                report.processed.push(id);
            }
        }
        let doc = self.doc.as_ref().unwrap();
        report.changed_splines = before.iter().filter(|(road, old)| **old != profile(doc, **road)).count();
        for id in requested {
            if let Some(p) = plans.get(&id) {
                let mut details = Vec::new();
                for a in &p.arms {
                    let road = (a.key, a.id);
                    let outer = externals.get(&(id, road, a.at_end)).map(|&(other, end)| {
                        let i = if end { 1 } else { 0 };
                        format!("id={} at_end={} z={:?}->{:?} grade={:?}->{:?}", other.1, end,
                            before[&other].map(|s| s.z[i]), profile(doc, other).map(|s| s.z[i]),
                            before[&other].map(|s| s.grade[i]), profile(doc, other).map(|s| s.grade[i]))
                    });
                    details.push(format!("spline={} at_end={} before={:?} after={:?} outer={outer:?}", a.id, a.at_end, before[&road], profile(doc, road)));
                }
                log::info!("junction level: id={id} H={} target={:?} skipped={} arms=[{}]", p.height, targets.get(&id), !targets.contains_key(&id), details.join("; "));
            } else {
                log::info!("junction level: id={id} H=unavailable arms=[] skipped=true");
            }
        }
        log::info!("junction level summary: processed={} ids={:?} changed_splines={} skipped={} ids={:?} conflicts={:?} protected={:?} fewer_than_two={:?}",
            report.processed.len(), report.processed, report.changed_splines, report.skipped.len(), report.skipped, report.conflicts, report.protected, report.too_few);
        report
    }
}

#[cfg(test)]
mod tests;
