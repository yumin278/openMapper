//! Road Blocks lane classification and tangent-preserving vehicle paths.
use super::*;

type Way<'a> = (&'a LaneEnd, &'a LaneEnd, i32, usize);

pub(super) fn bus_path(kind: i32, index: usize, bus: &[usize], bay: &[usize]) -> bool {
    kind == 0 && bus.contains(&index) && !bay.contains(&index)
}

/// As in the old separate bus pass, fill an otherwise unused bus lane from the nearest
/// existing movement on the same arm; if none exists, use a compatible other arm.
pub(super) fn repair_bus<'a>(lanes: &'a [LaneEnd], arms: usize, ways: &mut Vec<Way<'a>>) {
    repair_class(lanes, arms, ways, LaneClass::Bus);
}

pub(super) fn repair_class<'a>(lanes: &'a [LaneEnd], arms: usize, ways: &mut Vec<Way<'a>>, class: LaneClass) {
    for entering in [false, true] {
        let existing = ways.clone();
        for arm in 0..arms {
            let same: Vec<_> = lanes_conn::lanes_of(lanes, arm, entering).into_iter().filter(|l| l.class() == class).collect();
            for (rank, lane) in same.into_iter().enumerate() {
                let endpoint = |w: Way<'a>| if entering { w.0 } else { w.1 };
                if ways.iter().any(|w| std::ptr::eq(endpoint(*w), lane)) { continue; }
                let valid = |a: &LaneEnd, b: &LaneEnd| a.arm != b.arm && (arms == 2 || signed_turn(a.flow, b.flow).abs() <= 150.0);
                let nearest = existing.iter().copied().filter(|w| endpoint(*w).arm == arm)
                    .filter(|w| if entering { valid(lane, w.1) } else { valid(w.0, lane) })
                    .min_by(|a, b| endpoint(*a).pos.distance_squared(lane.pos).total_cmp(&endpoint(*b).pos.distance_squared(lane.pos)))
                    .map(|w| if entering { (lane, w.1) } else { (w.0, lane) });
                let pair = nearest.or_else(|| {
                    (0..arms).filter(|&i| i != arm).filter_map(|i| {
                        let peers: Vec<_> = lanes_conn::lanes_of(lanes, i, !entering).into_iter().filter(|l| l.class() == class).collect();
                        let p = *peers.first()?;
                        let (a, b) = if entering { (lane, p) } else { (p, lane) };
                        if !valid(a,b) { return None; }
                        let t = signed_turn(a.flow,b.flow);
                        let k = match blinker_of(t) { 3 => 0, 2 => peers.len()-1, _ => rank.min(peers.len()-1) };
                        let p = peers[k];
                        Some(if entering { (lane,p) } else { (p,lane) })
                    }).min_by(|a,b| signed_turn(a.0.flow,a.1.flow).abs().total_cmp(&signed_turn(b.0.flow,b.1.flow).abs()))
                });
                if let Some((a,b)) = pair {
                    let blinker = if arms == 2 { 0 } else { blinker_of(signed_turn(a.flow,b.flow)) };
                    ways.push((a,b,blinker,a.arm));
                }
            }
        }
    }
}

fn turning(a: &LaneEnd, b: &LaneEnd, blinker: i32) -> bool {
    blinker != 0 && signed_turn(a.flow,b.flow).abs() >= 30.0
}

/// The actual kerb is the same one used by the mesh. Only its tangent portions count
/// and only the physical outermost lane on the turning side uses them.
pub(super) fn leads(a: &LaneEnd, b: &LaneEnd, blinker: i32, lanes: &[LaneEnd], corners: &[Corner], left_hand: bool) -> (f64,f64) {
    let outer = |l: &LaneEnd| !lanes.iter().any(|other| (other.kind == 0 || other.rail.is_some()) && other.arm == l.arm && other.incoming == l.incoming &&
        if l.incoming != left_hand { other.side > l.side + 1e-6 } else { other.side < l.side - 1e-6 });
    let mut entry = TURN_LEAD;
    let mut exit = TURN_LEAD;
    if turning(a,b,blinker) && blinker == if left_hand { 2 } else { 3 } {
        let c = corners.iter().find(|c| if blinker == 3 { c.from == a.arm && c.to == b.arm } else { c.from == b.arm && c.to == a.arm });
        if let Some(c) = c {
            let (first,last) = if blinker == 3 { (c.kerb.first(),c.kerb.last()) } else { (c.kerb.last(),c.kerb.first()) };
            let tangent = |s: &Seg, flow: f64| s.radius == 0.0 && signed_turn(s.heading + if blinker == 2 { 180.0 } else { 0.0 }, flow).abs() < 0.01;
            if outer(a) { if let Some(s) = first.filter(|s| tangent(s, a.flow)) { entry = entry.max(s.length); } }
            if outer(b) { if let Some(s) = last.filter(|s| tangent(s, b.flow)) { exit = exit.max(s.length); } }
        }
    }
    (entry,exit)
}

#[derive(Clone, Copy)]
struct Stem<'a> {
    lane: &'a LaneEnd,
    light: Option<usize>,
    multiple_lights: bool,
    bus: bool,
    length: f64,
}

fn register<'a>(stems: &mut Vec<Stem<'a>>, lane: &'a LaneEnd, light: Option<usize>, bus: bool, length: f64) -> usize {
    if let Some(n) = stems.iter().position(|s| std::ptr::eq(s.lane,lane)) {
        let s = &mut stems[n];
        s.length = s.length.max(length);
        s.bus &= bus;
        s.multiple_lights |= s.light != light;
        n
    } else {
        stems.push(Stem { lane,light,multiple_lights:false,bus,length });
        stems.len()-1
    }
}

