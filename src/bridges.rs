//! Entry `sacrificial-bridges`: bridge layers above the floor of a recess (a counterbore or a nut
//! trap printed opening downwards), so the hole above it does not start in mid-air.
//!
//! For each selected floor face the plugin sketches on that face and cuts into the material:
//! 1. a slot as wide as the hole across the whole recess, one step (`bridge_height`) deep,
//! 2. a square around the hole, two steps deep,
//! 3. optionally an octagon around the hole, three steps deep.
//!
//! Each layer then only bridges straight across the opening below it. All sketches hang on
//! the edges projected from the face, so the bridges follow the hole and the recess when their
//! parameters change; the depths keep the expression given.

use serde_json::{json, Value};

use crate::geometry::{self, Curve, Vec2};
use crate::host::{Error, Host, Result};
use crate::util::{describe_selection, evaluate, first_created, num_fmt, operand, pt, solve, vec2, vec3};

const DEFAULT_HEIGHT: &str = "0.4 mm";
const ENTRY: &str = "sacrificial bridges";

#[derive(Debug, Clone, PartialEq)]
struct FaceRef {
    point: [f64; 3],
    /// Body and face index, as the selection reports them; `sketch.create` takes both or neither.
    body: Option<String>,
    index: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
struct Options {
    faces: Vec<FaceRef>,
    /// Height of each step, an expression.
    height: String,
    /// Slot direction from world X, degrees.
    slot_angle: f64,
    third_step: bool,
}

fn parse_face(v: &Value) -> Result<FaceRef> {
    let bad = || Error::input("faces", "each face is a point [x, y, z] on it, or {point, body}");
    match v {
        Value::Array(_) => Ok(FaceRef { point: vec3(Some(v)).ok_or_else(bad)?, body: None, index: None }),
        Value::Object(o) => Ok(FaceRef {
            point: vec3(o.get("point")).ok_or_else(bad)?,
            body: o.get("body").and_then(Value::as_str).map(String::from),
            index: o.get("index").and_then(Value::as_u64),
        }),
        _ => Err(bad()),
    }
}

fn parse_options(params: &Value) -> Result<Options> {
    if !params.is_object() && !params.is_null() {
        return Err(Error::input("params", "must be an object"));
    }
    let faces = match params.get("faces") {
        None | Some(Value::Null) => vec![],
        Some(Value::Array(a)) if a.first().is_some_and(Value::is_number) => vec![parse_face(&Value::Array(a.clone()))?],
        Some(Value::Array(a)) => a.iter().map(parse_face).collect::<Result<_>>()?,
        Some(v @ Value::Object(_)) => vec![parse_face(v)?],
        Some(_) => return Err(Error::input("faces", "must be a list of points on floor faces")),
    };
    let height = match params.get("bridge_height") {
        None | Some(Value::Null) => DEFAULT_HEIGHT.to_string(),
        Some(Value::Number(n)) => format!("{} mm", n),
        Some(Value::String(s)) if s.trim().is_empty() => DEFAULT_HEIGHT.to_string(),
        Some(Value::String(s)) => s.trim().to_string(),
        Some(_) => return Err(Error::input("bridge_height", "must be a length (mm) or an expression")),
    };
    let slot_angle = match params.get("slot_angle") {
        None | Some(Value::Null) => 0.0,
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(s)) if s.trim().is_empty() => 0.0,
        Some(Value::String(s)) => s
            .trim()
            .trim_end_matches("deg")
            .trim_end_matches('°')
            .trim()
            .parse()
            .map_err(|_| Error::input("slot_angle", "must be a number of degrees"))?,
        Some(_) => return Err(Error::input("slot_angle", "must be a number of degrees")),
    };
    if !slot_angle.is_finite() {
        return Err(Error::input("slot_angle", "must be a number of degrees"));
    }
    let third_step = match params.get("third_step") {
        None | Some(Value::Null) => false,
        Some(v) => v.as_bool().ok_or_else(|| Error::input("third_step", "must be true or false"))?,
    };
    Ok(Options { faces, height, slot_angle, third_step })
}

