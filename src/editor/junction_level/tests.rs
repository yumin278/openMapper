use super::*;
use crate::selection::tests::{add_spline, flat_map};

fn model() -> crate::assets::SplineModel {
    let lane = |x: f32, direction: i32| omsi_scenery::PathDef { kind: 0, start: [x, 0.0, 0.0], width: 3.0, direction, ..Default::default() };
    crate::assets::SplineModel {
        def: omsi_scenery::Spline {
            profiles: vec![omsi_scenery::SplineProfile {
                texture: 0,
                points: vec![omsi_scenery::SplineProfilePoint { x: -4.0, z: 0.0, ..Default::default() }, omsi_scenery::SplineProfilePoint { x: 4.0, z: 0.0, ..Default::default() }],
            }],
            paths: vec![lane(2.0, 0), lane(-2.0, 1)],
            ..Default::default()
        },
        materials: Vec::new(), half_width: 4.0,
    }
}

const K: TileKey = (0, 0);
fn arm(id: i64, at_end: bool) -> Arm { Arm { key: K, id, at_end } }

fn set_profile(doc: &mut Document, id: i64, z: f64, rise: f64) {
    let s = doc.tiles.get_mut(&K).unwrap().tile.splines.iter_mut().find(|s| s.id == id).unwrap();
    s.pos[2] = z;
    s.is_h = true;
    s.delta_h = Some(rise);
    s.grad_start = 3.0;
    s.grad_end = -2.0;
}

fn snapshot(doc: &Document) -> (Vec<(i64, Profile)>, Vec<(i64, [f64; 3], String)>) {
    let t = &doc.tiles[&K].tile;
    (t.splines.iter().filter(|s| !s.deleted).map(|s| (s.id, profile(doc, (K, s.id)).unwrap())).collect(),
     t.objects.iter().filter(|o| is_own_junction(&o.file)).map(|o| (o.id, o.pos, o.file.clone())).collect())
}

fn setup(name: &str, second: bool, split: bool) -> (Editor, Assets, i64, Option<i64>) {
    let roots = crate::doc::tests::scratch(name);
    let content = roots.content.clone();
    std::fs::create_dir_all(content.join("Sceneryobjects")).unwrap();
    let mut assets = Assets::new(roots.omsi.clone(), content.clone());
    assets.splines.insert("splines\\road.sli".into(), crate::assets::Slot::Ready(std::sync::Arc::new(model())));
    let mut doc = flat_map(1);
    doc.dir = content.join("maps").join(name);
    add_spline(&mut doc, K, 1, 68.0, 100.0, 270.0, 20.0, 0, 9);
    add_spline(&mut doc, K, 9, 48.0, 100.0, 270.0, 20.0, 1, 0);
    add_spline(&mut doc, K, 2, 80.0, 112.0, 0.0, 20.0, 0, 0);
    let len = if second { if split { 48.0 } else { 96.0 } } else { 20.0 };
    add_spline(&mut doc, K, 3, 92.0, 100.0, 90.0, len, 0, if second && split { 4 } else { 0 });
    if second && split {
        add_spline(&mut doc, K, 4, 140.0, 100.0, 90.0, 48.0, 3, 0);
    }
    if second {
        add_spline(&mut doc, K, 5, 200.0, 112.0, 0.0, 20.0, 0, 0);
        add_spline(&mut doc, K, 6, 212.0, 100.0, 90.0, 20.0, 0, 0);
    }
    for id in [1, 2, 3, 9] { set_profile(&mut doc, id, 2.0 + id as f64, id as f64 / 4.0); }
    if second {
        for id in [5, 6] { set_profile(&mut doc, id, 5.0 + id as f64, 1.0); }
        if split { set_profile(&mut doc, 4, 8.0, 2.0); }
    }
    let a = crate::junction::make_with(&mut doc, &mut assets, &content, None, DVec3::new(80.0, 100.0, 10.0), &[arm(1,false), arm(2,false), arm(3,false)], &Default::default()).unwrap();
    let b = second.then(|| crate::junction::make_with(&mut doc, &mut assets, &content, None, DVec3::new(200.0, 100.0, 14.0), &[arm(if split {4} else {3},true), arm(5,false), arm(6,false)], &Default::default()).unwrap());
    let mut ed = Editor::default();
    ed.content_dir = Some(content);
    ed.follow_ground = false;
    ed.open(doc);
    (ed, assets, a, b)
}

fn check_flat(doc: &Document, id: i64, h: f64) {
    let p = profile(doc, (K, id)).unwrap();
    assert!((p.z[0] - h).abs() < 1e-6 && (p.z[1] - h).abs() < 1e-6, "id={id} H={h} {p:?}");
    assert_eq!(p.grade, [0.0, 0.0], "id={id} {p:?}");
    let s = doc.spline(K, id).unwrap();
    let curve = omsi_geometry::SplineCurve::from_map(s, tile_origin(K));
    for i in 0..=20 { assert!((curve.point_at(s.length * i as f64 / 20.0).z - h).abs() < 1e-6, "id={id} {p:?}"); }
}