pub(super) fn segment(lane: &LaneEnd, centre: DVec3, length: f64) -> Seg {
    let at = lane.pos.truncate() - centre.truncate();
    Seg { start: if lane.incoming { at } else { at - roads::dir(lane.flow)*length }, heading: lane.flow, length, radius: 0.0 }
}

fn middle(pa: DVec2, ha: f64, pb: DVec2, hb: f64, is_turn: bool) -> Option<Vec<Seg>> {
    roads::biarc(pa,ha,pb,hb).or_else(|| if is_turn { None } else { roads::straight(pa,pb).map(|s| vec![s]) })
}

/// Each lane shares one straight stem per lane class. If its movements have different
/// lights, bind them on the movement-specific segments after the shared stem. This avoids
/// joining coincident stems with different lights into the wrong signal group.
/// A failed turn retains its tangents rather than creating a chord across the corner.
pub(super) fn paths(centre: DVec3, ways: Vec<Way<'_>>, lanes: &[LaneEnd], corners: &[Corner], left_hand: bool, light_of: impl Fn(usize,usize)->Option<usize>) -> Vec<PathRec> {
    let mut stems = Vec::new();
    let mut routes = Vec::new();
    for (a,b,blinker,i) in ways {
        if (a.bicycle.is_some() || b.bicycle.is_some()) && (a.class() != b.class() || a.bicycle == Some(0)) { continue; }
        let light = light_of(i,b.arm);
        let bus = a.bus && b.bus;
        let (la,lb) = leads(a,b,blinker,lanes,corners,left_hand);
        let from = register(&mut stems,a,light,bus,la);
        let to = register(&mut stems,b,None,bus,lb);
        routes.push((a,b,blinker,i,bus,from,to,light));
    }
    let mut out = Vec::new();
    for s in &stems {
        let z = s.lane.pos.z - centre.z;
        out.push(PathRec { seg: segment(s.lane,centre,s.length), z0:z,z1:z,kind:0,width:if s.lane.bicycle.is_some() { s.lane.width } else { s.lane.width.max(2.5) },direction:0,blinker:if s.lane.incoming { s.lane.turn.unwrap_or(0) } else { 0 },light:if s.multiple_lights { None } else { s.light },from:s.lane.incoming.then_some(s.lane.arm),bus:s.bus, bicycle:s.lane.bicycle });
    }
    for (a,b,blinker,i,bus,from,to,light) in routes {
        let entry = &stems[from];
        let exit = &stems[to];
        let pa = a.pos.truncate() - centre.truncate() + roads::dir(a.flow)*entry.length;
        let pb = segment(b,centre,exit.length).start;
        let is_turn = turning(a,b,blinker);
        let route = if a.bicycle.is_some() {
            roads::biarc_with_min_radius(pa,a.flow,pb,b.flow,1.0)
                .or_else(|| crate::join::plan(pa,a.flow,pb,b.flow,crate::join::Side::Auto,1.0))
        } else { middle(pa,a.flow,pb,b.flow,is_turn) };
        let Some(segs) = route else {
            log::warn!("junction movement {:?} -> {:?}: cannot connect fixed tangent ends {:?} -> {:?}, lengths {:.3}/{:.3}",a.pos,b.pos,pa,pb,entry.length,exit.length);
            continue;
        };
        let total: f64 = segs.iter().map(|s|s.length).sum::<f64>().max(0.01);
        let mut acc = 0.0;
        for (n,seg) in segs.into_iter().enumerate() {
            let z = |s:f64| a.pos.z+(b.pos.z-a.pos.z)*s/total-centre.z;
            let z0 = z(acc);
            acc += seg.length;
            out.push(PathRec { seg,z0,z1:z(acc),kind:0,width:if a.bicycle.is_some() { a.width.min(b.width) } else { a.width.max(2.5) },direction:0,blinker,light:if n==0 && entry.multiple_lights { light } else { None },from:Some(i),bus,bicycle:a.bicycle });
        }
    }
    out
}

#[cfg(test)]
mod tests;

#[test]
fn cs1_shared_stems_even_for_single_straight_routes() {
    for (bus,bicycle) in [(false,None),(true,None),(false,Some(4))] {
        let lanes: Vec<_> = (0..4).map(|arm| {
            let heading = arm as f64 * 90.0;
            LaneEnd { arm, pos:(roads::dir(heading)*20.0).extend(0.0),
                flow:if arm==0 {180.0} else {heading}, kind:0,width:3.0,side:0.0,
                incoming:arm==0,turn:None,bus,bicycle,rail:None }
        }).collect();
        for targets in [vec![2],vec![1,2,3]] {
            let ways = targets.iter().map(|&i| (&lanes[0],&lanes[i],[0,2,0,3][i],0)).collect();
            let paths = paths(DVec3::ZERO,ways,&lanes,&[],false,|_,_|None);
            for i in std::iter::once(0).chain(targets) {
                let stem = segment(&lanes[i],DVec3::ZERO,TURN_LEAD);
                assert_eq!(paths.iter().filter(|p| p.seg.radius==0.0 && p.seg.length>=TURN_LEAD &&
                    p.seg.start.distance(stem.start)<1e-5 && p.seg.end().distance(stem.end())<1e-5).count(),1);
                assert!(paths.iter().any(|p| if i==0 { p.seg.start.distance(stem.end())<1e-5 }
                    else { p.seg.end().distance(stem.start)<1e-5 }));
            }
        }
    }
}