/// The floor faces from the selection. `None` when nothing at all is selected.
fn faces_from_selection(host: &mut dyn Host) -> Result<Option<Vec<FaceRef>>> {
    let sel = host.run("selection.get", &json!({"detail": true}))?;
    let items = sel.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
    if items.is_empty() {
        return Ok(None);
    }
    let mut faces = Vec::new();
    for it in &items {
        let kind = it.get("kind").or_else(|| it.get("type")).and_then(Value::as_str);
        if kind != Some("face") {
            continue;
        }
        if it.get("planar").and_then(Value::as_bool) == Some(false) {
            return Err(Error::input("faces", "the selected face is not flat: select the flat floor of the recess"));
        }
        let point = vec3(it.get("point")).ok_or_else(|| {
            Error::input("faces", "the selection reports no point on the face; click the face again")
        })?;
        faces.push(FaceRef {
            point,
            body: it.get("body").and_then(Value::as_str).map(String::from),
            index: it.get("index").and_then(Value::as_u64),
        });
    }
    if faces.is_empty() {
        return Err(Error::input(
            "faces",
            format!("no face selected ({}). Select the flat floor of the recess, then run", describe_selection(&items)),
        ));
    }
    Ok(Some(faces))
}

/// What the projected outline of a floor face says: the hole and the recess outline.
#[derive(Debug, Clone)]
struct Floor {
    hole: String,
    /// The hole's centre point id.
    center_id: String,
    center: Vec2,
    radius: f64,
    /// Every curve projected from the face (to make construction where they are in the way).
    projected: Vec<String>,
    /// The recess outline, for the distance checks; `None` when a curve could not be read.
    outline: Option<Vec<Curve>>,
}

fn curve_of(c: &Value) -> Option<Curve> {
    match c.get("type").and_then(Value::as_str)? {
        "line" => Some(Curve::Line(vec2(c.get("start_at"))?, vec2(c.get("end_at"))?)),
        "circle" => Some(Curve::Circle(vec2(c.get("center_at"))?, c.get("radius")?.as_f64()?)),
        "arc" => Some(Curve::Arc(
            vec2(c.get("center_at"))?,
            c.get("radius")?.as_f64()?,
            vec2(c.get("start_at"))?,
            vec2(c.get("end_at"))?,
        )),
        _ => None,
    }
}

fn read_floor(sk: &Value) -> Result<Floor> {
    let curves = sk.get("curves").and_then(Value::as_array).cloned().unwrap_or_default();
    let find = |id: &str| curves.iter().find(|c| c.get("id").and_then(Value::as_str) == Some(id));
    let projected: Vec<String> = curves
        .iter()
        .filter(|c| c.get("link").is_some_and(|l| !l.is_null()))
        .filter_map(|c| c.get("id").and_then(Value::as_str).map(String::from))
        .collect();
    let ids = |v: &Value| -> Vec<String> {
        v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
    };
    // The face is the profile with holes: its outer loop is the recess outline, its hole the bore.
    let profiles = sk.get("profiles").and_then(Value::as_array).cloned().unwrap_or_default();
    let floors: Vec<&Value> = profiles
        .iter()
        .filter(|p| p.get("holes").and_then(Value::as_array).is_some_and(|h| !h.is_empty()))
        .collect();
    let floor = match floors.as_slice() {
        [] => {
            return Err(Error::input(
                "faces",
                "the face has no hole in it: drill the hole through the floor of the recess first",
            ))
        }
        [f] => *f,
        _ => return Err(Error::input("faces", "the face has more than one outline with holes; select the floor of one recess")),
    };
    let holes: Vec<Vec<String>> = floor["holes"].as_array().unwrap().iter().map(ids).collect();
    let hole = match holes.as_slice() {
        [h] if h.len() == 1 => h[0].clone(),
        [_] => return Err(Error::input("faces", "the hole in the floor is not round")),
        _ => return Err(Error::input("faces", format!("the floor has {} holes; it takes exactly one", holes.len()))),
    };
    let hc = find(&hole).ok_or_else(|| Error::command("sketch.inspect", format!("no curve `{hole}`")))?;
    if hc.get("type").and_then(Value::as_str) != Some("circle") {
        return Err(Error::input("faces", "the hole in the floor is not round"));
    }
    let center_id = hc.get("center").and_then(Value::as_str).unwrap_or_default().to_string();
    if center_id.is_empty() {
        return Err(Error::command("sketch.inspect", "the hole has no centre point"));
    }
    let center = vec2(hc.get("center_at")).ok_or_else(|| Error::command("sketch.inspect", "the hole has no centre"))?;
    let radius = hc
        .get("radius")
        .and_then(Value::as_f64)
        .ok_or_else(|| Error::command("sketch.inspect", "the hole has no radius"))?;
    let outline = ids(floor.get("curves").unwrap_or(&Value::Null))
        .iter()
        .map(|id| find(id).and_then(curve_of))
        .collect::<Option<Vec<Curve>>>();
    Ok(Floor { hole, center_id, center, radius, projected, outline })
}

