//! Everything the map generator reads from OpenStreetMap, in one query and one shape: ways with
//! their tags and node ids, areas (closed ways and multipolygon relations, their rings joined),
//! and tagged points (single trees, stops). An Overpass JSON answer (`out geom`) and an `.osm`
//! XML file are read the same way; the Overpass answer is cached on disk by `geo::fetch`.

use std::collections::HashMap;

use glam::DVec2;

/// Latitude, longitude (degrees).
pub type LatLon = (f64, f64);

#[derive(Clone, Debug, Default)]
pub struct Way {
    pub id: i64,
    pub tags: HashMap<String, String>,
    pub nodes: Vec<i64>,
    pub pts: Vec<LatLon>,
}

/// An area: its outer rings and the holes in them (each ring closed, first point not repeated).
#[derive(Clone, Debug, Default)]
pub struct Area {
    pub id: i64,
    pub tags: HashMap<String, String>,
    pub outer: Vec<Vec<LatLon>>,
    pub inner: Vec<Vec<LatLon>>,
}

#[derive(Clone, Debug, Default)]
pub struct Point {
    pub id: i64,
    pub tags: HashMap<String, String>,
    pub at: LatLon,
}

/// What a place holds in OpenStreetMap.
#[derive(Clone, Debug, Default)]
pub struct OsmData {
    /// Ways that are lines: roads, paths, railways, waterways, hedges, tree rows (and closed
    /// ways of those kinds, a roundabout).
    pub ways: Vec<Way>,
    /// Areas: buildings, landuse, natural, leisure, water, car parks.
    pub areas: Vec<Area>,
    pub points: Vec<Point>,
}

impl Way {
    pub fn tag(&self, k: &str) -> &str {
        self.tags.get(k).map(String::as_str).unwrap_or("")
    }
}

impl Area {
    pub fn tag(&self, k: &str) -> &str {
        self.tags.get(k).map(String::as_str).unwrap_or("")
    }
}

impl Point {
    pub fn tag(&self, k: &str) -> &str {
        self.tags.get(k).map(String::as_str).unwrap_or("")
    }
}

/// The keys that make a closed way an area (else a closed way is a line: a roundabout, a
/// closed footway round a square).
const AREA_KEYS: &[&str] = &["building", "building:part", "landuse", "natural", "leisure", "amenity", "water", "area:highway", "place", "man_made"];

/// Is a closed way with these tags an area?
fn is_area(tags: &HashMap<String, String>) -> bool {
    if tags.get("area").map(String::as_str) == Some("yes") {
        return true;
    }
    if tags.contains_key("highway") || tags.contains_key("railway") || tags.contains_key("barrier") {
        // (a closed road is a loop; `natural=tree_row` and hedges are lines)
        return false;
    }
    if matches!(tags.get("natural").map(String::as_str), Some("tree_row") | Some("coastline")) {
        return false;
    }
    if tags.contains_key("waterway") && !matches!(tags.get("waterway").map(String::as_str), Some("riverbank") | Some("dock")) {
        return false;
    }
    AREA_KEYS.iter().any(|k| tags.contains_key(*k)) || tags.get("waterway").is_some()
}

/// Is a way of this kind a line the generator uses?
fn is_line(tags: &HashMap<String, String>) -> bool {
    tags.contains_key("highway") || tags.contains_key("railway") || tags.contains_key("waterway") || matches!(tags.get("natural").map(String::as_str), Some("tree_row")) || matches!(tags.get("barrier").map(String::as_str), Some("hedge") | Some("wall") | Some("fence"))
}