#[test]
fn level_junction_arms_world_height_outer_end_rebuild_and_undo() {
    let (mut ed, mut assets, a, _) = setup("level-arms-single", false, false);
    let before = snapshot(ed.doc.as_ref().unwrap());
    let doc = ed.doc.as_ref().unwrap();
    let h = doc.object_world(K, doc.object(K,a).unwrap(), true).z;
    assert_eq!(h, 10.0);
    let outer = profile(doc, (K,9)).unwrap();
    let report = ed.level_junction_arms(&mut assets, &[a]);
    assert_eq!(report.processed, vec![a], "{report:?}");
    assert_eq!(report.changed_splines, 4, "{report:?}");
    ed.tick(&mut assets, 0.0, false);
    let doc = ed.doc.as_ref().unwrap();
    let after = snapshot(doc);
    println!("before={before:#?}\nafter={after:#?}\nreport={report:#?}");
    for id in [1,2,3] { check_flat(doc,id,h); }
    let n = profile(doc, (K,9)).unwrap();
    assert!((n.z[0] - h).abs() < 1e-6);
    assert_eq!(n.grade[0], 0.0);
    assert!((n.z[1]-outer.z[1]).abs() < 1e-6);
    assert_eq!(n.grade[1], outer.grade[1]);
    assert!(doc.object(K,a).is_none());
    assert_eq!(after.1.len(), 1);
    ed.undo();
    let undone = snapshot(ed.doc.as_ref().unwrap());
    println!("undo={undone:#?}");
    assert_eq!(before, undone);
}

fn conflict_case(split: bool) {
    let (mut ed, mut assets, a, b) = setup(if split {"level-arms-direct"} else {"level-arms-shared"}, true, split);
    let b = b.unwrap();
    let before = snapshot(ed.doc.as_ref().unwrap());
    for ids in [vec![a,b], vec![b,a], vec![a]] {
        let report = ed.level_junction_arms(&mut assets, &ids);
        ed.tick(&mut assets, 0.0, false);
        let after = snapshot(ed.doc.as_ref().unwrap());
        println!("ids={ids:?} before={before:#?}\nafter={after:#?}\nreport={report:#?}");
        assert_eq!(before, after);
        assert_eq!(report.processed.len(),0);
        assert_eq!(report.skipped, BTreeSet::from([a,b]));
        assert_eq!(report.conflicts.len(),1);
        assert_eq!(report.conflicts[0].junctions,[a,b]);
        assert_eq!(report.conflicts[0].heights,[10.0,14.0]);
        assert_eq!(report.conflicts[0].splines, if split {vec![3,4]} else {vec![3]});
    }
    // The user's own height adjustment, then retry in each order.
    ed.doc.as_mut().unwrap().tiles.get_mut(&K).unwrap().tile.objects.iter_mut().find(|o| o.id == b).unwrap().pos[2] = 10.0;
    let equal = snapshot(ed.doc.as_ref().unwrap());
    let mut expected = None;
    for ids in [vec![a,b],vec![b,a]] {
        let report = ed.level_junction_arms(&mut assets,&ids);
        assert_eq!(report.processed, vec![a,b], "{report:?}");
        assert!(report.conflicts.is_empty(), "{report:?}");
        ed.tick(&mut assets,0.0,false);
        let doc = ed.doc.as_ref().unwrap();
        for id in [1,2,3,5,6] { check_flat(doc,id,10.0); }
        if split { check_flat(doc,4,10.0); }
        let after = snapshot(doc);
        println!("equal={equal:#?}\nafter={after:#?}\nreport={report:#?}");
        // Undo deliberately does not recycle allocated object IDCodes. The two orders
        // must still produce exactly the same spline profiles, plate positions and SCOs.
        assert!(after.1.iter().all(|(id, _, _)| *id != a && *id != b));
        let geometry = (after.0, after.1.into_iter().map(|(_, pos, file)| (pos, file)).collect::<Vec<_>>());
        if let Some(old) = &expected { assert_eq!(old, &geometry); } else { expected = Some(geometry); }
        ed.undo();
        assert_eq!(equal,snapshot(ed.doc.as_ref().unwrap()));
    }
}

#[test]
fn level_junction_arms_shared_conflict() { conflict_case(false); }

#[test]
fn level_junction_arms_direct_conflict() { conflict_case(true); }

#[test]
fn level_junction_arms_all_one_undo() {
    let (mut ed, mut assets, a, b) = setup("level-arms-all", true, true);
    let b = b.unwrap();
    ed.doc.as_mut().unwrap().tiles.get_mut(&K).unwrap().tile.objects.iter_mut().find(|o| o.id == b).unwrap().pos[2] = 10.0;
    let before = snapshot(ed.doc.as_ref().unwrap());
    let ids = ed.all_junction_ids();
    assert_eq!(ids,vec![a,b]);
    let report = ed.level_junction_arms(&mut assets,&ids);
    ed.tick(&mut assets,0.0,false);
    let after = snapshot(ed.doc.as_ref().unwrap());
    println!("before={before:#?}\nafter={after:#?}\nreport={report:#?}");
    assert_eq!(report.processed,ids);
    assert_eq!(after.1.len(),2);
    ed.undo();
    assert_eq!(before,snapshot(ed.doc.as_ref().unwrap()));
}

#[test]
fn level_junction_arms_tolerance_and_order() {
    let (mut ed, mut assets, a, b) = setup("level-arms-tolerance", true, true);
    let b = b.unwrap();
    ed.doc.as_mut().unwrap().tiles.get_mut(&K).unwrap().tile.objects.iter_mut().find(|o| o.id == b).unwrap().pos[2] = 10.01;
    let before = snapshot(ed.doc.as_ref().unwrap());
    let report = ed.level_junction_arms(&mut assets,&[b,a]);
    assert!(report.conflicts.is_empty(), "{report:?}");
    assert_eq!(report.processed,vec![a,b]);
    ed.tick(&mut assets,0.0,false);
    let doc = ed.doc.as_ref().unwrap();
    for id in [1,2,3,4,5,6] { check_flat(doc,id,10.0); }
    println!("before={before:#?}\nafter={:#?}\nreport={report:#?}",snapshot(doc));
    ed.undo();
    assert_eq!(before,snapshot(ed.doc.as_ref().unwrap()));
}