fn sketch_on(host: &mut dyn Host, face: &FaceRef, name: &str) -> Result<(Value, Value)> {
    let mut plane = json!({"face": face.point});
    if let (Some(b), Some(i)) = (&face.body, face.index) {
        plane["body"] = json!(b);
        plane["index"] = json!(i);
    }
    let r = host.run("sketch.create", &json!({"plane": plane, "name": name, "project_edges": true}))?;
    let id = r.get("sketch").cloned().ok_or_else(|| Error::command("sketch.create", "reported no sketch id"))?;
    let sk = host.run("sketch.inspect", &json!({}))?;
    Ok((id, sk))
}

/// Line angle for a dimension against sketch x: undirected, in [0, 180).
fn line_angle(a: f64) -> String {
    let a = a.rem_euclid(180.0);
    let a = if a > 180.0 - 1e-9 { 0.0 } else { a };
    format!("{} deg", num_fmt(a))
}

/// Stage 1: the slot, as wide as the hole and longer than the recess. The cut takes only the
/// region inside the projected recess outline.
fn draw_slot(host: &mut dyn Host, floor: &Floor, angle: f64, half_len: f64) -> Result<()> {
    host.run("sketch.construction", &json!({"curves": [floor.hole], "value": true}))?;
    let r = angle.to_radians();
    let u = Vec2::new(r.cos(), r.sin());
    let w = u.left();
    let c = floor.center;
    let at = |along: f64, side: f64| c.add(u.scale(along)).add(w.scale(side));
    let rr = floor.radius;
    let reply = host.run(
        "sketch.line",
        &json!({
            "points": [pt(at(-half_len, rr)), pt(at(half_len, rr)), pt(at(half_len, -rr)), pt(at(-half_len, -rr))],
            "closed": true, "infer": false, "connect": false,
        }),
    )?;
    let l = crate::util::created(&reply, "curves");
    if l.len() != 4 {
        return Err(Error::command("sketch.line", format!("expected the 4 sides of the slot, got {l:?}")));
    }
    let (side1, end1, side2, end2) = (&l[0], &l[1], &l[2], &l[3]);
    host.run("sketch.constraint.tangent", &json!({"a": side1, "b": floor.hole}))?;
    host.run("sketch.constraint.tangent", &json!({"a": side2, "b": floor.hole}))?;
    host.run("sketch.constraint.parallel", &json!({"a": side1, "b": side2}))?;
    host.run("sketch.constraint.perpendicular", &json!({"a": side1, "b": end1}))?;
    host.run("sketch.constraint.perpendicular", &json!({"a": side1, "b": end2}))?;
    host.run("sketch.dimension", &json!({"entities": [side1, "x"], "type": "angle", "value": line_angle(angle)}))?;
    let centre = &floor.center_id;
    let len = format!("{} mm", num_fmt(half_len));
    host.run("sketch.dimension", &json!({"entities": [centre, end1], "value": len}))?;
    host.run("sketch.dimension", &json!({"entities": [centre, end2], "value": len}))?;
    Ok(())
}

