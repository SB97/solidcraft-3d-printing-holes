// End-to-end test of the built plugin against headless SolidCraft (solidcraft-cli run).
// Usage (from the repo root, after scripts/build.ps1):  node tests/e2e/run.mjs
// Each scenario: a 20 x 10 x 20 block standing on XY, a sketch on the XZ wall plane with a circle
// of radius hole_r, the plugin's teardrop, a 10 mm cut through the wall, then volume checks,
// also after changing hole_r (the teardrop must follow without re-running the plugin).

import { execFileSync } from "node:child_process";
import { mkdtempSync, writeFileSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const CLI = process.env.SOLIDCRAFT_CLI ?? "C:/Program Files/SolidCraft/solidcraft-cli.exe";
const PKG = "dist/solidcraft-3d-printing-holes";
const work = mkdtempSync(join(tmpdir(), "solidcraft-3d-printing-holes-e2e-"));

function run(steps, { allowErrors = false } = {}) {
  const script = join(work, "script.json");
  const out = join(work, "out.json");
  writeFileSync(script, JSON.stringify(steps, null, 1));
  const args = ["run", script, "--results", "--json-out", out];
  if (allowErrors) args.push("--allow-errors");
  try {
    execFileSync(CLI, args, { stdio: ["ignore", "pipe", "pipe"] });
  } catch (e) {
    return { error: (e.stderr?.toString() || e.stdout?.toString() || String(e)).trim() };
  }
  return { results: JSON.parse(readFileSync(out, "utf8")) };
}

const approval = (() => {
  const r = run([{ command: "plugin.inspect", params: { path: PKG } }]);
  if (r.error) throw new Error("plugin.inspect failed: " + r.error);
  const ins = r.results[0];
  if (!ins.within_host_limits) throw new Error("outside host limits: " + JSON.stringify(ins));
  return ins.approval;
})();

const PI = Math.PI;
const BLOCK = 20 * 10 * 20;
const DEPTH = 10;
const CZ = 10; // world Z of the hole centre

/** Area of the teardrop: phi from up to each tangent point, d = tip distance. */
function area(r, { phiDeg = 45, d } = {}) {
  const phi = (phiDeg * PI) / 180;
  d ??= r / Math.cos(phi);
  return r * r * (PI - phi) + r * d * Math.sin(phi);
}

function base({ select = true } = {}) {
  return [
    { command: "parameters.add", params: { name: "hole_r", expression: "4 mm" } },
    { command: "solid.box", params: { length: 20, width: 10, height: 20, corner: [-10, 0, 0], name: "Wall" } },
    { command: "sketch.create", params: { plane: "XZ" } },
    { command: "sketch.circle.center", params: { center: [0, -CZ], radius: "hole_r" } },
    { command: "sketch.dimension", params: { entities: ["c1.center", "origin"], type: "horizontal", value: 0 } },
    { command: "sketch.dimension", params: { entities: ["c1.center", "origin"], type: "vertical", value: CZ } },
    ...(select ? [{ command: "select.set", params: { items: [{ type: "sketch_curve", sketch: 2, id: "c1" }] } }] : []),
  ];
}

const plugin = (params, entry = "teardrop") => ({
  command: "plugin.run",
  params: { path: PKG, approval, entry, params },
});

const tail = (r2, extrude = {}) => [
  { command: "sketch.inspect", params: {} },
  { command: "sketch.finish", params: {} },
  { command: "solid.extrude", params: { distance: DEPTH, operation: "cut", profiles: "all", ...extrude } },
  { command: "inspect.measure", params: {} },
  { command: "parameters.change", params: { name: "hole_r", expression: `${r2} mm` } },
  { command: "inspect.measure", params: {} },
];

/** Every form field at its manifest default, as the generated dialog submits them. */
const FORM = { apply_to_all: false, up: "world +Z (print up)", warn_horizontal: true, tip_extra_d: 2.5, tip_height: "" };

/** A pointed tip at k * r: the flanks touch the circle at acos(1/k) from up. */
const low = (k) => (r) => area(r, { phiDeg: (Math.acos(1 / k) * 180) / PI, d: k * r });
const S30 = Math.sin(PI / 6), C30 = Math.cos(PI / 6);

const scenarios = [
  {
    name: "default: tip 2.5 % of the diameter above the circle, from selection, tip direction = world +Z",
    steps: [...base(), plugin({}), ...tail(6)],
    tipExpr: "hole_r + 2 * hole_r * 2.5 / 100",
    area: low(1.05),
    tipZ: (r) => CZ + 1.05 * r,
  },
  {
    name: "tip_extra_d 6 % (= 12 % of r)",
    steps: [...base(), plugin({ tip_extra_d: 6 }), ...tail(6)],
    area: low(1.12),
    tipZ: (r) => CZ + 1.12 * r,
  },
  {
    name: "older tip_extra 12 % of r (scripts)",
    steps: [...base(), plugin({ tip_extra: 12 }), ...tail(6)],
    area: low(1.12),
    tipZ: (r) => CZ + 1.12 * r,
  },
  {
    name: "explicit circle ids, overhang 50° (scripts)",
    steps: [...base({ select: false }), plugin({ circles: ["c1"], overhang_angle: 50 }), ...tail(6)],
    area: (r) => area(r, { phiDeg: 50 }),
    tipZ: (r) => CZ + r / Math.cos((50 * PI) / 180),
  },
  {
    name: "tip_height override 1.2*r",
    steps: [...base(), plugin({ tip_height: "1.2*r" }), ...tail(6)],
    area: low(1.2),
    tipZ: (r) => CZ + 1.2 * r,
  },
  {
    name: "tip_height override with d: 0.6*d",
    steps: [...base(), plugin({ tip_height: "0.6*d" }), ...tail(6)],
    area: low(1.2),
    tipZ: (r) => CZ + 1.2 * r,
  },
  {
    name: "oblique up: 300° in sketch = 30° off world +Z towards +X",
    steps: [...base(), plugin({ up: "300" }), ...tail(6)],
    area: low(1.05),
    tipZ: (r) => CZ + 1.05 * r * C30,
    tipX: (r) => 1.05 * r * S30,
  },
  {
    name: "classic 45° (overhang_angle)",
    steps: [...base(), plugin({ overhang_angle: 45 }), ...tail(6)],
    area: (r) => area(r),
    tipZ: (r) => CZ + r * Math.SQRT2,
  },
  {
    name: "form defaults (what the GUI dialog sends)",
    steps: [...base(), plugin(FORM), ...tail(6)],
    area: low(1.05),
    tipZ: (r) => CZ + 1.05 * r,
  },
  {
    name: "form: Apply to all circles in sketch, nothing selected",
    steps: [...base({ select: false }), plugin({ ...FORM, apply_to_all: true }), ...tail(6)],
    area: low(1.05),
    tipZ: (r) => CZ + 1.05 * r,
  },
  {
    // The GUI selects a circle of another sketch than the one being edited as an
    // external_sketch_curve: the plugin switches to the circle's sketch and back again.
    name: "circle in another sketch than the open one (external_sketch_curve)",
    steps: [
      ...base({ select: false }),
      { command: "sketch.finish", params: {} },
      { command: "sketch.create", params: { plane: "XZ" } },
      { command: "select.set", params: { items: [{ type: "external_sketch_curve", sketch: 2, id: "c1" }] } },
      plugin(FORM),
      { command: "document.inspect", params: { timeline: false, bodies: false, measure: false } },
      { command: "sketch.finish", params: {} },
      { command: "sketch.edit", params: { sketch: 2 } },
      ...tail(6, { sketch: 2 }),
    ],
    activeAfter: 3,
    area: low(1.05),
    tipZ: (r) => CZ + 1.05 * r,
  },
];

let failed = 0;
const check = (label, got, want, tol = 1e-3) => {
  const ok = Math.abs(got - want) <= tol * Math.max(1, Math.abs(want));
  if (!ok) failed++;
  console.log(`  ${ok ? "ok  " : "FAIL"} ${label}: ${got.toFixed(4)} (expected ${want.toFixed(4)})`);
};

for (const s of scenarios) {
  console.log(`\n# ${s.name}`);
  const r = run(s.steps);
  if (r.error) {
    failed++;
    console.log("  FAIL run: " + r.error.slice(0, 1500));
    continue;
  }
  const res = r.results;
  const n = s.steps.length;
  const pluginResult = res[s.steps.findIndex((x) => x.command === "plugin.run")];
  const conv = pluginResult.result.converted[0];
  if (s.activeAfter !== undefined) {
    const doc = res[s.steps.findIndex((x) => x.command === "plugin.run") + 1];
    const ok = doc.active_sketch === s.activeAfter;
    if (!ok) failed++;
    console.log(`  ${ok ? "ok  " : "FAIL"} sketch being edited afterwards: ${doc.active_sketch} (expected ${s.activeAfter})`);
  }
  if (conv.warnings.length) console.log("  warnings:", conv.warnings);
  if (s.tipExpr !== undefined) {
    const ok = conv.tip_expression === s.tipExpr;
    if (!ok) failed++;
    console.log(`  ${ok ? "ok  " : "FAIL"} tip expression: ${conv.tip_expression} (expected ${s.tipExpr})`);
  }
  const sk = res[n - 6];
  if (sk.dof !== 0) failed++;
  console.log(`  ${sk.dof === 0 ? "ok  " : "FAIL"} dof ${sk.dof}`);
  const upEnd = sk.points.find((p) => p.id === `${conv.up_line}.end`);
  check("up-line end world Z", upEnd.world[2], s.tipZ(4));
  check("up-line end world X", upEnd.world[0], s.tipX ? s.tipX(4) : 0);
  check("volume r=4", res[n - 3].total.volume_mm3, BLOCK - s.area(4) * DEPTH);
  check("volume r=6 (parametric)", res[n - 1].total.volume_mm3, BLOCK - s.area(6) * DEPTH);
}

// A horizontal sketch with tip direction = world +Z: no refusal, the tip goes to sketch +Y (here world +Y),
// with a warning unless warn_horizontal is off.
console.log("\n# horizontal sketch");
for (const [name, extra, wantWarning] of [
  ["XY sketch, tip direction = world +Z: warns", {}, true],
  ["XY sketch, tip direction = world +Z, warn_horizontal off: silent", { warn_horizontal: false }, false],
]) {
  const steps = [
    { command: "sketch.create", params: { plane: "XY" } },
    { command: "sketch.circle.center", params: { center: [0, 0], radius: 3 } },
    { command: "sketch.dimension", params: { entities: ["c1"], type: "radius", value: 3 } },
    plugin({ circles: ["c1"], ...extra }), // the centre snaps to the origin
    { command: "sketch.inspect", params: {} },
  ];
  const r = run(steps);
  if (r.error) {
    failed++;
    console.log(`  FAIL ${name}: ${r.error.split("\n")[0].slice(0, 300)}`);
    continue;
  }
  const conv = r.results[3].result.converted[0];
  const warned = conv.warnings.some((w) => w.includes("horizontal"));
  if (warned !== wantWarning) failed++;
  console.log(`  ${warned === wantWarning ? "ok  " : "FAIL"} ${name}: warnings ${JSON.stringify(conv.warnings)}`);
  const sk = r.results[4];
  if (sk.dof !== 0) failed++;
  console.log(`  ${sk.dof === 0 ? "ok  " : "FAIL"} dof ${sk.dof}`);
  const upEnd = sk.points.find((p) => p.id === `${conv.up_line}.end`);
  check("up-line end world Y", upEnd.world[1], 1.05 * 3);
}

// An empty design with nothing selected and no sketch open (as the plugin list's nightly test runs
// it, with params {}): the plugin draws an example hole of diameter hole_d on XZ at the origin,
// adding hole_d = 5 mm or using the design's own.
console.log("\n# example hole on an empty start");
for (const [name, pre, d] of [
  ["empty design, params {}", [], 5],
  ["design with its own hole_d = 8 mm", [{ command: "parameters.add", params: { name: "hole_d", expression: "8 mm" } }], 8],
]) {
  const steps = [
    ...pre,
    plugin({}),
    { command: "document.inspect", params: { timeline: false, bodies: false, measure: false } },
    { command: "sketch.edit", params: { sketch: "Teardrop" } },
    { command: "sketch.inspect", params: {} },
  ];
  const r = run(steps);
  if (r.error) {
    failed++;
    console.log(`  FAIL ${name}: ${r.error.split("\n")[0].slice(0, 300)}`);
    continue;
  }
  const res = r.results.slice(pre.length);
  const out = res[0].result;
  const ok = out.example === true && res[1].active_sketch == null;
  if (!ok) failed++;
  console.log(`  ${ok ? "ok  " : "FAIL"} ${name}: example drawn, sketch finished afterwards`);
  const conv = out.converted[0];
  if (conv.warnings.length) console.log("  warnings:", conv.warnings);
  const sk = res[3];
  if (sk.dof !== 0) failed++;
  console.log(`  ${sk.dof === 0 ? "ok  " : "FAIL"} dof ${sk.dof}`);
  check("radius", conv.radius, d / 2);
  const upEnd = sk.points.find((p) => p.id === `${conv.up_line}.end`);
  check("up-line end world Z", upEnd.world[2], 1.05 * (d / 2));
}

// Refusals: a tip below the circle.
console.log("\n# refusals");
for (const [name, steps, needle] of [
  ["tip_height below the radius", [...base(), plugin({ tip_height: "0.9*r" })], "tip must lie above"],
  ["tip_extra_d 0", [...base(), plugin({ tip_extra_d: 0 })], "tip_extra_d"],
  ["form, nothing selected", [...base({ select: false }), plugin(FORM)], "nothing is selected"],
]) {
  const r = run(steps);
  const ok = !!r.error && r.error.includes(needle);
  if (!ok) failed++;
  console.log(`  ${ok ? "ok  " : "FAIL"} ${name}: ${(r.error ?? "no error").split("\n")[0].slice(0, 300)}`);
}

// ---------------------------------------------------------------------------------------------
// Sacrificial bridges: a 20 x 20 x 10 block, a hole Ø hd drilled from below with a recess (a
// counterbore Ø cbd, or a hexagon nut trap) of depth CB at the bottom. The plugin cuts a slot
// (one step h deep), a square (two steps) and optionally an octagon (three steps) above the floor.
console.log("\n# sacrificial bridges");
const CB = 3.3;
const H = 0.4;
const bridges = (params) => plugin(params, "sacrificial-bridges");

/** Area of a convex polygon [[x,y]...]. */
const polyArea = (p) => Math.abs(p.reduce((a, [x, y], i) => { const [u, v] = p[(i + 1) % p.length]; return a + x * v - u * y; }, 0)) / 2;
/** Clip a convex polygon to the half plane n·p <= c. */
function clip(poly, [nx, ny], c) {
  const out = [];
  for (let i = 0; i < poly.length; i++) {
    const a = poly[i], b = poly[(i + 1) % poly.length];
    const da = nx * a[0] + ny * a[1] - c, db = nx * b[0] + ny * b[1] - c;
    if (da <= 0) out.push(a);
    if ((da < 0) !== (db < 0) && da !== db) { const t = da / (da - db); out.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]); }
  }
  return out;
}
/** Area of the strip |p·w| <= r (w perpendicular to the slot at angle deg) inside a polygon. */
function stripInPoly(poly, r, deg) {
  const a = (deg * PI) / 180, w = [-Math.sin(a), Math.cos(a)];
  return polyArea(clip(clip(poly, w, r), [-w[0], -w[1]], r));
}
const circlePoly = (R, n = 4096) => Array.from({ length: n }, (_, i) => [R * Math.cos((2 * PI * i) / n), R * Math.sin((2 * PI * i) / n)]);
/** Regular polygon with `sides` around a circle of radius `rin`, a flat's middle at `rot` degrees
 * (the polygon tool with angle a puts its first corner at a + 180°/n, so a flat's middle at a). */
