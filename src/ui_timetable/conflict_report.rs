//! Structured diagnostics for bulk recalculation. This does not choose or change routes.
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use omsi_timetable::StnLink;
use serde_json::{Value, json};

use super::{ConflictCandidate, ConflictCause, PlannedRoute, stop_label};

/// The same equality as the batch conflict detector, not rounded length or path alone.
pub(super) fn group_candidates(candidates: &[ConflictCandidate]) -> Vec<Vec<&ConflictCandidate>> {
    let mut groups: Vec<Vec<&ConflictCandidate>> = Vec::new();
    for candidate in candidates {
        if let Some(group) = groups.iter_mut().find(|g| g[0].link == candidate.link) {
            group.push(candidate);
        } else {
            groups.push(vec![candidate]);
        }
    }
    groups.sort_by(|a, b| a[0].link.length.total_cmp(&b[0].link.length));
    groups
}

struct Group<'a> {
    link: &'a StnLink,
    members: Vec<Value>,
}

fn link_json(link: &StnLink) -> Value {
    json!({
        "from_id": link.from_id,
        "to_id": link.to_id,
        "length": link.length,
        "params": link.params,
        "entries": link.entries.iter().map(|e| e.values).collect::<Vec<_>>(),
    })
}

/// Include every direct disagreement, even one not recorded as a rejection cause because
/// all its trips had already been rejected by another pair in the same round.
fn report(
    planned: &[PlannedRoute],
    conflicts: &HashSet<usize>,
    causes: &[ConflictCause],
    original: &[StnLink],
    names: &HashMap<i64, String>,
) -> Value {
    let mut by_pair: BTreeMap<(i64, i64), Vec<Group<'_>>> = BTreeMap::new();
    for (trip_index, (name, _, links)) in planned.iter().enumerate() {
        if !conflicts.contains(&trip_index) {
            continue;
        }
        // Route::links emits one link per adjacent pair of stops, in stop order.
        for (leg_index, link) in links.iter().enumerate() {
            let groups = by_pair.entry((link.from_id, link.to_id)).or_default();
            let member = json!({
                "trip": name,
                "from_stop_index": leg_index,
                "to_stop_index": leg_index + 1,
            });
            if let Some(group) = groups.iter_mut().find(|g| g.link == link) {
                group.members.push(member);
            } else {
                groups.push(Group { link, members: vec![member] });
            }
        }
    }
    let cause_by_pair: HashMap<_, _> = causes.iter().map(|c| ((c.from_id, c.to_id), c)).collect();
    let original_by_pair: HashMap<_, _> = original.iter().rev().map(|l| ((l.from_id, l.to_id), l)).collect();
    let mut pairs = Vec::new();
    for (pair, mut groups) in by_pair {
        let cause = cause_by_pair.get(&pair).copied();
        if cause.is_none() && groups.len() < 2 {
            continue;
        }
        groups.sort_by(|a, b| a.link.length.total_cmp(&b.link.length));
        let round = cause.map_or(0, |c| c.round);
        let kind = cause.map_or("Disagree", |c| c.kind.name());
        let rank = cause.map_or(0, |c| c.kind.rank());
        let via = cause.and_then(|c| c.via.as_ref()).map(|v| json!({
            "trip": v.trip,
            "station_pair": v.pair,
            "round": v.round,
        }));
        let first_rejected = cause.map_or_else(Vec::new, |c| c.new_trips.iter()
            .map(|&i| planned[i].0.as_str()).collect::<Vec<_>>());
        let variants = groups.into_iter().map(|g| json!({
            "link": link_json(g.link),
            "members": g.members,
        })).collect::<Vec<_>>();
        pairs.push(((round, rank, pair), json!({
            "from_id": pair.0,
            "to_id": pair.1,
            "from_name": stop_label(names, pair.0),
            "to_name": stop_label(names, pair.1),
            "kind": kind,
            "round": round,
            "original_link": original_by_pair.get(&pair).map(|l| link_json(l)),
            "groups": variants,
            "first_rejected_trips": first_rejected,
            "propagated_from": via,
        })));
    }
    pairs.sort_by_key(|(key, _)| *key);
    json!({
        "schema_version": 1,
        "planned_trip_count": planned.len(),
        "conflicting_trip_count": conflicts.len(),
        "conflicting_trips": planned.iter().enumerate().filter(|(i, _)| conflicts.contains(i))
            .map(|(_, p)| p.0.as_str()).collect::<Vec<_>>(),
        "station_pairs": pairs.into_iter().map(|(_, v)| v).collect::<Vec<_>>(),
    })
}

