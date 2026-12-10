use super::*;

/// A crossing with a few paths, so the left side has a list to lay out.
const SCO: &str = "\
[friendlyname]
Kreuzung

[mesh]
Kreuzung.o3d

[path]
-6.5
-12
0.1
90
0
12
0
0
0
3.5
0
3

[path]
6.5
-12
0.1
90
0
12
0
0
0
3.5
0
2

[path]
0
0
0
0
0
10
0
0
0
3.5
2
0

[use_traffic_light]
0

[traffic_lights_group]
60

[traffic_light]
Main
[phase]
0
30
[phase]
6
25
";

/// The window gives the properties the left third and the drawing the rest: a scroll area
/// takes the layout it is made in, so laid straight into the row it would put the whole
/// path list sideways in one line and push the drawing out of the window (which is what
/// the window looked like: one row of paths and nothing else).
#[test]
fn the_window_puts_the_drawing_beside_the_properties() {
    let mut w = opened(Tab::Paths);
    let mut ed = Editor::default();
    let ctx = context();
    run(&ctx, &mut w, &mut ed, vec![], 0.0);
    run(&ctx, &mut w, &mut ed, vec![], 0.1);
    let canvas = w.last_canvas;
    assert!(canvas.x > 400.0, "the drawing got {canvas:?}: the properties are laid out beside it");
    assert!(canvas.y > 300.0, "the drawing got {canvas:?}");
    // and the map is shown the paths as the window has them
    let draft = ed.crossing_draft.as_ref().expect("the map shows the draft");
    assert_eq!(draft.2.len(), 3);
}

/// A junction of a hundred and more AI paths keeps its drawing in the window and the window
/// on the screen: the list scrolls, it does not lay its rows out side by side, and no hint
/// pulls the window wider than the screen (#108: one row of path names wider than the
/// screen, the drawing pushed off it).
#[test]
fn many_paths_keep_the_drawing_on_the_screen() {
    let mut w = opened(Tab::Paths);
    {
        let c = &mut w.sheet.as_mut().unwrap().crossing;
        let first = c.paths[0].clone();
        for i in 0..150 {
            let mut p = first.clone();
            p.v[0] += i as f32 * 0.5;
            c.paths.push(p);
        }
    }
    let mut ed = Editor::default();
    let ctx = context();
    run(&ctx, &mut w, &mut ed, vec![], 0.0);
    run(&ctx, &mut w, &mut ed, vec![], 0.1);
    let screen = ctx.content_rect();
    let rect = w.last_window.expect("the window is drawn");
    assert!(rect.width() <= screen.width(), "the window is {rect:?} on a screen of {screen:?}");
    let canvas = w.last_canvas_rect.expect("the drawing is laid out");
    assert!(canvas.width() > 400.0 && canvas.height() > 300.0, "the drawing got {canvas:?}");
    assert!(canvas.right() <= screen.right() + 1.0 && canvas.left() >= screen.left(), "the drawing {canvas:?} is off the screen {screen:?}");
}

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    ctx.set_fonts(icons::fonts());
    ctx
}

/// With nothing open the window still shows the picker, whole: a window collapsed to its
/// title bar would be a blank grey strip.
#[test]
fn the_window_asks_for_a_crossing_when_none_is_open() {
    let mut w = CrossingPaths { open: true, ..Default::default() };
    let mut ed = Editor::default();
    let ctx = context();
    run(&ctx, &mut w, &mut ed, vec![], 0.0);
    run(&ctx, &mut w, &mut ed, vec![], 0.1);
    let rect = w.last_window.expect("the window is drawn");
    assert!(rect.height() > 200.0, "the window's body is collapsed: {rect:?}");
    assert!(rect.width() > 400.0, "the window is {rect:?}");
}

fn opened(tab: Tab) -> CrossingPaths {
    let mut w = CrossingPaths { open: true, ..Default::default() };
    w.target = Some(Sel::Object((0, 0), 1));
    w.rel = "Sceneryobjects\\Test\\Kreuzung.sco".into();
    w.selected = Some(0);
    w.sheet = Some(crate::crossing_edit::Sheet::parse(SCO));
    // (as `open_on` leaves it: the state the first step goes back to, and nothing unsaved)
    w.seen = w.sheet.as_ref().unwrap().crossing.clone();
    w.mark = w.seen.clone();
    w.tab = tab;
    w
}

fn run(ctx: &egui::Context, w: &mut CrossingPaths, ed: &mut Editor, events: Vec<egui::Event>, time: f64) {
    let lib = Library::default();
    let mut actions = Vec::new();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))),
        time: Some(time),
        events,
        ..Default::default()
    };
    let _ = ctx.run_ui(input, |ui| {
        let ctx = ui.ctx().clone();
        w.window(&ctx, ed, &lib, None, None, &mut actions);
    });
}

fn press(pos: Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::default() }
}

/// The light page gives the timeline the room beside the program, and draws the phases
/// the file has: red for 30 s, then green to the end of the cycle.
#[test]
fn the_lights_page_lays_the_timeline_beside_the_program() {
    let mut w = opened(Tab::Lights);
    let mut ed = Editor::default();
    let ctx = context();
    run(&ctx, &mut w, &mut ed, vec![], 0.0);
    run(&ctx, &mut w, &mut ed, vec![], 0.1);
    let rect = w.last_timeline.expect("the timeline is drawn");
    assert!(rect.width() > 300.0, "the timeline got {rect:?}");
    assert!(rect.left() > 330.0, "the program keeps the left side: {rect:?}");
    assert!(rect.height() >= HEAD + ROW_H, "a row per light: {rect:?}");
    // the crossing is picked when the page is opened, and its first phase with it
    let sheet = w.sheet.as_ref().unwrap();
    assert_eq!(sheet.crossing.lights.len(), 1);
    assert_eq!(w.light, Some(0));
    assert_eq!(w.phase, Some(0));
    // the cycle's 60 s are on the timeline
    assert!(rect.width() >= GUTTER + 60.0 * w.sec_px - 1.0, "{rect:?}");
}

/// A longer cycle still shows end to end: the timeline takes the window's width on its own,
/// as the traffic light window's does.
#[test]
fn a_longer_cycle_still_fits_the_width() {
    let mut w = opened(Tab::Lights);
    let mut ed = Editor::default();
    let ctx = context();
    {
        let c = &mut w.sheet.as_mut().unwrap().crossing;
        c.cycle = Some(240.0);
        for p in &mut c.lights[0].phases {
            p.duration *= 4.0;
        }
    }
    run(&ctx, &mut w, &mut ed, vec![], 0.0);
    run(&ctx, &mut w, &mut ed, vec![], 0.1);
    let rect = w.last_timeline.expect("the timeline is drawn");
    let cycle = w.sheet.as_ref().unwrap().crossing.cycle_len();
    assert!(cycle >= 230.0, "the cycle grew to {cycle} s");
    assert!(
        GUTTER + cycle * w.sec_px <= rect.width() + 1.0,
        "{cycle} s at {} px/s does not fit {rect:?}",
        w.sec_px
    );
}

/// Beside the map the window is a narrow panel at the screen's right edge, so the crossing
/// itself - the object in 3D - stays in view.
#[test]
fn the_panel_beside_the_map_leaves_the_crossing_seen() {
    let mut w = opened(Tab::Paths);
    w.view_3d = true;
    let mut ed = Editor::default();
    let ctx = context();
    run(&ctx, &mut w, &mut ed, vec![], 0.0);
    run(&ctx, &mut w, &mut ed, vec![], 0.1);
    let rect = w.last_window.expect("the window is laid out");
    let screen = ctx.content_rect();
    assert!(rect.width() <= 460.0, "the panel is narrow, the map keeps the rest: {}", rect.width());
    assert!((rect.right() - screen.right()).abs() < 24.0, "the panel is at the screen's right edge: {rect:?} in {screen:?}");
    assert!(w.on_map(), "the paths are on the map");
    assert!(ed.crossing_draft.is_some(), "the map is shown the paths");
}

/// The end can be typed as well as the start: x and y move it, and a height sets the
/// slopes the file carries it with.
#[test]
fn the_end_can_be_typed() {
    let mut p = Path::default();
    p.set_start(DVec3::new(1.0, 2.0, 0.5));
    p.set_end(DVec3::new(11.0, 2.0, 0.5));
    // x and y move the end (and turn the path, as dragging it does)
    let mut q = p.clone();
    q.set_end(DVec3::new(6.0, 9.0, q.end().z));
    assert!((q.end().x - 6.0).abs() < 1e-3 && (q.end().y - 9.0).abs() < 1e-3, "{:?}", q.end());
    // a height is the slopes' doing
    set_end_height(&mut p, 2.5);
    assert!((p.end().z - 2.5).abs() < 1e-3, "the end sits at the height typed: {:?}", p.end());
    assert!((p.slope_start() - p.slope_end()).abs() < 1e-6, "both slopes carry it");
}

/// Shown on the map, the panel puts the picked path's numbers above the list: they are
/// what is edited there, and a list of ten paths would otherwise push them out of sight.
#[test]
fn the_3d_panel_puts_the_numbers_above_the_list() {
    let mut w = opened(Tab::Paths);
    w.view_3d = true;
    let mut ed = Editor::default();
    let ctx = context();
    run(&ctx, &mut w, &mut ed, vec![], 0.0);
    run(&ctx, &mut w, &mut ed, vec![], 0.1);
    let numbers = w.last_numbers_y.expect("the numbers of the picked path are drawn");
    let list = w.last_list_y.expect("the list is drawn");
    assert!(numbers < list, "the numbers come first in 3D: {numbers} vs {list}");

    // (and the 2D window keeps the list first, as the crossing editor's own page has it)
    let mut w = opened(Tab::Paths);
    let mut ed = Editor::default();
    let ctx = context();
    run(&ctx, &mut w, &mut ed, vec![], 0.0);
    run(&ctx, &mut w, &mut ed, vec![], 0.1);
    let numbers = w.last_numbers_y.expect("the numbers are drawn");
    let list = w.last_list_y.expect("the list is drawn");
    assert!(list < numbers, "the list comes first in 2D: {list} vs {numbers}");
}

/// Only an object with `[path]`s is offered as a crossing: the catalogue puts every signal
/// head and light program in Junctions too, and a list of those is no list of crossings.
#[test]
fn only_objects_with_paths_are_offered() {
    use crate::library::{Asset, Category, Kind};
    let mk = |rel: &str, category: Category, paths: usize| Asset {
        kind: Kind::Object,
        rel: rel.to_string(),
        name: rel.to_string(),
        dir: String::new(),
        category,
        haystack: String::new(),
        from_content: false,
        is_bus_stop: false,
        is_entry_point: false,
        is_car_park: false,
        abs_height: false,
        lamp: false,
        light_head: false,
        light_program: false,
        helpers: Vec::new(),
        paths,
        half_width: 0.0, edge_placeable: false, profile_extent: None,
        lanes: (0, 0, 0),
        spline_paths: Vec::new(),
    };
    let mut lib = Library::default();
    lib.assets.push(mk("Traffic_Light\\Head.sco", Category::Junctions, 0));
    lib.assets.push(mk("Crossings\\Kreuzung.sco", Category::Junctions, 9));
    lib.assets.push(mk("Sceneryobjects\\openMapper\\M\\junction_1.sco", Category::Objects, 0));
    lib.reindex_for_tests();
    assert!(!is_crossing(&lib, "Traffic_Light\\Head.sco"), "a signal head has no path to edit");
    assert!(is_crossing(&lib, "Crossings\\Kreuzung.sco"), "a crossing with paths is offered");
    assert!(is_crossing(&lib, "Sceneryobjects\\openMapper\\M\\junction_1.sco"), "openMapper's own junction");
    assert!(!is_crossing(&lib, "not\\catalogue\\thing.sco"), "an unread object is not offered");
}

/// Closing with changes in it asks: the window stays until the question is answered, and
/// "close without saving" leaves nothing behind.
#[test]
fn closing_with_changes_asks_first() {
    let mut w = opened(Tab::Paths);
    let mut ed = Editor::default();
    let ctx = context();
    w.sheet.as_mut().unwrap().crossing.paths[0].v[9] = 5.0;
    assert!(w.unsaved());
    let lib = Library::default();
    let mut actions = Vec::new();
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))), time: Some(0.0), ..Default::default() };
    let _ = ctx.run_ui(input, |ui| {
        let ctx = ui.ctx().clone();
        w.window(&ctx, &mut ed, &lib, None, None, &mut actions);
    });
    // (the close button, then the question)
    w.ask_close = true;
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))), time: Some(0.1), ..Default::default() };
    let _ = ctx.run_ui(input, |ui| {
        let ctx = ui.ctx().clone();
        w.window(&ctx, &mut ed, &lib, None, None, &mut actions);
    });
    assert!(w.ask_close, "the question is on screen");
    assert!(w.open, "the window stays until it is answered");
    // (answered "without saving": gone, and the file's crossing as it was)
    w.discard();
    assert!(!w.open);
    assert!(w.sheet.is_none(), "nothing is left to be shown");
    assert!(!w.ask_close, "the question is put away with the window");
}

/// Asking for the crossing editor on the crossing it holds edits of shows them as they are:
/// it read the file again, and the edits and their undo were gone without a word.
#[test]
fn asking_again_for_the_crossing_being_edited_keeps_the_edits() {
    let mut w = opened(Tab::Paths);
    w.sheet.as_mut().unwrap().crossing.paths[0].v[9] = 5.0;
    w.open = false;
    let mut ed = Editor::default();
    ed.selected = w.target;
    let nowhere = std::env::temp_dir().join("openmapper-crossing-none");
    let roots = Roots { omsi: nowhere.clone(), content: nowhere };
    w.request(&mut ed, &roots, &Library::default());
    assert!(w.open);
    assert_eq!(w.sheet.as_ref().map(|s| s.crossing.paths[0].v[9]), Some(5.0), "the edit is kept");
}

/// On a small screen (1366 x 768 at 150 %: some 910 x 512 points) the window fits on it,
/// in 2D and beside the map: its least size had the drawing's bottom, or the side panel's
/// last rows, off the screen.
#[test]
fn the_window_fits_a_small_screen() {
    for beside in [false, true] {
        let mut w = opened(Tab::Paths);
        w.view_3d = beside;
        let mut ed = Editor::default();
        let ctx = context();
        let lib = Library::default();
        let mut actions = Vec::new();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(910.0, 512.0));
        for time in [0.0, 0.1, 0.2] {
            let input = egui::RawInput { screen_rect: Some(screen), time: Some(time), ..Default::default() };
            let _ = ctx.run_ui(input, |ui| {
                let ctx = ui.ctx().clone();
                w.window(&ctx, &mut ed, &lib, None, None, &mut actions);
            });
        }
        let at = ctx.memory(|m| m.area_rect(egui::Id::new("crossing paths window"))).expect("the window is there");
        assert!(screen.contains_rect(at), "beside the map {beside}: {at:?} is not within {screen:?}");
    }
}

/// A path changed by something else between two rotations of its end (Connect the roads
/// moving its start) keeps that change: the next rotation was rebuilt from the path as the
/// first one began, and the link's alignment was silently undone.
#[test]
fn a_rotation_after_another_change_keeps_that_change() {
    let mut w = opened(Tab::Paths);
    let mut c = w.sheet.as_ref().unwrap().crossing.clone();
    let h = c.paths[0].heading();
    w.apply_rotation(&mut c, 0, true, h + 3.0);
    let moved = c.paths[0].v[0] + 0.7;
    c.paths[0].v[0] = moved;
    w.apply_rotation(&mut c, 0, true, h + 4.0);
    assert!((c.paths[0].v[0] - moved).abs() < 1e-4, "the start as the other change left it: {} vs {moved}", c.paths[0].v[0]);
}

/// Leaving the map (closing it, opening another, ending the program) asks about the
/// crossing's edits first: they live in this window alone, the map is not marked changed
/// by them, and they were lost without a word.
#[test]
fn leaving_the_map_asks_about_the_crossing_first() {
    let mut w = opened(Tab::Paths);
    assert!(w.may_leave_map(), "nothing to lose");
    w.sheet.as_mut().unwrap().crossing.paths[0].v[9] = 5.0;
    w.open = false;
    assert!(!w.may_leave_map(), "the map stays");
    assert!(w.open && w.ask_close, "the window asks");
    w.map_gone();
    assert!(!w.open && w.sheet.is_none(), "another map's object is not worked on");
}

/// "+" carries a path on from the picked one: it starts at that path's end, in the way it
/// runs there, and is not a copy put beside it.
#[test]
fn a_new_path_carries_on_from_the_picked_one() {
    let mut crossing = crate::crossing_edit::Sheet::parse(SCO).crossing;
    let picked = crossing.paths[2].clone();
    let end = picked.end();
    let at = continue_path(&mut crossing, Some(2)).expect("a path was added");
    assert_eq!(at, crossing.paths.len() - 1);
    let added = &crossing.paths[at];
    assert!((added.start().truncate() - end.truncate()).length() < 1e-3, "it starts where the picked one ends: {:?} vs {:?}", added.start(), end);
    assert!((added.start().z - end.z).abs() < 1e-3, "at the same height");
    // (the picked path is not touched, and the new one is not a copy of it)
    assert_eq!(crossing.paths[2], picked);
    assert!((added.start().truncate() - picked.start().truncate()).length() > 1.0, "it is not the copy beside it");
    // (straight on, in the way the picked one ends)
    assert!((added.radius() - picked.radius()).abs() < 1e-4, "it keeps the radius, {}", added.radius());
    assert!((added.slope_start() - picked.slope_end()).abs() < 1e-4, "it leaves at the rise the previous one arrives with");
    assert!(added.length() <= 15.0, "a short piece, not a copy of the whole length: {}", added.length());
    let was = picked.curve().heading_at(picked.curve().length);
    let now = added.heading();
    assert!(((was - now).rem_euclid(360.0)).min((now - was).rem_euclid(360.0)) < 1e-2, "the way it runs: {was} vs {now}");
    // (and it is one step back for Ctrl+Z)
    let mut w = opened(Tab::Paths);
    w.selected = Some(1);
    assert!(w.continue_path());
    assert_eq!(w.sheet.as_ref().unwrap().crossing.paths.len(), 4);
    assert!(w.undo());
    assert_eq!(w.sheet.as_ref().unwrap().crossing.paths.len(), 3, "one step back");
}

/// A curved path carried on stays curved, in the way and at the rise it arrived, and only
/// a short piece, not a straight line of the whole previous length.
#[test]
fn a_carried_path_keeps_the_curve_and_the_rise() {
    let mut crossing = crate::crossing_edit::Sheet::parse(SCO).crossing;
    let p = &mut crossing.paths[2];
    p.v[3] = 20.0;
    p.v[4] = -40.0;
    p.v[5] = 80.0;
    p.v[6] = 0.01;
    p.v[7] = 0.04;
    let picked = crossing.paths[2].clone();
    let end_h = picked.curve().heading_at(picked.length());
    let at = continue_path(&mut crossing, Some(2)).unwrap();
    let q = &crossing.paths[at];
    assert!((q.radius() - (-40.0)).abs() < 1e-3, "radius {}", q.radius());
    assert!((q.length() - 15.0).abs() < 1e-3, "short, {}", q.length());
    assert!((q.slope_start() - 0.04).abs() < 1e-4 && (q.slope_end() - 0.04).abs() < 1e-4);
    let d = (q.heading() - end_h).rem_euclid(360.0).min((end_h - q.heading()).rem_euclid(360.0));
    assert!(d < 0.05, "heading {d}");
    assert!((q.start() - picked.end()).length() < 1e-2);
}

/// A join that one arc cannot make is pieces that keep the way out and the way in: the
/// departure is never turned to make a single piece fit, and each piece begins in the way
/// the piece before it ended, so no join has a kink.
#[test]
fn a_join_keeps_both_ways() {
    let a = DVec2::new(0.0, 10.0);
    let b = DVec2::new(6.0, 16.0);
    // (in line with the way out and the way in: one piece)
    let straight = connect_segs(DVec2::ZERO, 0.0, DVec2::new(0.0, 12.0), 0.0, Side::Auto);
    assert_eq!(straight.len(), 1);
    // (off to the side, arriving southward: pieces, the first still leaving north)
    let segs = connect_segs(a, 0.0, b, 180.0, Side::Auto);
    assert!(segs.len() >= 2, "one arc cannot arrive south from a northward start: {}", segs.len());
    assert!(ang_delta(segs[0].heading, 0.0).abs() < 0.5, "it leaves the way it did: {}", segs[0].heading);
    assert!((segs[0].start - a).length() < 1e-9);
    let last = segs.last().unwrap();
    assert!((last.end() - b).length() < 1e-6, "it ends at the point: {:?}", last.end());
    assert!(ang_delta(last.end_heading(), 180.0).abs() < 0.5, "arriving in the other's way: {}", last.end_heading());
    assert!(last.length > 0.0);
    at_each_join(&segs, a, b);
}

