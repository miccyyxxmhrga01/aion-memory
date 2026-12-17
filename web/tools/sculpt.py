"""Build the local brain mesh from scratch with NumPy and SciPy.

The folded hemispheres, cerebellum and brainstem share world coordinates.
The per-vertex groove depth controls translucency and light scattering.
"""

import json
import struct
from pathlib import Path

import numpy as np
from scipy.sparse import csr_matrix
from scipy.spatial import ConvexHull

OUT = Path(__file__).resolve().parents[1] / "src" / "assets" / "aion.glb"


def norm(p):
    return p / np.maximum(np.linalg.norm(p, axis=1, keepdims=True), 1.0e-10)


def smooth(x):
    t = np.clip(x, 0, 1)
    return t * t * (3 - 2 * t)


def average(v, faces):
    a, b = faces.ravel(), np.roll(faces, 1, axis=1).ravel()
    graph = csr_matrix((np.ones(len(a)), (a, b)), shape=(len(v), len(v)))
    graph = graph + graph.T
    return graph.multiply(1 / np.maximum(graph.sum(axis=1), 1)).tocsr()


def sphere(levels=6):
    # Icosahedron with nearly uniform triangle area over the entire surface.
    phi = (1 + np.sqrt(5)) * 0.5
    v = norm(
        np.array(
            [
                np.roll([0.0, a, b * phi], i)
                for i in range(3)
                for a in [-1, 1]
                for b in [-1, 1]
            ]
        )
    )
    hull = ConvexHull(v)
    f = hull.simplices.copy()
    a, b, c = v[f].transpose(1, 0, 2)
    reverse = (np.cross(b - a, c - a) * a).sum(1) < 0
    f[reverse] = f[reverse, ::-1]
    for _ in range(levels):
        edges = np.stack([f.ravel(), np.roll(f, -1, axis=1).ravel()], axis=1)
        pair, ids = np.unique(np.sort(edges, axis=1), axis=0, return_inverse=True)
        ab, bc, ca = (ids.reshape(f.shape) + len(v)).T
        v = np.vstack((v, norm(v[pair].mean(axis=1))))
        a, b, c = f.T
        f = np.vstack(
            [
                np.stack(t, 1)
                for t in [(a, ab, ca), (ab, b, bc), (ca, bc, c), (ab, bc, ca)]
            ]
        )
    return v, f


def cortex():
    direction, f = sphere()
    x, y, z = direction.T
    # The forehead is on the left, the occipital pole on the right. Give
    # the underside a temporal lobe and leave room for the cerebellum.
    frontal = smooth((-x - 0.34) / 0.275)
    rear = smooth((x - 0.08) / 0.57)
    lower = smooth(-y * 3)
    shape = np.column_stack(
        (
            1.075 * x
            + 0.038 * y
            - 0.026
            - 0.094 * lower * np.exp(-(((x + 0.29) / 0.225) ** 2)),
            0.245
            + y * (0.69 - lower * (0.26 * frontal + 0.178 * rear))
            - 0.116 * x
            - 0.088 * x * x,
            0.819 * z * (1 - 0.055 * x - 0.125 * lower),
        )
    )
    # Band-pass diffusion creates smooth, branching gyri. Anchor a few
    # deeper sulci along the hemisphere seam and above the temporal lobes.
    lap = average(direction, f)
    field = np.random.default_rng(137).normal(size=len(direction))
    for _ in range(16):
        blurred = field
        for step in range(31):
            blurred = lap @ blurred
            if step == 6:
                local = blurred
        field = np.tanh((local - blurred) * 4.6)
    furrows = (1 - np.abs(field)) ** 1.28
    seam = np.exp(-((z / 0.056) ** 2))
    side = smooth((0.67 - np.abs(x + 0.135)) / 0.23) * smooth((np.abs(z) - 0.16) / 0.42)
    lateral = (
        np.exp(-(((y + 0.32 - 0.51 * x + 0.055 * np.sin(9 * x)) / 0.062) ** 2)) * side
    )
    central = np.exp(
        -(((x - 0.048 - 0.23 * y + 0.034 * np.sin(14 * y)) / 0.05) ** 2)
    ) * smooth((y + 0.12) / 0.38)
    grooves = np.maximum.reduce((furrows, seam, lateral, central))
    w = 0.070 * grooves + 0.080 * seam + 0.065 * lateral + 0.025 * central
    v = shape - direction * w[:, None]
    return 0.58 * v + 0.42 * (lap @ v), f, grooves


