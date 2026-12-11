use super::*;

fn lane(arm: usize, pos: DVec2, flow: f64, side: f64, incoming: bool, bus: bool) -> LaneEnd {
    LaneEnd { arm,pos:pos.extend(0.0),flow,kind:0,width:3.0,side,incoming,turn:None,bus,bicycle:None,rail:None }
}

#[test]
fn road_blocks_only_classification_and_independent_bus_pass() {
    println!("classification: metadata bus=[0,1], bay=[1], kind/index: (0,0),(0,1),(1,0),(0,2)");
    let result = [bus_path(0,0,&[0,1],&[1]),bus_path(0,1,&[0,1],&[1]),bus_path(1,0,&[0,1],&[1]),bus_path(0,2,&[0,1],&[1])];
    println!("classified: {result:?}; empty metadata: {}", bus_path(0,0,&[],&[]));
    assert_eq!(result,[true,false,false,false]);
    assert!(!bus_path(0,0,&[],&[]));
    let mut lanes = Vec::new();
    for (arm,h) in [0.0,90.0,180.0,270.0].into_iter().enumerate() {
        let end = roads::dir(h)*25.0;
        let r = roads::right(h);
        for (side,bus) in [(2.0,false),(5.0,true)] {
            lanes.push(lane(arm,end-r*side,roads::norm_deg(h+180.0),side,true,bus));
            lanes.push(lane(arm,end+r*side,h,-side,false,bus));
        }
    }
    let report = |ways: &[Way<'_>]| ways.iter().map(|(a,b,k,_)|(a.arm,a.side,a.bus,b.arm,b.side,b.bus,*k)).collect::<Vec<_>>();
    let before = auto_ways_class(&lanes,4,false,false);
    println!("ordinary pass: {:?}",report(&before));
    let ways = auto_ways(&lanes,4,false);
    println!("separate passes: {:?}",report(&ways));
    assert!(ways.iter().all(|(a,b,_,_)|a.bus==b.bus));
    assert!(ways.iter().any(|(a,b,_,_)|a.bus&&b.bus));
    let recs = paths(DVec3::ZERO,ways,&lanes,&[],false,|_,_|None);
    let indices:Vec<_> = recs.iter().enumerate().filter_map(|(i,p)|p.bus.then_some(i)).collect();
    let rules = crate::crossing_config::bus_template_rules(&indices);
    for (i,p) in recs.iter().enumerate() { println!("path {i}: {:?} z={}/{} width={} blinker={} bus={}",p.seg,p.z0,p.z1,p.width,p.blinker,p.bus); }
    println!("generated rule template: {rules:?}");
    assert!(!indices.is_empty());
    assert_eq!(rules.len(),indices.len()*2);
    for l in &mut lanes { l.bus &= l.arm==0; }
    let ways = auto_ways(&lanes,4,false);
    println!("only one bus arm: {:?}",report(&ways));
    assert!(ways.iter().all(|(a,b,_,_)|!a.bus&&!b.bus));
    assert_eq!(report(&ways),report(&auto_ways_class(&lanes,4,false,false)));
}

#[test]
fn turns_keep_fixed_straights_and_shared_signal_stem() {
    for left_hand in [false,true] {
        let sign = if left_hand {-1.0} else {1.0};
        let a = lane(0,DVec2::new(0.0,-20.0),0.0,0.0,true,false);
        let b = lane(1,DVec2::new(sign*20.0,0.0),if left_hand {270.0}else{90.0},0.0,false,false);
        let c = lane(2,DVec2::new(0.0,20.0),0.0,0.0,false,false);
        let k = if left_hand {2}else{3};
        println!("input: {a:?} {b:?} {c:?}; old curve: {:?}",roads::biarc(a.pos.truncate(),a.flow,b.pos.truncate(),b.flow));
        let recs = paths(DVec3::ZERO,vec![(&a,&b,k,0),(&a,&c,0,0)],&[],&[],left_hand,|_,_|Some(1));
        for p in &recs { println!("new path: {:?} z={}/{} light={:?} blinker={}",p.seg,p.z0,p.z1,p.light,p.blinker); }
        let starts:Vec<_> = recs.iter().filter(|p|(p.seg.start-a.pos.truncate()).length()<1e-6).collect();
        assert_eq!(starts.len(),1);
        assert_eq!((starts[0].seg.length,starts[0].seg.radius,starts[0].light),(1.5,0.0,Some(1)));
        assert!(recs.iter().any(|p|p.seg.radius==0.0 && (p.seg.length-1.5).abs()<1e-6 && (p.seg.end()-b.pos.truncate()).length()<1e-6));
        assert!(recs.iter().any(|p|p.blinker==k && p.seg.radius!=0.0));
        assert!(recs.iter().any(|p|p.blinker==0 && (p.seg.end()-c.pos.truncate()).length()<1e-6));
        let near = lane(1,DVec2::new(sign*0.1,-19.9),b.flow,0.0,false,false);
        let failed = paths(DVec3::ZERO,vec![(&a,&near,k,0)],&[],&[],left_hand,|_,_|Some(1));
        println!("failed turn input: {near:?}; output: {:?}",failed.iter().map(|p|p.seg).collect::<Vec<_>>());
        assert_eq!(failed.len(),2);
        assert!(failed.iter().all(|p|p.seg.radius==0.0&&p.seg.length==1.5));
    }
}

#[test]
fn longer_kerb_tangents_and_separate_movement_signals() {
    let a = lane(0,DVec2::new(0.0,-25.0),0.0,0.0,true,false);
    let b = lane(1,DVec2::new(25.0,0.0),90.0,0.0,false,false);
    let c = lane(2,DVec2::new(0.0,25.0),0.0,0.0,false,false);
    let corner = Corner { from:0,to:1,kerb:vec![
        Seg { start:a.pos.truncate(),heading:0.0,length:3.0,radius:0.0 },
        Seg { start:DVec2::new(21.0,0.0),heading:90.0,length:4.0,radius:0.0 },
    ] };
    let lanes = [a,b,c];
    let lengths = leads(&lanes[0],&lanes[1],3,&lanes,&[corner],false);
    println!("fixed minimum={TURN_LEAD}; kerb leads={lengths:?}");
    assert_eq!(lengths,(3.0,4.0));
    let recs = paths(DVec3::ZERO,vec![(&a,&b,3,0),(&a,&c,0,0)],&[],&[],false,|_,j|Some(j));
    for p in &recs { println!("mixed light path {:?}: light={:?}, blinker={}",p.seg,p.light,p.blinker); }
    let first:Vec<_> = recs.iter().filter(|p|(p.seg.start-a.pos.truncate()).length()<1e-6).collect();
    assert_eq!(first.len(),1);
    assert_eq!(first[0].light,None);
    let fork = first[0].seg.end();
    for (k,light) in [(3,1),(0,2)] {
        assert!(recs.iter().any(|p|(p.seg.start-fork).length()<1e-6 && p.blinker==k && p.light==Some(light)));
    }
}

#[test]
fn bicycle_ways_are_separate_from_car_bus_and_missing_group_lanes() {
    let mut lanes = Vec::new();
    for (arm,h) in [0.0,90.0,180.0,270.0].into_iter().enumerate() {
        let end=roads::dir(h)*25.0;
        let r=roads::right(h);
        for (side,bus,bike) in [(2.0,false,None),(5.0,true,None),(8.0,false,Some(4)),(10.0,false,Some(0))] {
            for incoming in [true,false] {
                let mut l=lane(arm,end+r*side*if incoming {-1.0}else{1.0},roads::norm_deg(h+if incoming{180.0}else{0.0}),side*if incoming{1.0}else{-1.0},incoming,bus);
                l.bicycle=bike;
                if bike.is_some(){l.width=0.5;}
                lanes.push(l);
            }
        }
    }
    let ways=auto_ways(&lanes,4,false);
    assert!(ways.iter().all(|(a,b,_,_)| a.class()==b.class() && a.bicycle!=Some(0)));
    assert_eq!(ways.iter().filter(|(a,_,_,_)|a.bicycle==Some(4)).count(),12);
    let recs=paths(DVec3::ZERO,ways,&lanes,&[],false,|_,_|None);
    assert!(recs.iter().any(|r|r.bicycle==Some(4)));
    assert!(recs.iter().filter(|r|r.bicycle.is_some()).all(|r|r.kind==0&&r.width==0.5&&!r.bus));
    for l in &mut lanes { if l.bicycle==Some(4) && l.arm!=0 { l.bicycle=Some(0); } }
    assert!(auto_ways(&lanes,4,false).iter().all(|(a,b,_,_)|a.bicycle.is_none()&&b.bicycle.is_none()));
}