/// The Overpass query for everything the generator uses in a box (south, west, north, east).
pub fn query(b: [f64; 4]) -> String {
    let bb = format!("({:.6},{:.6},{:.6},{:.6})", b[0], b[1], b[2], b[3]);
    let mut q = String::from("[out:json][timeout:180];(");
    for part in [
        "way[\"highway\"]",
        "way[\"railway\"~\"^(rail|tram|light_rail|subway|narrow_gauge)$\"]",
        "way[\"building\"]",
        "relation[\"building\"]",
        "way[\"building:part\"]",
        "relation[\"building:part\"]",
        "way[\"landuse\"]",
        "relation[\"landuse\"]",
        "way[\"natural\"]",
        "relation[\"natural\"]",
        "way[\"leisure\"]",
        "relation[\"leisure\"]",
        "way[\"waterway\"]",
        "way[\"water\"]",
        "relation[\"water\"]",
        "way[\"amenity\"=\"parking\"]",
        "way[\"area:highway\"]",
        "way[\"barrier\"~\"^(hedge|wall|fence)$\"]",
        "node[\"natural\"=\"tree\"]",
        "node[\"highway\"=\"bus_stop\"]",
        "node[\"public_transport\"=\"platform\"]",
        "node[\"railway\"=\"tram_stop\"]",
        "node[\"highway\"~\"^(street_lamp|traffic_signals|crossing)$\"]",
        "node[\"amenity\"~\"^(bench|waste_basket|post_box|bicycle_parking)$\"]",
        "node[\"leisure\"=\"picnic_table\"]",
        "node[\"emergency\"=\"fire_hydrant\"]",
        "node[\"barrier\"=\"bollard\"]",
    ] {
        q.push_str(part);
        q.push_str(&bb);
        q.push(';');
    }
    q.push_str(");out geom;");
    q
}

fn tags_of(v: &serde_json::Value) -> HashMap<String, String> {
    v.get("tags").and_then(|t| t.as_object()).map(|o| o.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect()).unwrap_or_default()
}

fn geom_of(v: &serde_json::Value) -> Vec<LatLon> {
    v.get("geometry").and_then(|g| g.as_array()).into_iter().flatten().filter_map(|p| Some((p.get("lat")?.as_f64()?, p.get("lon")?.as_f64()?))).collect()
}

/// An Overpass JSON answer (`out geom`).
pub fn parse_json(body: &str) -> Result<OsmData, String> {
    let v: serde_json::Value = serde_json::from_str(body).map_err(|e| e.to_string())?;
    let mut out = OsmData::default();
    let mut members_of: Vec<(i64, HashMap<String, String>, Vec<(String, Vec<LatLon>)>)> = Vec::new();
    for e in v.get("elements").and_then(|e| e.as_array()).into_iter().flatten() {
        let id = e.get("id").and_then(|i| i.as_i64()).unwrap_or(0);
        match e.get("type").and_then(|t| t.as_str()) {
            Some("node") => {
                let (Some(lat), Some(lon)) = (e.get("lat").and_then(|x| x.as_f64()), e.get("lon").and_then(|x| x.as_f64())) else { continue };
                let tags = tags_of(e);
                if !tags.is_empty() {
                    out.points.push(Point { id, tags, at: (lat, lon) });
                }
            }
            Some("way") => {
                let nodes: Vec<i64> = e.get("nodes").and_then(|n| n.as_array()).into_iter().flatten().filter_map(|n| n.as_i64()).collect();
                add_way(&mut out, Way { id, tags: tags_of(e), nodes, pts: geom_of(e) });
            }
            Some("relation") => {
                let tags = tags_of(e);
                let members: Vec<(String, Vec<LatLon>)> = e
                    .get("members")
                    .and_then(|m| m.as_array())
                    .into_iter()
                    .flatten()
                    .filter(|m| m.get("type").and_then(|t| t.as_str()) == Some("way"))
                    .map(|m| (m.get("role").and_then(|r| r.as_str()).unwrap_or("").to_string(), geom_of(m)))
                    .collect();
                members_of.push((id, tags, members));
            }
            _ => {}
        }
    }
    for (id, tags, members) in members_of {
        add_relation(&mut out, id, tags, members);
    }
    Ok(out)
}

