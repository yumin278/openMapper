//! Directed Road Blocks rail movements and their matching swept steel profiles.
use super::*;
use crate::road_maker::tram::{LEFT_RAIL, RIGHT_RAIL, RAIL_V};

fn key(l: &LaneEnd) -> (usize, usize) { (l.arm, l.rail.unwrap()) }

/// Canonical physical endpoints, so two-way track geometry is only emitted once.
fn movements(lanes: &[LaneEnd]) -> Vec<(&LaneEnd, &LaneEnd, i32)> {
    let mut out = Vec::new();
    for a in lanes.iter().filter(|l| l.kind == 2 && l.rail.is_some() && l.incoming) {
        for b in lanes.iter().filter(|l| l.kind == 2 && l.rail.is_some() && !l.incoming && l.arm != a.arm) {
            let reverse = lanes.iter().any(|l| l.rail.is_some() && key(l) == key(b) && l.incoming)
                && lanes.iter().any(|l| l.rail.is_some() && key(l) == key(a) && !l.incoming);
            if reverse && key(a) > key(b) { continue; }
            out.push((a, b, if reverse { 2 } else { 0 }));
        }
    }
    out
}

fn records(a: &LaneEnd, b: &LaneEnd, direction: i32, entry: f64, exit: f64) -> Option<Vec<PathRec>> {
    let p = routing::segment(a,DVec3::ZERO,entry).end();
    let q = routing::segment(b,DVec3::ZERO,exit).start;
    let segs = roads::biarc(p,a.flow,q,b.flow)
        .or_else(|| roads::biarc_with_min_radius(p,a.flow,q,b.flow,1.0))
        .or_else(|| crate::join::plan(p,a.flow,q,b.flow,crate::join::Side::Auto,1.0))?;
    let length = roads::total_length(&segs);
    let mut run = 0.0;
    let mut out = Vec::new();
    for seg in segs {
        let z = |s:f64| a.pos.z + (b.pos.z-a.pos.z)*s/length;
        let z0 = z(run);
        run += seg.length;
        out.push(PathRec { seg, z0, z1:z(run), kind:2, width:0.0, direction, blinker:0, light:None, from:None, bus:false, bicycle:None });
    }
    Some(out)
}

/// Sweep the same steel profiles as Road Maker along the path, including its slope.
fn sweep(mesh: &mut Mesh, p: &PathRec, mat: usize, start_v: f64) {
    let seg = &p.seg;
    let n = (seg.length/0.20).ceil().max(1.0) as usize;
    for profile in [&LEFT_RAIL, &RIGHT_RAIL] {
        for i in 0..n {
            let s0 = seg.length*i as f64/n as f64;
            let s1 = seg.length*(i+1) as f64/n as f64;
            let point = |s:f64, (x,y,_):(f32,f32,f32)| {
                let at = seg.point(s)+roads::right(seg.heading_at(s))*x as f64;
                at.extend(p.z0+(p.z1-p.z0)*s/seg.length+y as f64)
            };
            for w in profile.windows(2) {
                let [a,b] = [w[0],w[1]];
                let [a0,b0,a1,b1] = [point(s0,a),point(s0,b),point(s1,a),point(s1,b)];
                let uv = |u:f32,s:f64| [u as f64, (start_v+s)/RAIL_V as f64];
                let normal = (b0-a0).cross(a1-a0).normalize_or_zero();
                mesh.tri([a0,b0,b1],[uv(a.2,s0),uv(b.2,s0),uv(b.2,s1)],normal,mat);
                mesh.tri([a0,b1,a1],[uv(a.2,s0),uv(b.2,s1),uv(a.2,s1)],normal,mat);
            }
        }
    }
}

fn rail_texture(doc: &Document, arm: &Arm, index: usize) -> Option<PathBuf> {
    let s = doc.spline(arm.key, arm.id)?;
    let (path,spec) = crate::road_maker::bus_rules::road_spec_for(doc,&s.file,doc.content_root.as_deref())?;
    let tex = &spec.strips.iter().filter_map(|s| s.track()).nth(index)?.rail_tex;
    let tex = if tex.as_os_str().is_empty() { &spec.roadway_tex } else { tex };
    let local = path.parent()?.join("texture").join(tex.file_name()?);
    if local.is_file() { Some(local) } else if tex.is_file() { Some(tex.clone()) } else { None }
}

