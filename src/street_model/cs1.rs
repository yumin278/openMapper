//! CS1 explicit cross-sections, in the source way's physical left-to-right order.
use super::RawWay;
use crate::road_maker::{Direction, RoadSpec, Strip, Track};
use std::path::{Path, PathBuf};

pub(crate) const REVERSED_TAG: &str = "openmapper:cs1_reversed";

#[derive(Clone, Debug, PartialEq)]
struct Lane {
    kind: String,
    vehicles: Vec<String>,
    dir: char,
    x: f32,
    width: f32,
}

impl Lane {
    fn has(&self, kind: &str) -> bool { self.vehicles.iter().any(|v| v == kind) }
    fn road(&self) -> bool { matches!(self.kind.as_str(), "Vehicle" | "TransportVehicle") }
    fn walk(&self) -> bool { self.kind == "Pedestrian" }
    fn divider(&self) -> bool { self.kind == "None" && self.vehicles.len() == 1 && self.has("None") }
    fn pole(&self) -> bool { self.kind == "None" && self.vehicles.iter().any(|v| v.contains("Pole")) }
    fn elevated(&self) -> bool { self.road() && !self.vehicles.is_empty() && self.vehicles.iter().all(|v| matches!(v.as_str(), "Monorail" | "Metro" | "Train" | "CableCar")) }
    fn skipped_surface(&self) -> bool { self.pole() || self.elevated() }
    fn bicycle(&self) -> bool { self.road() && self.has("Bicycle") && !self.car() && !self.tram() }
    fn car(&self) -> bool { self.road() && self.has("Car") }
    fn tram(&self) -> bool { self.road() && self.has("Tram") }
    fn direction(&self) -> Option<Direction> {
        match self.dir { 'F' => Some(Direction::Fwd), 'B' => Some(Direction::Back), _ => None }
    }
}

fn parse(raw: &str) -> Result<Vec<Lane>, String> {
    let mut lanes = Vec::new();
    for part in raw.split(';').filter(|p| !p.trim().is_empty()) {
        let parts: Vec<_> = part.split('/').map(str::trim).collect();
        if parts.len() != 5 { return Err(format!("expected five fields: {part}")); }
        let x: f32 = parts[3].parse().map_err(|_| format!("bad x: {part}"))?;
        let width: f32 = parts[4].parse().map_err(|_| format!("bad width: {part}"))?;
        if !x.is_finite() || !width.is_finite() || width < 0.0 { return Err(format!("invalid geometry: {part}")); }
        let dir = match parts[2] { "F" => 'F', "B" => 'B', "2" => '2', "0" => '0', _ => return Err(format!("bad direction: {part}")) };
        if width == 0.0 { continue; }
        let mut vehicles: Vec<String> = parts[1].split(',').map(|v| v.trim().to_string()).collect();
        vehicles.sort();
        vehicles.dedup();
        lanes.push(Lane { kind: parts[0].into(), vehicles, dir, x: if x == 0.0 { 0.0 } else { x }, width });
    }
    if lanes.is_empty() { return Err("empty cross-section".into()); }
    sort(&mut lanes);
    Ok(lanes)
}

fn sort(lanes: &mut [Lane]) {
    lanes.sort_by(|a,b| a.x.total_cmp(&b.x).then(a.kind.cmp(&b.kind)).then(a.vehicles.cmp(&b.vehicles)).then(a.dir.cmp(&b.dir)).then(a.width.total_cmp(&b.width)));
}

fn oriented(lanes: &[Lane], reverse: bool) -> Vec<Lane> {
    let mut lanes = lanes.to_vec();
    if reverse {
        for l in &mut lanes {
            l.x = if l.x == 0.0 { 0.0 } else { -l.x };
            l.dir = match l.dir { 'F' => 'B', 'B' => 'F', d => d };
        }
        sort(&mut lanes);
    }
    lanes
}