pub(super) fn write_json_report(
    path: &Path,
    planned: &[PlannedRoute],
    conflicts: &HashSet<usize>,
    causes: &[ConflictCause],
    original: &[StnLink],
    names: &HashMap<i64, String>,
) -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(&report(planned, conflicts, causes, original, names))?;
    std::fs::write(path, text + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use omsi_timetable::StnLinkEntry;
    use super::super::{conflicting_batch_routes, conflict_report as text_report};

    fn link(a: i64, b: i64, length: f64, lane: f64) -> StnLink {
        StnLink {
            from_id: a, to_id: b, length, params: [0.0; 6],
            entries: vec![StnLinkEntry { values: [lane, 0.0, 0.0, length, -1.0, 0.0, 0.0] }],
        }
    }

    fn plan(name: &str, links: Vec<StnLink>) -> PlannedRoute {
        (name.to_owned(), Vec::new(), links)
    }

    #[test]
    fn groups_complete_links_sorted_by_length_with_exact_stop_indices() {
        let long = link(1, 2, 200.0, 300.0);
        let short = link(1, 2, 100.0, 100.0);
        let other_lane = link(1, 2, 100.0, 200.0);
        let mut other_params = short.clone();
        other_params.params[2] = 0.001;
        let back = link(2, 1, 90.0, 400.0);
        let plans = vec![
            plan("long", vec![long.clone()]),
            plan("a", vec![short.clone(), back, short.clone()]),
            plan("b", vec![short.clone()]),
            plan("different lane", vec![other_lane.clone()]),
            plan("different params", vec![other_params.clone()]),
        ];
        let names = HashMap::new();
        let original = vec![short.clone()];
        let (conflicts, causes) = conflicting_batch_routes(&plans, &original, &HashSet::new(), &names);
        let data = report(&plans, &conflicts, &causes, &original, &names);
        println!("Ungrouped input:\n{plans:#?}\nGrouped text:\n{}\nJSON:\n{data:#}", text_report(Path::new("/map"), &plans, &conflicts, &causes));
        let pair = &data["station_pairs"][0];
        let groups = pair["groups"].as_array().unwrap();
        assert_eq!(groups.len(), 4);
        assert_eq!(groups.iter().map(|g| g["link"].clone()).collect::<Vec<_>>(),
            vec![link_json(&short), link_json(&other_lane), link_json(&other_params), link_json(&long)]);
        assert_eq!(groups[0]["members"], json!([
            {"trip":"a","from_stop_index":0,"to_stop_index":1},
            {"trip":"a","from_stop_index":2,"to_stop_index":3},
            {"trip":"b","from_stop_index":0,"to_stop_index":1}
        ]));
        assert_eq!(pair["original_link"], link_json(&short));
        assert_eq!(data["conflicting_trip_count"], 5);
        assert_eq!(data["station_pairs"].as_array().unwrap().len(), 1);
        assert!(text_report(Path::new("/map"), &plans, &conflicts, &causes).contains("group 1 (3 occurrences): a, a, b"));
    }

    #[test]
    fn includes_disagreements_not_selected_as_rejection_causes() {
        let plans = vec![
            plan("a", vec![link(1, 2, 100.0, 10.0), link(2, 3, 100.0, 20.0)]),
            plan("b", vec![link(1, 2, 110.0, 11.0), link(2, 3, 110.0, 21.0)]),
        ];
        let names = HashMap::new();
        let (conflicts, causes) = conflicting_batch_routes(&plans, &[], &HashSet::new(), &names);
        let data = report(&plans, &conflicts, &causes, &[], &names);
        println!("Input:\n{plans:#?}\nOriginal causes:\n{causes:#?}\nComplete JSON:\n{data:#}");
        assert_eq!(causes.len(), 1);
        let pairs = data["station_pairs"].as_array().unwrap();
        assert_eq!(pairs.len(), 2);
        assert_eq!(pairs[0]["from_id"], 1);
        assert_eq!(pairs[1]["from_id"], 2);
        assert!(pairs.iter().all(|p| p["kind"] == "Disagree" && p["groups"].as_array().unwrap().len() == 2));
    }

    #[test]
    fn preserves_protection_provenance_and_overwrites_clean_report() {
        let plans = vec![
            plan("a", vec![link(1, 2, 100.0, 10.0), link(2, 3, 120.0, 20.0)]),
            plan("b", vec![link(1, 2, 110.0, 11.0)]),
            plan("c", vec![link(2, 3, 120.0, 20.0)]),
        ];
        let original = vec![link(2, 3, 90.0, 99.0)];
        let names = HashMap::new();
        let (conflicts, causes) = conflicting_batch_routes(&plans, &original, &HashSet::new(), &names);
        let path = std::env::temp_dir().join(format!("openmapper-structured-conflicts-{}.json", std::process::id()));
        write_json_report(&path, &plans, &conflicts, &causes, &original, &names).unwrap();
        let before = std::fs::read_to_string(&path).unwrap();
        let data: Value = serde_json::from_str(&before).unwrap();
        let pair = &data["station_pairs"][1];
        assert_eq!(pair["kind"], "Propagated");
        assert_eq!(pair["propagated_from"]["trip"], "a");
        assert_eq!(pair["propagated_from"]["station_pair"], json!([1, 2]));
        assert_eq!(pair["original_link"], link_json(&original[0]));
        write_json_report(&path, &plans[..1], &HashSet::new(), &[], &original, &names).unwrap();
        let after = std::fs::read_to_string(&path).unwrap();
        println!("Input:\n{plans:#?}\nBefore:\n{before}\nAfter:\n{after}");
        let clean: Value = serde_json::from_str(&after).unwrap();
        assert_eq!(clean["station_pairs"], json!([]));
        assert_eq!(clean["conflicting_trip_count"], 0);
        std::fs::remove_file(path).unwrap();
    }
}