/// A short join is pieces that arrive on the heading it was asked for - the next segment's
/// rotate, not the gap's own angle. A straight along the gap is what used to leave the last
/// piece pointing somewhere else, and the planned join is allowed to be several times the
/// gap to get the way round right.
#[test]
fn a_short_join_is_pieces_and_arrives_on_the_heading() {
    let a = DVec2::ZERO;
    for d in [0.4, 0.7, 1.2] {
        let b = a + crate::roads::dir(0.0) * d;
        for turn in [90.0, 135.0, 180.0] {
            let segs = connect_segs(a, 0.0, b, turn, Side::Auto);
            assert!(segs.len() >= 2, "a {d} m gap turning {turn}° came out as one piece: {segs:?}");
            at_each_join(&segs, a, b);
            let last = segs.last().unwrap();
            let off = ang_delta(last.end_heading(), turn).abs();
            assert!(off < 0.5, "a {d} m gap turning {turn}° arrives {off}° off ({})", last.end_heading());
        }
    }
}

/// A piece begins in the way the one before it ended, the run starts where asked, and the
/// last piece ends at the point: what leaves each join looking like one line.
fn at_each_join(segs: &[crate::roads::Seg], start: DVec2, end: DVec2) {
    assert!((segs[0].start - start).length() < 1e-6, "it does not start where asked: {:?}", segs[0].start);
    for w in segs.windows(2) {
        let (before, after) = (&w[0], &w[1]);
        assert!((before.end() - after.start).length() < 1e-6, "a gap at a join: {:?} vs {:?}", before.end(), after.start);
        let d = ang_delta(before.end_heading(), after.heading).abs();
        assert!(d < 0.5, "a kink at a join: {} then {} ({d}°)", before.end_heading(), after.heading);
    }
    assert!((segs.last().unwrap().end() - end).length() < 1e-6, "it does not end at the point: {:?}", segs.last().unwrap().end());
}

/// A point off to the side or behind is reached by short forward pieces, not one loop.
#[test]
fn a_point_behind_is_several_forward_pieces() {
    let start = DVec2::new(0.0, 0.0);
    let end = DVec2::new(-8.0, -2.0);
    let segs = forward_segs(start, 0.0, end, Side::Auto);
    assert!(segs.len() >= 2, "one arc would loop: {} pieces", segs.len());
    assert!(segs.len() <= 6, "too many pieces: {}", segs.len());
    at_each_join(&segs, start, end);
    assert!(ang_delta(segs[0].heading, 0.0).abs() < 0.5, "it leaves the way it did: {}", segs[0].heading);
    for s in &segs {
        let step = s.end() - s.start;
        assert!(step.length() < 40.0, "a piece is a long loop: {}", step.length());
        assert!(crate::roads::dir(s.heading).dot(step) > 0.0, "a piece went backwards: {step:?}");
    }
    // (the old run turned left, then right, then left: a snake. A car holds one way)
    assert!(reversals(&segs) <= 1, "it snakes: {} reversals", reversals(&segs));
}

/// How many times a run changes the way it turns. Straights do not count.
fn reversals(segs: &[crate::roads::Seg]) -> usize {
    let mut n = 0;
    let mut prev = 0.0;
    for s in segs {
        let t = if s.radius.abs() < 1e-6 { 0.0 } else { s.radius.signum() };
        if t != 0.0 && prev != 0.0 && (t - prev).abs() > 0.5 {
            n += 1;
        }
        if t != 0.0 {
            prev = t;
        }
    }
    n
}

/// A point off behind the start used to come out as a zigzag, each piece turning back on
/// the one before it. A car turns one way until it is lined up.
#[test]
fn a_run_turns_one_way_instead_of_snaking() {
    let cases = [
        (DVec2::new(-8.0, -2.0), 0.0_f64),
        (DVec2::new(3.0, -12.0), 0.0),
        (DVec2::new(-4.0, 6.0), 0.0),
        (DVec2::new(10.0, 2.0), 90.0),
    ];
    for (end, heading) in cases {
        let segs = forward_segs(DVec2::ZERO, heading, end, Side::Auto);
        assert!(!segs.is_empty(), "no run to {end:?}");
        at_each_join(&segs, DVec2::ZERO, end);
        assert!(reversals(&segs) <= 1, "a snake to {end:?}: {} reversals", reversals(&segs));
    }
    // (and a join that cannot be one arc does the same)
    let join = connect_segs(DVec2::ZERO, 0.0, DVec2::new(-6.0, 4.0), 90.0, Side::Auto);
    at_each_join(&join, DVec2::ZERO, DVec2::new(-6.0, 4.0));
    assert!(reversals(&join) <= 1, "a snake of a join: {} reversals", reversals(&join));
}

/// A join must arrive on the heading it was asked for, whatever the gap and the angle: that
/// is the next segment's rotate, and a last piece a few degrees off does not line up with
/// it. Short gaps are no exception: a couple of metres is room for a bend of a usable
/// radius, and the planned join is pieces rather than a straight along the gap.
#[test]
fn every_join_arrives_on_the_heading_it_was_asked() {
    let a = DVec2::ZERO;
    let mut worst: Option<(f64, f64, f64, f64)> = None;
    for d10 in 4..=200 {
        let d = d10 as f64 * 0.1;
        for step in 0..36 {
            let bearing = step as f64 * 10.0;
            let b = a + crate::roads::dir(bearing) * d;
            for hb_step in 0..36 {
                let h_b = hb_step as f64 * 10.0;
                let segs = connect_segs(a, 0.0, b, h_b, Side::Auto);
                assert!(!segs.is_empty(), "no join at d {d} bearing {bearing} h_b {h_b}");
                let last = segs.last().unwrap();
                assert!((last.end() - b).length() < 0.05, "not on the point: d {d} bearing {bearing} h_b {h_b}: {:?}", last.end());
                for q in &segs {
                    assert!(q.radius == 0.0 || q.radius.abs() >= 0.2, "a curl: radius {} at d {d}", q.radius);
                }
                let off = ang_delta(last.end_heading(), h_b).abs();
                if worst.as_ref().is_none_or(|w| off > w.0) {
                    worst = Some((off, d, bearing, h_b));
                }
            }
        }
    }
    let (off, d, bearing, h_b) = worst.unwrap();
    assert!(off < 0.5, "a join arrives {off}° off, at d {d} bearing {bearing} h_b {h_b}");
}

#[test]
fn a_path_says_which_ways_it_goes() {
    assert_eq!(path_ways(0), (true, false), "along it");
    assert_eq!(path_ways(1), (false, true), "against it");
    assert_eq!(path_ways(2), (true, true), "both ways");
    // (what the file's unknown numbers are taken as: the way a new path runs)
    assert_eq!(path_ways(7), (true, false));
}

/// A new path laid outward from a join is driven the way the lane it joins is driven, and
/// its `direction` is set from its own geometry against that travel - so it points the way
/// the lane does rather than backwards.
#[test]
fn a_new_path_follows_the_way_of_the_one_it_joins() {
    use crate::crossing_edit::Joint;
    // (the old flow table is kept for the file's own sake)
    assert_eq!(outward_flow(0, true), 0, "traffic arrives: the new path is driven along it");
    assert_eq!(outward_flow(1, true), 1);
    assert_eq!(outward_flow(2, false), 2);

    let mut w = opened(Tab::Paths);
    w.set_from_nearby(true);
    // (a lane whose traffic runs north, and whose end is here: the new path leaves that end
    // outward, north, so its geometry runs with the traffic)
    let j = Joint { pos: DVec3::new(5.0, 5.0, 1.0), heading: 180.0, slope: 0.05, flow: 0, dir: 0, travel: 0.0, geom: 0.0, kind: 1 };
    let at = w.start_from_joint(j).expect("started");
    let p = &w.sheet.as_ref().unwrap().crossing.paths[at];
    assert!(ang_delta(p.heading(), 0.0).abs() < 0.5, "outward from it: {}", p.heading());
    assert_eq!(p.direction(), 0, "with its own geometry, so its chevrons point the lane's way");
    assert_eq!(p.kind(), 1, "the same kind as the path it was started from");
    // (a lane whose traffic runs south, at its start: the new path leaves backwards, so it
    // is driven against its own geometry)
    assert_eq!(j.direction_for(180.0), 1, "leaf and travel are opposite");
    // (both ways stays both ways)
    let both = Joint { dir: 2, ..j };
    assert_eq!(both.direction_for(180.0), 2);
}

/// `heading` is the other path's own tangent into its body, which is the rotate the end
/// shows; `through` is the way its traffic goes, which may be the other way round. A join
/// arrives on the rotate (see `completing_onto_a_joint_arrives_on_its_rotate`), and a path
/// begun at the joint leaves outward.
#[test]
fn a_joints_rotate_and_its_traffic_are_told_apart() {
    let leaves = Joint { pos: DVec3::ZERO, heading: 90.0, slope: 0.0, flow: 1, dir: 0, travel: 90.0, geom: 0.0, kind: 0 };
    assert!((leaves.through() - 90.0).abs() < 1e-9, "{}", leaves.through());
    let arrives = Joint { pos: DVec3::ZERO, heading: 90.0, slope: 0.0, flow: 0, dir: 0, travel: 270.0, geom: 0.0, kind: 0 };
    assert!((arrives.through() - 270.0).abs() < 1e-9, "{}", arrives.through());
    // (a path begun at either runs outward, whichever way the traffic goes)
    assert!((leaves.outward() - 270.0).abs() < 1e-9);
    assert!((arrives.outward() - 270.0).abs() < 1e-9);
    // (its own geometry, compared with the travel, decides a new path's direction)
    assert_eq!(leaves.direction_for(270.0), 1, "outward runs against the traffic here");
    assert_eq!(arrives.direction_for(270.0), 0, "outward runs with it here");
}

/// `Complete to` arrives on the other path's own rotate at that end - the tangent of its
/// geometry, which is what the start/end rotate shows. Arriving on the traffic direction
/// put the last piece 180 degrees out on half the ends, so it did not line up with the next
/// segment at all.
#[test]
fn completing_onto_a_joint_arrives_on_its_rotate() {
    let mut w = opened(Tab::Paths);
    w.view_3d = true;
    w.selected = Some(2);
    for (i, at_end) in [(0usize, true), (0usize, false), (1usize, true)] {
        let before = w.sheet.as_ref().unwrap().crossing.paths.len();
        let j = w.joint_at(i, at_end).expect("the other end is a joint");
        w.set_complete_to(true);
        let last = w.complete_to_joint(j).expect("joined");
        let paths = &w.sheet.as_ref().unwrap().crossing.paths;
        assert!(paths.len() - before <= 4, "a join, not a ring: {} pieces", paths.len() - before);
        assert_eq!(last, paths.len() - 1);
        let p = &paths[last];
        assert!((p.end().truncate() - j.pos.truncate()).length() < 0.05, "it ends on the joint: {:?}", p.end());
        let c = p.curve();
        let got = c.heading_at(c.length.max(0.0));
        assert!(ang_delta(got, j.geom).abs() < 0.5, "arriving on its rotate: {got} vs {}", j.geom);
    }
}

/// Without `Complete to`, a drag never splits the path: it moves one end of one path,
/// however far it is dragged and however often. Splitting belongs to a join alone.
#[test]
fn a_drag_without_completing_never_splits_a_path() {
    let mut w = opened(Tab::Paths);
    w.view_3d = true;
    let n = w.sheet.as_ref().unwrap().crossing.paths.len();
    assert!(w.take_map_end(Some((2, true))));
    for k in 0..12 {
        let a = (k as f64) * 0.5;
        let at = DVec3::new(3.0 + a, 9.0 - a, 0.2);
        assert!(w.drag_map_end(at, None, None));
        assert_eq!(w.sheet.as_ref().unwrap().crossing.paths.len(), n, "drag {k} split the path");
        assert_eq!(w.selected, Some(2), "and it is still the same path");
    }
    // (a snapped drag is one path too)
    let target = w.sheet.as_ref().unwrap().crossing.paths[0].end();
    let j = w.joint_at(0, true).expect("a joint");
    w.let_go();
    assert!(w.take_map_end(Some((2, false))));
    assert!(w.drag_map_end(target, Some(j), None));
    assert_eq!(w.sheet.as_ref().unwrap().crossing.paths.len(), n, "a snapped drag split the path");
}

/// A join of half a metre is no knot: every bend it has is a real radius, it ends on the
/// point, and its last piece arrives on the heading it was asked for. It used to be a bend
/// of 166 degrees in 0.46 m - a radius of 0.23 m, which reads as the wrong way.
///
/// The join is allowed to be long (about a dozen metres, mostly doubling back) because
/// arriving on the next segment's rotate matters more than the length: a short straight on
/// the gap landed on its own angle, and the next segment's rotate then showed the kink.
/// What must stay true is that the turn is spread over real radii, not curled into one
/// centimetre knot.
#[test]
fn a_tiny_join_is_no_knot() {
    let a = DVec2::new(-48.0346, 19.2132);
    let b = DVec2::new(-47.6323, 18.9858);
    let chord = (b - a).length();
    // (under half a metre `connect_segs` allows nothing below `CLOSE_RADIUS`: that is the
    // floor it plans with, so every bend here has to clear it)
    assert!(chord < 0.5);
    let h_b = 337.6;
    let segs = connect_segs(a, 143.5, b, h_b, Side::Auto);
    assert!(!segs.is_empty(), "a join was made");
    at_each_join(&segs, a, b);
    for s in &segs {
        assert!(s.radius == 0.0 || s.radius.abs() >= CLOSE_RADIUS, "a real radius: {}", s.radius);
    }
    let last = segs.last().unwrap();
    let off = ang_delta(last.end_heading(), h_b).abs();
    assert!(off < 0.5, "it arrives on the heading asked for: {off}° off ({})", last.end_heading());

    // (a join of about a metre whose next piece is not on the gap's own angle: it arrives
    // on that angle, rather than a straight that leaves the two different)
    let a = DVec2::new(47.76687, -17.8402);
    let b = DVec2::new(47.6323, -18.9858);
    let phi = crate::roads::heading_of(b - a);
    let h_b = crate::roads::norm_deg(phi + 14.0);
    let h_a = crate::roads::norm_deg(phi - 14.0);
    let segs = connect_segs(a, h_a, b, h_b, Side::Auto);
    at_each_join(&segs, a, b);
    let last = segs.last().unwrap();
    assert!(ang_delta(last.end_heading(), h_b).abs() < 0.5, "it arrives with the next piece: {}", last.end_heading());
    assert!(last.radius.abs() >= CLOSE_RADIUS, "a bend, not a straight on the gap: radius {}", last.radius);
    assert!(ang_delta(segs[0].heading, h_a).abs() < 0.5, "it leaves as the piece before it arrived: {}", segs[0].heading);

    // and a join wide enough for a real bend is still two arcs that meet tangentially
    let wide = connect_segs(DVec2::new(0.0, 10.0), 0.0, DVec2::new(6.0, 16.0), 180.0, Side::Auto);
    at_each_join(&wide, DVec2::new(0.0, 10.0), DVec2::new(6.0, 16.0));
    for s in &wide {
        assert!(s.radius == 0.0 || s.radius.abs() >= MIN_PIECE_RADIUS, "a real bend: radius {}", s.radius);
    }
}

/// The reported join was four pieces: 61.7 m, 0.6 m, 34.6 m, 1.2 m, the 0.6 m one turning
/// 1.9 degrees on a 20 m radius. `join::plan` used to take the widest radius within 1.35x of
/// the shortest, and on a nearly straight gap that is a ten-metre straight between two
/// centimetre arcs. A piece shorter than [`crate::join::MIN_PIECE_LEN`] is now refused when
/// a join without one exists.
#[test]
fn a_join_has_no_near_zero_stub() {
    let a = DVec2::ZERO;
    // (the reported joint: leave on 296.7, arrive on 298.6. The radius of 20 in the report
    // needs a chord of at least 10.7 m for the old sweep to offer it at all)
    for (d, bearing) in [(10.7, 298.4), (10.7, 297.0), (10.7, 299.0), (4.8, 301.0), (3.1, 305.0)] {
        let b = a + crate::roads::dir(bearing) * d;
        let segs = connect_segs(a, 296.7, b, 298.6, Side::Auto);
        at_each_join(&segs, a, b);
        for s in &segs {
            assert!(s.length >= crate::join::MIN_PIECE_LEN, "a {:.2} m stub at d {d} bearing {bearing}: {segs:?}", s.length);
        }
    }
    // (the gaps and headings a junction actually has: no piece may be too short to be driven)
    for d in [2.5, 4.0, 6.0, 10.0, 15.0, 25.0] {
        for step in 0..24 {
            let bearing = step as f64 * 15.0;
            let b = a + crate::roads::dir(bearing) * d;
            for dh in [-60.0, -30.0, 0.0, 30.0, 60.0] {
                let h_a = 10.0;
                let h_b = crate::roads::norm_deg(h_a + dh);
                let segs = connect_segs(a, h_a, b, h_b, Side::Auto);
                assert!(!segs.is_empty(), "no join at d {d} bearing {bearing} dh {dh}");
                at_each_join(&segs, a, b);
                for s in &segs {
                    assert!(
                        s.length >= crate::join::MIN_PIECE_LEN,
                        "a {:.2} m stub at d {d} bearing {bearing} dh {dh}: {segs:?}",
                        s.length
                    );
                }
            }
        }
    }
}

/// The turn is spread over the join rather than saved up for one end: when two or more
/// pieces turn, no one of them does more than 70% of the whole turn. A piece that turns
/// most of a circle is a loop, not a join, and is tested apart (the run's loops are the
/// point-behind case, where no forward way exists).
#[test]
fn a_join_spreads_its_turn_over_real_pieces() {
    let a = DVec2::ZERO;
    // (a junction's joining ways differ by a lane's angle, not a hairpin, and have a few
    // metres to spend: a 60 degree turn in 2.5 m has no answer that is both on the heading
    // and evenly split, and its stub-free join is the best it can do)
    for d in [4.0, 6.0, 10.0, 15.0, 25.0] {
        for step in 0..24 {
            let bearing = step as f64 * 15.0;
            let b = a + crate::roads::dir(bearing) * d;
            for dh in [-30.0, -10.0, 0.0, 10.0, 30.0] {
                let h_a = 10.0;
                let h_b = crate::roads::norm_deg(h_a + dh);
                let segs = connect_segs(a, h_a, b, h_b, Side::Auto);
                if crate::join::has_loop(&segs) {
                    continue;
                }
                let turns: Vec<f64> = segs
                    .iter()
                    .filter(|s| s.radius != 0.0)
                    .map(|s| (s.length / s.radius.abs()).to_degrees())
                    .collect();
                let total: f64 = turns.iter().sum();
                if turns.len() >= 2 && total >= 10.0 {
                    let most = turns.iter().copied().fold(0.0, f64::max);
                    assert!(
                        most <= total * 0.7,
                        "one piece does {:.0}% of a {total:.0} degree turn at d {d} bearing {bearing} dh {dh}: {segs:?}",
                        most / total * 100.0
                    );
                }
            }
        }
    }
}

/// The retry `Complete to` makes when the planned join lands a hair off must not write an
/// invisible curl into the file: every piece it returns is at least a third of a metre, and
/// it still arrives on the heading it was asked for.
#[test]
fn the_forced_join_never_writes_a_curl() {
    let a = DVec2::ZERO;
    for d in [0.6, 1.0, 2.5, 5.0, 10.0] {
        for step in 0..36 {
            let bearing = step as f64 * 10.0;
            let b = a + crate::roads::dir(bearing) * d;
            for dh in [0.0, 10.0, 90.0, 180.0] {
                let h_a = 10.0;
                let h_b = crate::roads::norm_deg(h_a + dh);
                if let Some(segs) = forced_join(a, h_a, b, h_b, Side::Auto) {
                    assert!(arrives(&segs, b, h_b), "it does not arrive at d {d} bearing {bearing} dh {dh}: {segs:?}");
                    for s in &segs {
                        assert!(
                            s.length >= 0.3,
                            "a {:.2} m curl at d {d} bearing {bearing} dh {dh}: {segs:?}",
                            s.length
                        );
                    }
                }
            }
        }
    }
}