pub(super) fn build(doc: &Document, arms: &[Arm], plate: &PlateFrame, mesh: &mut Mesh) -> Vec<PathRec> {
    let mut out = Vec::new();
    let textures: std::collections::BTreeMap<_,_> = plate.lanes.iter().filter(|l|l.rail.is_some()).map(|l| (key(l),rail_texture(doc,&arms[plate.order[l.arm]],l.rail.unwrap()))).collect();
    let mut emitted = std::collections::BTreeSet::new();
    let ways = movements(&plate.lanes);
    let mut lengths = std::collections::BTreeMap::new();
    // Register either orientation of two-way movements before deduplicating steel.
    for &(a,b,direction) in &ways {
        let mut register = |a:&LaneEnd,b:&LaneEnd| {
            let turn = blinker_of(signed_turn(a.flow,b.flow));
            let (entry,exit) = routing::leads(a,b,turn,&plate.lanes,&mesh.corners,doc.global.left_hand_traffic);
            for (lane,len) in [(a,entry),(b,exit)] {
                let length = lengths.entry(key(lane)).or_insert(TURN_LEAD);
                *length = length.max(len);
            }
        };
        register(a,b);
        if direction==2 {
            let reverse = |end:&LaneEnd| plate.lanes.iter().find(|l|l.rail.is_some() && key(l)==key(end) && l.incoming!=end.incoming);
            if let (Some(from),Some(to))=(reverse(b),reverse(a)) { register(from,to); }
        }
    }
    for (a,b,direction) in ways {
        let Some(recs) = records(a,b,direction,lengths[&key(a)],lengths[&key(b)]) else {
            log::warn!("junction rail movement {:?} -> {:?}: no tangent-preserving curve",key(a),key(b));
            continue;
        };
        let texture = |l:&LaneEnd| textures.get(&key(l)).cloned().flatten();
        let mat_a = mesh.material(texture(a).or_else(|| texture(b)));
        let mat_b = mesh.material(texture(b).or_else(|| texture(a)));
        for (lane, mat) in [(a,mat_a),(b,mat_b)] {
            if !emitted.insert(key(lane)) { continue; }
            let both = plate.lanes.iter().any(|l| l.rail.is_some() && key(l)==key(lane) && l.incoming != lane.incoming);
            let stem = PathRec {
                seg: routing::segment(lane,DVec3::ZERO,lengths[&key(lane)]),
                z0:lane.pos.z, z1:lane.pos.z, kind:2, width:0.0,
                direction:if both {2} else {0}, blinker:0, light:None, from:None, bus:false, bicycle:None,
            };
            sweep(mesh,&stem,mat,0.0);
            out.push(stem);
        }
        let length: f64 = recs.iter().map(|r|r.seg.length).sum();
        let mut run = 0.0;
        for p in &recs {
            let mat = if run+p.seg.length*0.5 < length*0.5 {mat_a} else {mat_b};
            sweep(mesh,p,mat,run);
            run += p.seg.length;
        }
        log::info!("junction rail movement {:?} -> {:?}: direction={direction}, {} paths",key(a),key(b),recs.len());
        out.extend(recs);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn end(arm:usize, track:usize, incoming:bool, both:bool) -> LaneEnd {
        let heading=arm as f64*90.0;
        let pos=roads::dir(heading)*20.0+roads::right(heading)*if both {0.0}else if incoming {3.1}else{-3.1};
        LaneEnd{arm,pos:pos.extend(0.1),flow:roads::norm_deg(heading+if incoming {180.0}else{0.0}),kind:2,width:0.0,side:0.0,incoming,turn:None,bus:false,bicycle:None,rail:Some(track)}
    }
    #[test]
    fn directional_four_arm_tracks_have_twelve_movements_and_mesh() {
        let lanes:Vec<_>=(0..4).flat_map(|i|[end(i,0,true,false),end(i,1,false,false)]).collect();
        let ways=movements(&lanes);
        assert_eq!(ways.len(),12);
        let mut mesh=Mesh{verts:vec![],tris:vec![],textures:vec![],roadway:vec![],corners:vec![]};
        let mat=mesh.material(None);
        for (a,b,d) in ways {
            assert_eq!(d,0); assert_ne!(a.arm,b.arm);
            let recs=records(a,b,d,TURN_LEAD,TURN_LEAD).unwrap();
            assert!((recs[0].seg.start-routing::segment(a,DVec3::ZERO,TURN_LEAD).end()).length()<0.001);
            assert!((recs.last().unwrap().seg.end()-routing::segment(b,DVec3::ZERO,TURN_LEAD).start).length()<0.001);
            assert!(recs.iter().all(|p|p.kind==2&&p.direction==0));
            let before=mesh.tris.len();
            for r in &recs {sweep(&mut mesh,r,mat,0.0);}
            assert!(mesh.tris.len()>before);
        }
    }
    #[test]
    fn cs1_two_way_straight_track_has_two_unique_stems() {
        let doc=crate::selection::tests::flat_map(1);
        let arms:Vec<_>=(0..3).map(|id|Arm{key:(0,0),id,at_end:false}).collect();
        let plate=PlateFrame{order:vec![0,1,2],turn:0.,arms:vec![],
            lanes:[0,2].into_iter().flat_map(|i|[end(i,0,true,true),end(i,0,false,true)]).collect()};
        let mut mesh=Mesh{verts:vec![],tris:vec![],textures:vec![],roadway:vec![],corners:vec![]};
        let paths=build(&doc,&arms,&plate,&mut mesh);
        assert!(paths.iter().all(|p|p.direction==2 && p.seg.radius==0.));
        assert_eq!(paths.iter().filter(|p|(p.seg.length-TURN_LEAD).abs()<1e-6).count(),2);
        assert!((paths.iter().map(|p|p.seg.length).sum::<f64>()-40.).abs()<1e-6);
        assert!(!mesh.tris.is_empty());
    }
    #[test]
    fn bidirectional_tracks_share_geometry_and_legacy_tracks_are_ignored() {
        let mut lanes:Vec<_>=(0..3).flat_map(|i|[end(i,0,true,true),end(i,0,false,true)]).collect();
        lanes.push(LaneEnd{rail:None,..end(3,0,true,true)});
        let ways=movements(&lanes);
        assert_eq!(ways.len(),3);
        assert!(ways.iter().all(|(a,b,d)|a.arm<3&&b.arm<3&&*d==2));
    }
}