/// Stages 2 and 3: a regular polygon around the hole, its first side at `angle`.
fn draw_polygon(host: &mut dyn Host, floor: &Floor, sides: u32, angle: f64) -> Result<()> {
    if !floor.projected.is_empty() {
        host.run("sketch.construction", &json!({"curves": floor.projected, "value": true}))?;
    }
    let reply = host.run(
        "sketch.polygon.circumscribed",
        &json!({"center": pt(floor.center), "radius": floor.radius, "sides": sides, "angle": angle, "connect": false}),
    )?;
    let support = reply
        .get("support_circle")
        .and_then(Value::as_str)
        .map(String::from)
        .ok_or_else(|| Error::command("sketch.polygon.circumscribed", "reported no support circle"))?;
    let first = reply
        .get("curves")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(Value::as_str)
        .map(String::from)
        .map_or_else(|| first_created(&reply, "curves", "sketch.polygon.circumscribed"), Ok)?;
    // The support circle on the hole: concentric and equal, so the sides touch the hole.
    host.run("sketch.constraint.coincident", &json!({"a": floor.hole, "b": support}))?;
    // The tool puts the first corner at `angle + 180°/n`, so its first side runs at
    // `angle + 90° + 360°/n`: hold it there (the sides are then parallel to `angle`, mod 360°/n).
    let first_side = angle + 90.0 + 360.0 / sides as f64;
    host.run("sketch.dimension", &json!({"entities": [first, "x"], "type": "angle", "value": line_angle(first_side)}))?;
    Ok(())
}

fn finish_checked(host: &mut dyn Host, what: &str) -> Result<()> {
    let dof = solve(host, what)?;
    if let Some(d) = dof.filter(|d| *d > 0) {
        return Err(Error::command("sketch.solve", format!("{what} keeps {d} degrees of freedom")));
    }
    host.run("sketch.finish", &json!({}))?;
    Ok(())
}

fn cut(host: &mut dyn Host, sketch: &Value, name: &str, depth: &str, point: Option<Vec2>, body: Option<&str>) -> Result<()> {
    let mut p = json!({
        "sketch": sketch, "distance": depth, "direction": "negative", "operation": "cut", "name": name,
    });
    if let Some(at) = point {
        p["profiles"] = json!([{"point": pt(at)}]);
        p["exact_regions"] = json!(true);
    }
    if let Some(b) = body {
        p["targets"] = json!([b]);
    }
    let r = host.run("solid.extrude", &p)?;
    let changed = r.get("changed_bodies").and_then(Value::as_array).is_some_and(|a| !a.is_empty());
    if !changed {
        return Err(Error::command("solid.extrude", format!("`{name}` cut nothing: is the face the floor of a recess?")));
    }
    Ok(())
}

/// A base name `Bridges <n>` that no feature or sketch uses yet.
fn free_base(doc: &Value) -> String {
    let names: Vec<String> = ["timeline", "sketches"]
        .iter()
        .flat_map(|k| doc.get(*k).and_then(Value::as_array).cloned().unwrap_or_default())
        .filter_map(|f| f.get("name").and_then(Value::as_str).map(String::from))
        .collect();
    (1..)
        .map(|n| format!("Bridges {n}"))
        .find(|b| !names.iter().any(|n| n.starts_with(&format!("{b} "))))
        .unwrap()
}

