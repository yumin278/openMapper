//! Test the emitted triangle soup in the same local frame as the SCO paths.
use super::*;

fn height(mesh: &Mesh, ids: [usize; 3], p: DVec2) -> Option<f64> {
    let [a, b, c] = ids.map(|i| DVec3::from_array(mesh.verts[i].0));
    let (u, v, w) = ((b - a).truncate(), (c - a).truncate(), p - a.truncate());
    let den = u.perp_dot(v);
    if den.abs() < 1e-10 {
        return None;
    }
    let (s, t) = (w.perp_dot(v) / den, u.perp_dot(w) / den);
    (s >= -1e-6 && t >= -1e-6 && s + t <= 1.000001).then(|| a.z + s * (b.z - a.z) + t * (c.z - a.z))
}

pub(super) fn check(name: &str, mesh: &Mesh, paths: &[PathRec]) -> usize {
    let mut failures = 0;
    for (i, path) in paths.iter().enumerate().filter(|(_, p)| p.kind == 1) {
        let n = (path.seg.length / 0.5).ceil().max(1.) as usize;
        for j in 0..=n {
            let d = (j as f64 * 0.5).min(path.seg.length);
            let p = path.seg.point(d);
            let z = path.z0 + (path.z1 - path.z0) * d / path.seg.length.max(1e-9);
            let found = mesh.paving.iter().find_map(|&k| {
                let (ids, mat) = mesh.tris[k];
                let h = height(mesh, ids, p)?;
                ((z - h).abs() <= 0.05).then_some((mat, h))
            });
            #[cfg(test)]
            if super::cs1_tests::active() {
                println!(
                    "{name} walk {i} at {:?} paving={found:?} road={:?}",
                    p.extend(z),
                    mesh.roadway_z(p)
                );
            }
            if found.is_none() {
                failures += 1;
                let below: Vec<_> = mesh
                    .tris
                    .iter()
                    .filter_map(|&(ids, m)| {
                        let h = height(mesh, ids, p)?;
                        (h <= z + 0.05).then_some((m, &mesh.textures[m], h))
                    })
                    .collect();
                log::warn!(
                    "{name} pedestrian path {i} at {:?}: no pavement within 5 cm, materials below {below:?}",
                    p.extend(z)
                );
            }
        }
    }
    failures
}