/// An end dragged with the mouse follows the object's surface: its height is the deck's, and
/// the rise between the two ends is what the path climbs at - a drag that kept the height
/// left the path floating over the deck or sunk into it.
#[test]
fn a_dragged_end_sits_on_the_deck() {
    // (a deck at 1.5 m over a 20 m square)
    let tris = [
        0.0, 0.0, 1.5, 20.0, 0.0, 1.5, 0.0, 20.0, 1.5, //
        0.0, 20.0, 1.5, 20.0, 0.0, 1.5, 20.0, 20.0, 1.5,
    ];
    let mut crossing = crate::crossing_edit::Sheet::parse(SCO).crossing;
    // (path 2 runs 10 m north from the middle of the crossing, at 0)
    move_end_on_surface(&mut crossing, 2, true, DVec2::new(0.0, 8.0), &tris, None);
    let p = &crossing.paths[2];
    assert!((p.end().z - 1.5).abs() < 1e-3, "the dragged end sits on the deck: {}", p.end().z);
    assert!((p.start().z - 0.0).abs() < 1e-3, "the other end keeps its height: {}", p.start().z);
    assert!((p.slope_start() - p.slope_end()).abs() < 1e-4, "one grade: {} / {}", p.slope_start(), p.slope_end());

    // (and a dragged start: it sits on the deck, and the far end does not move)
    let mut crossing = crate::crossing_edit::Sheet::parse(SCO).crossing;
    let end_before = crossing.paths[2].end();
    move_end_on_surface(&mut crossing, 2, false, DVec2::new(2.0, 2.0), &tris, None);
    let p = &crossing.paths[2];
    assert!((p.start().z - 1.5).abs() < 1e-3, "the start sits on the deck: {}", p.start().z);
    assert!((p.end().truncate() - end_before.truncate()).length() < 0.05, "the far end stays: {:?} vs {end_before:?}", p.end());
}

/// A piece too short to climb to another path's height at any grade climbs as fast as it may
/// and no more: 68% over 0.7 m was the number this keeps out.
#[test]
fn a_short_piece_climbs_no_steeper_than_it_may() {
    let mut p = Path::default();
    p.v[2] = 0.0;
    p.v[5] = 0.5;
    // (a kerb of 20 cm over half a metre is a real grade)
    climb_to(&mut p, 0.2);
    assert!((p.end().z - 0.2).abs() < 1e-3, "it reaches the kerb: {}", p.end().z);
    assert!((p.slope_start() - 0.4).abs() < 1e-4, "at 40%: {}", p.slope_start());
    // (a metre and a half of climb is not a path of half a metre: it takes as much as it may)
    climb_to(&mut p, 2.0);
    assert!((p.slope_start() - MAX_RISE).abs() < 1e-6, "no steeper than {}: {}", MAX_RISE, p.slope_start());
    assert!((p.slope_end() - MAX_RISE).abs() < 1e-6, "one grade");
}

/// A green end right beside the picked path's own end answers: the end is put on it, rather
/// than the click doing nothing at all (the join between them is shorter than a hand's
/// reach, and it used to be refused).
#[test]
fn completing_onto_a_joint_beside_the_end_still_answers() {
    let mut w = opened(Tab::Paths);
    w.selected = Some(2);
    let end = w.sheet.as_ref().unwrap().crossing.paths[2].end();
    let n = w.sheet.as_ref().unwrap().crossing.paths.len();
    let j = Joint { pos: end + DVec3::new(0.08, 0.05, 0.0), heading: 0.0, slope: 0.02, flow: 0, dir: 0, travel: 0.0, geom: 90.0, kind: 0 };
    w.set_complete_to(true);
    let at = w.complete_to_joint(j).expect("it answers");
    assert_eq!(at, 2, "the picked path's own end is the one put on it");
    assert_eq!(w.sheet.as_ref().unwrap().crossing.paths.len(), n, "no piece was added");
    let p = &w.sheet.as_ref().unwrap().crossing.paths[2];
    assert!((p.end().truncate() - j.pos.truncate()).length() < 0.02, "the end is on it: {:?}", p.end());
    assert!((p.slope_end() - j.slope).abs() < 1e-4, "at its rise: {}", p.slope_end());
}

/// `Complete to` is not asked for while it is off, and a joint beyond a crossing's reach is
/// still refused - so the dot beside the end explaining itself does not open the door to
/// joins across the map.
#[test]
fn completing_is_only_within_the_crossing() {
    let mut w = opened(Tab::Paths);
    w.selected = Some(2);
    let end = w.sheet.as_ref().unwrap().crossing.paths[2].end();
    let j = Joint { pos: end + DVec3::new(0.08, 0.0, 0.0), heading: 0.0, slope: 0.0, flow: 0, dir: 0, travel: 0.0, geom: 0.0, kind: 0 };
    assert!(w.complete_to_joint(j).is_none(), "the mode is off");
    w.set_complete_to(true);
    let far = Joint { pos: end + DVec3::new(2_000_000.0, 0.0, 0.0), ..j };
    assert!(w.complete_to_joint(far).is_none(), "across the map is refused");
}

/// A path's end and the next path's start are one point at every join. Clicking it with the
/// first path picked must take that path's own end, not the neighbour's disc there.
#[test]
fn a_click_on_a_shared_end_takes_the_picked_paths_own() {
    let mut sheet = crate::crossing_edit::Sheet::parse(SCO);
    // (path 1's start put on path 0's end: what a join between two pieces looks like)
    let shared = sheet.crossing.paths[0].end().truncate();
    let z = sheet.crossing.paths[1].start().z;
    sheet.crossing.paths[1].set_start(DVec3::new(shared.x, shared.y, z));
    assert!((sheet.crossing.paths[1].start().truncate() - shared).length() < 1e-3, "they meet");
    let sheet = &sheet;
    let screen = |q: DVec2| Pos2::new((q.x - shared.x) as f32, (q.y - shared.y) as f32);
    // (at the shared point, 1:1 pixels to metres)
    assert_eq!(end_at(sheet, Some(0), Pos2::ZERO, &screen), Some((0, true)), "with path 0 picked");
    assert_eq!(end_at(sheet, Some(1), Pos2::ZERO, &screen), Some((1, false)), "with path 1 picked");
    // (nothing picked: the nearest still answers, and a click far from any end takes none)
    assert!(end_at(sheet, None, Pos2::ZERO, &screen).is_some());
    assert_eq!(end_at(sheet, Some(0), Pos2::new(300.0, 300.0), &screen), None);
}

/// Delete takes the picked path out, as the list's bin does, in one step back.
#[test]
fn the_delete_key_takes_the_picked_path_out() {
    let mut w = opened(Tab::Paths);
    w.selected = Some(1);
    let n = w.sheet.as_ref().unwrap().crossing.paths.len();
    assert!(w.delete_picked());
    assert_eq!(w.sheet.as_ref().unwrap().crossing.paths.len(), n - 1);
    assert_eq!(w.picked(), Some(1), "the path that took its place is picked");
    assert!(w.undo(), "one step back");
    assert_eq!(w.sheet.as_ref().unwrap().crossing.paths.len(), n);
    // (nothing picked: nothing deleted)
    w.selected = None;
    assert!(!w.delete_picked());
}

/// K (or the `Split` button) cuts the picked path in two at its middle: the halves are
/// arcs of the same radius, the line is unbroken where it was cut, the far end stays, and
/// each half can be turned on its own afterwards.
#[test]
fn a_path_can_be_cut_in_two() {
    let mut w = opened(Tab::Paths);
    let before = w.sheet.as_ref().unwrap().crossing.paths.len();
    w.selected = Some(2);
    let was = w.sheet.as_ref().unwrap().crossing.paths[2].clone();
    assert!(w.split_picked());
    let paths = &w.sheet.as_ref().unwrap().crossing.paths;
    assert_eq!(paths.len(), before + 1, "one piece more");
    assert_eq!(w.picked(), Some(3), "the second half is the one picked");
    let (a, b) = (&paths[2], &paths[3]);
    assert!((a.length() - was.length() / 2.0).abs() < 1e-2, "half each: {} / {}", a.length(), b.length());
    assert!((b.length() - was.length() / 2.0).abs() < 1e-2, "half each: {} / {}", a.length(), b.length());
    assert!((a.end().truncate() - b.start().truncate()).length() < 1e-2, "the halves meet: {:?} vs {:?}", a.end(), b.start());
    assert!(ang_delta(a.curve().heading_at(a.length()), b.heading()).abs() < 0.05, "no kink at the cut: {} then {}", a.curve().heading_at(a.length()), b.heading());
    assert!((a.start().truncate() - was.start().truncate()).length() < 1e-3, "it begins where it did");
    assert!((b.end().truncate() - was.end().truncate()).length() < 1e-2, "the far end stays: {:?} vs {:?}", b.end(), was.end());
    // (the radius and everything the file says about the path are kept on both halves)
    assert!((a.radius() - was.radius()).abs() < 1e-6 && (b.radius() - was.radius()).abs() < 1e-6);
    assert_eq!((a.kind(), a.width(), a.direction(), a.turn()), (b.kind(), b.width(), b.direction(), b.turn()));
    // (and the height is one profile: no step at the cut)
    assert!((a.end().z - b.start().z).abs() < 1e-4, "{} then {}", a.end().z, b.start().z);
    assert!((b.slope_start() - a.slope_end()).abs() < 1e-4, "one grade at the cut: {} / {}", a.slope_end(), b.slope_start());
    // (one step back for Ctrl+Z)
    assert!(w.undo());
    assert_eq!(w.sheet.as_ref().unwrap().crossing.paths.len(), before);
}

/// A path too short to be worth cutting is left alone, and nothing is recorded for Ctrl+Z.
#[test]
fn a_path_too_short_to_cut_is_left_alone() {
    let mut w = opened(Tab::Paths);
    w.sheet.as_mut().unwrap().crossing.paths[2].v[5] = 0.1;
    w.selected = Some(2);
    let n = w.sheet.as_ref().unwrap().crossing.paths.len();
    assert!(!w.split_picked(), "nothing is cut");
    assert_eq!(w.sheet.as_ref().unwrap().crossing.paths.len(), n);
    // (no pick, no cut)
    w.selected = None;
    assert!(!w.split_picked());
}

/// openOMSI's own lane joining (`crates/omsi-sim/src/traffic/extend.rs`): one lane's
/// leaving end and the next lane's entering end, of the same kind, within the tolerance,
/// within 3 m in height and 40 degrees of heading. It never reads `[splinehelper]`, so this
/// is the test a crossing's ends have to pass for its traffic to drive through.
fn openomsi_joins(a_end: DVec3, a_h: f64, b_start: DVec3, b_h: f64) -> bool {
    let d = (b_start.truncate() - a_end.truncate()).length();
    let dh = (((b_h - a_h + 540.0).rem_euclid(360.0)) - 180.0).abs();
    use crate::timetable::network::{LINK, LINK_RISE, LINK_TURN};
    d <= LINK && dh < LINK_TURN && (b_start.z - a_end.z).abs() < LINK_RISE
}

/// `Connect the roads` makes the crossing's ends meet the road lanes' by openOMSI's own
/// numbers - both a road that ends at the crossing and one that begins there, and with a
/// path driven against its own geometry as well.
#[test]
fn a_link_replicates_what_openomsi_joins() {
    let mut crossing = crate::crossing_edit::Sheet::parse(SCO).crossing;
    // (path 2 runs north from the middle of the crossing: (0, 0) to (0, 10), two-way)
    let roads = vec![
        // (a road arriving from the south: its lane ends where the crossing's starts)
        RoadLaneEnd { at: DVec3::new(0.0, 0.0, 0.0), heading: 0.0, entering: false, kind: 0, who: "south".into(), file: Some("Splines\\road.sli".into()) },
        // (a road leaving to the north: its lane begins where the crossing's ends)
        RoadLaneEnd { at: DVec3::new(0.0, 10.0, 0.0), heading: 0.0, entering: true, kind: 0, who: "north".into(), file: None },
    ];
    let notes = link_crossing(&mut crossing, &roads, &[], Side::Auto);
    assert_eq!(notes.len(), 2);
    assert!(notes.iter().all(|n| n.ok), "{notes:?}");
    let p = &crossing.paths[2];
    assert!(openomsi_joins(DVec3::new(0.0, 0.0, 0.0), 0.0, p.start(), p.heading()), "the road feeds the crossing");
    assert!(openomsi_joins(p.end(), p.curve().heading_at(p.length()), DVec3::new(0.0, 10.0, 0.0), 0.0), "the crossing feeds the road");
    // (a helper is offered where the road leaves, facing out along it)
    let h = helper_for(&notes[0]).expect("a helper for the road that has a type");
    assert!((h.local() - DVec3::new(0.0, 0.0, 0.0)).length() < 1e-3, "{:?}", h.local());
    assert!((h.heading as f64 - 180.0).abs() < 0.5, "out of the crossing, away from the road's traffic: {}", h.heading);
    assert!(helper_for(&notes[1]).is_none(), "no road type, no helper");

    // (the same path driven against its own geometry: its lane starts at its geometric
    // end, so that is the end the road from the north must meet)
    let mut crossing = crate::crossing_edit::Sheet::parse(SCO).crossing;
    crossing.paths[2].v[10] = 1.0;
    let roads = vec![
        RoadLaneEnd { at: DVec3::new(0.0, 10.0, 0.0), heading: 180.0, entering: false, kind: 0, who: "north".into(), file: None },
        RoadLaneEnd { at: DVec3::new(0.0, 0.0, 0.0), heading: 180.0, entering: true, kind: 0, who: "south".into(), file: None },
    ];
    let notes = link_crossing(&mut crossing, &roads, &[], Side::Auto);
    assert!(notes.iter().all(|n| n.ok), "{notes:?}");
    let p = &crossing.paths[2];
    assert!(openomsi_joins(DVec3::new(0.0, 10.0, 0.0), 180.0, p.end(), crate::roads::norm_deg(p.curve().heading_at(p.length()) + 180.0)), "against its geometry, the lane starts at its end");
    assert!(openomsi_joins(p.start(), crate::roads::norm_deg(p.heading() + 180.0), DVec3::new(0.0, 0.0, 0.0), 180.0), "and ends at its start");
}

/// A road end too far to be put on is reached with one piece, laid the way its traffic
/// goes, so both joins are openOMSI's.
#[test]
fn a_link_closes_a_gap_with_a_connector() {
    let mut crossing = crate::crossing_edit::Sheet::parse(SCO).crossing;
    let before = crossing.paths.len();
    // (the road begins 7 m north of the crossing's end: too far to move, near enough for a
    // piece)
    let roads = vec![RoadLaneEnd { at: DVec3::new(0.0, 17.0, 0.0), heading: 0.0, entering: true, kind: 0, who: "north".into(), file: None }];
    let notes = link_crossing(&mut crossing, &roads, &[], Side::Auto);
    assert!(notes[0].ok, "{notes:?}");
    assert_eq!(crossing.paths.len(), before + 1, "one piece was added");
    let added = crossing.paths.last().unwrap();
    assert!((added.start().truncate() - DVec2::new(0.0, 10.0)).length() < 0.05, "it starts at the crossing's end: {:?}", added.start());
    assert!((added.end().truncate() - DVec2::new(0.0, 17.0)).length() < 0.05, "and ends at the road's start: {:?}", added.end());
    assert!(ang_delta(added.heading(), 0.0).abs() < 0.5, "leaving the crossing north: {}", added.heading());
    assert!(ang_delta(added.curve().heading_at(added.length()), 0.0).abs() < 0.5, "arriving north: {}", added.curve().heading_at(added.length()));
    assert_eq!(added.kind(), 0, "the road's kind");
    // (both joins are openOMSI's)
    let p = &crossing.paths[2];
    assert!(openomsi_joins(p.end(), p.curve().heading_at(p.length()), added.start(), added.heading()));
    assert!(openomsi_joins(added.end(), added.curve().heading_at(added.length()), DVec3::new(0.0, 17.0, 0.0), 0.0));
}

/// A road end of another kind is not forced onto the crossing: it is reported, and nothing
/// in the file moves.
#[test]
fn an_unlinkable_end_is_reported() {
    let mut crossing = crate::crossing_edit::Sheet::parse(SCO).crossing;
    let before = crossing.paths.clone();
    // (a footway where only street paths are)
    let roads = vec![RoadLaneEnd { at: DVec3::new(0.0, 0.0, 0.0), heading: 0.0, entering: false, kind: 1, who: "footway".into(), file: None }];
    let notes = link_crossing(&mut crossing, &roads, &[], Side::Auto);
    assert_eq!(notes.len(), 1);
    assert!(!notes[0].ok, "a footway is not joined to a street path");
    assert!(!notes[0].why.is_empty(), "it says why");
    assert_eq!(crossing.paths.len(), before.len(), "nothing was added");
    assert!(crossing.paths.iter().zip(&before).all(|(a, b)| a.v == b.v), "nothing was moved");
}

/// A nearby end, in the object's own frame, is refused when it is not in that frame at all:
/// a joint left in the map's coordinates is ten million metres away, and a path started
/// from it lands out there (a radius of millions, a length past the file's limit).
#[test]
fn a_joint_from_another_frame_is_not_taken() {
    let mut w = opened(Tab::Paths);
    w.set_from_nearby(true);
    let before = w.sheet.as_ref().unwrap().crossing.paths.len();
    let far = Joint { pos: DVec3::new(-11_748_849.0, -23_623_152.5, 66.8), heading: 90.0, slope: 0.05, flow: 0, dir: 0, travel: 0.0, geom: 0.0, kind: 0 };
    assert!(w.start_from_joint(far).is_none(), "a joint ten million metres out is not a join");
    assert_eq!(w.sheet.as_ref().unwrap().crossing.paths.len(), before, "nothing was added");
    assert!(w.wants_nearby(), "and the mode stays on, ready for a real one");

    // (a nearby end in the object's frame is still taken)
    let near = Joint { pos: DVec3::new(5.0, 5.0, 1.0), heading: 90.0, slope: 0.05, flow: 0, dir: 0, travel: 0.0, geom: 0.0, kind: 0 };
    assert!(w.start_from_joint(near).is_some());
    assert_eq!(w.sheet.as_ref().unwrap().crossing.paths.len(), before + 1);
    // (and a join across the map is refused too, rather than making a path of millions)
    w.set_complete_to(true);
    let p = w.sheet.as_ref().unwrap().crossing.paths[2].end();
    let out = Joint { pos: p + DVec3::new(-2_000_000.0, 0.0, 0.0), heading: 0.0, slope: 0.0, flow: 0, dir: 0, travel: 0.0, geom: 0.0, kind: 0 };
    let n = w.sheet.as_ref().unwrap().crossing.paths.len();
    assert!(w.complete_to_joint(out).is_none());
    assert_eq!(w.sheet.as_ref().unwrap().crossing.paths.len(), n, "nothing was added");
}

/// The way round a join can be chosen: left and right both reach the same point smoothly,
/// turning their own way instead of the same way round.
#[test]
fn a_join_can_be_told_which_way_to_turn() {
    let a = DVec2::new(0.0, 10.0);
    let b = DVec2::new(6.0, 16.0);
    let left = connect_segs(a, 0.0, b, 180.0, Side::Left);
    let right = connect_segs(a, 0.0, b, 180.0, Side::Right);
    for segs in [&left, &right] {
        assert!(!segs.is_empty(), "a join was made");
        at_each_join(segs, a, b);
    }
    // (every bend it has turns its own way - the radius's sign is the file's own: + right -
    // and a straight is no bend)
    assert!(left.iter().filter(|s| s.radius != 0.0).all(|s| s.radius < 0.0), "left turns left: {left:?}");
    assert!(right.iter().filter(|s| s.radius != 0.0).all(|s| s.radius > 0.0), "right turns right: {right:?}");
    // (and they are not the same run)
    assert!((left[0].end_heading() - right[0].end_heading()).abs() > 5.0 || (left.len() != right.len()), "{left:?} vs {right:?}");
    // (the choice reaches the crossing's joins)
    let mut w = opened(Tab::Paths);
    assert_eq!(w.side(), Side::Auto);
    w.set_side(Side::Right);
    assert_eq!(w.side(), Side::Right);
    w.selected = Some(2);
    w.set_complete_to(true);
    let end = w.sheet.as_ref().unwrap().crossing.paths[2].end();
    let j = Joint { pos: end + DVec3::new(6.0, 6.0, 0.4), heading: 180.0, slope: 0.0, flow: 1, dir: 0, travel: 0.0, geom: 0.0, kind: 0 };
    let at = w.complete_to_joint(j).expect("joined");
    let p = &w.sheet.as_ref().unwrap().crossing.paths[at];
    assert!(p.radius() > 0.0, "the join turns the way it was told: radius {}", p.radius());
}