/// An `.osm` XML file (as JOSM or the OSM website's export writes it).
pub fn parse_xml(text: &str) -> Result<OsmData, String> {
    let doc = roxmltree::Document::parse(text).map_err(|e| e.to_string())?;
    let mut nodes: HashMap<i64, LatLon> = HashMap::new();
    let mut way_pts: HashMap<i64, Vec<LatLon>> = HashMap::new();
    let mut out = OsmData::default();
    let tags_of = |n: roxmltree::Node| -> HashMap<String, String> { n.children().filter(|c| c.has_tag_name("tag")).filter_map(|c| Some((c.attribute("k")?.to_string(), c.attribute("v")?.to_string()))).collect() };
    let root = doc.root_element();
    for n in root.children().filter(|c| c.has_tag_name("node")) {
        let (Some(id), Some(lat), Some(lon)) = (n.attribute("id").and_then(|v| v.parse::<i64>().ok()), n.attribute("lat").and_then(|v| v.parse::<f64>().ok()), n.attribute("lon").and_then(|v| v.parse::<f64>().ok())) else { continue };
        nodes.insert(id, (lat, lon));
        let tags = tags_of(n);
        if !tags.is_empty() {
            out.points.push(Point { id, tags, at: (lat, lon) });
        }
    }
    for w in root.children().filter(|c| c.has_tag_name("way")) {
        let id = w.attribute("id").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
        let refs: Vec<i64> = w.children().filter(|c| c.has_tag_name("nd")).filter_map(|c| c.attribute("ref")?.parse().ok()).collect();
        let pts: Vec<LatLon> = refs.iter().filter_map(|r| nodes.get(r).copied()).collect();
        if pts.len() != refs.len() {
            // (a way cut by the export's box keeps the nodes that are there)
        }
        way_pts.insert(id, pts.clone());
        add_way(&mut out, Way { id, tags: tags_of(w), nodes: refs, pts });
    }
    for r in root.children().filter(|c| c.has_tag_name("relation")) {
        let id = r.attribute("id").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
        let members: Vec<(String, Vec<LatLon>)> = r
            .children()
            .filter(|c| c.has_tag_name("member") && c.attribute("type") == Some("way"))
            .filter_map(|c| Some((c.attribute("role").unwrap_or("").to_string(), way_pts.get(&c.attribute("ref")?.parse::<i64>().ok()?)?.clone())))
            .collect();
        add_relation(&mut out, id, tags_of(r), members);
    }
    Ok(out)
}

/// A file of either kind, by its first character.
pub fn parse_file(path: &std::path::Path) -> Result<OsmData, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if text.trim_start().starts_with('<') { parse_xml(&text) } else { parse_json(&text) }
}

fn add_way(out: &mut OsmData, mut w: Way) {
    if w.pts.len() < 2 {
        return;
    }
    let closed = w.pts.len() >= 4 && (w.pts[0] == w.pts[w.pts.len() - 1] || (w.nodes.len() >= 4 && w.nodes.first() == w.nodes.last()));
    if closed && is_area(&w.tags) {
        let mut ring = w.pts.clone();
        if ring.first() == ring.last() {
            ring.pop();
        }
        out.areas.push(Area { id: w.id, tags: std::mem::take(&mut w.tags), outer: vec![ring], inner: Vec::new() });
    } else if is_line(&w.tags) {
        out.ways.push(w);
    }
}

/// A multipolygon (or building / landuse relation): its member ways joined end to end into
/// rings.
fn add_relation(out: &mut OsmData, id: i64, tags: HashMap<String, String>, members: Vec<(String, Vec<LatLon>)>) {
    let kind = tags.get("type").map(String::as_str).unwrap_or("");
    if !matches!(kind, "multipolygon" | "boundary" | "building") && !is_area(&tags) {
        return;
    }
    if !is_area(&tags) {
        return;
    }
    let (outer, inner): (Vec<_>, Vec<_>) = members.into_iter().partition(|(r, _)| r != "inner");
    let outer = join_rings(outer.into_iter().map(|m| m.1).collect());
    let inner = join_rings(inner.into_iter().map(|m| m.1).collect());
    if !outer.is_empty() {
        out.areas.push(Area { id: -id, tags, outer, inner });
    }
}

