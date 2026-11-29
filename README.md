# 3D Printing Holes – SolidCraft plugin

![Two tools: Teardrop for horizontal holes, Sacrificial Bridges for holes above a recess printed upside down](docs/cover.png)

Holes that print without supports: **Teardrop** for horizontal holes, **Sacrificial Bridges** for counterbores and nut traps printed upside down.
Both are in **Plugins › 3D Printing Holes** and in the ribbon under **Model › Plugins**.
Run one with nothing selected in an empty design and it builds an example. [Install](#install)

## Features

### Teardrop: horizontal holes

![Default teardrop with a tip 2.5 % of the diameter above the circle (left) and a classic 45° teardrop (right); the arrow is the print direction](docs/teardrop.png)

- **Use it when** the hole's axis is **horizontal** (lies parallel to the print bed).
- **Problem:** the top of the hole is a flat overhang and sags.
- **Fix:** the circle gets a small tip pointing up, so the top is two short slopes.
- **Select** sketch circle(s). The result is constrained sketch geometry that follows the circle's parameter.

[Details](#teardrop)

### Sacrificial Bridges: holes in the ceiling of a recess

Test print: the same block printed with the recess facing the bed, seen from below.

| Without bridges | With Sacrificial Bridges |
|---|---|
| ![Counterbore printed upside down without bridges: loose loops and strings around the hole](examples/example_sacrificial-bridges_reference.jpg) | ![The same counterbore with sacrificial bridges: straight bridge lines, a slot and a square, clean round hole](examples/example_sacrificial-bridges.jpg) |

- **Use it when** the hole is **vertical** and starts in the **ceiling of a recess that opens towards the bed** (counterbore or nut trap printed upside down).
- **Problem:** the hole's first perimeter is printed over thin air and turns into spaghetti.
- **Fix:** two or three thin layers above the floor of the recess: a slot, then a square (optionally an octagon); each layer only bridges in straight lines.
- **Select** the flat floor of the recess. The result is cut features that follow the hole and recess parameters.

[Details](#sacrificial-bridges)

## Teardrop

A horizontal hole in a vertical wall has a flat ceiling that sags when it is printed.
The teardrop replaces that ceiling with two tangent flanks that meet in a small tip.
By default the tip sits only **2.5 % of the diameter** above the circle. That is enough to make up for
the sag, and the hole stays practically round. The classic 45° teardrop is still available.

### Usage

![Select a circle, run Teardrop, cut the hole, change the radius parameter](docs/usage.gif)

1. In a sketch, draw a normal circle and dimension it, e.g. radius `hole_r`.
2. Press **Esc** to end the active sketch tool and select the circle (hold Shift for several).
3. Open **Plugins › 3D Printing Holes › Teardrop…** (or **Model › Plugins › Teardrop** in the ribbon).
4. Check the fields in the form, press **Run** and approve the package the first time.

The circle's sketch does not need to be open. If the selected circle belongs to a different sketch
than the one being edited (SolidCraft reports it as `external_sketch_curve`), the plugin closes the active
sketch, converts the circle in its own sketch and then reopens the sketch you were in.

If the plugin finds no selected circle, the error message says what was selected instead.
Alternatively, tick **Apply to all circles in sketch** to convert every circle of the open sketch without selecting anything.

With **nothing selected and no sketch open** (e.g. in a new design), the plugin draws an example instead:
a sketch `Teardrop` on the XZ plane with a teardrop hole on the origin whose diameter is the parameter `hole_d`
(added at 5 mm, or the design's own `hole_d` if it already has one).

SolidCraft builds the form itself from the input schema in the manifest.
The whole run is a single undo step.

The circle becomes an arc around the old centre plus two tangent flanks up to the tip.
The result is ordinary, constrained sketch geometry:

- **Construction line centre → tip:** shows permanently in the sketch where "up" is.
- **Radius:** the circle's radius or diameter dimension moves to the arc together with its expression. Change the parameter and the whole teardrop follows.
- **Tip:** held by a length dimension with an expression that keeps the percentage visible, e.g. `hole_d / 2 + hole_d * 2.5 / 100` (or `hole_r + 2 * hole_r * 2.5 / 100` for a radius dimension). Edit the `2.5` there to change one hole afterwards; when the size changes the tip moves with it, without running the plugin again.

### Form fields

In the order the form shows them:

| Field | Default | Meaning |
|---|---|---|
| **Apply to all circles in sketch** (`apply_to_all`) | off | Off = only the selected sketch circles; on = all (non-construction) circles of the open sketch |
| **Tip above circle (% of Ø)** (`tip_extra_d`) | `2.5` | How far the tip rises above the circle, in percent of the diameter: the hole gets that much taller at the top |
| **Override: tip from centre** (`tip_height`) | empty | Empty = use **Tip above circle**. Set = replaces it with the distance from the centre (not from the circle) to the tip, in mm or as an expression with `r` = radius and `d` = diameter, e.g. `d/2 + 0.3 mm` or `d*sqrt(2)/2` (classic 45°) |
| **Tip direction** (`up`) | `world +Z (print up)` | Direction of the tip: `world +Z (print up)` = world +Z projected into the sketch plane (the usual print direction); `sketch +X`, `sketch -X`, `sketch +Y`, `sketch -Y` = the sketch's own axes |
| **Warn on horizontal sketch** (`warn_horizontal`) | on | Warn when Tip direction = `world +Z` finds no direction on a horizontal sketch (see below) |

Script/CLI only (not in the form): `tip_extra` (older form of `tip_extra_d`, in percent of the radius; `tip_extra_d` wins), `scope` (older form of `apply_to_all`: `"selected"` or `"all in sketch"`), `circles` (circle ids `"c1"` or `{id, sketch}`, empty = selection) and `sketch` (sketch id/name when no sketch is open).
There, `up` also takes an angle in degrees from sketch +X, counter-clockwise, e.g. `"300"` for a part printed at a tilt, and the short values `auto`, `+x`, `-x`, `+y`, `-y`. `overhang_angle` (degrees from the horizontal) builds the teardrop with an angle constraint instead of the height and takes precedence over `tip_extra_d`.

### Formulas

- Default: **h = r + d·p/100** with p = `tip_extra_d`, i.e. **h = 1.05·r** at 2.5 %. The hole is d·(1 + p/100) tall.
- The flanks touch the circle at the angle φ = acos(r/h) from "up" (at 2.5 %: φ ≈ 17.8°) and are inclined φ to the horizontal.
  So the tip only bridges a short chord of 2·r·sin φ (≈ 0.61·r) instead of the whole hole width.
- Area: r²·(π − φ) + r·h·sin φ; at 2.5 % that is only ≈ 0.3 % more than the circle.
- Classic with overhang angle α: h = r / cos(α), so h = r·√2 ≈ 1.414·r at 45°.

The sag is more of a fixed distance (one or two layer heights) than a fraction of the diameter.
For very large or very small holes an expression like `tip_height = d/2 + 0.3 mm` is often a better fit.

**Horizontal sketches:** the CAD orientation is not always the print orientation.
On a horizontal sketch, Tip direction = `world +Z (print up)` gives no direction, so the tip points to sketch +Y.
The plugin warns about it; with **Warn on horizontal sketch** = off it stays quiet.
If the part is printed in a different orientation than it is modelled, set Tip direction to a sketch axis.

Constraints that were attached to the circle (e.g. tangent to something) are lost; the plugin reports them as a warning.
It is best to convert the circle before extruding.

## Sacrificial Bridges

![The test block from the photos below, seen from below: counterbore Ø20, hole Ø10, a slot along X across the recess, then a square, each step 0.4 mm (the default settings)](docs/bridges.png)

A counterbore or nut trap that opens towards the print bed has a ceiling: the floor of the recess.
The small hole starts in that ceiling, so its first round perimeter would be printed over thin air.
Sacrificial bridges add a few thin steps above the floor so that every layer only bridges in straight lines:

1. **Slot** (one step deep): as wide as the hole, across the whole recess. The material on both sides bridges the recess.
2. **Square** (two steps deep): the hole's diameter on each side, turned 90° to the slot. Its sides bridge across the slot.
3. **Octagon** (three steps deep, optional): for large holes, so the hole starts on an octagon instead of a square.

The steps are cut into the material above the floor, so nothing has to be removed after printing: the hole is open as soon as the part leaves the bed.

In the [test print](#sacrificial-bridges-holes-in-the-ceiling-of-a-recess) without bridges the hole's perimeter
is printed in mid-air; with them every layer rests on straight lines of the layer below.
The test block is in [examples/](examples/): `sacrificial-bridges.sc` (SolidCraft design) and `sacrificial-bridges.3mf`.

### Usage

1. Model the recess and drill the hole through its floor (for example `solid.hole` with type counterbore, drilled from below, or a hexagon cut for a nut).
2. Select the **flat floor of the recess** (hold Shift for several).
3. Open **Plugins › 3D Printing Holes › Sacrificial Bridges…** (or **Model › Plugins › Sacrificial Bridges** in the ribbon) and press **Run**.

For each floor the plugin adds sketches `Bridges <n> slot`, `Bridges <n> square` (and `Bridges <n> octagon`) on the floor face
and one cut per sketch. The sketches hang on the floor's projected edges, so the bridges follow the hole and the recess when their
parameters change; the depths keep the expression from **Height of each step**.
The recess may have any outline (circle, hexagon, slot); the hole must be round. The plugin refuses a floor without a hole
and a recess too small for the square (its corners would cut into the wall).

With **nothing selected in an empty design**, the plugin builds an example: a 20 × 20 × 10 block with a counterbore drilled from below
(hole Ø `bridge_hole_d` = 3.4 mm, counterbore Ø `bridge_cb_d` = 6.5 mm, 3.3 mm deep; the design's own values if it has those parameters).

SolidCraft's own `solid.hole` has a `bridge` option for counterbores it drills itself (two steps, the slot along X).
The plugin works on any existing recess and adds the slot direction and the third step.

### Form fields

| Field | Default | Meaning |
|---|---|---|
| **Height of each step** (`bridge_height`) | `0.4 mm` | Thickness of each step: a whole number of print layers (e.g. 2 × 0.2 mm). A length or an expression, e.g. `2 * layer_h` |
| **Slot direction (deg)** (`slot_angle`) | `0` | Direction of the slot in degrees from world X, projected into the floor (world Y on a floor facing X) |
| **Third step (octagon)** (`third_step`) | off | Adds the octagon step for large holes |

Script/CLI only: `faces`, a list of points on floor faces (`[x, y, z]` or `{point, body, index}`), instead of the selection.

### Formulas

With hole radius r, step height h and the recess area A:

- Step 1 removes (S − πr²)·h, where S is the area of the strip of width 2r inside the recess (a circle of radius R: S = 2·(r·√(R² − r²) + R²·asin(r/R))).
- Step 2 removes (4r² − πr²)·h, step 3 (8·r²·tan 22.5° − πr²)·h.
- The square needs the recess wall at least r·√2 from the hole's centre.

## Install

Download `solidcraft-3d-printing-holes.zip` from the [latest release](../../releases/latest), or build it yourself (see below).

- **GUI:** *Plugins › Install plugin…* (or *Preferences › Plugins*) and choose the zip. An installed older version is replaced.
- **Manual:** copy the folder `solidcraft-3d-printing-holes/` from the zip to `%LOCALAPPDATA%\SolidCraft\plugins\solidcraft-3d-printing-holes\` and restart SolidCraft.

Without the GUI (script, MCP, agent chat, CLI) run it with `plugin.inspect` (returns the approval hash) followed by `plugin.run`:

```json
[{"command":"plugin.inspect","params":{"path":"dist/solidcraft-3d-printing-holes"}}]
[{"command":"plugin.run","params":{"path":"dist/solidcraft-3d-printing-holes","approval":"<hash>","entry":"teardrop","params":{}}}]
```

The menu entry and ribbon button need SolidCraft 0.42 or later.

## Build

Requirements (Windows):

- rustup; `rust-toolchain.toml` selects the `stable-x86_64-pc-windows-gnu` toolchain automatically, so no Visual Studio Build Tools are needed
- [wasm-tools](https://github.com/bytecodealliance/wasm-tools) on `PATH`
- [PowerShell 7](https://learn.microsoft.com/powershell/scripting/install/installing-powershell-on-windows) (`pwsh`) for the scripts

```powershell
pwsh .\scripts\build.ps1     # -> dist/solidcraft-3d-printing-holes/ and dist/solidcraft-3d-printing-holes.zip
cargo test                   # geometry and parser tests
node tests/e2e/run.mjs       # end-to-end against solidcraft-cli (headless)
```

Pushing a tag `v*` (e.g. `v0.1.0`) builds the zip on GitHub Actions and attaches it to a release
([.github/workflows/release.yml](.github/workflows/release.yml)). The tag must match the `version` in `plugin/plugin.json`.

## Layout

| File | Content |
|---|---|
| [src/geometry.rs](src/geometry.rs) | pure geometry: teardrop, projection of "up" and of the slot direction, bridge areas and outline distances |
| [src/teardrop.rs](src/teardrop.rs) | Teardrop: inputs, reading the circle, creating geometry and constraints via app commands |
| [src/bridges.rs](src/bridges.rs) | Sacrificial Bridges: inputs, reading the floor face, sketches and cuts per step |
| [src/util.rs](src/util.rs) | helpers shared by both entries |
| [src/lib.rs](src/lib.rs) | entry dispatch and WIT bindings (`craft:plugin@0.1.0`) |
| [wit/plugin.wit](wit/plugin.wit) | pinned copy of the SolidCraft plugin WIT |
| [plugin/plugin.json](plugin/plugin.json) | manifest: entries, input schemas, allowed commands |
| [scripts/cover.ps1](scripts/cover.ps1) | builds `docs/cover.png` (README's first picture, card image on the plugin list) |

## Inspiration

- Makers Muse: [video on YouTube](https://www.youtube.com/watch?v=j6508J94VsA)
- Slant 3D: [video on YouTube](https://www.youtube.com/watch?v=Bd7Yyn61XWQ)
- Joseph Willis, sacrificial bridges: [How to Design 3D Printed Bores Without Supports](https://www.youtube.com/watch?v=FAJZG9p4lwM)

## License

MIT, see [LICENSE](LICENSE).