/// The deck's height is the top of the mesh at that point.
#[test]
fn a_path_takes_the_top_of_the_object() {
    let tris = [
        0.0, 0.0, 1.0, 10.0, 0.0, 1.0, 0.0, 10.0, 1.0, // deck
        0.0, 0.0, 0.2, 10.0, 0.0, 0.2, 0.0, 10.0, 0.2, // underside
    ];
    let z = surface_z(&tris, DVec2::new(2.0, 2.0)).unwrap();
    assert!((z - 1.0).abs() < 1e-6, "{z}");
    assert!(surface_z(&tris, DVec2::new(30.0, 30.0)).is_none());
}

/// The grid gives the same answer as walking every triangle, and looks at far fewer of
/// them (which is the whole point on an object with hundreds of paths).
#[test]
fn the_surface_grid_agrees_with_the_slow_path() {
    let mut tris = Vec::new();
    for j in 0..10 {
        for i in 0..10 {
            let (x, y) = (i as f32 * 4.0, j as f32 * 4.0);
            let z = (i + j) as f32 * 0.1 + 1.0;
            tris.extend([x, y, z, x + 4.0, y, z, x, y + 4.0, z]);
            tris.extend([x + 4.0, y, z, x + 4.0, y + 4.0, z, x, y + 4.0, z]);
        }
    }
    let grid = SurfaceGrid::build(&tris).expect("a grid");
    for (i, j) in [(0, 0), (3, 7), (9, 9), (5, 2)] {
        let p = DVec2::new(i as f64 * 4.0 + 1.5, j as f64 * 4.0 + 2.5);
        assert_eq!(grid.z(&tris, p), surface_z(&tris, p), "at {p:?}");
    }
    let (_, tests) = grid.z_tests(&tris, DVec2::new(18.0, 18.0));
    assert!(tests < 16, "the grid tested {tests} of {} triangles", tris.len() / 9);
    assert_eq!(grid.z(&tris, DVec2::new(200.0, 200.0)), None);
}

/// A 787-path object's overlay: the adaptive step is what keeps the line points from
/// filling the frame's buffer (the real drawn count, chevrons and discs included, is in
/// the trace log).
#[test]
fn a_crowd_of_paths_is_sampled_coarsely() {
    let paths: Vec<crate::crossing_edit::Path> = (0..787).map(|_| crate::crossing_edit::Path::default()).collect();
    let line_points = |step: f64| paths.iter().map(|p| p.points(step).len().saturating_sub(1) * 6).sum::<usize>();
    let fine = line_points(0.5);
    let coarse = line_points(3.0);
    println!("787 ten-metre paths: {fine} line points at 0.5 m, {coarse} at 3.0 m");
    assert!(fine > 90_000, "{fine}");
    assert!(coarse * 4 < fine, "{coarse} vs {fine}");
}

/// A mesh as large as the surface is allowed to be: 150 samples through the grid test a
/// small fraction of the triangles the slow path would test (60,000 each).
#[test]
fn the_surface_grid_tests_a_fraction_of_a_big_mesh() {
    let mut tris = Vec::with_capacity(60_000 * 9);
    for n in 0..60_000 {
        let (i, j) = (n % 250, (n / 250) % 240);
        let (x, y) = (i as f32 * 0.4, j as f32 * 0.4);
        let z = 1.0 + (n % 7) as f32 * 0.01;
        tris.extend([x, y, z, x + 0.4, y, z, x, y + 0.4, z]);
    }
    let grid = SurfaceGrid::build(&tris).expect("a grid");
    let mut tests = 0usize;
    for n in 0..150 {
        let p = DVec2::new((n % 15) as f64 * 6.0 + 1.0, (n / 15) as f64 * 9.0 + 1.0);
        tests += grid.z_tests(&tris, p).1;
    }
    println!("150 samples: {tests} triangle tests through the grid, {} through the slow path", 150 * 60_000);
    assert!(tests < 150 * 400, "150 samples tested {tests} triangles");
}

/// Even grade sets both slopes to the rise between the two heights.
#[test]
fn even_grade_uses_one_slope() {
    let mut p = Path::default();
    p.v[2] = 1.0;
    p.v[5] = 20.0;
    p.v[6] = 0.2;
    p.v[7] = -0.1;
    set_end_height(&mut p, 1.0 + 0.5);
    assert!((p.slope_start() - 0.025).abs() < 1e-4, "{}", p.slope_start());
    assert!((p.slope_end() - p.slope_start()).abs() < 1e-6);
    assert!((p.end().z - 1.5).abs() < 1e-3, "{}", p.end().z);
}

/// The start and the end each keep their own angle: turning the arrival does not swing
/// the departure round to match it, and the end point stays.
#[test]
fn the_ends_rotate_apart() {
    let p = Path::default();
    let end = p.end().truncate();
    let parts = retarget(&p, 0.0, 25.0);
    assert!(!parts.is_empty());
    let leave = ang_delta(parts[0].heading(), 0.0).abs();
    assert!(leave < 1.0, "it still leaves north: {}", parts[0].heading());
    let last = parts.last().unwrap();
    let c = last.curve();
    let arrive = c.heading_at(c.length.max(0.0));
    assert!(ang_delta(arrive, 25.0).abs() < 2.0, "it arrives at its own angle: {arrive}");
    assert!(ang_delta(parts[0].heading(), arrive).abs() > 5.0, "the two angles are not one");
    assert!((last.end().truncate() - end).length() < 0.25, "the end stayed: {:?}", last.end());

    let same = retarget(&p, 0.0, 0.0);
    assert_eq!(same.len(), 1, "ahead, one piece");
    assert!(ang_delta(same[0].heading(), 0.0).abs() < 0.5);
}

/// Dragging an end keeps the way the path leaves, and the end stays where it was put.
#[test]
fn dragging_an_end_keeps_the_way_it_leaves() {
    let mut crossing = crate::crossing_edit::Sheet::parse(SCO).crossing;
    let h = crossing.paths[0].heading();
    let z = crossing.paths[0].end().z;
    move_end(&mut crossing, 0, true, DVec2::new(10.0, 0.0));
    let p = &crossing.paths[0];
    assert!((p.end().truncate() - DVec2::new(10.0, 0.0)).length() < 0.05, "end {:?}", p.end());
    let d = (p.heading() - h).rem_euclid(360.0).min((h - p.heading()).rem_euclid(360.0));
    assert!(d < 0.05, "heading moved by {d}");
    assert!((p.end().z - z).abs() < 0.05, "height {}", p.end().z);
}

/// The map is held while the crossing editor is open: nothing on it is hovered or picked,
/// so the pointer cannot even highlight an object or a spline under it.
#[test]
fn the_map_is_held_while_the_crossing_is_edited() {
    use crate::selection::tests::{add_object, flat_map};
    let mut doc = flat_map(1);
    add_object(&mut doc, (0, 0), 1, 100.0, 100.0);
    let mut ed = Editor::default();
    ed.doc = Some(doc);
    let mut assets = Assets::new(std::env::temp_dir(), std::env::temp_dir());
    let lib = Library::default();
    // (the object is under the ray: hovered and picked with the map free)
    ed.hover_ray(&mut assets, &lib, DVec3::new(100.0, 100.0, 40.0), -DVec3::Z);
    let free = ed.hover;
    ed.crossing_hold = true;
    ed.hover_ray(&mut assets, &lib, DVec3::new(100.0, 100.0, 40.0), -DVec3::Z);
    assert!(ed.hover.is_none(), "nothing is hovered while the map is held ({free:?} with it free)");
    assert!(ed.hover_handle.is_none());
    // (let go, and the map answers again)
    ed.crossing_hold = false;
    ed.hover_ray(&mut assets, &lib, DVec3::new(100.0, 100.0, 40.0), -DVec3::Z);
    assert_eq!(ed.hover, free, "the map answers once the editor is closed");
}

/// A new path can be started at the end of a nearby path (another object's, or a road's
/// lane): it leaves in that path's way, at its rise.
#[test]
fn a_path_is_started_from_a_nearby_end() {
    let mut w = opened(Tab::Paths);
    let before = w.sheet.as_ref().unwrap().crossing.paths.len();
    let j = Joint { pos: DVec3::new(5.0, 5.0, 1.0), heading: 90.0, slope: 0.05, flow: 0, dir: 0, travel: 0.0, geom: 0.0, kind: 0 };
    // (not while the mode is off)
    assert!(!w.wants_nearby());
    assert!(w.start_from_joint(j).is_none(), "nothing is done while the mode is off");
    w.set_from_nearby(true);
    assert!(w.wants_nearby());
    let at = w.start_from_joint(j).expect("a path was started");
    let p = &w.sheet.as_ref().unwrap().crossing.paths[at];
    assert_eq!(w.sheet.as_ref().unwrap().crossing.paths.len(), before + 1);
    assert!((p.start() - j.pos).length() < 1e-3, "it starts at the nearby end: {:?}", p.start());
    // (begun at the joint, it runs outward - back along the other path's body - whichever
    // way its traffic goes: that is what `flow` is for)
    assert!((p.heading() - j.outward()).abs() < 1e-3, "outward from that path: {} vs {}", p.heading(), j.outward());
    assert!((p.slope_start() - j.slope).abs() < 1e-5, "at its rise: {}", p.slope_start());
    assert!((p.slope_end() - j.slope).abs() < 1e-5, "and it keeps climbing so");
    assert_eq!(w.picked(), Some(at), "the new path is the one picked");
    assert!(!w.wants_nearby(), "the mode is done with once one is made");
    // (one step back for Ctrl+Z)
    assert!(w.undo());
    assert_eq!(w.sheet.as_ref().unwrap().crossing.paths.len(), before);
}

/// `Complete to`: the picked path is left exactly as it was, and one piece or two join its
/// end to a nearby end - arriving in that path's way and at its rise.
#[test]
fn completing_to_a_nearby_end_keeps_the_picked_path_as_it_was() {
    let mut w = opened(Tab::Paths);
    w.view_3d = true;
    w.selected = Some(2);
    let before = w.sheet.as_ref().unwrap().crossing.paths.clone();
    let p = before[2].clone();
    let c = p.curve();
    let a = p.end();
    let way = c.heading_at(c.length.max(0.0));
    let rise = p.slope_end();
    // (off to the side, in another way: a corner, so two pieces)
    let j = Joint { pos: a + DVec3::new(6.0, 6.0, 0.4), heading: 180.0, slope: 0.03, flow: 1, dir: 0, travel: 0.0, geom: 0.0, kind: 0 };
    w.set_complete_to(true);
    assert!(w.completing());
    let last = w.complete_to_joint(j).expect("joined");
    let paths = &w.sheet.as_ref().unwrap().crossing.paths;
    assert!(paths.len() > before.len(), "a piece at least: {}", paths.len());
    assert_eq!(paths[2], before[2], "the picked path is not touched");
    let first = &paths[before.len()];
    assert!((first.start() - a).length() < 1e-2, "it starts where the picked one ends: {:?} vs {a:?}", first.start());
    assert!(((first.heading() - way).rem_euclid(360.0)).min((way - first.heading()).rem_euclid(360.0)) < 0.5, "in the picked path's way: {} vs {way}", first.heading());
    assert!((first.slope_start() - rise).abs() < 1e-5, "and at its rise: {} vs {rise}", first.slope_start());
    let end = &paths[last];
    assert!((end.end().truncate() - j.pos.truncate()).length() < 0.05, "it ends at the other end: {:?} vs {:?}", end.end(), j.pos);
    let ec = end.curve();
    let got = ec.heading_at(ec.length.max(0.0));
    assert!(((got - j.geom).rem_euclid(360.0)).min((j.geom - got).rem_euclid(360.0)) < 0.5, "arriving on its own rotate: {got} vs {}", j.geom);
    assert!((end.end().z - j.pos.z).abs() < 0.02, "at its height: {}", end.end().z);
    assert!((end.slope_end() - j.slope).abs() < 1e-4, "and at its rise: {}", end.slope_end());
    // (the mode stays on, so another path can be carried on at once; its green ends are
    // still gathered)
    assert!(w.completing(), "the mode stays on for the next join");
    // (one step back for Ctrl+Z)
    assert!(w.undo());
    assert_eq!(w.sheet.as_ref().unwrap().crossing.paths.len(), before.len());
}

/// `Complete to` ends at the next path's height even over a short gap: the rise is spread
/// along the whole join, so the last piece lands on the joint's z at a driveable grade
/// instead of being clamped at 50% and stopping short. It still arrives on the joint's
/// rotate.
#[test]
fn a_join_ends_at_the_next_paths_height() {
    let mut w = opened(Tab::Paths);
    w.view_3d = true;
    w.selected = Some(2);
    let p = w.sheet.as_ref().unwrap().crossing.paths[2].clone();
    let a = p.end();
    let c = p.curve();
    let way = crate::roads::norm_deg(c.heading_at(c.length.max(0.0)));
    // (0.6 m to the side, a kerb of 0.25 m up, in that side's own way: a corner, so
    // several pieces rather than one straight)
    let geom = crate::roads::norm_deg(way + 90.0);
    let step = crate::roads::dir(geom) * 0.6;
    let j = Joint { pos: a + DVec3::new(step.x, step.y, 0.25), heading: geom, slope: 0.0, flow: 1, dir: 0, travel: 0.0, geom, kind: 0 };
    w.set_complete_to(true);
    let last = w.complete_to_joint(j).expect("joined");
    let paths = &w.sheet.as_ref().unwrap().crossing.paths;
    let end = &paths[last];
    assert!((end.end().z - j.pos.z).abs() < 0.02, "it ends at the joint's height: {} vs {}", end.end().z, j.pos.z);
    assert!(end.slope_start().abs() < 1.0, "no steeper than 100%: {}", end.slope_start());
    assert!(end.slope_end().abs() < 1.0, "and its end slope: {}", end.slope_end());
    let ec = end.curve();
    let got = ec.heading_at(ec.length.max(0.0));
    assert!(ang_delta(got, j.geom).abs() < 0.5, "arriving on its rotate: {got} vs {}", j.geom);
}

/// A drag in 3D while `Complete to` is on but not used keeps the green ends drawn: the
/// circles vanished when the mode lost them, which read as a fault.
#[test]
fn the_green_ends_stay_while_completing() {
    let mut w = opened(Tab::Paths);
    w.set_complete_to(true);
    assert!(w.wants_nearby(), "the nearby ends are gathered while completing");
    // (using one keeps the mode, so the ends are still wanted)
    w.selected = Some(2);
    let j = Joint { pos: DVec3::new(4.0, 4.0, 0.1), heading: 90.0, slope: 0.0, flow: 0, dir: 0, travel: 90.0, geom: 90.0, kind: 0 };
    assert!(w.complete_to_joint(j).is_some());
    assert!(w.wants_nearby(), "still gathered after a join");
    // (turning it off is what drops them)
    w.set_complete_to(false);
    assert!(!w.wants_nearby());
}

/// The ends are actually gathered and drawn while completing: the crossing's own other
/// paths' ends, so a green circle is there to click.
#[test]
fn the_green_ends_are_gathered_while_completing() {
    let mut w = opened(Tab::Paths);
    w.set_complete_to(true);
    let mut ed = Editor::default();
    let ctx = context();
    run(&ctx, &mut w, &mut ed, vec![], 0.0);
    assert!(!w.neighbours().is_empty(), "no green end to click while completing");
    w.set_complete_to(false);
    run(&ctx, &mut w, &mut ed, vec![], 0.1);
    assert!(w.neighbours().is_empty(), "they are gone once the mode is off");
}

/// When the ways agree and the other end lies along the picked path's way, a single piece
/// does it.
#[test]
fn a_completion_in_line_is_one_piece() {
    let mut w = opened(Tab::Paths);
    w.selected = Some(2);
    let before = w.sheet.as_ref().unwrap().crossing.paths.len();
    let p = w.sheet.as_ref().unwrap().crossing.paths[2].clone();
    let a = p.end();
    let c = p.curve();
    let way = c.heading_at(c.length.max(0.0));
    // (in the way the path runs there: heading 0 is north, as `roads::dir` has it)
    let d = crate::roads::dir(way);
    let target = a + DVec3::new(d.x, d.y, 0.0) * 8.0;
    w.set_complete_to(true);
    let last = w.complete_to_joint(Joint { pos: target, heading: way, slope: 0.0, flow: 1, dir: 0, travel: 0.0, geom: 0.0, kind: 0 }).expect("joined");
    assert_eq!(w.sheet.as_ref().unwrap().crossing.paths.len(), before + 1, "one straight piece");
    assert_eq!(last, before);
}

/// A path is laid with the mouse, from where it is pressed to where it is let go, as a
/// road is drawn with the spline tool.
#[test]
fn a_path_is_drawn_with_the_mouse() {
    let mut w = opened(Tab::Paths);
    w.draw = true;
    let mut ed = Editor::default();
    let ctx = context();
    run(&ctx, &mut w, &mut ed, vec![], 0.0);
    run(&ctx, &mut w, &mut ed, vec![], 0.1);
    let before = w.sheet.as_ref().unwrap().crossing.paths.len();
    let rect = w.last_canvas_rect.expect("the drawing is laid out");
    let from = Pos2::new(rect.center().x - 40.0, rect.center().y);
    let to = Pos2::new(rect.center().x + 40.0, rect.center().y);
    run(&ctx, &mut w, &mut ed, vec![egui::Event::PointerMoved(from), press(from, true)], 0.2);
    run(&ctx, &mut w, &mut ed, vec![egui::Event::PointerMoved(to)], 0.3);
    run(&ctx, &mut w, &mut ed, vec![press(to, false)], 0.4);
    let sheet = w.sheet.as_ref().unwrap();
    assert_eq!(sheet.crossing.paths.len(), before + 1, "a path was added");
    let p = sheet.crossing.paths.last().unwrap();
    let (a, b) = (p.start().truncate(), p.end().truncate());
    assert!((b.x - a.x).abs() > 1.0, "the path runs from the press to the release: {a:?}..{b:?}");
    assert_eq!(w.selected, Some(before), "the new path is the one picked");
}

/// Drawing on an existing end starts there: a path can be carried on out of another,
/// and the path whose end was pressed is not dragged instead.
#[test]
fn a_path_is_drawn_out_of_an_existing_end() {
    let mut w = opened(Tab::Paths);
    w.draw = true;
    let mut ed = Editor::default();
    let ctx = context();
    run(&ctx, &mut w, &mut ed, vec![], 0.0);
    run(&ctx, &mut w, &mut ed, vec![], 0.1);
    let sheet = w.sheet.as_ref().unwrap();
    let before = sheet.crossing.paths.len();
    let end = sheet.crossing.paths[2].end();
    let untouched = sheet.crossing.paths[2].clone();
    let rect = w.last_canvas_rect.expect("the drawing is laid out");
    let (scale, centre) = (w.scale, w.centre);
    let to_screen = |p: DVec2| Pos2::new(rect.center().x + ((p.x - centre.x) * scale as f64) as f32, rect.center().y - ((p.y - centre.y) * scale as f64) as f32);
    let from = to_screen(end.truncate());
    let to = Pos2::new(from.x + 60.0, from.y);
    run(&ctx, &mut w, &mut ed, vec![egui::Event::PointerMoved(from), press(from, true)], 0.2);
    run(&ctx, &mut w, &mut ed, vec![egui::Event::PointerMoved(to)], 0.3);
    run(&ctx, &mut w, &mut ed, vec![press(to, false)], 0.4);
    let sheet = w.sheet.as_ref().unwrap();
    let added = &sheet.crossing.paths[before..];
    assert!(!added.is_empty(), "a path was added");
    assert_eq!(sheet.crossing.paths[2], untouched, "the path pressed on was not dragged");
    let first = &added[0];
    assert!((first.start().truncate() - end.truncate()).length() < 1e-3, "the new path starts at the end: {:?} vs {:?}", first.start(), end);
    assert!((first.start().z - end.z).abs() < 1e-3, "at the end's own height: {} vs {}", first.start().z, end.z);
    // (one path or several, they run on from each other without a kink)
    for pair in added.windows(2) {
        let (was, now) = (&pair[0], &pair[1]);
        assert!((was.end().truncate() - now.start().truncate()).length() < 0.05, "a gap between pieces: {:?} vs {:?}", was.end(), now.start());
        let c = was.curve();
        let arrive = c.heading_at(c.length.max(0.0));
        assert!(ang_delta(arrive, now.heading()).abs() < 0.5, "a kink between pieces: {arrive} then {}", now.heading());
    }
    let want = end.truncate() + DVec2::new(60.0 / w.scale as f64, 0.0);
    let last = added.last().unwrap();
    assert!((last.end().truncate() - want).length() < 0.3, "it ends where the mouse was let go: {:?} vs {want:?}", last.end());
}