def cerebellum():
    p, f = sphere(5)
    x, y, z = p.T
    shift = y + 0.18 * x + 0.052 * np.sin(5 * z + 2 * x) + 0.028 * np.cos(11 * x)
    ridges = (0.5 + 0.5 * np.cos(shift * 50)) ** 2
    seam = np.exp(-((z / 0.185) ** 2))
    v = p * (1 - 0.035 * ridges - 0.10 * seam)[:, None]
    v *= [0.371, 0.249, 0.534]
    v[:, 1] += 0.018 * x - 0.043 * seam
    v += [0.491, -0.407, 0.0]
    return v, f, np.maximum(ridges * 0.66, seam)


def brainstem():
    # Sweep a tapered, ribbed surface down the curved axis of the stem.
    t, a = np.mgrid[0:1:85j, 0 : 2 * np.pi : 65j]
    t, a = t[:, :-1].ravel(), a[:, :-1].ravel()
    w = 0.17 * (1.0 - t) ** 1.31 + 0.038 + 0.065 * np.exp(-(((t - 0.415) / 0.132) ** 2))
    groove = (0.5 + 0.5 * np.cos(a * 12 + 0.9 * np.sin(t * 5))) ** 2
    w *= (1.0 - 0.062 * groove) * smooth((1.002 - t) / 0.049)
    v = np.column_stack(
        (
            0.063 + 0.247 * smooth(t * 1.04) + w * np.cos(a),
            -0.093 - 0.987 * t,
            0.97 * w * np.sin(a),
        )
    )
    indices = np.arange(len(v)).reshape(85, 64)
    u = indices[:-1].ravel()
    r = np.roll(indices[:-1], -1, axis=1).ravel()
    f = np.vstack(
        (np.column_stack((u, r, u + 64)), np.column_stack((r, r + 64, u + 64)))
    )
    return v, f, groove


def export(meshes):
    data = bytearray()
    gltf = {
        "asset": {"version": "2.0", "generator": "Aion sculpture"},
        "scene": 0,
        "nodes": [],
        "meshes": [],
        "accessors": [],
        "bufferViews": [],
        "scenes": [{"nodes": []}],
    }

    def write(values):
        while len(data) % 4:
            data.append(0)
        k = len(gltf["bufferViews"])
        gltf["bufferViews"].append(
            {"buffer": 0, "byteOffset": len(data), "byteLength": values.nbytes}
        )
        data.extend(values.tobytes())
        item = {
            "bufferView": k,
            "componentType": 5123 if values.dtype == np.uint16 else 5126,
            "type": "VEC3" if values.ndim == 2 else "SCALAR",
            "count": len(values),
        }
        if values.ndim == 2:
            item.update(min=values.min(0).tolist(), max=values.max(0).tolist())
        gltf["accessors"].append(item)
        return k

    for name, (v, f, *attr) in meshes.items():
        assert len(v) < 65536
        attributes = {"POSITION": write(v.astype("<f4"))}
        if attr:
            attributes["_GROOVE"] = write(attr[0].astype("<f4"))
        index = len(gltf["nodes"])
        gltf["meshes"].append(
            {
                "primitives": [
                    {
                        "attributes": attributes,
                        "indices": write(f.ravel().astype("<u2")),
                    }
                ]
            }
        )
        gltf["nodes"].append({"mesh": index, "name": name})
        gltf["scenes"][0]["nodes"].append(index)
        print(name, len(v), len(f), v.min(0), v.max(0))
    while len(data) % 4:
        data.append(0)
    gltf["buffers"] = [{"byteLength": len(data)}]
    meta = json.dumps(gltf, separators=(",", ":")).encode()
    meta += b" " * ((-len(meta)) % 4)
    OUT.write_bytes(
        struct.pack(
            "<4sIIII", b"glTF", 2, len(meta) + len(data) + 28, len(meta), 0x4E4F534A
        )
        + meta
        + struct.pack("<II", len(data), 0x004E4942)
        + data
    )


if __name__ == "__main__":
    export({"Cortex": cortex(), "Cerebellum": cerebellum(), "Stem": brainstem()})