fn bridge_face(host: &mut dyn Host, opts: &Options, face: &FaceRef, base: &str, step: f64) -> Result<Value> {
    let mut warnings: Vec<String> = Vec::new();
    // Stage 1 sketch. Every sketch is made before the first cut: the cut splits the floor face.
    let slot_name = format!("{base} slot");
    let (slot_sketch, sk) = sketch_on(host, face, &slot_name)?;
    let floor = read_floor(&sk)?;
    let plane = sk.get("plane");
    let (x, y) = (vec3(plane.and_then(|p| p.get("x_dir"))), vec3(plane.and_then(|p| p.get("y_dir"))));
    let (x, y) = x.zip(y).ok_or_else(|| Error::command("sketch.inspect", "the sketch reports no plane"))?;
    let angle = geometry::slot_angle(x, y, opts.slot_angle);
    let r = floor.radius;
    let sides_last = if opts.third_step { 8 } else { 4 };
    let reach = match floor.outline.as_deref().and_then(|o| geometry::outline_range(floor.center, o)) {
        Some((near, far)) => {
            let need = geometry::polygon_clearance(r, 4);
            if near < need * (1.0 + 1e-6) {
                return Err(Error::input(
                    "faces",
                    format!(
                        "the recess is too small for the bridges: the square around the Ø {} mm hole reaches {} mm from its centre, the recess wall comes to {} mm",
                        num_fmt(2.0 * r), num_fmt(need), num_fmt(near)
                    ),
                ));
            }
            far
        }
        None => {
            warnings.push("the recess outline has curves the plugin cannot measure; check that the square stays inside it".into());
            10.0 * r
        }
    };
    // Far past the recess, so the slot still crosses it when the recess grows.
    let half_len = 2.0 * reach + 10.0;
    draw_slot(host, &floor, angle, half_len)?;
    finish_checked(host, &format!("sketch `{slot_name}`"))?;

    let sq_name = format!("{base} square");
    let (sq_sketch, sk) = sketch_on(host, face, &sq_name)?;
    let f2 = read_floor(&sk)?;
    draw_polygon(host, &f2, 4, angle)?;
    finish_checked(host, &format!("sketch `{sq_name}`"))?;

    let oct = if opts.third_step {
        let name = format!("{base} octagon");
        let (id, sk) = sketch_on(host, face, &name)?;
        let f3 = read_floor(&sk)?;
        draw_polygon(host, &f3, 8, angle)?;
        finish_checked(host, &format!("sketch `{name}`"))?;
        Some((id, name))
    } else {
        None
    };

    let h = opts.height.clone();
    let body = face.body.as_deref();
    cut(host, &slot_sketch, &format!("{slot_name} cut"), &h, Some(floor.center), body)?;
    cut(host, &sq_sketch, &format!("{sq_name} cut"), &format!("2 * {}", operand(&h)), None, body)?;
    if let Some((id, name)) = &oct {
        cut(host, id, &format!("{name} cut"), &format!("3 * {}", operand(&h)), None, body)?;
    }
    Ok(json!({
        "face": face.point,
        "hole_diameter": 2.0 * r,
        "slot_angle_sketch": angle,
        "steps": if opts.third_step { 3 } else { 2 },
        "step_height": step,
        "polygon_sides": sides_last,
        "recess_reach": reach,
        "features": {
            "slot": slot_name, "square": sq_name, "octagon": oct.as_ref().map(|(_, n)| n.clone()),
        },
        "warnings": warnings,
    }))
}

/// Parameters of the example on an empty design.
const EX_HOLE: (&str, &str) = ("bridge_hole_d", "3.4 mm");
const EX_CB: (&str, &str) = ("bridge_cb_d", "6.5 mm");
const EX_DEPTH: f64 = 3.3;