const regular = (rin, sides, rot = 0) => {
  const rv = rin / Math.cos(PI / sides);
  return Array.from({ length: sides }, (_, i) => { const t = ((rot + 180 / sides + (360 * i) / sides) * PI) / 180; return [rv * Math.cos(t), rv * Math.sin(t)]; });
};
const stripCircle = (r, R) => 2 * (r * Math.sqrt(R * R - r * r) + R * R * Math.asin(r / R));

/** Volume after the bridges: recess area A, strip area S, steps 2 or 3. */
function bridgedVolume({ d, recessArea, strip, third = false, h = H }) {
  const r = d / 2, hole = PI * r * r;
  let v = 4000 - hole * (10 - CB) - recessArea * CB;
  v -= (strip - hole) * h; // step 1: the slot
  v -= (4 * r * r - hole) * h; // step 2: the square
  if (third) v -= (8 * r * r * Math.tan(PI / 8) - hole) * h;
  return v;
}

const roundBase = (hd = 3.4, cbd = 6.5) => [
  { command: "parameters.add", params: { name: "hd", expression: `${hd} mm` } },
  { command: "parameters.add", params: { name: "cbd", expression: `${cbd} mm` } },
  { command: "solid.box", params: { length: 20, width: 20, height: 10, center: [0, 0, 5], name: "Block" } },
  { command: "solid.hole", params: { position: [0, 0, 0], direction: [0, 0, 1], diameter: "hd", type: "counterbore", cb_diameter: "cbd", cb_depth: CB, name: "CB" } },
];
const floorPoint = (r, R) => [(r + R) / 2, 0, CB];
const selectFloor = (p) => ({ command: "select.set", params: { items: [{ type: "face", body: "Body1", point: p }] } });