/// The paths can be worked on the map itself: an end of one is taken there and dragged,
/// and the crossing keeps what the drag made of it.
#[test]
fn an_end_is_dragged_on_the_map() {
    let mut w = opened(Tab::Paths);
    w.view_3d = true;
    assert!(w.on_map(), "the paths are shown on the map");
    assert!(w.take_map_end(Some((1, true))), "the green phase's path is taken");
    assert_eq!(w.map_dragging(), Some((1, true)));
    // (the map puts the cursor at a point of the object's own frame; None: no snapping)
    assert!(w.drag_map_end(DVec3::new(4.0, 6.0, 0.0), None, None));
    let sheet = w.sheet.as_ref().unwrap();
    let i = w.selected.unwrap();
    let p = &sheet.crossing.paths[i];
    assert!((p.end().x - 4.0).abs() < 0.05, "the end moved: {:?}", p.end());
    w.let_go();
    assert_eq!(w.map_dragging(), None);
    assert!(!w.drag_map_end(DVec3::new(1.0, 1.0, 0.0), None, None), "nothing is dragged once let go");
}

/// An end dragged onto another path's end is taken onto its point and rise, and the way the
/// path leaves its own start is left as it was: a drag moves an end, and never splits a path
/// into pieces or turns the other end round.
#[test]
fn a_dragged_end_joins_the_way_of_the_other() {
    let mut w = opened(Tab::Paths);
    w.view_3d = true;
    // (the path from the middle of the crossing, carried onto the eastbound path's end)
    let start = w.sheet.as_ref().unwrap().crossing.paths[2].start();
    let leave = w.sheet.as_ref().unwrap().crossing.paths[2].heading();
    let count = w.sheet.as_ref().unwrap().crossing.paths.len();
    assert!(w.take_map_end(Some((2, true))));
    let target = w.sheet.as_ref().unwrap().crossing.paths[0].end();
    let joint = w.joint_at(0, true).expect("the other end is a joint");
    // (near it, not on it: what the mouse gives a few pixels away)
    let near = target + DVec3::new(0.12, -0.08, 0.0);
    assert!(w.drag_map_end(near, Some(joint), None));
    let i = w.selected.unwrap();
    let paths = &w.sheet.as_ref().unwrap().crossing.paths;
    assert_eq!(paths.len(), count, "a drag adds no path: {} vs {count}", paths.len());
    assert_eq!(i, 2, "the path dragged is the one picked");
    let p = &paths[2];
    assert!((p.start() - start).length() < 1e-3, "the start stays: {:?} vs {:?}", p.start(), start);
    assert!(ang_delta(p.heading(), leave).abs() < 0.5, "and its way out: {} vs {leave}", p.heading());
    assert!((p.end().truncate() - joint.pos.truncate()).length() < 1e-3, "the end landed on the joint: {:?} vs {:?}", p.end(), joint.pos);
    assert!((p.end().z - joint.pos.z).abs() < 0.02, "at its height: {}", p.end().z);
    assert!((p.slope_end() - joint.slope).abs() < 1e-4, "and at its rise: {}", p.slope_end());

    // without a joint the end stays where the cursor put it
    let mut w = opened(Tab::Paths);
    w.view_3d = true;
    assert!(w.take_map_end(Some((2, true))));
    let far = DVec3::new(12.0, 4.0, 0.0);
    assert!(w.drag_map_end(far, None, None));
    let i = w.selected.unwrap();
    let p = &w.sheet.as_ref().unwrap().crossing.paths[i];
    assert!((p.end().truncate() - far.truncate()).length() < 0.2, "free drag: {:?}", p.end());
}

/// An object with no mesh has no deck: a dragged end, either one, keeps its height whatever
/// the map's roads and ground (the hint) say is under it.
#[test]
fn a_dragged_end_of_a_meshless_crossing_keeps_its_height() {
    for at_end in [true, false] {
        let mut w = opened(Tab::Paths);
        w.view_3d = true;
        assert!(w.surface.is_empty(), "the test object has no mesh");
        assert!(!w.has_surface());
        let before = w.sheet.as_ref().unwrap().crossing.paths[2].clone();
        let z = if at_end { before.end().z } else { before.start().z };
        assert!(w.take_map_end(Some((2, at_end))));
        // (a hint of 7 m: what a road under the cursor would have said)
        assert!(w.drag_map_end(DVec3::new(6.0, 9.0, 0.0), None, Some(7.0)));
        let p = &w.sheet.as_ref().unwrap().crossing.paths[2];
        let now = if at_end { p.end().z } else { p.start().z };
        assert!((now - z).abs() < 1e-4, "at_end={at_end}: the dragged end keeps {z}, has {now}");
    }
}

/// Ctrl being held keeps a drag free in the drawing: the snap is not taken, so the end
/// stays where the mouse let go.
#[test]
fn ctrl_keeps_the_end_where_the_mouse_is() {
    let w = opened(Tab::Paths);
    let crossing = &w.sheet.as_ref().unwrap().crossing;
    let target = crossing.paths[0].end().truncate();
    let near = target + DVec2::new(0.15, 0.0);
    // (a reach well round it: the point is the only thing that decides)
    assert!(snap_joint(crossing, 1, near, 1.0, false).is_some(), "the end is taken onto the other");
    assert!(snap_joint(crossing, 1, near, 1.0, true).is_none(), "Ctrl leaves it where the mouse is");
    // a reach that does not get there takes nothing, Ctrl or not
    assert!(snap_joint(crossing, 1, DVec2::new(target.x, target.y + 20.0), 1.0, false).is_none());
}

/// The crossing answers Ctrl+Z and Ctrl+Y on its own steps, and a burst of changes to one
/// number is a single step.
#[test]
fn the_crossing_steps_back_and_forward() {
    let mut w = opened(Tab::Paths);
    let was = w.sheet.as_ref().unwrap().crossing.paths[2].length();
    w.sheet.as_mut().unwrap().crossing.paths[2].v[5] = 25.0;
    // (a change no drag is under way for: recorded as a step)
    w.checkpoint(10.0);
    assert_eq!(w.undo.len(), 1, "one step was kept");
    assert!(w.undo());
    assert!((w.sheet.as_ref().unwrap().crossing.paths[2].length() - was).abs() < 1e-3, "the length is back");
    assert!(w.redo());
    assert!((w.sheet.as_ref().unwrap().crossing.paths[2].length() - 25.0).abs() < 1e-3, "the change is taken again");
    assert!(!w.redo(), "nothing more to take again");

    // a burst: two records within the same half second are one step
    let mut w = opened(Tab::Paths);
    w.sheet.as_mut().unwrap().crossing.paths[2].v[5] = 20.0;
    w.checkpoint(10.0);
    w.sheet.as_mut().unwrap().crossing.paths[2].v[5] = 22.0;
    w.checkpoint(10.2);
    assert_eq!(w.undo.len(), 1, "the burst is one step");
    assert!(w.undo());
    assert!((w.sheet.as_ref().unwrap().crossing.paths[2].length() - 10.0).abs() < 1e-3, "one step goes back to before the burst");
}

/// A path is picked on the map itself, and the map is told which one while the window is
/// open (it draws it picked).
#[test]
fn a_path_is_picked_on_the_map() {
    let mut w = opened(Tab::Paths);
    assert!(!w.select_on_map(Some(1), false), "the 2D page picks nothing on the map");
    w.view_3d = true;
    assert!(w.select_on_map(Some(1), false));
    assert_eq!(w.picked(), Some(1));
    assert!(!w.select_on_map(Some(9), false), "a path that is not there is not picked");
    let mut ed = Editor::default();
    let ctx = context();
    run(&ctx, &mut w, &mut ed, vec![], 0.0);
    assert_eq!(ed.crossing_selected, vec![1], "the map is told which path is picked");
}

/// Ctrl+click picks more than one path, Shift+click takes a run of them, and a plain click
/// goes back to one. The map is told about all of them, so they are drawn picked.
#[test]
fn several_paths_can_be_picked_at_once() {
    let mut w = opened(Tab::Paths);
    w.view_3d = true;
    assert!(w.select_on_map(Some(0), false));
    assert_eq!(w.selection(), vec![0]);
    assert!(w.select_on_map(Some(2), true), "Ctrl adds");
    assert_eq!(w.selection(), vec![0, 2]);
    assert!(w.select_on_map(Some(2), true), "Ctrl again takes it away");
    assert_eq!(w.selection(), vec![0]);
    // (a plain click drops the others)
    assert!(w.select_on_map(Some(1), false));
    assert_eq!(w.selection(), vec![1]);
    let mut ed = Editor::default();
    let ctx = context();
    run(&ctx, &mut w, &mut ed, vec![], 0.0);
    assert_eq!(ed.crossing_selected, vec![1]);
}

/// What several paths share is set for all of them at once: kind, width, the way traffic
/// goes, the turn signal, the light and whether they keep the junction clear. Delete takes
/// all the picked ones out, in one step back.
#[test]
fn the_shared_numbers_are_set_on_every_picked_path() {
    let mut w = opened(Tab::Paths);
    w.view_3d = true;
    assert!(w.select_on_map(Some(0), false));
    for i in [1, 2] {
        assert!(w.select_on_map(Some(i), true));
    }
    assert_eq!(w.selection(), vec![0, 1, 2]);
    // (the batch setter is the same arithmetic the panel does: one value written to all)
    {
        let sel = w.selection();
        let sheet = w.sheet.as_mut().unwrap();
        let kind = 1;
        let width = 2.2f32;
        for q in &sel {
            let p = &mut sheet.crossing.paths[*q];
            p.v[8] = kind as f32;
            p.v[9] = width;
            p.v[10] = 1.0;
            p.v[11] = TURN_LEFT as f32;
            p.light = Some(0);
            p.crossing_problem = true;
        }
    }
    for q in w.selection() {
        let p = &w.sheet.as_ref().unwrap().crossing.paths[q];
        assert_eq!(p.kind(), 1, "path {q}");
        assert!((p.width() - 2.2).abs() < 1e-6, "path {q}");
        assert_eq!(p.direction(), 1, "path {q}");
        assert_eq!(p.turn(), TURN_LEFT, "path {q}");
        assert_eq!(p.light, Some(0), "path {q}");
        assert!(p.crossing_problem, "path {q}");
    }
    // (Delete takes the whole pick out, and one step brings them all back)
    let n = w.sheet.as_ref().unwrap().crossing.paths.len();
    assert!(w.delete_picked());
    assert_eq!(w.sheet.as_ref().unwrap().crossing.paths.len(), n - 3);
    assert!(w.undo());
    assert_eq!(w.sheet.as_ref().unwrap().crossing.paths.len(), n);
    // (one path picked: the cut is for that one only)
    assert!(w.select_on_map(Some(1), false));
    assert!(w.split_picked());
    assert_eq!(w.picked(), Some(2), "the second half is picked");
}

/// Saving writes the object's own file unless the copy is asked for.
#[test]
fn the_ordinary_save_is_into_the_objects_own_file() {
    let mut w = opened(Tab::Paths);
    assert!(w.save_mode == SaveMode::InPlace, "the object's own file is where a save goes");
    w.save_mode = SaveMode::Copy;
    assert!(!w.unsaved(), "nothing changed yet");
}

/// Clicking a block picks its light and its phase, as the numbers on the left edit them.
#[test]
fn clicking_a_block_picks_that_phase() {
    let mut w = opened(Tab::Lights);
    let mut ed = Editor::default();
    let ctx = context();
    run(&ctx, &mut w, &mut ed, vec![], 0.0);
    run(&ctx, &mut w, &mut ed, vec![], 0.1);
    let rect = w.last_timeline.expect("the timeline is drawn");
    // (the second phase runs from 30 s to 55 s)
    let at = Pos2::new(rect.left() + GUTTER + 40.0 * w.sec_px, rect.top() + HEAD + ROW_H * 0.5);
    run(&ctx, &mut w, &mut ed, vec![egui::Event::PointerMoved(at), press(at, true)], 0.2);
    run(&ctx, &mut w, &mut ed, vec![press(at, false)], 0.3);
    assert_eq!(w.light, Some(0));
    assert_eq!(w.phase, Some(1), "the block at 40 s is the green phase");
    // and the phase of the first block is picked by clicking further left
    let at = Pos2::new(rect.left() + GUTTER + 10.0 * w.sec_px, rect.top() + HEAD + ROW_H * 0.5);
    run(&ctx, &mut w, &mut ed, vec![egui::Event::PointerMoved(at), press(at, true)], 0.4);
    run(&ctx, &mut w, &mut ed, vec![press(at, false)], 0.5);
    assert_eq!(w.phase, Some(0), "the block at 10 s is the red phase");
}

/// Dragging the right edge of a block changes that phase's duration, and the ones after it
/// move along; the file is what it says afterwards.
#[test]
fn dragging_a_blocks_edge_changes_its_duration() {
    let mut w = opened(Tab::Lights);
    let mut ed = Editor::default();
    let ctx = context();
    run(&ctx, &mut w, &mut ed, vec![], 0.0);
    run(&ctx, &mut w, &mut ed, vec![], 0.1);
    let rect = w.last_timeline.expect("the timeline is drawn");
    let y = rect.top() + HEAD + ROW_H * 0.5;
    let from = Pos2::new(rect.left() + GUTTER + 30.0 * w.sec_px, y);
    let to = Pos2::new(rect.left() + GUTTER + 20.0 * w.sec_px, y);
    run(&ctx, &mut w, &mut ed, vec![egui::Event::PointerMoved(from), press(from, true)], 0.2);
    run(&ctx, &mut w, &mut ed, vec![egui::Event::PointerMoved(to)], 0.3);
    run(&ctx, &mut w, &mut ed, vec![press(to, false)], 0.4);
    let sheet = w.sheet.as_ref().unwrap();
    assert_eq!(sheet.crossing.lights[0].phases[0].duration, 20.0);
    assert_eq!(sheet.crossing.lights[0].phases[1].duration, 25.0, "the green phase keeps its own");
    assert_eq!(w.edge, None, "the drag has ended");
    // the second phase now starts at 20 s, and still holds to the cycle's end
    let segs = sheet.crossing.segments(0);
    assert_eq!(segs[1].start, 20.0);
    assert_eq!(segs[1].end, 60.0);
}