/// On an empty design with nothing selected: a 20 × 20 × 10 block with a counterbore drilled from
/// below (Ø `bridge_hole_d`, counterbore Ø `bridge_cb_d`). Returns a point on its floor.
fn draw_example(host: &mut dyn Host) -> Result<FaceRef> {
    let mut vals = [0.0; 2];
    for (i, (name, default)) in [EX_HOLE, EX_CB].iter().enumerate() {
        let known = host.run("expr.evaluate", &json!({"expression": name, "kind": "length"}))?;
        if known.get("ok").and_then(Value::as_bool) != Some(true) {
            host.run(
                "parameters.add",
                &json!({"name": name, "expression": default, "comment": "Sacrificial bridges example"}),
            )?;
        }
        vals[i] = evaluate(host, name, name)?;
    }
    let [d, cb] = vals;
    if !(cb > d * 2f64.sqrt() && cb < 19.0) {
        return Err(Error::input(EX_CB.0, "the example counterbore must be wider than √2 × the hole and fit the 20 mm block"));
    }
    let r = host.run(
        "solid.box",
        &json!({"length": 20, "width": 20, "height": 10, "center": [0, 0, 5], "name": "Bridges example block"}),
    )?;
    let body = r
        .get("created_bodies")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(Value::as_str)
        .map(String::from);
    host.run(
        "solid.hole",
        &json!({
            "position": [0, 0, 0], "direction": [0, 0, 1], "diameter": EX_HOLE.0, "type": "counterbore",
            "cb_diameter": EX_CB.0, "cb_depth": format!("{} mm", num_fmt(EX_DEPTH)), "name": "Bridges example hole",
        }),
    )?;
    Ok(FaceRef { point: [(d + cb) / 4.0, 0.0, EX_DEPTH], body, index: None })
}

