"""Audit every text DirectX junction in the output of cs1_audit_map.

Run with Python 3 and NumPy, passing CS1_OUTPUT as the only argument.
"""
import json
import math
import re
import sys
from pathlib import Path

import numpy as np


def load_x(path):
    text = path.read_text(encoding="utf-8")
    body = text.split("Mesh {", 1)[1].split("MeshNormals", 1)[0]
    data = np.fromstring(body.replace(";", " ").replace(",", " "), sep=" ")
    count = int(data[0])
    vertices = data[1:1 + 3 * count].reshape(-1, 3)
    faces = data[2 + 3 * count:].astype(int).reshape(-1, 4)
    assert np.all(faces[:, 0] == 3)
    materials = text.split("MeshMaterialList {", 1)[1]
    prefix, *sections = materials.split("Material {")
    ids = np.fromstring(prefix.replace(";", " ").replace(",", " "), sep=" ", dtype=int)
    assert ids[0] == len(sections) and ids[1] == len(faces) == len(ids) - 2
    names = []
    for section in sections:
        match = re.search(r'TextureFilename\s*\{\s*"([^"]+)"', section)
        names.append(match.group(1) if match else "<untextured>")
    return vertices[faces[:, 1:]], ids[2:], names


def outside(points, triangles):
    """Remove all samples inside any projected triangle, including its edges."""
    for tri in triangles:
        if not len(points):
            break
        a, b, c = tri
        u, v = b - a, c - a
        det = u[0]*v[1] - u[1]*v[0]
        if abs(det) < 1e-10:
            continue
        x, y = (points - a).T
        s = (x*v[1] - y*v[0])/det
        t = (y*u[0] - x*u[1])/det
        points = points[(s < -1e-6) | (t < -1e-6) | (s+t > 1.000001)]
    return points


def arm_gaps(arm, triangles):
    angle = math.radians(arm["out"])
    axes = np.array([[math.cos(angle), math.sin(angle)],
                     [-math.sin(angle), math.cos(angle)]])
    start = -arm["left"] - 0.5
    stop = arm["right"] + 0.5
    lateral = np.arange(start, stop - 1e-7, 0.1)
    lateral = np.append(lateral, stop)
    local = (triangles - arm["end"][:2]) @ axes
    keep = ((local[:, :, 1].max(axis=1) >= -0.001) &
            (local[:, :, 1].min(axis=1) <= 0.501))
    samples = np.array([(x, y/10) for x in lateral for y in range(6)])
    missing = outside(samples, local[keep])
    for lo, hi in arm["spans"]:
        missing = missing[(missing[:, 0] < lo-1e-5) | (missing[:, 0] > hi+1e-5)]
    return len(samples), len(missing)


def inside_gaps(root, arm, core):
    """Independent shoulder check 10 cm into the plate, with no spline credit."""
    path = root.joinpath(*arm["file"].replace(chr(92), "/").split("/"))
    strips = json.loads(path.with_suffix(".road.json").read_text())["strips"]
    width = sum(value["width"] for strip in strips for key, value in strip.items()
                if key in ("Lane", "Median", "CentreBarrier"))
    mid = (arm["right"] - arm["left"])/2
    lateral = np.arange(mid-width/2+0.05, mid+width/2-1e-5, 0.1)
    h = math.radians(arm["out"])
    across = np.array([math.cos(h), -math.sin(h)])
    mouth = arm["end"][:2] + lateral[:, None]*across
    inner = mouth - 0.1*np.array([math.sin(h), math.cos(h)])
    return len(inner), len(outside(inner, core))


def main(root):
    models = {p.stem: p for p in root.glob("Sceneryobjects/openMapper/*/model/junction_*.x")}
    rows = json.loads((root/"junctions.json").read_text())
    assert models and set(models) == {r["name"] for r in rows}
    bad, gaps, terrain_errors, total_samples = [], 0, 0, 0
    inside_count = inside_failed = 0
    for row in sorted(rows, key=lambda r: r["name"]):
        name, arms = row["name"], row["arms"]
        triangles, ids, names = load_x(models[name])
        # The writer assigns core first. Check the actual material indices on
        # all horizontal road faces, retaining untextured entries in the list.
        horizontal = np.all(np.abs(triangles[:, :, 1] - 0.10) < 0.00051, axis=1)
        flat = np.unique(ids[horizontal])
        asphalt = names[0]
        # Inclined plates may have no horizontal core faces. Inspect the
        # core separately and check every material on the requested plane.
        if 0 not in ids or any(not names[i].lower().startswith("str_asphdrk")
                               for i in [0, *flat]):
            bad.append((name, names))
        samples, counts = zip(*(arm_gaps(a, triangles[:, :, [0, 2]]) for a in arms))
        total_samples += sum(samples)
        gaps += sum(counts)
        core = triangles[ids == 0][:, :, [0, 2]]
        checks, failures = zip(*(inside_gaps(root, a, core) for a in arms))
        inside_count += sum(checks)
        inside_failed += sum(failures)
        terrain = "-"
        if any(re.search(r"_(BR|TN)\.sli$", a["file"], re.I) for a in arms):
            low, high, orig_low, orig_high, diff = row["terrain"]
            terrain = f"min={low:.6f} max={high:.6f} original={orig_low:.6f}..{orig_high:.6f} max_delta={diff:.6f}"
            terrain_errors += diff > 1e-5
        print(f"{name} centre={row['centre']} blocks={all(a['blocks'] for a in arms)} "
              f"core={asphalt} y=.10={[names[i] for i in flat]} uncovered={sum(counts)} "
              f"samples={sum(samples)} by_arm={counts} inside_gaps={sum(failures)} terrain={terrain}")
    for name, materials in bad:
        print(f"FAIL {name} materials={materials}")
    print(f"models={len(models)} instances={len(rows)} bad_materials={len(bad)} "
          f"samples={total_samples} uncovered={gaps} inside_samples={inside_count} inside_gaps={inside_failed} terrain_errors={terrain_errors}")
    return int(bool(bad or gaps or terrain_errors or inside_failed))


if __name__ == "__main__":
    sys.exit(main(Path(sys.argv[1])))