// A hex nut trap (across flats 5.5 mm) cut from below, with a through hole Ø 3.4.
const HEX_AF = 5.5;
const hexBase = [
  { command: "parameters.add", params: { name: "hd", expression: "3.4 mm" } },
  { command: "solid.box", params: { length: 20, width: 20, height: 10, center: [0, 0, 5], name: "Block" } },
  { command: "solid.hole", params: { position: [0, 0, 0], direction: [0, 0, 1], diameter: "hd", name: "Hole" } },
  { command: "sketch.create", params: { plane: "XY", name: "Hex" } },
  { command: "sketch.polygon.circumscribed", params: { center: [0, 0], radius: HEX_AF / 2, sides: 6, angle: 0 } },
  { command: "sketch.finish", params: {} },
  { command: "solid.extrude", params: { sketch: "Hex", distance: CB, operation: "cut", name: "Nut trap" } },
];
const hexPoly = regular(HEX_AF / 2, 6); // flats left/right (x = ±2.75), as the polygon tool draws angle 0

const bridgeScenarios = [
  {
    name: "round counterbore, defaults (2 steps, slot along X)",
    steps: [...roundBase(), selectFloor(floorPoint(1.7, 3.25)), bridges({})],
    volume: bridgedVolume({ d: 3.4, recessArea: PI * 3.25 ** 2, strip: stripCircle(1.7, 3.25) }),
    after: { set: { hd: "4 mm", cbd: "8 mm" }, volume: bridgedVolume({ d: 4, recessArea: PI * 16, strip: stripCircle(2, 4) }) },
  },
  {
    name: "form defaults, third step (octagon), step 0.3 mm",
    steps: [...roundBase(), selectFloor(floorPoint(1.7, 3.25)), bridges({ bridge_height: "0.3 mm", slot_angle: 0, third_step: true })],
    volume: bridgedVolume({ d: 3.4, recessArea: PI * 3.25 ** 2, strip: stripCircle(1.7, 3.25), third: true, h: 0.3 }),
  },
  {
    name: "faces given by script, step as a parameter expression",
    steps: [...roundBase(), { command: "parameters.add", params: { name: "layer_h", expression: "0.2 mm" } },
      bridges({ faces: [floorPoint(1.7, 3.25)], bridge_height: "2 * layer_h" })],
    volume: bridgedVolume({ d: 3.4, recessArea: PI * 3.25 ** 2, strip: stripCircle(1.7, 3.25) }),
    after: { set: { layer_h: "0.3 mm" }, volume: bridgedVolume({ d: 3.4, recessArea: PI * 3.25 ** 2, strip: stripCircle(1.7, 3.25), h: 0.6 }) },
  },
  {
    name: "hex nut trap, slot along X (across the flats)",
    steps: [...hexBase, selectFloor([2.4, 0, CB]), bridges({})],
    volume: bridgedVolume({ d: 3.4, recessArea: polyArea(hexPoly), strip: stripInPoly(hexPoly, 1.7, 0) }),
  },
  {
    name: "hex nut trap, slot_angle 90 (across the corners)",
    steps: [...hexBase, selectFloor([2.4, 0, CB]), bridges({ slot_angle: 90 })],
    volume: bridgedVolume({ d: 3.4, recessArea: polyArea(hexPoly), strip: stripInPoly(hexPoly, 1.7, 90) }),
  },
  {
    name: "hex nut trap, slot_angle 30, octagon",
    steps: [...hexBase, selectFloor([2.4, 0, CB]), bridges({ slot_angle: 30, third_step: true })],
    volume: bridgedVolume({ d: 3.4, recessArea: polyArea(hexPoly), strip: stripInPoly(hexPoly, 1.7, 30), third: true }),
    // The square must turn with the slot (its volume does not show it): read the sketches.
    sides: 30,
  },
];