/// Lines joined end to end into closed rings (a ring that does not close is dropped).
pub fn join_rings(mut parts: Vec<Vec<LatLon>>) -> Vec<Vec<LatLon>> {
    parts.retain(|p| p.len() >= 2);
    let same = |a: LatLon, b: LatLon| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9;
    let mut rings = Vec::new();
    while let Some(mut ring) = parts.pop() {
        loop {
            if ring.len() >= 4 && same(ring[0], ring[ring.len() - 1]) {
                break;
            }
            let end = ring[ring.len() - 1];
            let Some(i) = parts.iter().position(|p| same(p[0], end) || same(p[p.len() - 1], end)) else { break };
            let mut next = parts.swap_remove(i);
            if !same(next[0], end) {
                next.reverse();
            }
            ring.extend(next.into_iter().skip(1));
        }
        if ring.len() >= 4 && same(ring[0], ring[ring.len() - 1]) {
            ring.pop();
            rings.push(ring);
        }
    }
    rings
}

/// Ring of latitude / longitude made world points.
pub fn to_world(ring: &[LatLon], world: &dyn Fn(f64, f64) -> DVec2) -> Vec<DVec2> {
    ring.iter().map(|p| world(p.0, p.1)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_ways_areas_relations_and_points() {
        let body = r#"{"elements":[
            {"type":"node","id":1,"lat":50.0,"lon":8.0,"tags":{"natural":"tree"}},
            {"type":"way","id":10,"nodes":[1,2,3],"tags":{"highway":"primary","lanes":"4"},"geometry":[{"lat":50,"lon":8},{"lat":50.001,"lon":8},{"lat":50.002,"lon":8}]},
            {"type":"way","id":11,"nodes":[5,6,7,8,5],"tags":{"building":"house"},"geometry":[{"lat":0,"lon":0},{"lat":0,"lon":1},{"lat":1,"lon":1},{"lat":1,"lon":0},{"lat":0,"lon":0}]},
            {"type":"way","id":12,"nodes":[5,6,7,8,5],"tags":{"highway":"primary","junction":"roundabout"},"geometry":[{"lat":0,"lon":0},{"lat":0,"lon":1},{"lat":1,"lon":1},{"lat":1,"lon":0},{"lat":0,"lon":0}]},
            {"type":"relation","id":20,"tags":{"type":"multipolygon","landuse":"forest"},"members":[
                {"type":"way","ref":1,"role":"outer","geometry":[{"lat":0,"lon":0},{"lat":0,"lon":2}]},
                {"type":"way","ref":2,"role":"outer","geometry":[{"lat":2,"lon":2},{"lat":0,"lon":2}]},
                {"type":"way","ref":3,"role":"outer","geometry":[{"lat":2,"lon":2},{"lat":2,"lon":0},{"lat":0,"lon":0}]},
                {"type":"way","ref":4,"role":"inner","geometry":[{"lat":0.5,"lon":0.5},{"lat":0.5,"lon":1},{"lat":1,"lon":1},{"lat":0.5,"lon":0.5}]}]}
        ]}"#;
        let d = parse_json(body).unwrap();
        assert_eq!(d.points.len(), 1);
        assert_eq!(d.ways.len(), 2, "the road and the roundabout (a closed road is a line)");
        assert_eq!(d.areas.len(), 2);
        let forest = d.areas.iter().find(|a| a.tag("landuse") == "forest").unwrap();
        assert_eq!(forest.outer.len(), 1);
        assert_eq!(forest.outer[0].len(), 4, "three pieces joined into one ring");
        assert_eq!(forest.inner.len(), 1);
    }

    #[test]
    fn xml_file() {
        let text = r#"<?xml version="1.0"?><osm version="0.6">
            <node id="1" lat="50" lon="8"/><node id="2" lat="50.001" lon="8"/>
            <node id="3" lat="50.001" lon="8.001"><tag k="natural" v="tree"/></node>
            <way id="5"><nd ref="1"/><nd ref="2"/><tag k="highway" v="residential"/></way>
            <way id="6"><nd ref="1"/><nd ref="2"/><nd ref="3"/><nd ref="1"/><tag k="building" v="yes"/></way>
        </osm>"#;
        let d = parse_xml(text).unwrap();
        assert_eq!((d.ways.len(), d.areas.len(), d.points.len()), (1, 1, 1));
        assert_eq!(d.ways[0].nodes, [1, 2]);
        assert_eq!(d.areas[0].outer[0].len(), 3);
    }
}