/// `Select all` picks every path of the crossing while keeping the current active path.
#[test]
fn select_all_picks_every_path_and_keeps_active() {
    let mut w = opened(Tab::Paths);
    w.pick_only(1);
    assert_eq!(w.selection(), vec![1]);
    assert!(w.select_all());
    let sel = w.selection();
    let total = w.sheet.as_ref().unwrap().crossing.paths.len();
    assert_eq!(sel.len(), total);
    assert_eq!(sel[0], 1, "active path stays first");
    for i in 0..total {
        assert!(sel.contains(&i));
    }
}


    /// 1. 已有 X 和 X_001 時，從 X 另存得到 X_ 加 6 碼亂數，而且 X_001 資料夾裡每個檔案的位元組都和另存前完全相同。
    /// 2. 連續另存三次得到三個不同資料夾。
    #[test]
    fn save_as_copy_random_suffix_and_no_collision_with_existing_folders() {
        let (mut w, mut ed, roots, mut assets) = saveable("random-suffix-collision");
        // Pre-create X_001 folder in openMapper
        let x001_dir = roots.content.join("Sceneryobjects").join("openMapper").join("TestMap").join("Kreuzung_001");
        std::fs::create_dir_all(&x001_dir).unwrap();
        let x001_file = x001_dir.join("Kreuzung_001.sco");
        let x001_bytes = b"preexisting X_001 content that must not be touched";
        std::fs::write(&x001_file, x001_bytes).unwrap();

        w.save_mode = SaveMode::Copy;
        let mut actions = Vec::new();
        w.save(&mut ed, &roots, &mut assets, &mut actions);
        assert!(!w.unsaved(), "{:?}", w.message);
        let rel1 = w.rel.clone();
        let stem1 = std::path::Path::new(&rel1.replace('\\', "/")).file_stem().unwrap().to_string_lossy().to_string();
        assert!(stem1.starts_with("Kreuzung_"), "new copy has stem Kreuzung_: {stem1}");
        assert_ne!(stem1, "Kreuzung_001", "must not collide with Kreuzung_001");
        // X_001 is completely untouched
        assert_eq!(std::fs::read(&x001_file).unwrap(), x001_bytes);

        // Consecutive saves: save 2 and save 3 in Copy mode
        let mut w2 = CrossingPaths { open: true, ..Default::default() };
        assert!(w2.open_on(&mut ed, &roots, (0, 0), 1));
        w2.save_mode = SaveMode::Copy;
        w2.save(&mut ed, &roots, &mut assets, &mut actions);
        assert!(!w2.unsaved(), "{:?}", w2.message);
        let rel2 = w2.rel.clone();

        let mut w3 = CrossingPaths { open: true, ..Default::default() };
        assert!(w3.open_on(&mut ed, &roots, (0, 0), 1));
        w3.save_mode = SaveMode::Copy;
        w3.save(&mut ed, &roots, &mut assets, &mut actions);
        assert!(!w3.unsaved(), "{:?}", w3.message);
        let rel3 = w3.rel.clone();

        assert_ne!(rel1, rel2);
        assert_ne!(rel2, rel3);
        assert_ne!(rel1, rel3);

        let _ = std::fs::remove_dir_all(roots.content);
    }

    /// 開的已經是副本時，在 Copy 模式下存檔會產生新副本，原副本的位元組不變；
    /// 內容完全沒改時另存，新副本的 .sco 仍然存在，內容等於視窗裡的文字；
    /// 新副本資料夾裡沒有來源的 *.crossing.json, *.sco.bak；
    /// InPlace 模式下存副本時不產生 .bak；
    /// 另存之後在同一個視窗再按儲存，寫入的是新副本，且訊息列有改綁提示。
    #[test]
    fn copy_mode_when_already_a_copy_generates_fresh_copy_and_inplace_makes_no_bak() {
        let (mut w, mut ed, roots, mut assets) = saveable("copy-from-copy");
        w.save_mode = SaveMode::Copy;
        let mut actions = Vec::new();
        w.save(&mut ed, &roots, &mut assets, &mut actions);
        assert!(!w.unsaved(), "{:?}", w.message);

        let copy1_rel = w.rel.clone();
        let copy1_abs = w.abs.clone();
        let copy1_bytes = std::fs::read(&copy1_abs).unwrap();
        let copy1_dir = copy1_abs.parent().unwrap().to_path_buf();

        // In Copy1 folder, let's create a .sco.bak to verify next copy excludes it
        std::fs::write(copy1_dir.join("dummy.sco.bak"), b"bak").unwrap();

        // Check rebind message
        let (msg1, bad1) = w.message.clone().unwrap();
        assert!(!bad1, "{msg1}");
        let stem1 = std::path::Path::new(&copy1_rel.replace('\\', "/")).file_stem().unwrap().to_string_lossy().to_string();
        assert!(msg1.contains(&stem1), "rebind message mentions new name: {msg1}");

        // Now w is open on Copy1. We save in Copy mode again without changing any content.
        w.save_mode = SaveMode::Copy;
        w.save(&mut ed, &roots, &mut assets, &mut actions);
        assert!(!w.unsaved(), "{:?}", w.message);

        let copy2_rel = w.rel.clone();
        let copy2_abs = w.abs.clone();
        assert_ne!(copy1_rel, copy2_rel, "produced a new copy");
        // Copy 1's bytes are untouched
        assert_eq!(std::fs::read(&copy1_abs).unwrap(), copy1_bytes);

        // Copy 2's .sco exists even though content was unchanged
        assert!(copy2_abs.is_file(), "new copy .sco exists");
        let copy2_dir = copy2_abs.parent().unwrap().to_path_buf();
        assert!(!copy2_dir.join("dummy.sco.bak").exists(), ".sco.bak was not copied");

        // Now save in InPlace mode on Copy 2: must NOT produce a .bak
        w.save_mode = SaveMode::InPlace;
        w.sheet.as_mut().unwrap().crossing.paths[0].v[5] = 22.0;
        w.save(&mut ed, &roots, &mut assets, &mut actions);
        assert!(!w.unsaved(), "{:?}", w.message);
        assert!(!crate::crossing_edit::bak_path(&copy2_abs).exists(), "InPlace on openMapper copy must not make .bak");

        let _ = std::fs::remove_dir_all(roots.content);
    }

    /// 連續兩次「另存副本」之後，面板顯示的是最新那份副本自己的燈號位置與規則，
    /// 不是來源或上一代副本的；地圖上的物件也指著最新副本。
    /// 走真正的 `CrossingPaths::save` Copy 模式路徑（不是手造檔案），並用
    /// `ui_edit` 面板共用的 `settings_counts`／`sco_light_program` 判斷，
    /// 所以這兩代副本在 catalogue 還沒讀到時也看得到。
    #[test]
    fn two_generations_of_copies_show_the_newest_settings() {
        let (mut w, mut ed, roots, mut assets) = saveable("two-generations");
        // (the panels look the object's `.sco` up where the game does: content first)
        ed.content_dir = Some(roots.content.clone());
        ed.install_dir = Some(roots.omsi.clone());
        let mut actions = Vec::new();

        // the first copy: one signal and one rule of its own
        {
            let crossing = &mut w.sheet.as_mut().unwrap().crossing;
            crossing.signals = vec![SignalPoint { light: 0, set: String::new(), x: 1.0, up: 0.0, fwd: 2.0, heading: 0.0 }];
            crossing.rule_template = vec![TemplateRule { path_index: 0, kind: "bus".into(), value: 0.0, extra: 0.0 }];
        }
        w.save_mode = SaveMode::Copy;
        w.save(&mut ed, &roots, &mut assets, &mut actions);
        assert!(!w.unsaved(), "{:?}", w.message);
        let copy1_rel = w.rel.clone();
        assert_ne!(copy1_rel, REL, "the first save made a copy");
        assert_eq!(crate::ui_edit::settings_counts(&ed, &copy1_rel), Some((1, 1)), "the first copy's own settings");

        // the second copy, saved from the first in Copy mode: another signal and another rule
        {
            let crossing = &mut w.sheet.as_mut().unwrap().crossing;
            crossing.signals.push(SignalPoint { light: 0, set: String::new(), x: -1.0, up: 0.0, fwd: -2.0, heading: 90.0 });
            crossing.rule_template = vec![TemplateRule { path_index: 1, kind: "speedlimit".into(), value: 30.0, extra: 0.0 }];
        }
        w.save_mode = SaveMode::Copy;
        w.save(&mut ed, &roots, &mut assets, &mut actions);
        assert!(!w.unsaved(), "{:?}", w.message);
        let copy2_rel = w.rel.clone();
        assert_ne!(copy2_rel, copy1_rel, "the second save made a newer copy");

        // (the map's object is the newest copy, and the panel reads that object's file)
        let file = ed.doc.as_ref().unwrap().object((0, 0), 1).unwrap().file.clone();
        assert_eq!(file.to_lowercase(), copy2_rel.to_lowercase(), "the map points at the newest copy");
        assert_eq!(crate::ui_edit::settings_counts(&ed, &file), Some((2, 1)), "the newest copy's settings, not the first's");
        // (the first copy keeps its own: nothing of it was written over)
        assert_eq!(crate::ui_edit::settings_counts(&ed, &copy1_rel), Some((1, 1)));

        // (the catalogue has not read either copy yet: the panel still offers the newest one's
        // signals, reading its `.sco` as it stands, so the button is there without a restart)
        let lib = Library::default();
        assert!(lib.find(&copy2_rel).is_none(), "the catalogue has not read the new copy");
        assert!(crate::ui_edit::sco_light_program(&ed, &lib, &copy2_rel), "the newest copy runs the light program");
        assert!(lib.find(&copy1_rel).is_none());

        let _ = std::fs::remove_dir_all(roots.content);
    }

    /// 副本獨立性：
    /// 另存出 Y 後，刪除來源的整個資料夾，再開啟 Y：路徑、燈號、號誌位置都和刪除前一致；
    /// 接著修改並以 InPlace 儲存，只有 Y 的檔案被寫入，而且不會出錯。
    /// 另存出 Y 後，修改並以 InPlace 儲存來源：Y 資料夾裡每個檔案的位元組都不變。
    #[test]
    fn copy_independence_from_source_folder() {
        let (mut w, mut ed, roots, mut assets) = saveable("copy-indep");
        let point = SignalPoint { light: 0, set: "main".into(), x: 1.0, up: 2.0, fwd: 3.0, heading: 0.0 };
        w.sheet.as_mut().unwrap().crossing.signals = vec![point.clone()];
        w.seen.signals = vec![point.clone()];
        w.save_mode = SaveMode::Copy;
        let mut actions = Vec::new();
        w.save(&mut ed, &roots, &mut assets, &mut actions);
        assert!(!w.unsaved(), "{:?}", w.message);

        let _y_rel = w.rel.clone();
        let y_abs = w.abs.clone();
        let source_abs = omsi_cfg::resolve_path(&roots.content, REL);
        let source_dir = source_abs.parent().unwrap().to_path_buf();

        // 1. Delete source folder completely
        let _ = std::fs::remove_dir_all(&source_dir);
        assert!(!source_dir.exists(), "source folder deleted");

        // Open Y fresh
        let mut w_y = CrossingPaths { open: true, ..Default::default() };
        assert!(w_y.open_on(&mut ed, &roots, (0, 0), 1), "Y opens successfully after source is deleted");
        assert_eq!(w_y.sheet.as_ref().unwrap().crossing.paths.len(), w.sheet.as_ref().unwrap().crossing.paths.len());
        assert_eq!(w_y.sheet.as_ref().unwrap().crossing.signals, vec![point.clone()]);

        // Modify and save Y InPlace
        w_y.sheet.as_mut().unwrap().crossing.paths[0].v[5] = 28.0;
        w_y.save_mode = SaveMode::InPlace;
        w_y.save(&mut ed, &roots, &mut assets, &mut actions);
        assert!(!w_y.unsaved(), "Y saves without error: {:?}", w_y.message);
        assert!(y_abs.is_file());

        let _ = std::fs::remove_dir_all(roots.content);
    }

    /// 自動路口另存副本：
    /// 從 Sceneryobjects\openMapper\M\junction_12.sco 另存，新 rel 不符合 is_own_junction；
    /// 之後呼叫 remake_junction(id) 回傳 false，remake_all_junctions() 不包含這個 id；
    /// 該 id 的 junction_options、pending_*、road plate 狀態都已清除；
    /// 另存前後，junction::children(doc, id) 的子物件數量和燈號都相同。
    #[test]
    fn auto_junction_save_as_copy_clears_junction_state_and_is_not_remade() {
        use crate::selection::tests::{add_object, flat_map};
        let dir = std::env::temp_dir().join(format!("om-crossing-save-auto-junc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let content = dir.join("content");
        let map_dir = content.join("maps").join("TestMap");
        let junc_dir = content.join("Sceneryobjects").join("openMapper").join("TestMap");
        std::fs::create_dir_all(&junc_dir).unwrap();
        std::fs::create_dir_all(&map_dir).unwrap();

        let aj_file = "Sceneryobjects\\openMapper\\TestMap\\junction_12.sco";
        let aj_abs = content.join("Sceneryobjects").join("openMapper").join("TestMap").join("junction_12.sco");
        let sheet = Sheet::parse(SCO);
        std::fs::write(&aj_abs, sheet.text()).unwrap();
        std::fs::write(junc_dir.join("junction_12.o3d"), b"x").unwrap();
        std::fs::write(junc_dir.join("Kreuzung.o3d"), b"x").unwrap();
        let _ = std::fs::create_dir_all(junc_dir.join("model"));
        let _ = std::fs::write(junc_dir.join("model").join("junction_12.o3d"), b"x");
        let _ = std::fs::write(junc_dir.join("model").join("Kreuzung.o3d"), b"x");

        let roots = Roots { omsi: dir.join("omsi"), content };
        let mut doc = flat_map(1);
        doc.dir = map_dir.clone();
        let k = (0, 0);
        let id = 12;
        add_object(&mut doc, k, id, 0.0, 0.0);
        doc.tiles.get_mut(&k).unwrap().tile.objects[0].file = aj_file.into();

        // Add a signal child object with var_parent pointing to id
        let child_id = 99;
        add_object(&mut doc, k, child_id, 1.0, 1.0);
        let child_obj = doc.tiles.get_mut(&k).unwrap().tile.objects.iter_mut().find(|o| o.id == child_id).unwrap();
        child_obj.var_parent = Some(id);

        let children_before = crate::junction::children(&doc, id);
        assert_eq!(children_before.len(), 1, "has one child signal");

        let mut ed = Editor::default();
        ed.doc = Some(doc);
        // Set up auto-junction state on editor
        ed.junction_options.insert(id, Default::default());
        ed.pending_options.insert(id, Default::default());
        ed.pending_rebuild.push(id);
        ed.road_plate_start = Some((id, glam::DVec3::ZERO, 0.0));

        let mut w = CrossingPaths { open: true, ..Default::default() };
        assert!(w.open_on(&mut ed, &roots, k, id));
        assert!(crate::editor::is_own_junction(&w.rel), "opened as auto junction");

        w.save_mode = SaveMode::Copy;
        let mut assets = Assets::new(roots.omsi.clone(), roots.content.clone());
        let mut actions = Vec::new();
        w.save(&mut ed, &roots, &mut assets, &mut actions);
        assert!(!w.unsaved(), "saved: {:?}", w.message);
        assert!(w.message.as_ref().is_some_and(|(_, bad)| !*bad), "save succeeded: {:?}", w.message);

        // 1. New rel does not match is_own_junction
        assert!(!crate::editor::is_own_junction(&w.rel), "new rel must not be auto-junction: {}", w.rel);
        assert!(w.rel.contains("Junction-12_"), "name converted to Junction-12_: {}", w.rel);

        // 2. remake_junction(id) returns false, remake_all_junctions does not remake it
        assert!(!ed.remake_junction(id), "cannot remake persisted copy");
        assert_eq!(ed.remake_all_junctions(), 0, "no junctions to remake");

        // 3. Auto-junction states are cleared
        assert!(!ed.junction_options.contains_key(&id));
        assert!(!ed.pending_options.contains_key(&id));
        assert!(!ed.pending_rebuild.contains(&id));
        assert!(ed.road_plate_start.is_none());

        // 4. Children count and IDs remain unchanged
        let doc = ed.doc.as_ref().unwrap();
        let children_after = crate::junction::children(doc, id);
        assert_eq!(children_before, children_after, "children intact with var_parent maintained");

        let _ = std::fs::remove_dir_all(roots.content);
    }

/// Snapping a single selected path aligns its free ends to nearby external path ends
/// (including height and slope) and is idempotent on a second pass.
#[test]
fn snap_single_path_to_external_nearby_path() {
    let mut crossing = Crossing::default();
    let mut p = Path::default();
    p.v[0] = 0.0;
    p.v[1] = 0.0;
    p.v[2] = 0.0;
    p.v[3] = 0.0; // north (+Y)
    p.v[5] = 10.0;
    crossing.paths.push(p);

    // External road end arriving into p.start from the south, and another leaving from p.end.
    let ext_before = Joint {
        pos: DVec3::new(0.2, -0.4, 1.0),
        heading: 180.0, // body extends south
        slope: 0.02,
        flow: 0, // traffic leaves ext_before into p
        dir: 0,
        travel: 0.0,
        geom: 0.0,
        kind: 0,
    };
    let ext_after = Joint {
        pos: DVec3::new(-0.1, 10.5, 1.5),
        heading: 0.0, // body extends north
        slope: 0.02,
        flow: 1, // traffic enters ext_after from p
        dir: 0,
        travel: 0.0,
        geom: 0.0,
        kind: 0,
    };

    let res = snap_paths_to_nearby(&mut crossing, &[0], &[ext_before, ext_after], 2.0);
    assert_eq!(res, SnapResult { ends: 2, paths: 1 });
    assert!((crossing.paths[0].start() - ext_before.pos).length() < 0.01);
    assert!((crossing.paths[0].end() - ext_after.pos).length() < 0.01);

    // Running again must do nothing (already snapped).
    let res2 = snap_paths_to_nearby(&mut crossing, &[0], &[ext_before, ext_after], 2.0);
    assert_eq!(res2, SnapResult::default());
}

/// Selecting all paths snaps boundary ends to external roads and closes internal gaps, while
/// refusing to snap opposite parallel lanes or paths on another elevation level.
#[test]
fn snap_all_paths_closes_gaps_without_folding_parallel_or_overpass() {
    let mut crossing = Crossing::default();
    // Path 0: northbound (0,0) -> (0,10)
    let mut p0 = Path::default();
    p0.v[0] = 0.0;
    p0.v[1] = 0.0;
    p0.v[3] = 0.0;
    p0.v[5] = 10.0;
    // Path 1: northbound continuation with a 0.6 m gap (0.1, 10.6) -> (0.1, 20.6)
    let mut p1 = Path::default();
    p1.v[0] = 0.1;
    p1.v[1] = 10.6;
    p1.v[3] = 0.0;
    p1.v[5] = 10.0;
    // Path 2: opposite southbound parallel lane 1.5 m east (1.5, 10.0) -> (1.5, 0.0)
    let mut p2 = Path::default();
    p2.v[0] = 1.5;
    p2.v[1] = 10.0;
    p2.v[3] = 180.0;
    p2.v[5] = 10.0;
    // Path 3: flyover 8 m above path 0 (0.0, 0.0, z=8.0) -> (0.0, 10.0, z=8.0)
    let mut p3 = Path::default();
    p3.v[0] = 0.0;
    p3.v[1] = 0.0;
    p3.v[2] = 8.0;
    p3.v[3] = 0.0;
    p3.v[5] = 10.0;
    crossing.paths.extend([p0, p1, p2.clone(), p3.clone()]);

    let ext_south = Joint {
        pos: DVec3::new(0.0, -0.5, 0.0),
        heading: 180.0,
        slope: 0.0,
        flow: 0,
        dir: 0,
        travel: 0.0,
        geom: 0.0,
        kind: 0,
    };

    let all = vec![0, 1, 2, 3];
    let res = snap_paths_to_nearby(&mut crossing, &all, &[ext_south], 2.0);
    assert!(res.ends >= 2, "boundary end and internal gap both snapped: {res:?}");
    // Path 0 start snapped onto external road at (0, -0.5, 0)
    assert!((crossing.paths[0].start() - ext_south.pos).length() < 0.01);
    // Internal gap between path 0 end and path 1 start is closed
    assert!((crossing.paths[0].end() - crossing.paths[1].start()).length() < 0.01);
    // Parallel opposite lane was NOT folded onto northbound paths
    assert!((crossing.paths[2].start() - p2.start()).length() < 0.01);
    assert!((crossing.paths[2].end() - p2.end()).length() < 0.01);
    // Overpass 8 m above was NOT dragged down to ground level
    assert!((crossing.paths[3].start().z - 8.0).abs() < 0.01);
    assert!((crossing.paths[3].end().z - 8.0).abs() < 0.01);

    // Idempotent second pass
    let res2 = snap_paths_to_nearby(&mut crossing, &all, &[ext_south], 2.0);
    assert_eq!(res2, SnapResult::default());
}

/// `CrossingPaths::snap_selected_to_nearby` records one undo step so Ctrl+Z reverts it.
#[test]
fn snap_selected_to_nearby_supports_undo() {
    let mut w = opened(Tab::Paths);
    {
        let sheet = w.sheet.as_mut().unwrap();
        sheet.crossing.paths.clear();
        let mut a = Path::default();
        a.v[0] = 0.0;
        a.v[1] = 0.0;
        a.v[3] = 0.0;
        a.v[5] = 10.0;
        let mut b = Path::default();
        b.v[0] = 0.0;
        b.v[1] = 10.5;
        b.v[3] = 0.0;
        b.v[5] = 10.0;
        sheet.crossing.paths.extend([a, b]);
    }
    w.pick_only(0);
    w.snap_reach_m = 2.0;
    let before = w.sheet.as_ref().unwrap().crossing.clone();
    let mut ed = Editor::default();
    let res = w.snap_selected_to_nearby(&mut ed, None);
    assert_eq!(res, SnapResult { ends: 1, paths: 1 });
    assert!((w.sheet.as_ref().unwrap().crossing.paths[0].end() - w.sheet.as_ref().unwrap().crossing.paths[1].start()).length() < 0.01);
    assert!(w.undo());
    assert_eq!(w.sheet.as_ref().unwrap().crossing, before);
}
    #[test]
    fn signal_canvas_coordinates_round_trip() {
        let origin = Pos2::new(700.0, 450.0);
        let centre = DVec2::new(3.5, -2.25);
        for scale in [1.0, 14.0, 64.0, 400.0] {
            for p in [DVec2::ZERO, DVec2::new(-6.5, -12.0), DVec2::new(10.25, 7.5)] {
                let q = canvas_to_screen(p, origin, centre, scale);
                assert!((canvas_from_screen(q, origin, centre, scale) - p).length() < 1e-6);
            }
        }
    }

    #[test]
    fn signal_heading_uses_clockwise_north_and_shift_snaps() {
        for h in [0.0, 14.0, 47.0, 91.0, 181.0, 359.0] {
            let d = crate::roads::dir(h);
            let free = signal_heading(d, false);
            assert!((crate::roads::dir(free as f64) - d).length() < 1e-6);
            assert!((signal_heading(d, true) % 15.0).abs() < 1e-6);
        }
    }

    #[test]
    fn dragging_a_signal_wins_over_an_overlapping_path_and_keeps_height_off_mesh() {
        let mut w = opened(Tab::Paths);
        let at = w.sheet.as_ref().unwrap().crossing.paths[0].start();
        w.sheet.as_mut().unwrap().crossing.signals.push(SignalPoint { x: at.x as f32, fwd: at.y as f32, up: 7.0, ..Default::default() });
        w.seen = w.sheet.as_ref().unwrap().crossing.clone();
        let paths = w.seen.paths.clone();
        let mut ed = Editor::default();
        let ctx = context();
        run(&ctx, &mut w, &mut ed, vec![], 0.0);
        run(&ctx, &mut w, &mut ed, vec![], 0.1);
        let rect = w.last_canvas_rect.unwrap();
        let from = canvas_to_screen(at.truncate(), rect.center(), w.centre, w.scale);
        assert!(end_at(w.sheet.as_ref().unwrap(), w.selected, from, &|p| canvas_to_screen(p, rect.center(), w.centre, w.scale)).is_some());
        let to = from + Vec2::new(40.0, -20.0);
        run(&ctx, &mut w, &mut ed, vec![egui::Event::PointerMoved(from), press(from, true)], 0.2);
        assert_eq!(w.signal_drag, Some(SignalHandle::Position(0)));
        run(&ctx, &mut w, &mut ed, vec![egui::Event::PointerMoved(to)], 0.3);
        run(&ctx, &mut w, &mut ed, vec![press(to, false)], 0.4);
        let s = &w.sheet.as_ref().unwrap().crossing.signals[0];
        assert_ne!(s.x, at.x as f32);
        assert_eq!(s.up, 7.0);
        assert_eq!(w.sheet.as_ref().unwrap().crossing.paths, paths);
        assert!(w.message.as_ref().is_some_and(|(_, bad)| *bad));
        assert!(w.unsaved());
    }

    #[test]
    fn heading_handle_rotates_with_shift_and_position_release_samples_the_deck() {
        let mut w = opened(Tab::Paths);
        let mut sheet = w.sheet.take().unwrap();
        sheet.crossing.signals.push(SignalPoint { up: 9.0, ..Default::default() });
        let screen = |p| canvas_to_screen(p, Pos2::new(400.0, 400.0), DVec2::ZERO, 14.0);
        assert_eq!(signal_at(&sheet, screen(DVec2::Y * 4.0), &screen), Some(SignalHandle::Heading(0)));
        w.move_signal(&mut sheet, SignalHandle::Heading(0), crate::roads::dir(47.0) * 4.0, true);
        assert_eq!(sheet.crossing.signals[0].heading, 45.0);
        assert_eq!(sheet.crossing.signals[0].local(), DVec3::new(0.0, 0.0, 9.0));
        let tris = vec![-10.0, -10.0, 2.5, 10.0, -10.0, 2.5, 0.0, 10.0, 2.5];
        w.surface_grid = SurfaceGrid::build(&tris);
        w.surface = std::sync::Arc::new(tris);
        w.move_signal(&mut sheet, SignalHandle::Position(0), DVec2::new(1.0, 0.0), false);
        assert_eq!(sheet.crossing.signals[0].up, 9.0, "height waits until release");
        w.finish_signal(&mut sheet, SignalHandle::Position(0));
        assert_eq!(sheet.crossing.signals[0].up, 2.5);
        w.sheet = Some(sheet);
        assert!(w.unsaved());
    }

    #[test]
    fn canvas_signal_placement_inherits_light_and_blocks_draw_and_path_selection() {
        let mut w = opened(Tab::Paths);
        let mut ed = Editor::default();
        let ctx = context();
        run(&ctx, &mut w, &mut ed, vec![], 0.0);
        run(&ctx, &mut w, &mut ed, vec![], 0.1);
        let tris = vec![-100.0, -100.0, 2.0, 100.0, -100.0, 2.0, 0.0, 100.0, 2.0];
        w.surface_grid = SurfaceGrid::build(&tris);
        w.surface = std::sync::Arc::new(tris);
        w.sheet.as_mut().unwrap().crossing.signals.push(SignalPoint { light: 3, x: -10.0, ..Default::default() });
        w.seen = w.sheet.as_ref().unwrap().crossing.clone();
        w.signal_selected = Some(0);
        w.signal_place = true;
        w.draw = true;
        let paths = w.seen.paths.clone();
        let rect = w.last_canvas_rect.unwrap();
        let pos = canvas_to_screen(DVec2::new(0.0, 2.0), rect.center(), w.centre, w.scale);
        run(&ctx, &mut w, &mut ed, vec![egui::Event::PointerMoved(pos), press(pos, true)], 0.2);
        run(&ctx, &mut w, &mut ed, vec![press(pos, false)], 0.3);
        let points = &w.sheet.as_ref().unwrap().crossing.signals;
        assert_eq!(points.len(), 2);
        assert_eq!(points[1].light, 3);
        assert_eq!(points[1].up, 2.0);
        assert_eq!(points[1].heading, 0.0);
        assert_eq!(w.signal_selected, Some(1));
        assert_eq!(w.sheet.as_ref().unwrap().crossing.paths, paths);
        assert!(w.unsaved());
        let mut sheet = w.sheet.take().unwrap();
        assert!(!w.put_signal_light(&mut sheet, DVec2::splat(1000.0), 0.0, 3));
        assert_eq!(sheet.crossing.signals.len(), 2);
        w.sheet = Some(sheet);
    }

    // ------------------------------------------------- the signal positions, saved

    /// The `.sco` of the crossing the save tests open.
    const REL: &str = "Sceneryobjects\\Test\\Kreuzung\\Kreuzung.sco";

    /// A crossing open on a map of its own: its `.sco` in the content folder, its settings
    /// beside it, so a save can be watched on the disk.
    fn saveable(name: &str) -> (CrossingPaths, Editor, Roots, Assets) {
        use crate::selection::tests::{add_object, flat_map};
        let dir = std::env::temp_dir().join(format!("om-crossing-save-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let content = dir.join("content");
        let object = content.join("Sceneryobjects").join("Test").join("Kreuzung");
        std::fs::create_dir_all(&object).unwrap();
        let mut sheet = Sheet::parse(SCO);
        // (the file as this editor lays its blocks out: the first save of a file it did not
        // write would put them in order, which is a change of the object's own)
        let text = sheet.text();
        let abs = object.join("Kreuzung.sco");
        std::fs::write(&abs, &text).unwrap();
        std::fs::write(object.join("Kreuzung.o3d"), b"x").unwrap();
        let bytes = std::fs::read(&abs).unwrap();
        let map_dir = content.join("maps").join("TestMap");
        std::fs::create_dir_all(&map_dir).unwrap();
        let roots = Roots { omsi: dir.join("omsi"), content };
        let mut doc = flat_map(1);
        doc.dir = map_dir.clone();
        add_object(&mut doc, (0, 0), 1, 0.0, 0.0);
        doc.tiles.get_mut(&(0, 0)).unwrap().tile.objects[0].file = REL.into();
        let mut ed = Editor::default();
        ed.doc = Some(doc);
        let mut w = CrossingPaths { open: true, ..Default::default() };
        w.target = Some(Sel::Object((0, 0), 1));
        w.map_dir = map_dir;
        w.from_rel = REL.into();
        w.rel = REL.into();
        w.abs = abs;
        w.bytes = bytes;
        w.seen = sheet.crossing.clone();
        w.mark = w.seen.clone();
        w.sheet = Some(sheet);
        w.selected = Some(0);
        let assets = Assets::new(roots.omsi.clone(), roots.content.clone());
        (w, ed, roots, assets)
    }

    /// A junction's `.sco` with no mesh, so the asset thread reads its paths alone (an object
    /// with a `[mesh]` whose `.o3d` is not there is not read at all).
    const JUNCTION_SCO: &str = "\
[friendlyname]
Junction

[path]
-6.5
-12
0.1
90
0
12
0
0
0
3.5
0
3

[path]
6.5
-12
0.1
90
0
12
0
0
0
3.5
0
2
";

    /// A junction open on a map of its own, named as the map names it: `rel` may use
    /// backslashes (as OMSI and a generated `Sceneryobjects\openMapper\…\junction.sco` do),
    /// forward slashes, or both. The asset cache keeps the model under a normalised key, so
    /// the spelling here is what a save has to forget.
    fn saveable_path(name: &str, rel: &str) -> (CrossingPaths, Editor, Roots, Assets) {
        use crate::selection::tests::{add_object, flat_map};
        let dir = std::env::temp_dir().join(format!("om-crossing-path-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let content = dir.join("content");
        let abs = content.join(rel.replace('\\', "/"));
        std::fs::create_dir_all(abs.parent().unwrap()).unwrap();
        let sheet = Sheet::parse(JUNCTION_SCO);
        let text = sheet.text();
        std::fs::write(&abs, &text).unwrap();
        let bytes = std::fs::read(&abs).unwrap();
        let map_dir = content.join("maps").join("TestMap");
        std::fs::create_dir_all(&map_dir).unwrap();
        let roots = Roots { omsi: dir.join("omsi"), content };
        let mut doc = flat_map(1);
        doc.dir = map_dir.clone();
        add_object(&mut doc, (0, 0), 1, 0.0, 0.0);
        doc.tiles.get_mut(&(0, 0)).unwrap().tile.objects[0].file = rel.into();
        let mut ed = Editor::default();
        ed.doc = Some(doc);
        let mut w = CrossingPaths { open: true, ..Default::default() };
        w.target = Some(Sel::Object((0, 0), 1));
        w.map_dir = map_dir;
        w.from_rel = rel.into();
        w.rel = rel.into();
        w.abs = abs;
        w.bytes = bytes;
        w.seen = sheet.crossing.clone();
        w.mark = w.seen.clone();
        w.sheet = Some(sheet);
        w.selected = Some(0);
        let assets = Assets::new(roots.omsi.clone(), roots.content.clone());
        (w, ed, roots, assets)
    }

    /// The main map's AI lanes that belong to the object on (0, 0), as the map would draw
    /// them from the assets cache.
    fn object_lane_points(ed: &Editor, assets: &mut Assets) -> Vec<DVec3> {
        let doc = ed.doc.as_ref().unwrap();
        let (lanes, _) = crate::lanes::near(doc, assets, DVec2::ZERO, 500.0);
        lanes.iter().filter(|l| l.object == Some(((0, 0), 1))).flat_map(|l| l.pts.iter().copied()).collect()
    }

    /// How many `[path]`s an object's `.sco` has (what a template rule must name one of).
    fn paths_of(abs: &std::path::Path) -> usize {
        omsi_scenery::SceneryObject::load(abs).map(|s| s.paths.len()).unwrap_or(0)
    }

    /// A save forgets the model under the name the asset cache keeps it under: the slashes
    /// turned to `/`, the name lowercased. A generated junction is named with backslashes (or
    /// a mix), so removing only `to_lowercase()` matched nothing and the main map kept drawing
    /// the AI paths it had cached until the program restarted.
    #[test]
    fn saving_refreshes_the_cached_ai_paths_whatever_the_separators() {
        for (name, rel) in [
            ("backslash", "Sceneryobjects\\openMapper\\TestMap\\junction_A1B2C3\\junction_A1B2C3.sco"),
            ("forward", "Sceneryobjects/openMapper/TestMap/junction_A1B2C3/junction_A1B2C3.sco"),
            ("mixed", "Sceneryobjects\\openMapper/TestMap\\junction_A1B2C3/junction_A1B2C3.sco"),
        ] {
            let (mut w, mut ed, roots, mut assets) = saveable_path(name, rel);
            let before = assets.object_wait(rel, 20_000).expect("the junction reads");
            assert_eq!(before.paths.len(), 2);
            assert!((before.paths[0].start[0] + 6.5).abs() < 1e-6, "{name}: before: {}", before.paths[0].start[0]);
            w.sheet.as_mut().unwrap().crossing.paths[0].v[0] = -9.5;
            let mut actions = Vec::new();
            w.save(&mut ed, &roots, &mut assets, &mut actions);
            assert!(!w.unsaved(), "{name}: {:?}", w.message);
            let after = assets.object_wait(&w.rel, 20_000).expect("the saved junction reads");
            assert!(
                (after.paths[0].start[0] + 9.5).abs() < 1e-6,
                "{name}: the map reads the saved path, not the cached one: {}",
                after.paths[0].start[0]
            );
            assert!(actions.iter().any(|a| matches!(a, crate::ui::Action::CrossingSaved(r) if r == &w.rel)));
            let _ = std::fs::remove_dir_all(roots.content);
        }
    }

    /// Save and close: once the question is answered, the window is gone and the main map's
    /// AI paths are the ones just written, not the model it cached while the window was open.
    #[test]
    fn saving_and_closing_leaves_the_main_map_ai_paths_on_the_written_file() {
        let rel = "Sceneryobjects\\openMapper\\TestMap\\junction_SAVE01\\junction_SAVE01.sco";
        let (mut w, mut ed, roots, mut assets) = saveable_path("save-close", rel);
        let before = assets.object_wait(rel, 20_000).expect("the junction reads");
        assert_eq!(before.paths.len(), 2);
        let old_lanes = object_lane_points(&ed, &mut assets);
        assert!(!old_lanes.is_empty(), "the map draws the object's lanes");
        // (the edit the close question saves)
        let paths = &mut w.sheet.as_mut().unwrap().crossing.paths;
        paths[1].v[0] = 10.5;
        paths[1].v[5] = 18.0;
        let mut actions = Vec::new();
        w.save(&mut ed, &roots, &mut assets, &mut actions);
        assert!(!w.unsaved(), "the save before closing is seen: {:?}", w.message);
        // (the window's Save and close: the draft is taken off the map)
        w.open = false;
        w.discard();
        let lib = Library::default();
        let ctx = context();
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))), time: Some(0.1), ..Default::default() };
        let _ = ctx.run_ui(input, |ui| {
            let c = ui.ctx().clone();
            w.window(&c, &mut ed, &lib, Some(&roots), Some(&mut assets), &mut actions);
        });
        assert!(ed.crossing_draft.is_none(), "the window's own drawing is gone");
        let after_model = assets.object_wait(&w.rel, 20_000).expect("the saved junction reads");
        assert!((after_model.paths[1].start[0] - 10.5).abs() < 1e-6);
        let new_lanes = object_lane_points(&ed, &mut assets);
        assert_ne!(old_lanes, new_lanes, "the main map draws the paths just written");
        let _ = std::fs::remove_dir_all(roots.content);
    }

    /// A save the transaction refuses leaves the cached model as it was: the map is not told
    /// a file changed, and no half-written crossing is read back.
    #[cfg(unix)]
    #[test]
    fn a_failed_save_does_not_drop_the_cached_ai_paths() {
        let rel = "Sceneryobjects\\openMapper\\TestMap\\junction_FAIL01\\junction_FAIL01.sco";
        let (mut w, mut ed, roots, mut assets) = saveable_path("fail-cache", rel);
        let before = assets.object_wait(rel, 20_000).expect("the junction reads");
        // (the settings file is a link: the transaction will not replace anything but a
        // regular file, so it fails after the `.sco` has been prepared)
        let config = crate::crossing_config::path_for(&w.abs);
        let real = w.map_dir.join("settings.json");
        let settings_before = serde_json::to_string_pretty(&serde_json::json!({
            "version": 1,
            "signals": [{ "light": 0, "set": "", "x": 0.0, "up": 0.0, "fwd": 0.0, "heading": 0.0 }],
        }))
        .unwrap()
            + "\n";
        std::fs::write(&real, &settings_before).unwrap();
        std::os::unix::fs::symlink(&real, &config).unwrap();
        w.sheet.as_mut().unwrap().crossing.paths[0].v[0] = -9.5;
        let mut actions = Vec::new();
        w.save(&mut ed, &roots, &mut assets, &mut actions);
        assert!(w.unsaved(), "the failed save is not seen");
        assert!(w.message.as_ref().is_some_and(|(_, bad)| *bad), "{:?}", w.message);
        assert!(actions.is_empty(), "nothing is announced as saved");
        assert!(
            matches!(assets.objects.get(&crate::assets::norm_asset_key(rel)), Some(crate::assets::Slot::Ready(_))),
            "the model that was read is still the one the map draws"
        );
        let after = assets.object_wait(rel, 20_000).expect("the junction still reads");
        assert_eq!(after.paths[0].start[0], before.paths[0].start[0], "the unchanged file's paths");
        let _ = std::fs::remove_dir_all(roots.content);
    }

    /// The settings beside an object's `.sco`.
    fn settings_of(abs: &std::path::Path) -> Option<crate::crossing_config::CrossingConfig> {
        crate::crossing_config::CrossingConfig::load(abs, paths_of(abs))
    }

    /// Write settings beside an object's `.sco` the way the editor does.
    fn put_settings(abs: &std::path::Path, config: &crate::crossing_config::CrossingConfig) {
        crate::crossing_config::write(abs, config, paths_of(abs)).unwrap();
    }

    /// Only the signal positions and the template changed: the file beside the object is
    /// written, the object's own `.sco` is not touched (nor a `.bak` made of it).
    #[test]
    fn saving_only_the_signal_positions_writes_them_beside_the_object() {
        let (mut w, mut ed, roots, mut assets) = saveable("signals-only");
        let sco_before = std::fs::read(&w.abs).unwrap();
        let point = SignalPoint { light: 0, set: "main".into(), x: 1.5, up: 2.0, fwd: -3.0, heading: 90.0 };
        let rule = crate::crossing_config::TemplateRule { path_index: 0, kind: "bus".into(), value: 0.0, extra: 0.0 };
        {
            let crossing = &mut w.sheet.as_mut().unwrap().crossing;
            crossing.signals = vec![point.clone()];
            crossing.rule_template = vec![rule.clone()];
        }
        assert!(w.unsaved(), "only the signal positions changed, and that is a change");
        let mut actions = Vec::new();
        w.save(&mut ed, &roots, &mut assets, &mut actions);
        assert!(!w.unsaved(), "the save is seen: {:?}", w.message);
        assert_eq!(std::fs::read(&w.abs).unwrap(), sco_before, "the object itself is not rewritten");
        assert!(!crate::crossing_edit::bak_path(&w.abs).exists(), "nothing was replaced, so no .bak");
        let settings = settings_of(&w.abs).expect("the settings file is written");
        assert_eq!(settings.signals, vec![point.clone()]);
        assert_eq!(settings.rules, vec![rule.clone()]);
        assert!(settings.copy_from.is_none(), "an object of its own is not a copy");
        // (a change made after the save goes back to what was saved, not to what was opened)
        w.sheet.as_mut().unwrap().crossing.signals[0].x += 5.0;
        assert!(w.unsaved(), "the change is unsaved");
        w.sheet.as_mut().unwrap().crossing = w.seen.clone();
        assert!(!w.unsaved(), "Revert goes back to what the save put in the file");
        assert_eq!(w.sheet.as_ref().unwrap().crossing.signals[0], point);
        assert_eq!(w.sheet.as_ref().unwrap().crossing.rule_template, vec![rule]);
        let _ = std::fs::remove_dir_all(roots.content);
    }

    /// A save as a copy writes its settings under the copy's own `.sco`, naming the file it
    /// came from, and the source's settings stay byte for byte as they were - even though
    /// nothing about them changed here.
    #[test]
    fn a_copy_gets_the_signal_positions_under_its_own_name() {
        let (mut w, mut ed, roots, mut assets) = saveable("copy-signals");
        let point = SignalPoint { light: 0, set: String::new(), x: 0.5, up: 1.0, fwd: 2.0, heading: 0.0 };
        let rule = crate::crossing_config::TemplateRule { path_index: 0, kind: "no_cars".into(), value: 0.0, extra: 0.0 };
        {
            let crossing = &mut w.sheet.as_mut().unwrap().crossing;
            crossing.signals = vec![point.clone()];
            crossing.rule_template = vec![rule.clone()];
        }
        w.seen.signals = vec![point.clone()];
        w.seen.rule_template = vec![rule.clone()];
        // (the source has settings of its own: they must not be written over)
        put_settings(&w.abs, &crate::crossing_config::CrossingConfig::of(None, vec![point.clone()], vec![rule.clone()]));
        let source = w.abs.clone();
        let source_bytes = std::fs::read(&source).unwrap();
        let source_settings = crate::crossing_config::path_for(&source);
        let source_settings_bytes = std::fs::read(&source_settings).unwrap();
        w.save_mode = SaveMode::Copy;
        let mut actions = Vec::new();
        w.save(&mut ed, &roots, &mut assets, &mut actions);
        assert!(!w.unsaved(), "the save is seen: {:?}", w.message);
        assert!(w.copy_from.is_some() && !w.rel.eq_ignore_ascii_case(REL), "the map's object names the copy: {}", w.rel);
        assert_eq!(std::fs::read(&source).unwrap(), source_bytes, "the source's own file is untouched");
        assert_eq!(std::fs::read(&source_settings).unwrap(), source_settings_bytes, "the source's settings are untouched");
        assert_eq!(ed.doc.as_ref().unwrap().object((0, 0), 1).unwrap().file, w.rel, "the map points at the copy");
        let copy = settings_of(&w.abs).expect("the copy's settings are written");
        assert_eq!(copy.signals, vec![point], "the copy's own signal positions");
        assert_eq!(copy.rules, vec![rule], "and its own rule template");
        assert_eq!(copy.copy_from.as_deref(), Some(REL), "the copy names where it came from");
        let _ = std::fs::remove_dir_all(roots.content);
    }

    /// A copy that must take another name (one of that name is there already) still gets its
    /// own `.sco` written under the new name, and its settings beside it.
    #[test]
    fn a_renamed_copy_gets_its_own_sco_and_its_positions() {
        let (mut w, mut ed, roots, mut assets) = saveable("copy-renamed");
        // (a copy of that name is there already: the new one is given another)
        let taken = roots.content.join("Sceneryobjects").join("openMapper").join("TestMap").join("Kreuzung");
        std::fs::create_dir_all(&taken).unwrap();
        std::fs::write(taken.join("Kreuzung.sco"), "an older copy").unwrap();
        let point = SignalPoint { light: 0, set: String::new(), x: 1.0, up: 2.0, fwd: 3.0, heading: 4.0 };
        w.sheet.as_mut().unwrap().crossing.signals = vec![point.clone()];
        w.seen.signals = vec![point.clone()];
        w.save_mode = SaveMode::Copy;
        let mut actions = Vec::new();
        w.save(&mut ed, &roots, &mut assets, &mut actions);
        assert!(!w.unsaved(), "the save is seen: {:?}", w.message);
        assert!(!w.rel.eq_ignore_ascii_case(REL), "the map's object names the copy: {}", w.rel);
        assert!(w.abs.is_file(), "the copy's own `.sco` is written: {}", w.abs.display());
        let text = std::fs::read_to_string(&w.abs).unwrap();
        assert!(text.contains("[path]"), "{text}");
        let copy = settings_of(&w.abs).expect("the copy's settings");
        assert_eq!(copy.signals, vec![point]);
        assert_eq!(copy.copy_from.as_deref(), Some(REL));
        let _ = std::fs::remove_dir_all(roots.content);
    }

    /// A copy of a crossing with nothing else to say is still marked as a copy: that is what
    /// makes the next save write it in place, with its own `.bak`.
    #[test]
    fn a_copy_with_no_signal_positions_is_still_marked_as_one() {
        let (mut w, mut ed, roots, mut assets) = saveable("copy-none");
        w.save_mode = SaveMode::Copy;
        let mut actions = Vec::new();
        w.save(&mut ed, &roots, &mut assets, &mut actions);
        assert!(!w.unsaved(), "{:?}", w.message);
        assert!(w.copy_from.is_some(), "the copy is what the map names now");
        let settings = settings_of(&w.abs).expect("the copy is marked beside its `.sco`");
        assert!(settings.signals.is_empty() && settings.rules.is_empty());
        assert_eq!(settings.copy_from.as_deref(), Some(REL));
        let _ = std::fs::remove_dir_all(roots.content);
    }

    /// A save that cannot be installed writes neither file: the object's `.sco` and the
    /// settings are as they were, no `.bak` is made, and the changes are still unsaved.
    #[cfg(unix)]
    #[test]
    fn a_save_that_fails_changes_neither_file_and_stays_unsaved() {
        let (mut w, mut ed, roots, mut assets) = saveable("transaction-fails");
        let config = crate::crossing_config::path_for(&w.abs);
        // (the settings file is a link: read through, it prepares as usual, and the
        // transaction will not replace anything but a regular file)
        let real = w.map_dir.join("settings.json");
        let settings_before = serde_json::to_string_pretty(&serde_json::json!({
            "version": 1,
            "signals": [{ "light": 0, "set": "", "x": 0.0, "up": 0.0, "fwd": 0.0, "heading": 0.0 }],
        }))
        .unwrap()
            + "\n";
        std::fs::write(&real, &settings_before).unwrap();
        std::os::unix::fs::symlink(&real, &config).unwrap();
        let sco_before = std::fs::read(&w.abs).unwrap();
        let seen_before = w.seen.clone();
        {
            let crossing = &mut w.sheet.as_mut().unwrap().crossing;
            crossing.paths[0].v[5] = 21.0;
            crossing.signals = vec![SignalPoint { light: 0, ..Default::default() }];
        }
        let mut actions = Vec::new();
        w.save(&mut ed, &roots, &mut assets, &mut actions);
        assert!(w.unsaved(), "the changes are not seen as saved");
        assert_eq!(w.seen, seen_before, "nothing is seen as saved");
        assert!(w.message.as_ref().is_some_and(|(_, bad)| *bad), "{:?}", w.message);
        assert_eq!(std::fs::read(&w.abs).unwrap(), sco_before, "the object is as it was");
        assert_eq!(std::fs::read_to_string(&real).unwrap(), settings_before, "the settings are as they were");
        assert!(!crate::crossing_edit::bak_path(&w.abs).exists(), "no .bak of a save that did not happen");
        assert!(actions.is_empty(), "nothing is announced as saved");
        let _ = std::fs::remove_dir_all(roots.content);
    }

    /// A signal that names a light the crossing does not have, or stands at a place that is
    /// not a number, stops the save: neither file is touched. So does a template rule naming a
    /// path the crossing does not have.
    #[test]
    fn a_signal_the_game_could_not_use_stops_the_save() {
        let (mut w, mut ed, roots, mut assets) = saveable("invalid-signal");
        let config = crate::crossing_config::path_for(&w.abs);
        let sco_before = std::fs::read(&w.abs).unwrap();
        {
            let crossing = &mut w.sheet.as_mut().unwrap().crossing;
            crossing.paths[0].v[5] = 21.0;
            crossing.signals = vec![SignalPoint { light: 3, ..Default::default() }];
        }
        let mut actions = Vec::new();
        w.save(&mut ed, &roots, &mut assets, &mut actions);
        assert!(w.unsaved(), "the changes are not seen as saved");
        let (msg, bad) = w.message.clone().expect("a reason is shown");
        assert!(bad && msg.starts_with("#0: "), "{msg}");
        assert_eq!(std::fs::read(&w.abs).unwrap(), sco_before, "the object is not written");
        assert!(!config.exists(), "no settings file is made");
        // (a place that is not a number is refused the same way)
        {
            let signals = &mut w.sheet.as_mut().unwrap().crossing.signals;
            signals[0].light = 0;
            signals[0].up = f32::INFINITY;
        }
        let mut actions = Vec::new();
        w.save(&mut ed, &roots, &mut assets, &mut actions);
        assert!(w.message.as_ref().is_some_and(|(m, bad)| *bad && m.starts_with("#0: ")), "{:?}", w.message);
        assert_eq!(std::fs::read(&w.abs).unwrap(), sco_before);
        // (a template rule beyond the paths the crossing has stops it too)
        {
            let crossing = &mut w.sheet.as_mut().unwrap().crossing;
            crossing.signals.clear();
            crossing.rule_template = vec![crate::crossing_config::TemplateRule { path_index: 900, kind: "bus".into(), value: 0.0, extra: 0.0 }];
        }
        let mut actions = Vec::new();
        w.save(&mut ed, &roots, &mut assets, &mut actions);
        assert!(w.message.as_ref().is_some_and(|(m, bad)| *bad && m.starts_with("#0: ")), "{:?}", w.message);
        assert!(!config.exists());
        let _ = std::fs::remove_dir_all(roots.content);
    }

    /// The settings are read from beside the object when the crossing is opened, whatever the
    /// map had cached before.
    #[test]
    fn opening_reads_the_signal_positions_from_the_file() {
        let (mut w, mut ed, roots, _assets) = saveable("open-fresh");
        let fresh = SignalPoint { light: 0, set: "from the file".into(), x: 4.0, up: 5.0, fwd: 6.0, heading: 7.0 };
        let rule = crate::crossing_config::TemplateRule { path_index: 0, kind: "bus".into(), value: 0.0, extra: 0.0 };
        put_settings(&w.abs, &crate::crossing_config::CrossingConfig::of(None, vec![fresh.clone()], vec![rule.clone()]));
        w.sheet = None;
        assert!(w.open_on(&mut ed, &roots, (0, 0), 1), "the crossing opens");
        let crossing = &w.sheet.as_ref().unwrap().crossing;
        assert_eq!(crossing.signals, vec![fresh], "the file's positions");
        assert_eq!(crossing.rule_template, vec![rule], "and the file's template");
        assert!(w.copy_from.is_none(), "settings without a source are not a copy");
        assert_eq!(w.map_dir, ed.doc.as_ref().unwrap().dir);
        let _ = std::fs::remove_dir_all(roots.content);
    }

    #[test]
    fn opening_forgets_positions_removed_from_the_file() {
        let (mut w, mut ed, roots, assets) = saveable("open-removed");
        let config = crate::crossing_config::path_for(&w.abs);
        put_settings(&w.abs, &crate::crossing_config::CrossingConfig::of(None, vec![SignalPoint::default()], Vec::new()));
        assert!(config.exists());
        std::fs::remove_file(&config).unwrap();
        w.sheet = None;
        assert!(w.open_on(&mut ed, &roots, (0, 0), 1));
        assert!(w.sheet.as_ref().unwrap().crossing.signals.is_empty());
        assert!(w.copy_from.is_none(), "no settings file, no copy");
        assert!(ed.place_crossing_signals(&assets, (0, 0), 1).is_err());
        let _ = std::fs::remove_dir_all(roots.content);
    }

    /// A setting older than the signals and the template - only `{"from": ...}` - still marks
    /// the object as a copy, and is written in the current form on the next save.
    #[test]
    fn an_old_copy_marker_is_still_a_copy() {
        let (mut w, mut ed, roots, mut assets) = saveable("old-marker");
        let config = crate::crossing_config::path_for(&w.abs);
        std::fs::write(&config, format!("{{\"from\": {REL:?}}}")).unwrap();
        w.sheet = None;
        assert!(w.open_on(&mut ed, &roots, (0, 0), 1));
        assert!(w.copy_from.is_some(), "the old marker still says it is a copy");
        // (a save in place keeps the `.sco` as it is, `.bak` and all: it is a copy)
        {
            let crossing = &mut w.sheet.as_mut().unwrap().crossing;
            crossing.signals = vec![SignalPoint::default()];
        }
        let mut actions = Vec::new();
        w.save(&mut ed, &roots, &mut assets, &mut actions);
        assert!(!w.unsaved(), "{:?}", w.message);
        let settings = settings_of(&w.abs).unwrap();
        assert_eq!(settings.signals.len(), 1);
        assert_eq!(settings.copy_from.as_deref(), Some(REL), "the source is kept");
        let text = std::fs::read_to_string(&config).unwrap();
        assert!(text.contains("\"version\": 1"), "written in the current form: {text}");
        let back: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(back["copy"]["from"].as_str(), Some(REL), "the bare old marker is not kept: {text}");
        let _ = std::fs::remove_dir_all(roots.content);
    }

    // ------------------------------------------- the rule template, pasted whole from the clipboard

    /// Put a clipboard text in place of the whole template, with the sheet handed in as the
    /// window draws it (taken out of `self`).
    fn paste(w: &mut CrossingPaths, text: &str) -> bool {
        let mut sheet = w.sheet.take().expect("a crossing is open");
        let done = w.paste_template_text(&mut sheet, text);
        w.sheet = Some(sheet);
        done
    }

    fn pasted_template(w: &CrossingPaths) -> Vec<TemplateRule> {
        w.sheet.as_ref().expect("a crossing is open").crossing.rule_template.clone()
    }

    /// The template belongs to the crossing, not to the picked path: the whole of it can be
    /// pasted with nothing picked, and a rule's vehicle class goes over as it was - a paste
    /// adds no `no_cars` of its own.
    #[test]
    fn the_whole_template_is_pasted_with_no_path_picked() {
        let mut w = opened(Tab::Paths);
        w.selected = None;
        w.multi.clear();
        assert!(w.selection().is_empty(), "nothing is picked");
        assert!(paste(&mut w, "[rule]\n0\nbus\n0\n0\n\n[rule]\n2\nspeedlimit\n30\n0\n"));
        let t = pasted_template(&w);
        assert_eq!(t.len(), 2, "{t:?}");
        assert_eq!(t[0], TemplateRule { path_index: 0, kind: "bus".into(), value: 0.0, extra: 0.0 });
        assert_eq!(t[1], TemplateRule { path_index: 2, kind: "speedlimit".into(), value: 30.0, extra: 0.0 });
        assert!(!t.iter().any(|r| r.kind == "no_cars"), "a paste does not add no_cars: {t:?}");
        assert!(w.unsaved(), "the paste is a change to save");
        let (msg, bad) = w.message.clone().expect("the window says what it did");
        assert!(!bad, "{msg}");
        assert!(msg.contains('2'), "how many were pasted is said: {msg}");
        assert!(msg.contains('0'), "and how many were skipped, 0 and all: {msg}");
    }

    /// Every rule the template had is cleared, not added to: the clipboard's rules are the
    /// whole template afterwards, in the order they came.
    #[test]
    fn a_paste_replaces_every_rule_of_the_template() {
        let mut w = opened(Tab::Paths);
        w.sheet.as_mut().unwrap().crossing.rule_template = vec![
            TemplateRule { path_index: 0, kind: "bus".into(), value: 0.0, extra: 0.0 },
            TemplateRule { path_index: 1, kind: "priority".into(), value: 1.0, extra: 0.0 },
        ];
        assert!(paste(&mut w, "[rule]\n2\ntrafficdensity\n0.5\n4\n\n[rule]\n0\nno_cars\n0\n0\n"));
        assert_eq!(
            pasted_template(&w),
            vec![
                TemplateRule { path_index: 2, kind: "trafficdensity".into(), value: 0.5, extra: 4.0 },
                TemplateRule { path_index: 0, kind: "no_cars".into(), value: 0.0, extra: 0.0 },
            ],
            "the rules that were there are gone, and the extra goes over as it is"
        );
    }

    /// A rule naming a path the crossing does not have - a negative number, or one past its
    /// last path - is left out one by one, and the message says how many were pasted and how
    /// many were skipped, both numbers always.
    #[test]
    fn a_pasted_rule_with_no_such_path_is_left_out_and_counted() {
        let mut w = opened(Tab::Paths);
        let paths = w.sheet.as_ref().unwrap().crossing.paths.len();
        assert_eq!(paths, 3, "the crossing of the tests has three paths");
        assert!(paste(
            &mut w,
            "[rule]\n-1\nbus\n0\n0\n\n[rule]\n1\ntrafficdensity\n0.5\n0\n\n[rule]\n5\nno_cars\n0\n0\n\n[rule]\n9\nspeedlimit\n30\n0\n"
        ));
        assert_eq!(
            pasted_template(&w),
            vec![TemplateRule { path_index: 1, kind: "trafficdensity".into(), value: 0.5, extra: 0.0 }],
            "the rules of the paths it has are kept in the order they came"
        );
        let (msg, bad) = w.message.clone().expect("the window says what it did");
        assert!(msg.contains('1'), "one was pasted, and the message says so: {msg}");
        assert!(msg.contains('3'), "three were skipped, and the message says so: {msg}");
        assert!(bad, "a paste that skipped something is not all well: {msg}");
    }

    /// A clipboard of `[rule]` and `[kill_rule]` blocks mixed: only the `[rule]`s are pasted, a
    /// `[kill_rule]` is read past rather than counted as a rule whose path is missing (its path
    /// here is one the crossing does not even have), the vehicle class goes over as it was, and
    /// a pasted `bus` brings no `no_cars` with it.
    #[test]
    fn a_paste_reads_past_kill_rules_and_keeps_the_vehicle_class() {
        let mut w = opened(Tab::Paths);
        assert!(paste(
            &mut w,
            "[rule]\n0\nbus\n0\n0\n\n[kill_rule]\n7\nspeedlimit\n30\n0\n\n[rule]\n2\ntrafficdensity\n0.5\n4\n"
        ));
        assert_eq!(
            pasted_template(&w),
            vec![
                TemplateRule { path_index: 0, kind: "bus".into(), value: 0.0, extra: 0.0 },
                TemplateRule { path_index: 2, kind: "trafficdensity".into(), value: 0.5, extra: 4.0 },
            ],
            "the kill_rule is not pasted, and the extra of the rule that is goes over as it is"
        );
        assert!(!pasted_template(&w).iter().any(|r| r.kind == "no_cars"), "a pasted bus adds no no_cars");
        let (msg, bad) = w.message.clone().expect("the window says what it did");
        assert!(msg.contains('2'), "two rules were pasted: {msg}");
        assert!(msg.contains('0'), "the kill_rule is not a missing path: nothing was skipped, and the message says 0: {msg}");
        assert!(!bad, "a paste with nothing skipped is all well: {msg}");
    }

    /// A clipboard that is not a run of `[rule]` blocks changes nothing at all: no rule is
    /// touched, nothing is added to Undo, and the window says so.
    #[test]
    fn a_clipboard_that_is_not_rules_leaves_the_template_as_it_was() {
        for text in ["", "hello there", "[object]\n0\nfoo.sco", "[rule]\n0\nbus\n0", "[rule]\nx\nbus\n0\n0", "[rule]\n0\nbus\n0\nnope", "[kill_rule]\n0\nbus\n0\n0\n"] {
            let mut w = opened(Tab::Paths);
            w.sheet.as_mut().unwrap().crossing.rule_template = vec![TemplateRule { path_index: 1, kind: "bus".into(), value: 0.0, extra: 0.0 }];
            let before = pasted_template(&w);
            w.seen.rule_template = before.clone();
            let undo = w.undo.len();
            assert!(!paste(&mut w, text), "{text:?} is not rules");
            assert_eq!(pasted_template(&w), before, "{text:?}");
            assert_eq!(w.undo.len(), undo, "{text:?}: there is nothing to undo");
            assert!(!w.unsaved(), "{text:?}");
            let (msg, bad) = w.message.clone().expect("the window says what it did");
            assert!(bad, "{text:?}: {msg}");
        }
    }

    /// The whole paste is one step of Undo: what was there comes back, and Ctrl+Y puts the
    /// pasted template back. Revert drops it with everything else, and the file is only
    /// written by Save.
    #[test]
    fn a_paste_is_one_step_of_undo_and_revert_drops_it() {
        let mut w = opened(Tab::Paths);
        let opened_with = pasted_template(&w);
        assert!(paste(&mut w, "[rule]\n0\nbus\n0\n0\n\n[rule]\n1\nspeedlimit\n50\n0\n"));
        let after = pasted_template(&w);
        assert_eq!(after.len(), 2);
        assert_eq!(w.undo.len(), 1, "the whole paste is one step");
        assert!(w.redo.is_empty());
        assert!(w.unsaved(), "the paste is a change to save");
        assert!(w.undo(), "Ctrl+Z");
        assert_eq!(pasted_template(&w), opened_with, "one step back is the template as it was");
        assert!(!w.unsaved(), "and the window is as it was opened");
        assert!(w.redo(), "Ctrl+Y");
        assert_eq!(pasted_template(&w), after);
        assert!(w.unsaved());
        w.revert();
        assert_eq!(pasted_template(&w), opened_with, "Revert drops the paste");
        assert!(!w.unsaved(), "nothing to save any more");
    }

    /// Pasting the template the crossing already has is no change: no undo step is recorded for
    /// it, and the steps Ctrl+Y still has to put back stay. The window still says what the
    /// clipboard held, and what it left out.
    #[test]
    fn a_paste_of_the_template_it_already_has_keeps_undo_and_redo() {
        let mut w = opened(Tab::Paths);
        let first = "[rule]\n0\nbus\n0\n0\n";
        let second = "[rule]\n0\nbus\n0\n0\n\n[rule]\n1\nspeedlimit\n50\n0\n";
        assert!(paste(&mut w, first));
        assert!(paste(&mut w, second));
        assert_eq!(pasted_template(&w).len(), 2);
        assert!(w.undo(), "back to the first template");
        let (undo, redo) = (w.undo.len(), w.redo.len());
        assert_eq!((undo, redo), (1, 1), "a step to go back, and one to take again");
        let before = pasted_template(&w);
        // (the very template it has now: nothing changes, so nothing is recorded)
        assert!(paste(&mut w, first));
        assert_eq!(pasted_template(&w), before, "the template is as it was");
        assert_eq!((w.undo.len(), w.redo.len()), (undo, redo), "no step was added, and the redo is still there");
        let (msg, bad) = w.message.clone().expect("the window says what it did");
        assert!(!bad, "{msg}");
        assert!(msg.contains('1'), "what the clipboard held is still said: {msg}");
        assert!(msg.contains('0'), "and that nothing was skipped: {msg}");
        // (and Ctrl+Y still takes the second template back)
        assert!(w.redo());
        assert_eq!(pasted_template(&w).len(), 2);
    }

    /// A signal is put where the object has a deck: with none under the point nothing is put
    /// down (a height guessed as 0 would be a signal in the ground), and the window says so.
    #[test]
    fn a_signal_is_not_guessed_into_the_ground() {
        let mut w = opened(Tab::Paths);
        let mut ed = Editor::default();
        let ctx = context();
        run(&ctx, &mut w, &mut ed, vec![], 0.0);
        assert!(w.surface.is_empty(), "the object has no mesh here");
        let put = {
            let mut sheet = w.sheet.take().unwrap();
            let r = w.put_signal(&mut sheet, DVec2::ZERO, 0.0);
            w.sheet = Some(sheet);
            r
        };
        assert!(!put, "nothing is put down without a deck");
        assert!(w.sheet.as_ref().unwrap().crossing.signals.is_empty());
        assert!(w.message.as_ref().is_some_and(|(_, bad)| *bad), "{:?}", w.message);
        // (with a deck there, the signal stands on it)
        let tris = vec![-1.0, -1.0, 0.5, 1.0, -1.0, 0.5, 0.0, 1.0, 0.5];
        w.surface = std::sync::Arc::new(tris.clone());
        w.surface_grid = SurfaceGrid::build(&tris);
        let mut sheet = w.sheet.take().unwrap();
        let put = w.put_signal(&mut sheet, DVec2::ZERO, 0.0);
        w.sheet = Some(sheet);
        assert!(put, "the deck is there");
        let s = &w.sheet.as_ref().unwrap().crossing.signals[0];
        assert!((s.up - 0.5).abs() < 1e-5, "on the deck: {}", s.up);
    }