/** Undirected angle of a sketch line, degrees in [0, 180). */
const lineDeg = (sk, id) => {
  const l = sk.curves.find((c) => c.id === id);
  const a = (Math.atan2(l.end_at[1] - l.start_at[1], l.end_at[0] - l.start_at[0]) * 180) / PI;
  return ((a % 180) + 180) % 180;
};
const modDiff = (a, b, m) => { const d = (((a - b) % m) + m) % m; return Math.min(d, m - d); };

for (const s of bridgeScenarios) {
  console.log(`\n## ${s.name}`);
  const extra = [{ command: "inspect.measure", params: {} }];
  if (s.after) {
    for (const [name, expression] of Object.entries(s.after.set)) extra.push({ command: "parameters.change", params: { name, expression } });
    extra.push({ command: "inspect.measure", params: {} });
  }
  const names = ["Bridges 1 slot", "Bridges 1 square", ...(s.steps.at(-1).params.params.third_step ? ["Bridges 1 octagon"] : [])];
  const sketchSteps = names.flatMap((n) => [
    { command: "sketch.edit", params: { sketch: n } },
    { command: "sketch.inspect", params: {} },
    { command: "sketch.finish", params: {} },
  ]);
  const steps = [...s.steps, ...extra, ...sketchSteps];
  const r = run(steps);
  if (r.error) {
    failed++;
    console.log("  FAIL run: " + r.error.slice(0, 1500));
    continue;
  }
  const res = r.results;
  const out = res[s.steps.length - 1].result.bridged[0];
  if (out.warnings.length) console.log("  warnings:", out.warnings);
  check("volume", res[s.steps.length].total.volume_mm3, s.volume, 1e-5);
  if (s.after) check(`volume after ${JSON.stringify(s.after.set)} (parametric)`, res[s.steps.length + extra.length - 1].total.volume_mm3, s.after.volume, 1e-5);
  const sketches = names.map((_, i) => res[s.steps.length + extra.length + 3 * i + 1]);
  sketches.forEach((sk, i) => {
    const ok = sk.dof === 0;
    if (!ok) failed++;
    console.log(`  ${ok ? "ok  " : "FAIL"} sketch ${names[i]}: dof ${sk.dof}`);
  });
  if (s.sides !== undefined) {
    const slot = sketches[0], sq = sketches[1];
    const slotLine = slot.curves.find((c) => c.type === "line" && !c.construction && !c.link);
    const sqLine = sq.curves.find((c) => c.type === "line" && !c.construction && !c.link);
    const a = lineDeg(slot, slotLine.id), b = lineDeg(sq, sqLine.id);
    const ok = Math.abs(a - s.sides) < 1e-6 && modDiff(a, b, 90) < 1e-6;
    if (!ok) failed++;
    console.log(`  ${ok ? "ok  " : "FAIL"} slot at ${a.toFixed(4)}°, square side at ${b.toFixed(4)}° (expected ${s.sides}° mod 90)`);
    if (sketches[2]) {
      const oct = sketches[2];
      const c = lineDeg(oct, oct.curves.find((x) => x.type === "line" && !x.construction && !x.link).id);
      const ok8 = modDiff(a, c, 45) < 1e-6;
      if (!ok8) failed++;
      console.log(`  ${ok8 ? "ok  " : "FAIL"} octagon side at ${c.toFixed(4)}° (expected ${s.sides}° mod 45)`);
    }
  }
}

