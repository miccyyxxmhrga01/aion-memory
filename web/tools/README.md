# Aion neural network

[The bundled model](../src/assets/aion.glb) contains three procedurally generated meshes. The cortex has branching folds, the cerebellum has closely spaced ridges, and the brainstem follows a tapered curve. The custom `_GROOVE` attribute controls the shading of those folds.

Three.js adds the colored hubs, fibers and traveling pulses. The lights respond to pointer and touch positions. The SVG rings follow the same center as the 3D canvas. Their angular motion and the neural signals are decorative and use no memory content. Vault counts and edit times appear separately in the activity charts.

## Optional mesh rebuild

The web app loads the GLB directly. To regenerate it after editing `sculpt.py`, run the following commands from the repository root in a Python environment with NumPy and SciPy installed.

```powershell
python web/tools/sculpt.py
npm --prefix web run build
```

The script writes `web/src/assets/aion.glb`. Keep the mesh names and the custom vertex attribute in sync with `Cortex3D.tsx` and `cortexMaterials.ts`.