#[derive(Clone, Debug)]
pub(crate) struct WaySection {
    structure: String,
    kind: String,
    raw: String,
    lanes: Option<Vec<Lane>>,
    reversed: bool,
}

impl WaySection {
    pub(crate) fn read(w: &RawWay) -> Option<Self> {
        let raw = w.tags.get("cs1:lanes")?.clone();
        let reversed = w.tag(REVERSED_TAG) == "yes";
        let lanes = match parse(&raw) {
            Ok(lanes) => Some(oriented(&lanes, reversed)),
            Err(e) => { log::warn!("CS1 way {}: {e}; falling back to ordinary road inference", w.id); None }
        };
        Some(Self { structure: w.tag("cs1:structure").into(), kind: w.tag("cs1:type").into(), raw, lanes, reversed })
    }
}

pub(crate) fn compatible(a: Option<&WaySection>, b: Option<&WaySection>, reverse_b: bool) -> bool {
    match (a,b) {
        (None,None) => true,
        (Some(a),Some(b)) if a.kind == b.kind && a.structure == b.structure => match (&a.lanes,&b.lanes) {
            (Some(a),Some(b)) => *a == oriented(b, reverse_b),
            _ => false,
        },
        _ => false,
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Input {
    pub way: i64,
    pub raw: String,
    pub reversed: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Section {
    pub structure: String,
    kind: String,
    lanes: Vec<Lane>,
    pub inputs: Vec<Input>,
}

#[derive(Default)]
pub(crate) struct TrackTextures {
    pub rail: PathBuf,
    pub wire: PathBuf,
    pub pickup: PathBuf,
    pub available: Vec<PathBuf>,
}

impl Section {
    pub(crate) fn from_members<'a>(members: impl Iterator<Item=(i64, &'a WaySection, bool)>) -> Option<Self> {
        let mut inputs = Vec::new();
        let mut first = None;
        for (way, section, rev) in members {
            let lanes = oriented(section.lanes.as_ref()?, rev);
            if let Some((kind, structure, reference)) = &first {
                if structure != &section.structure || kind != &section.kind || reference != &lanes { return None; }
            } else { first = Some((section.kind.clone(), section.structure.clone(), lanes)); }
            if !inputs.iter().any(|i: &Input| i.way == way && i.reversed == (section.reversed ^ rev)) {
                inputs.push(Input { way, raw: section.raw.clone(), reversed: section.reversed ^ rev });
            }
        }
        let (kind, structure, lanes) = first?;
        Some(Self { kind, structure, lanes, inputs })
    }

    pub(crate) fn has_tram(&self) -> bool { self.lanes.iter().any(Lane::tram) }
    pub(crate) fn car_counts(&self) -> (u8,u8) {
        (self.lanes.iter().filter(|l| l.car() && l.dir == 'F').count().min(255) as u8,
         self.lanes.iter().filter(|l| l.car() && l.dir == 'B').count().min(255) as u8)
    }
    pub(crate) fn half_width(&self) -> f64 {
        self.lanes.iter().filter(|l| !l.skipped_surface()).map(|l| (l.x.abs()+l.width/2.0) as f64).fold(0.0, f64::max)
    }
    pub(crate) fn carriageway_width(&self) -> f64 {
        let (lo,hi) = self.lanes.iter().filter(|l| !l.walk() && !l.skipped_surface()).fold((f32::INFINITY,f32::NEG_INFINITY), |(a,b), l| (a.min(l.x-l.width/2.0),b.max(l.x+l.width/2.0)));
        if hi > lo { (hi-lo) as f64 } else { self.half_width()*2.0 }
    }

    pub(crate) fn bicycle_count(&self) -> usize { self.lanes.iter().filter(|l| l.bicycle()).count() }

    fn name(&self, bicycles: bool) -> String {
        // Stable FNV-1a over the canonical, axis-oriented lane list (not Rust's randomized hash).
        let mut hash = 0xcbf29ce484222325u64;
        let canonical = self.lanes.iter().map(|l| format!("{}/{}/{}/{:08x}/{:08x};",l.kind,l.vehicles.join(","),l.dir,l.x.to_bits(),l.width.to_bits())).collect::<String>();
        for b in canonical.bytes() { hash = (hash ^ b as u64).wrapping_mul(0x100000001b3); }
        // Corrected resources get new names rather than overwriting already referenced PR #79 assets.
        if self.lanes.iter().any(Lane::skipped_surface) || self.bicycle_count() > 0 {
            for b in if bicycles && self.bicycle_count() > 0 { b"surface-v2-bike" } else { b"surface-v2-none" } { hash = (hash ^ *b as u64).wrapping_mul(0x100000001b3); }
        }
        let kind = crate::omsi_name::ascii_stem_with_replacements(&self.kind).0;
        format!("cs1_{}_{hash:016x}", if kind.is_empty() { "road" } else { &kind })
    }

    pub(crate) fn road_spec(&self, asphalt: &Path, paving: &Path, textures: &TrackTextures, left_hand: bool) -> RoadSpec {
        self.road_spec_with_bicycles(asphalt, paving, textures, left_hand, false)
    }

    pub(crate) fn road_spec_with_bicycles(&self, asphalt: &Path, paving: &Path, textures: &TrackTextures, left_hand: bool, bicycles: bool) -> RoadSpec {
        #[derive(Clone)]
        struct Band { lane: Lane, lo: f32, hi: f32, track_dir: Option<char>, tram_only: bool, raised: bool, outer_walk: bool }
        let mut bands: Vec<Band> = Vec::new();
        let first_road = self.lanes.iter().position(|l| !l.walk() && !l.skipped_surface()).unwrap_or(0);
        let last_road = self.lanes.iter().rposition(|l| !l.walk() && !l.skipped_surface()).unwrap_or(first_road);
        for (i,l) in self.lanes.iter().enumerate() {
            if l.skipped_surface() {
                log::info!("CS1 {}: omitted non-surface entry {}/{} at x={}", self.kind, l.kind, l.vehicles.join(", "), l.x);
                continue;
            }
            // Coincident motor and tram entries share one physical strip.
            if l.tram() && !l.car() && self.lanes.iter().any(|c| c.car() && (c.x-l.x).abs()<0.001) { continue; }
            let track = if l.car() {
                self.lanes.iter().find(|t| t.tram() && (t.x-l.x).abs()<0.001)
            } else if l.tram() { Some(l) } else { None };
            let outer_walk = l.walk() && (i < first_road || i > last_road);
            // Outer None strips on a tram portal are paved shoulders.
            let shoulder = self.structure == "portal" && self.has_tram() && (i == first_road || i == last_road);
            let raised = l.walk() || (l.divider() && !shoulder);
            let (lo,hi) = (l.x-l.width/2.0,l.x+l.width/2.0);
            // Interior walkways and divider overlap in CS1; union, never sum their widths.
            if !outer_walk && raised {
                if let Some(prev) = bands.last_mut().filter(|b| b.raised && !b.outer_walk && b.track_dir.is_none()) {
                    prev.lo=prev.lo.min(lo);
                    prev.hi=prev.hi.max(hi);
                    continue;
                }
            }
            bands.push(Band { lane:l.clone(),lo,hi,track_dir:track.map(|t|t.dir),tram_only:l.tram()&&!l.car(),raised,outer_walk });
        }
        // Resolve adjacent gaps/overlap halfway between their nominal edges, constrained
        // between source centres. Path offsets below retain exact x even when width changes.
        for i in 1..bands.len() {
            let a=bands[i-1].hi; let b=bands[i].lo;
            if (a-b).abs()>0.0001 {
                let left=(bands[i-1].lo+a)/2.0;
                let right=(b+bands[i].hi)/2.0;
                // Keep the bicycle surface's nominal CS1 width. Prefer its boundary
                // over a midpoint when only one side is a bicycle lane; its neighbour
                // absorbs the verge/gap (unless that would cross a source centre).
                let preferred = match (bands[i-1].lane.bicycle(), bands[i].lane.bicycle()) {
                    (true, false) => a,
                    (false, true) => b,
                    _ => (a+b)/2.0,
                };
                let mid=if left < right { preferred.clamp(left,right) } else { (a+b)/2.0 };
                log::info!("CS1 {} boundary {}: gap/overlap {:.3}m ({} to {}) -> {}",self.kind,i,b-a,a,b,mid);
                bands[i-1].hi=mid;
                bands[i].lo=mid;
            }
        }
        let mut spec=RoadSpec {
            name:self.name(bicycles),advanced:true,left_hand:Some(left_hand),
            roadway_tex:asphalt.to_path_buf(),footway_tex:paving.to_path_buf(),median_tex:paving.to_path_buf(),
            wire_tex: if self.has_tram() {textures.wire.clone()} else {PathBuf::new()},
            wire_pickup_tex: if self.has_tram() {textures.pickup.clone()} else {PathBuf::new()},
            ..Default::default()
        };
        for b in &bands {
            let l=&b.lane;
            let width=(b.hi-b.lo).max(0.001);
            let path_offset=l.x-(b.lo+b.hi)/2.0;
            if (width-l.width).abs()>0.001 {
                log::info!("CS1 {} {} at x={}: width {} -> {}",self.kind,l.kind,l.x,l.width,width);
            }
            let strip=if b.outer_walk {
                Strip::Footway {width,tex:paving.to_path_buf(),path:true,path_offset,height:None,uv:None}
            } else if l.car() || b.tram_only || (bicycles && l.bicycle()) {
                if l.bicycle() { spec.bicycle_strips.push(spec.strips.len()); }
                let track=b.track_dir.map(|d|Track {rail_tex:textures.rail.clone(),tram_only:b.tram_only,direction:match d {'F'=>Some(Direction::Fwd),'B'=>Some(Direction::Back),_=>None}});
                Strip::Lane {width,dir:l.direction().unwrap_or(Direction::Fwd),bus_only:l.kind=="TransportVehicle"&&l.car(),path_offset,track}
            } else {
                // Parking and unsupported lanes are flat asphalt, not fake through/bus lanes.
                Strip::Median {width,raised:b.raised,tex:if b.raised {paving.to_path_buf()}else{PathBuf::new()},height:None,uv:None,outer_height:None,track:None}
            };
            spec.strips.push(strip);
        }
        use crate::road_maker::{BarrierKind,Deck,TunnelShell,TunnelMode};
        let texture = |name| crate::road_maker::find_named_texture(&textures.available,name).unwrap_or_default();
        match self.structure.as_str() {
            "bridge" => {
                let barrier = Strip::Barrier { kind:BarrierKind::A, tex:texture("str_betonplatten.bmp") };
                spec.strips.insert(0,barrier.clone());
                spec.strips.push(barrier);
                for index in &mut spec.bicycle_strips { *index += 1; }
                spec.deck = Some(Deck::default());
            }
            "tunnel" | "portal" => {
                // End is a longitudinally uniform open cut, not a directional end face.
                spec.tunnel = Some(TunnelShell {
                    mode: if self.structure=="portal" {TunnelMode::End} else {TunnelMode::Full},
                    foot_tex:texture("beton_tonnel.bmp"), wall_tex:texture("Tonnel_stena.bmp"),
                    ceiling_tex:texture("Tonnel_potolok.bmp"), lamp_tex:texture("Tonnel_svet.bmp"),
                    ..Default::default()
                });
            }
            _ => {}
        }
        let code = spec.structure_code();
        if !code.is_empty() { spec.name.push_str(&format!("_{code}")); }
        // The maker centres its layout on the through roadway, CS1 on the way axis.
        // Align the left boundary (all remaining boundaries are cumulative).
        if let (Some(b),Some((lo,_)))=(bands.first(),spec.strip_positions().get(usize::from(spec.deck.is_some()))) {spec.x_offset=b.lo-*lo;}
        spec
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use glam::DVec2;
    pub(crate) const MEDIUM: &str="Pedestrian/None/2/-14/4;Vehicle/Car/F/-9.4/3;Vehicle/Car/F/-6.25/3;Vehicle/Tram/F/-3.1/3;Pedestrian/None/2/-0.8/1;None/None/0/0/3.2;Pedestrian/None/2/0.8/1;Vehicle/Tram/B/3.1/3;Vehicle/Car/B/6.25/3;Vehicle/Car/B/9.4/3;Pedestrian/None/2/14/4";
    pub(crate) const TRAM:&str="Pedestrian/None/2/-4.25/1.5;Vehicle/Tram/B/-1.5/3;Vehicle/Tram/F/1.5/3;Pedestrian/None/2/4.25/1.5";
    const SINGLE:&str="Pedestrian/None/2/-3.25/1.5;Vehicle/Tram/F/0/3;Pedestrian/None/2/3.25/1.5";
    const ONE: &str="Pedestrian/None/2/-7/2;Parking/Car/F/-4/2;Vehicle/Car, Tram/F/-1.5/3;Vehicle/Car/F/1.5/3;Parking/Car/F/4/2;Pedestrian/None/2/7/2";
    const BUS: &str="Pedestrian/None/2/-14/4;Parking/Car/F/-10/2;TransportVehicle/Car/F/-7.5/3;Vehicle/Car/F/-4.5/3;Vehicle/Car/F/-1.5/3;Vehicle/Car/B/1.5/3;Vehicle/Car/B/4.5/3;TransportVehicle/Car/B/7.5/3;Parking/Car/B/10/2;Pedestrian/None/2/14/4";
    fn section(kind:&str, raw:&str)->Section {Section {structure:String::new(),kind:kind.into(),lanes:parse(raw).unwrap(),inputs:vec![]}}
    fn spec(s:&Section)->RoadSpec {s.road_spec(Path::new("asphalt.bmp"),Path::new("paving.bmp"),&TrackTextures::default(),true)}
    fn lanes(s:&RoadSpec)->Vec<(Direction,bool,bool,bool)> {
        s.strips.iter().filter_map(|s|match s {Strip::Lane{dir,bus_only,track,..}=>Some((*dir,*bus_only,track.is_some(),track.as_ref().is_some_and(|t|t.tram_only))),_=>None}).collect()
    }
    #[test]
    fn cs1_three_examples_and_exact_track_positions() {
        use Direction::{Fwd,Back};
        let m=spec(&section("Medium Road Tram",MEDIUM));
        assert_eq!(lanes(&m),vec![(Fwd,false,false,false),(Fwd,false,false,false),(Fwd,false,true,true),(Back,false,true,true),(Back,false,false,false),(Back,false,false,false)]);
        assert!(matches!(m.strips[4],Strip::Median{raised:true,..}));
        assert!(matches!(m.strips.first(),Some(Strip::Footway{path:true,..})));
        let pos=m.strip_positions();
        let track_x:Vec<_>=m.strips.iter().zip(pos).filter_map(|(s,(a,b))|match s {Strip::Lane{track:Some(_),path_offset,..}=>Some(m.output_x((a+b)/2.0+path_offset)),_=>None}).collect();
        assert!((track_x[0]+3.1).abs()<0.001&&(track_x[1]-3.1).abs()<0.001,"{track_x:?}");
        let sli=m.sli(true);
        let paths:Vec<_>=sli.split("[path]\n").skip(1).map(|p|p.lines().take(5).collect::<Vec<_>>()).collect();
        assert_eq!(paths.iter().filter(|p|p[0]=="0").count(),4);
        let rails:Vec<_>=paths.iter().filter(|p|p[0]=="2").map(|p|p[4]).collect();
        assert_eq!(rails,vec!["0","1"]);
        let o=spec(&section("Oneway Road Tram",ONE));
        assert_eq!(lanes(&o),vec![(Fwd,false,true,false),(Fwd,false,false,false)]);
        assert!(matches!(o.strips[1],Strip::Median{raised:false,..}));
        let b=spec(&section("Large Road Bus",BUS));
        assert_eq!(lanes(&b),vec![(Fwd,true,false,false),(Fwd,false,false,false),(Fwd,false,false,false),(Back,false,false,false),(Back,false,false,false),(Back,true,false,false)]);
        let ordinary=spec(&section("Oneway Road Tram",&ONE.replace("Car, Tram","Car")));
        assert_ne!(o.file_stem(),ordinary.file_stem());
    }
    #[test]
    fn cs1_distinct_splines_round_trip_with_map_local_resources() {
        let root=std::env::temp_dir().join(format!("openmapper-cs1-write-{}",std::process::id()));
        let _=std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let asphalt=root.join("asphalt.png");
        let paving=root.join("paving.png");
        let rail=root.join("rail.png");
        let wire=root.join("wire.png");
        let pickup=root.join("pickup.png");
        for p in [&asphalt,&paving,&rail,&wire,&pickup] {
            image::RgbaImage::from_pixel(8,8,image::Rgba([80,80,80,255])).save(p).unwrap();
        }
        let textures=TrackTextures{rail,wire,pickup,..Default::default()};
        let m=section("Same road",ONE).road_spec(&asphalt,&paving,&textures,true);
        let n=section("Same road",&ONE.replace("Car, Tram","Car")).road_spec(&asphalt,&paving,&textures,true);
        let map=root.join("maps").join("CS1 City");
        for (kind,raw,dirs) in [("Tram Track",TRAM,vec![Direction::Back,Direction::Fwd]),("Oneway Tram Track",SINGLE,vec![Direction::Fwd])] {
            let t=section(kind,raw).road_spec(&asphalt,&paving,&textures,false);
            assert_eq!(t.strips.len(),dirs.len()+2);
            for edge in [t.strips.first(),t.strips.last()] { assert!(matches!(edge,Some(Strip::Footway{path:true,..}))); }
            assert_eq!(lanes(&t),dirs.iter().map(|d|(*d,false,true,true)).collect::<Vec<_>>());
            let file=t.write_generated_type(&root,&map,false).unwrap();
            let path=crate::doc::safe::own_path(&root,&file);
            let sli=omsi_scenery::Spline::load(&path).unwrap();
            assert!(!sli.paths.iter().any(|p|p.kind==0));
            assert_eq!(sli.paths.iter().filter(|p|p.kind==2).count(),dirs.len());
            assert!(path.with_file_name(format!("{}_wire.sli",path.file_stem().unwrap().to_string_lossy())).is_file());
        }
        let a=m.write_generated_type(&root,&map,true).unwrap();
        let b=n.write_generated_type(&root,&map,true).unwrap();
        assert_ne!(a,b);
        assert!(a.starts_with(r"Splines\openMapper\CS1 City\cs1_"));
        let path=crate::doc::safe::own_path(&root,&a);
        let old=std::fs::read(&path).unwrap();
        assert_eq!(m.write_generated_type(&root,&map,true).unwrap(),a);
        assert_eq!(std::fs::read(&path).unwrap(),old);
        assert_eq!(RoadSpec::of_with_traffic(&path,true).unwrap().strips,m.strips);
        let wire_path=path.with_file_name(format!("{}_wire.sli",path.file_stem().unwrap().to_string_lossy()));
        assert!(wire_path.is_file());
        let sli=omsi_scenery::Spline::load(&path).unwrap();
        assert_eq!(sli.paths.iter().filter(|p|p.kind==2).count(),1);
        assert_eq!(sli.paths.iter().filter(|p|p.kind==0).count(),2);
        let normal=omsi_scenery::Spline::load(&crate::doc::safe::own_path(&root,&b)).unwrap();
        assert_eq!(normal.paths.iter().filter(|p|p.kind==2).count(),0);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cs1_separate_rail_entry_at_same_x_shares_car_lane() {
        let s=spec(&section("Coincident","Vehicle/Car/F/-1.5/3;Vehicle/Tram/F/-1.5/3;Vehicle/Car/B/1.5/3"));
        assert_eq!(lanes(&s),vec![(Direction::Fwd,false,true,false),(Direction::Back,false,false,false)]);
    }

    fn way(id:i64, nodes:[i64;2],pts:[DVec2;2],raw:&str)->RawWay {
        RawWay{id,nodes:nodes.to_vec(),pts:pts.to_vec(),tags:[("highway".into(),"secondary".into()),("cs1:type".into(),"Asymmetric".into()),("cs1:lanes".into(),raw.into())].into_iter().collect()}
    }
    #[test]
    fn cs1_reversed_way_chains_only_when_oriented_sections_match() {
        let a="Vehicle/Car, Tram/F/-2/3;Vehicle/Car/B/2/3";
        let b="Vehicle/Car/F/-2/3;Vehicle/Car, Tram/B/2/3";
        let p=[DVec2::ZERO,DVec2::new(0.0,100.0),DVec2::new(0.0,200.0)];
        let w1=way(1,[1,2],[p[0],p[1]],a);
        let w2=way(2,[3,2],[p[2],p[1]],b);
        let n=super::super::network(&[w1.clone(),w2]);
        assert_eq!(n.streets.len(),1);
        let s=&n.cs1_sections[&0];
        assert_eq!(s.inputs.len(),2);
        assert!(s.inputs.iter().any(|i|i.way==2&&i.reversed));
        assert_eq!(s.lanes,parse(a).unwrap());
        let n=super::super::network(&[w1,way(2,[3,2],[p[2],p[1]],a)]);
        assert_eq!(n.streets.len(),2);
        assert_eq!(n.cs1_sections.len(),2);
    }
}

#[cfg(test)]
mod surface_regressions {
    use super::*;
    use Direction::{Fwd, Back};
    const TROLLEY: &str = "Pedestrian/None/2/-14/4;None/TrolleybusRightPole/F/-10.1/0.1;Parking/Car/F/-10/2;None/TrolleybusLeftPole/F/-8.9/0.1;Vehicle/Car, Trolleybus/F/-7.5/3;Vehicle/Car/F/-4.5/3;None/None/0/0/6;Vehicle/Car/B/4.5/3;Vehicle/Car, Trolleybus/B/7.5/3;None/TrolleybusLeftPole/B/8.9/0.1;Parking/Car/B/10/2;None/TrolleybusRightPole/B/10.1/0.1;Pedestrian/None/2/14/4";
    const BICYCLE: &str = "Pedestrian/None/2/-7/2;Vehicle/Bicycle/F/-4/2;Vehicle/Car/F/-1.5/3;Vehicle/Car/B/1.5/3;Vehicle/Bicycle/B/4/2;Pedestrian/None/2/7/2";
    const MONORAIL: &str = "Pedestrian/None/2/-14/4;Parking/Car/F/-10/2;Vehicle/Car/F/-7.5/3;Vehicle/Car/F/-4.5/3;Vehicle/Monorail/F/-1.5/3;None/None/0/0/4;Vehicle/Monorail/B/1.5/3;Vehicle/Car/B/4.5/3;Vehicle/Car/B/7.5/3;Parking/Car/B/10/2;Pedestrian/None/2/14/4";
    fn spec(kind: &str, raw: &str, bike: bool) -> RoadSpec {
        Section { structure:String::new(), kind: kind.into(), lanes: parse(raw).unwrap(), inputs: vec![] }.road_spec_with_bicycles(Path::new("road.bmp"), Path::new("paving.bmp"), &TrackTextures::default(), true, bike)
    }
    fn kinds(s: &RoadSpec) -> Vec<&'static str> {
        s.strips.iter().map(|s| match s {
            Strip::Footway { path: true, .. } => "walk",
            Strip::Median { raised: true, track: None, .. } => "raised",
            Strip::Median { raised: false, track: None, .. } => "flat",
            Strip::Lane { dir: Fwd, bus_only: false, track: None, .. } => "F",
            Strip::Lane { dir: Back, bus_only: false, track: None, .. } => "B",
            _ => "unexpected"
        }).collect()
    }
    fn car_paths(s: &RoadSpec) -> Vec<(f32, i32)> {
        let sli = s.sli(true);
        sli.split("[path]\n").skip(1).filter_map(|p| {
            let p: Vec<_> = p.lines().take(5).collect();
            (p[0] == "0").then(|| (p[3].parse().unwrap(), p[4].parse().unwrap()))
        }).collect()
    }
    #[test]
    fn cs1_trolley_poles_never_become_surface_strips() {
        let s = spec("Medium Road Trolleybus", TROLLEY, false);
        assert_eq!(kinds(&s), vec!["walk","flat","F","F","raised","B","B","flat","walk"]);
        assert_eq!(car_paths(&s).len(), 4);
        assert!((s.strips[4].width()-6.0).abs()<0.001);
    }
    #[test]
    fn cs1_monorail_is_not_a_ground_surface() {
        let s = spec("Medium Road Monorail", MONORAIL, false);
        assert_eq!(kinds(&s), vec!["walk","flat","F","F","raised","B","B","flat","walk"]);
        assert_eq!(car_paths(&s).len(), 4);
        assert!((s.strips[4].width()-5.0).abs()<0.001);
    }
    #[test]
    fn cs1_bicycle_paths_require_group_and_have_uvg_rules() {
        let groups = vec![("Normal Cars".into(),1),("Trucks".into(),1),("Commercials".into(),1),("Ambulance".into(),1),("Byicycles".into(),0)];
        let group = crate::road_rules::bicycle_group(&groups,None).unwrap();
        assert_eq!(group,4);
        assert_eq!(crate::road_rules::bicycle_group(&groups[..4],None),None);
        let s = spec("Basic Road Bicycle", BICYCLE, true);
        assert_eq!(kinds(&s),vec!["walk","F","F","B","B","walk"]);
        assert_eq!(s.bicycle_path_indices(),vec![1,4]);
        let paths=car_paths(&s);
        assert_eq!(paths.len(),4);
        assert_eq!(paths[0],(0.5,0));
        assert_eq!(paths[3],(0.5,1));
        assert!((s.strips[1].width()-2.0).abs()<0.001);
        let mut rules=crate::road_rules::TypeRules::default();
        rules.set_bicycles(&s.bicycle_path_indices(),group);
        let rules:crate::road_rules::TypeRules=serde_json::from_str(&serde_json::to_string(&rules).unwrap()).unwrap();
        let mut written=Vec::new();
        rules.apply(&mut written,&[(1,2),(0,0),(0,0),(0,1),(0,1),(1,2)]);
        assert_eq!(written.len(),4);
        for p in [1,4] {
            assert!(written.iter().any(|r|r.path_index==p&&r.kind=="trafficdensity"&&r.extra==0.0&&r.value==0.0&&!r.kill));
            assert!(written.iter().any(|r|r.path_index==p&&r.kind=="trafficdensity"&&r.extra==4.0&&r.value==1.0&&!r.kill));
            assert!(crate::road_rules::normal_cars_closed(&written,p as usize));
        }
        let no=spec("Basic Road Bicycle",BICYCLE,false);
        assert_eq!(kinds(&no),vec!["walk","flat","F","B","flat","walk"]);
        assert_eq!(car_paths(&no).len(),2);
        assert!(no.bicycle_path_indices().is_empty());
        assert_ne!(s.file_stem(),no.file_stem());
    }
}