// Empty design with params {} (the plugin list's nightly test): an example block with a counterbore.
{
  console.log("\n## sacrificial bridges: example on an empty design");
  const r = run([bridges({}), { command: "inspect.measure", params: {} }, { command: "document.inspect", params: { timeline: "summary", bodies: false, measure: false } }]);
  if (r.error) {
    failed++;
    console.log("  FAIL run: " + r.error.slice(0, 1500));
  } else {
    const out = r.results[0].result;
    const ok = out.example === true && r.results[2].active_sketch == null;
    if (!ok) failed++;
    console.log(`  ${ok ? "ok  " : "FAIL"} example built, no sketch left open`);
    check("volume", r.results[1].total.volume_mm3, bridgedVolume({ d: 3.4, recessArea: PI * 3.25 ** 2, strip: stripCircle(1.7, 3.25) }), 1e-5);
  }
}

console.log("\n## sacrificial bridges: refusals");
for (const [name, steps, needle] of [
  ["face without a hole", [{ command: "solid.box", params: { length: 20, width: 20, height: 10, center: [0, 0, 5] } }, selectFloor([5, 5, 0]), bridges({})], "no hole"],
  ["recess too small for the square", [...roundBase(3.4, 4.5), selectFloor(floorPoint(1.7, 2.25)), bridges({})], "too small"],
  ["a sketch is open", [...roundBase(), selectFloor(floorPoint(1.7, 3.25)), { command: "sketch.create", params: { plane: "XY" } }, bridges({})], "sketch is open"],
  ["nothing selected in a design with bodies", [...roundBase(), bridges({})], "nothing is selected"],
  ["bridge_height 0", [...roundBase(), selectFloor(floorPoint(1.7, 3.25)), bridges({ bridge_height: "0 mm" })], "more than 0"],
]) {
  const r = run(steps);
  const ok = !!r.error && r.error.includes(needle);
  if (!ok) failed++;
  console.log(`  ${ok ? "ok  " : "FAIL"} ${name}: ${(r.error ?? "no error").split("\n")[0].slice(0, 300)}`);
}

console.log(failed ? `\n${failed} check(s) FAILED` : "\nall checks passed");
process.exit(failed ? 1 : 0);