pub fn run(host: &mut dyn Host, params: &Value) -> Result<Value> {
    let opts = parse_options(params)?;
    let doc = host.run("document.inspect", &json!({"timeline": "summary", "bodies": "names", "measure": false}))?;
    if doc.get("active_sketch").is_some_and(|s| !s.is_null()) {
        return Err(Error::input("sketch", "a sketch is open: finish it, select the floor face of the recess, then run"));
    }
    let mut example = false;
    let faces = if !opts.faces.is_empty() {
        opts.faces.clone()
    } else {
        match faces_from_selection(host)? {
            Some(f) => f,
            None => {
                let has_bodies = doc.get("bodies").and_then(Value::as_array).is_some_and(|b| !b.is_empty());
                if has_bodies {
                    return Err(Error::input(
                        "faces",
                        "nothing is selected: select the flat floor of the recess (the face the hole starts from), then run",
                    ));
                }
                example = true;
                let f = draw_example(host)?;
                host.log(&format!(
                    "{ENTRY}: nothing selected in an empty design, so an example was built: a block with a counterbore from below (Ø `{}`, counterbore Ø `{}`)",
                    EX_HOLE.0, EX_CB.0
                ));
                vec![f]
            }
        }
    };
    let step = evaluate(host, "bridge_height", &opts.height)?;
    if !(step > 0.0) {
        return Err(Error::input("bridge_height", format!("`{}` must be more than 0", opts.height)));
    }
    let mut done = Vec::new();
    for face in &faces {
        let doc = host.run("document.inspect", &json!({"timeline": "summary", "bodies": false, "measure": false}))?;
        let base = free_base(&doc);
        let out = bridge_face(host, &opts, face, &base, step)?;
        for w in out["warnings"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            host.warn(&format!("{ENTRY}: {w}"));
        }
        host.log(&format!("{ENTRY}: {base} on the face at {:?}", face.point));
        done.push(out);
    }
    let mut out = json!({"bridged": done});
    if example {
        out["example"] = json!(true);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_defaults_and_form() {
        let o = parse_options(&json!({})).unwrap();
        assert_eq!(o, Options { faces: vec![], height: "0.4 mm".into(), slot_angle: 0.0, third_step: false });
        let form = json!({"bridge_height": "0.4 mm", "slot_angle": 0, "third_step": false});
        assert_eq!(parse_options(&form).unwrap(), o);
        let o = parse_options(&json!({"bridge_height": 0.3, "slot_angle": "90 deg", "third_step": true})).unwrap();
        assert_eq!((o.height.as_str(), o.slot_angle, o.third_step), ("0.3 mm", 90.0, true));
        assert_eq!(parse_options(&json!({"bridge_height": " "})).unwrap().height, "0.4 mm");
        assert!(parse_options(&json!({"slot_angle": "quer"})).is_err());
        assert!(parse_options(&json!({"third_step": "yes"})).is_err());
        assert!(parse_options(&json!({"bridge_height": true})).is_err());
    }

    #[test]
    fn faces_from_script() {
        let o = parse_options(&json!({"faces": [1, 2, 3]})).unwrap();
        assert_eq!(o.faces, vec![FaceRef { point: [1.0, 2.0, 3.0], body: None, index: None }]);
        let o = parse_options(&json!({"faces": [[1, 2, 3], {"point": [4, 5, 6], "body": "B", "index": 7}]})).unwrap();
        assert_eq!(o.faces[1], FaceRef { point: [4.0, 5.0, 6.0], body: Some("B".into()), index: Some(7) });
        assert!(parse_options(&json!({"faces": [[1, 2]]})).is_err());
        assert!(parse_options(&json!({"faces": "top"})).is_err());
    }

    #[test]
    fn angle_text() {
        assert_eq!(line_angle(0.0), "0 deg");
        assert_eq!(line_angle(200.0), "20 deg");
        assert_eq!(line_angle(-30.0), "150 deg");
    }

    #[test]
    fn base_names() {
        let doc = json!({"timeline": [{"name": "Bridges 1 slot cut"}, {"name": "Block"}], "sketches": [{"name": "Bridges 2 slot"}]});
        assert_eq!(free_base(&doc), "Bridges 3");
        assert_eq!(free_base(&json!({})), "Bridges 1");
    }

    fn probe_sketch() -> Value {
        // What sketch.inspect gave on the floor of a Ø 6.5 counterbore with a Ø 3.4 hole.
        json!({
            "curves": [
                {"id": "c1", "type": "circle", "center": "p1", "center_at": [0, 0], "radius": 3.25, "link": "j1"},
                {"id": "c2", "type": "circle", "center": "p1", "center_at": [0, 0], "radius": 1.7, "link": "j1"},
            ],
            "profiles": [
                {"curves": ["c1"], "holes": [["c2"]], "index": 0},
                {"curves": ["c2"], "holes": [], "index": 1},
            ],
        })
    }

    #[test]
    fn reads_the_floor() {
        let f = read_floor(&probe_sketch()).unwrap();
        assert_eq!((f.hole.as_str(), f.center_id.as_str()), ("c2", "p1"));
        assert_eq!(f.radius, 1.7);
        assert_eq!(f.projected, vec!["c1", "c2"]);
        assert_eq!(geometry::outline_range(f.center, f.outline.as_ref().unwrap()), Some((3.25, 3.25)));
        let mut no_hole = probe_sketch();
        no_hole["profiles"] = json!([{"curves": ["c1"], "holes": []}]);
        assert!(read_floor(&no_hole).unwrap_err().to_string_lossy().contains("no hole"));
        let mut two = probe_sketch();
        two["profiles"] = json!([{"curves": ["c1"], "holes": [["c2"], ["c3"]]}]);
        assert!(read_floor(&two).unwrap_err().to_string_lossy().contains("2 holes"));
        let mut square = probe_sketch();
        square["profiles"] = json!([{"curves": ["c1"], "holes": [["l1", "l2", "l3", "l4"]]}]);
        assert!(read_floor(&square).unwrap_err().to_string_lossy().contains("not round"));
    }

    trait Lossy {
        fn to_string_lossy(&self) -> String;
    }
    impl Lossy for Error {
        fn to_string_lossy(&self) -> String {
            format!("{self:?}")
        }
    }
}
