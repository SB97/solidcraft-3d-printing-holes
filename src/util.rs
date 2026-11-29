//! Small helpers shared by the entries: number formatting, reading command replies.

use serde_json::{json, Value};

use crate::geometry::Vec2;
use crate::host::{Error, Host, Result};

/// `e` as an operand: bare when it is a single name or number (`hole_r`, `23`, `8 mm`),
/// otherwise in parentheses.
pub fn operand(e: &str) -> String {
    let e = e.trim();
    if !e.is_empty() && !e.contains(|c: char| "+-*/^(),".contains(c)) {
        e.to_string()
    } else {
        format!("({e})")
    }
}

/// A number without trailing zeros (and never `-0`).
pub fn num_fmt(v: f64) -> String {
    let s = format!("{:.9}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

pub fn pt(v: Vec2) -> Value {
    json!([v.x, v.y])
}

/// The ids a sketch command reports under `created.<kind>`.
pub fn created(reply: &Value, kind: &str) -> Vec<String> {
    reply
        .pointer(&format!("/created/{kind}"))
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default()
}

pub fn first_created(reply: &Value, kind: &str, command: &str) -> Result<String> {
    created(reply, kind)
        .into_iter()
        .next()
        .ok_or_else(|| Error::command(command, format!("created no {kind}")))
}

pub fn vec3(v: Option<&Value>) -> Option<[f64; 3]> {
    let a = v?.as_array()?;
    Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?, a.get(2)?.as_f64()?])
}

pub fn vec2(v: Option<&Value>) -> Option<Vec2> {
    let a = v?.as_array()?;
    Some(Vec2::new(a.first()?.as_f64()?, a.get(1)?.as_f64()?))
}

/// Evaluate a length expression in the design; an error names `field`.
pub fn evaluate(host: &mut dyn Host, field: &str, expr: &str) -> Result<f64> {
    let r = host.run("expr.evaluate", &json!({"expression": expr, "kind": "length"}))?;
    if r.get("ok").and_then(Value::as_bool) != Some(true) {
        let why = r.get("error").and_then(Value::as_str).unwrap_or("does not evaluate");
        return Err(Error::input(field, format!("`{expr}`: {why}")));
    }
    r.get("value")
        .and_then(Value::as_f64)
        .ok_or_else(|| Error::input(field, format!("`{expr}` has no value")))
}

/// Check that the active sketch solves; returns its dof.
pub fn solve(host: &mut dyn Host, what: &str) -> Result<Option<u64>> {
    let s = host.run("sketch.solve", &json!({}))?;
    let status = s.get("status").and_then(Value::as_str).unwrap_or("");
    let failing = s.get("failing").and_then(Value::as_array).map(|a| a.len()).unwrap_or(0);
    if status != "solved" || failing > 0 {
        return Err(Error::command("sketch.solve", format!("{what} does not solve: {s}")));
    }
    Ok(s.get("dof").and_then(Value::as_u64))
}

/// What a selection holds, for error messages: "nothing is selected" or "the selection holds 2: face, ...".
pub fn describe_selection(items: &[Value]) -> String {
    if items.is_empty() {
        return "nothing is selected".to_string();
    }
    let kinds: Vec<String> = items
        .iter()
        .take(5)
        .map(|it| {
            let kind = it.get("kind").or_else(|| it.get("type")).and_then(Value::as_str).unwrap_or("?");
            match it.get("entity").and_then(Value::as_str) {
                Some(e) => format!("{kind} ({e})"),
                None => kind.to_string(),
            }
        })
        .collect();
    format!("the selection holds {}: {}", items.len(), kinds.join(", "))
}
