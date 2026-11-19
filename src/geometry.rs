//! Pure 2D geometry of a teardrop hole, in sketch coordinates. No host calls.
//!
//! A teardrop is a circle (centre `c`, radius `r`) whose top is replaced by two
//! tangent lines meeting in a tip on the "up" axis, at `d` from the centre. The plugin's
//! default is a low tip, `d = r * (1 + p/100)` with a few percent `p`; with an overhang
//! angle `alpha` (from the horizontal) instead, `d = r / cos(alpha)`: `r * sqrt(2)` for 45°.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec2 {
    pub x: f64,
    pub y: f64,
}

impl Vec2 {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
    pub fn add(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x + o.x, self.y + o.y)
    }
    pub fn scale(self, k: f64) -> Vec2 {
        Vec2::new(self.x * k, self.y * k)
    }
    pub fn len(self) -> f64 {
        self.x.hypot(self.y)
    }
    pub fn normalized(self) -> Option<Vec2> {
        let l = self.len();
        (l > 1e-12).then(|| self.scale(1.0 / l))
    }
    /// Rotated 90° counter-clockwise.
    pub fn left(self) -> Vec2 {
        Vec2::new(-self.y, self.x)
    }
    /// Angle from the sketch X axis in degrees, in [0, 360).
    pub fn angle_deg(self) -> f64 {
        let a = self.y.atan2(self.x).to_degrees();
        let a = if a < 0.0 { a + 360.0 } else { a };
        if a >= 360.0 - 1e-9 {
            0.0
        } else {
            a
        }
    }
}

/// Minimum tilt between the sketch plane and the horizontal (in sin) for `up` = world +Z.
/// Below that world +Z gives no usable direction in the sketch.
pub const MIN_AUTO_UP: f64 = 0.17; // ~10°

/// World +Z projected into a sketch plane, as a sketch-space unit vector; `None` when the
/// plane is (nearly) horizontal and the projection gives no direction.
pub fn auto_up(x_dir: [f64; 3], y_dir: [f64; 3]) -> Option<Vec2> {
    let v = Vec2::new(x_dir[2], y_dir[2]);
    if v.len() < MIN_AUTO_UP {
        return None;
    }
    v.normalized()
}

/// Parse an explicit `up` value: `+x`, `-x`, `+y`, `-y`, or an angle in degrees from sketch X.
pub fn parse_up(text: &str) -> Result<Vec2, String> {
    let t = text.trim().to_ascii_lowercase();
    let v = match t.as_str() {
        "+x" | "x" => Vec2::new(1.0, 0.0),
        "-x" => Vec2::new(-1.0, 0.0),
        "+y" | "y" => Vec2::new(0.0, 1.0),
        "-y" => Vec2::new(0.0, -1.0),
        _ => {
            let num = t.trim_end_matches("deg").trim_end_matches('°').trim();
            let a: f64 = num.parse().map_err(|_| {
                format!("`{text}` is not world +Z, a sketch axis (+X, -X, +Y, -Y) or an angle in degrees")
            })?;
            let r = a.to_radians();
            Vec2::new(r.cos(), r.sin())
        }
    };
    // Snap tiny components so axis directions stay exactly axis aligned.
    let snap = |c: f64| if c.abs() < 1e-12 { 0.0 } else { c };
    Ok(Vec2::new(snap(v.x), snap(v.y)))
}

/// How the tip is sized.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tip {
    /// Overhang angle from the horizontal, degrees (0 < a < 90).
    Angle(f64),
    /// Distance from the centre to the tip, mm (> r).
    Height(f64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Teardrop {
    /// Distance centre → (virtual) tip.
    pub tip_dist: f64,
    /// Half the angle the arc leaves open at the top, measured from `up` (= overhang angle).
    pub phi_deg: f64,
    /// Apex angle between the two flanks, degrees (= 180 - 2*overhang).
    pub apex_deg: f64,
    pub tip: Vec2,
    /// Tangent point on the left of `up` (counter-clockwise side): the arc's start.
    pub t_left: Vec2,
    /// Tangent point on the right of `up`: the arc's end (the arc runs CCW around the bottom).
    pub t_right: Vec2,
}

pub fn teardrop(center: Vec2, r: f64, up: Vec2, tip: Tip) -> Result<Teardrop, String> {
    if !(r.is_finite() && r > 0.0) {
        return Err(format!("the circle's radius must be positive (is {r})"));
    }
    let u = up.normalized().ok_or("`up` must not be a zero vector")?;
    let (tip_dist, phi) = match tip {
        Tip::Angle(a) => {
            if !(a.is_finite() && a > 0.0 && a < 90.0) {
                return Err(format!("overhang_angle must be between 0 and 90 degrees (is {a})"));
            }
            let a = a.to_radians();
            (r / a.cos(), a)
        }
        Tip::Height(h) => {
            if !(h.is_finite() && h > r * (1.0 + 1e-6)) {
                return Err(format!(
                    "the tip must lie above the circle: the override is measured from the centre, so {h:.4} mm must exceed the radius {r:.4} mm (e.g. d/2 + 0.3 mm)"
                ));
            }
            (h, (r / h).acos())
        }
    };
    let w = u.left();
    let at = |along: f64, side: f64| center.add(u.scale(along)).add(w.scale(side));
    let (s, c) = phi.sin_cos();
    let t_left = at(r * c, r * s);
    let t_right = at(r * c, -r * s);
    Ok(Teardrop {
        tip_dist,
        phi_deg: phi.to_degrees(),
        apex_deg: 180.0 - 2.0 * phi.to_degrees(),
        tip: at(tip_dist, 0.0),
        t_left,
        t_right,
    })
}

/// Area of the teardrop profile (for checks): bottom sector plus the kite.
pub fn area(r: f64, t: &Teardrop) -> f64 {
    let phi = t.phi_deg.to_radians();
    let sector = r * r * (std::f64::consts::PI - phi);
    // Two right triangles centre-tangent point-tip, legs r and L = d*sin(phi).
    let kite = r * t.tip_dist * phi.sin();
    sector + kite
}

// ---------------------------------------------------------------------------------------------
// Sacrificial bridges: a slot as wide as the hole across the recess, then a square, then
// (optionally) an octagon, each one layer step above the last.

/// A world direction projected into a sketch plane, as a sketch-space unit vector; `None`
/// when the direction is (nearly) normal to the plane.
pub fn in_plane_dir(x_dir: [f64; 3], y_dir: [f64; 3], world: [f64; 3]) -> Option<Vec2> {
    let dot = |a: [f64; 3]| a[0] * world[0] + a[1] * world[1] + a[2] * world[2];
    let v = Vec2::new(dot(x_dir), dot(y_dir));
    if v.len() < MIN_AUTO_UP {
        return None;
    }
    v.normalized()
}

/// Where the slot runs, as an angle in degrees in the sketch: world X projected into the
/// plane (world Y when the plane faces X), turned by `extra_deg` counter-clockwise. In [0, 180):
/// a slot has no sense of direction.
pub fn slot_angle(x_dir: [f64; 3], y_dir: [f64; 3], extra_deg: f64) -> f64 {
    let base = in_plane_dir(x_dir, y_dir, [1.0, 0.0, 0.0])
        .or_else(|| in_plane_dir(x_dir, y_dir, [0.0, 1.0, 0.0]))
        .unwrap_or(Vec2::new(1.0, 0.0));
    let a = (base.angle_deg() + extra_deg).rem_euclid(180.0);
    if a > 180.0 - 1e-9 || a.abs() < 1e-9 { 0.0 } else { a }
}

/// Distance from the centre to the corners of a regular polygon with `sides` sides drawn
/// around a circle of radius `r`.
pub fn polygon_clearance(r: f64, sides: u32) -> f64 {
    r / (std::f64::consts::PI / sides as f64).cos()
}

/// Area of a regular polygon with `sides` sides around a circle of radius `r`.
pub fn polygon_area(r: f64, sides: u32) -> f64 {
    sides as f64 * r * r * (std::f64::consts::PI / sides as f64).tan()
}

/// Area of the strip of width `2r` through the centre of a circle of radius `big_r` (> r).
pub fn strip_area(r: f64, big_r: f64) -> f64 {
    2.0 * (r * (big_r * big_r - r * r).sqrt() + big_r * big_r * (r / big_r).asin())
}

/// A curve of a recess outline, in sketch coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    Line(Vec2, Vec2),
    Circle(Vec2, f64),
    /// Centre, radius, start and end point; counter-clockwise from start to end.
    Arc(Vec2, f64, Vec2, Vec2),
}

fn sub(a: Vec2, b: Vec2) -> Vec2 {
    Vec2::new(a.x - b.x, a.y - b.y)
}

/// Nearest and farthest distance from `p` to a curve.
pub fn distance_range(p: Vec2, c: &Curve) -> (f64, f64) {
    match *c {
        Curve::Line(a, b) => {
            let ab = sub(b, a);
            let l2 = ab.x * ab.x + ab.y * ab.y;
            let t = if l2 > 0.0 {
                (((p.x - a.x) * ab.x + (p.y - a.y) * ab.y) / l2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let near = sub(p, a.add(ab.scale(t))).len();
            (near, sub(p, a).len().max(sub(p, b).len()))
        }
        Curve::Circle(c, r) => {
            let d = sub(p, c).len();
            ((d - r).abs(), d + r)
        }
        Curve::Arc(c, r, s, e) => {
            let ang = |v: Vec2| sub(v, c).angle_deg();
            let (a0, a1) = (ang(s), ang(e));
            let sweep = (a1 - a0).rem_euclid(360.0);
            let within = |a: f64| (a - a0).rem_euclid(360.0) <= sweep;
            let d = sub(p, c).len();
            let ends = [sub(p, s).len(), sub(p, e).len()];
            let mut near = ends[0].min(ends[1]);
            let mut far = ends[0].max(ends[1]);
            if d > 1e-12 {
                let toward = sub(p, c).angle_deg();
                if within(toward) {
                    near = near.min((d - r).abs());
                }
                if within((toward + 180.0) % 360.0) {
                    far = far.max(d + r);
                }
            } else {
                near = r;
                far = r;
            }
            (near, far)
        }
    }
}

/// Nearest and farthest distance from `p` to an outline made of `curves`.
pub fn outline_range(p: Vec2, curves: &[Curve]) -> Option<(f64, f64)> {
    curves.iter().map(|c| distance_range(p, c)).fold(None, |acc, (n, f)| match acc {
        None => Some((n, f)),
        Some((an, af)) => Some((an.min(n), af.max(f))),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_direction_follows_world_x() {
        // Floor of a recess opening downwards: sketch x = world X, y = world -Y.
        assert!(close(slot_angle([1.0, 0.0, 0.0], [0.0, -1.0, 0.0], 0.0), 0.0));
        assert!(close(slot_angle([1.0, 0.0, 0.0], [0.0, -1.0, 0.0], 90.0), 90.0));
        // World X runs along sketch -x: still angle 0 (a slot has no sense).
        assert!(close(slot_angle([-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 0.0), 0.0));
        assert!(close(slot_angle([-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 30.0), 30.0));
        // A YZ plane: world X is its normal, world Y (sketch +x) is used.
        assert!(close(slot_angle([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], 0.0), 0.0));
        // Sketch rotated: world X along sketch +y.
        assert!(close(slot_angle([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], 0.0), 90.0));
        assert!(close(slot_angle([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], -45.0), 135.0));
    }

    #[test]
    fn bridge_areas() {
        assert!(close(polygon_area(1.0, 4), 4.0));
        assert!(close(polygon_clearance(1.0, 4), 2f64.sqrt()));
        assert!((polygon_area(2.0, 8) - 8.0 * 4.0 * (std::f64::consts::PI / 8.0).tan()).abs() < 1e-12);
        // A strip as wide as the circle is the whole circle.
        assert!((strip_area(1.0, 1.0) - std::f64::consts::PI).abs() < 1e-12);
        // Probe in SolidCraft: r 1.7 in R 3.25.
        assert!((strip_area(1.7, 3.25) - 21.04616).abs() < 1e-4);
    }

    #[test]
    fn outline_distances() {
        let o = Vec2::new(0.0, 0.0);
        assert_eq!(outline_range(o, &[Curve::Circle(o, 3.0)]), Some((3.0, 3.0)));
        // A hexagon across flats 5.5: nearest 2.75, farthest 2.75 / cos 30°.
        let rv = 2.75 / (30f64).to_radians().cos();
        let pts: Vec<Vec2> = (0..6)
            .map(|i| {
                let a = (i as f64 * 60.0).to_radians();
                Vec2::new(rv * a.cos(), rv * a.sin())
            })
            .collect();
        let hex: Vec<Curve> = (0..6).map(|i| Curve::Line(pts[i], pts[(i + 1) % 6])).collect();
        let (n, f) = outline_range(o, &hex).unwrap();
        assert!(close(n, 2.75) && close(f, rv));
        // Half a circle (upper arc) plus its diameter, seen from below it.
        let arc = Curve::Arc(o, 2.0, Vec2::new(2.0, 0.0), Vec2::new(-2.0, 0.0));
        let p = Vec2::new(0.0, -1.0);
        let (n, f) = distance_range(p, &arc);
        assert!(close(n, 5f64.sqrt()) && close(f, 3.0));
        assert_eq!(outline_range(o, &[]), None);
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn classic_45_degrees() {
        let t = teardrop(Vec2::new(0.0, 0.0), 4.0, Vec2::new(0.0, 1.0), Tip::Angle(45.0)).unwrap();
        assert!(close(t.tip_dist, 4.0 * 2f64.sqrt()));
        assert!(close(t.apex_deg, 90.0));
        assert!(close(t.tip.y, 4.0 * 2f64.sqrt()) && close(t.tip.x, 0.0));
        let s = 4.0 / 2f64.sqrt();
        assert!(close(t.t_left.x, -s) && close(t.t_left.y, s));
        assert!(close(t.t_right.x, s) && close(t.t_right.y, s));
        // r²(3π/4 + 1)
        assert!(close(area(4.0, &t), 16.0 * (0.75 * std::f64::consts::PI + 1.0)));
    }

    #[test]
    fn up_down_in_sketch_matches_solidcraft_prototype() {
        // XZ plane: sketch y = world -Z, so up is -y. Centre (0,5), r 4: tip at y = 5 - 4√2.
        let up = auto_up([1.0, 0.0, 0.0], [0.0, 0.0, -1.0]).unwrap();
        assert_eq!(up, Vec2::new(0.0, -1.0));
        let t = teardrop(Vec2::new(0.0, 5.0), 4.0, up, Tip::Angle(45.0)).unwrap();
        assert!(close(t.tip.y, 5.0 - 4.0 * 2f64.sqrt()));
        // arc start (left of up = CCW of (0,-1) = +x side)
        assert!(t.t_left.x > 0.0 && t.t_right.x < 0.0);
        assert!((area(4.0, &t) - 53.69911184).abs() < 1e-6);
    }

    #[test]
    fn horizontal_plane_gives_no_direction() {
        assert!(auto_up([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]).is_none());
    }

    #[test]
    fn tilted_plane_projects_z() {
        let k = 0.5f64.sqrt();
        let up = auto_up([1.0, 0.0, 0.0], [0.0, k, k]).unwrap();
        assert!(close(up.x, 0.0) && close(up.y, 1.0));
    }

    #[test]
    fn explicit_up() {
        assert_eq!(parse_up("+x").unwrap(), Vec2::new(1.0, 0.0));
        assert_eq!(parse_up("-Y").unwrap(), Vec2::new(0.0, -1.0));
        assert_eq!(parse_up("90").unwrap(), Vec2::new(0.0, 1.0));
        assert_eq!(parse_up("180 deg").unwrap(), Vec2::new(-1.0, 0.0));
        assert!(parse_up("oben").is_err());
        assert!(close(Vec2::new(0.0, -1.0).angle_deg(), 270.0));
        assert!(close(Vec2::new(1.0, 0.0).angle_deg(), 0.0));
    }

    #[test]
    fn height_override() {
        let t = teardrop(Vec2::new(0.0, 0.0), 4.0, Vec2::new(0.0, 1.0), Tip::Height(8.0)).unwrap();
        assert!(close(t.phi_deg, 60.0)); // cos φ = r/h = 0.5
        assert!(close(t.apex_deg, 60.0));
        assert!(teardrop(Vec2::new(0.0, 0.0), 4.0, Vec2::new(0.0, 1.0), Tip::Height(4.0)).is_err());
    }


    #[test]
    fn bad_angles() {
        for a in [0.0, 90.0, -5.0, f64::NAN] {
            assert!(teardrop(Vec2::new(0.0, 0.0), 1.0, Vec2::new(0.0, 1.0), Tip::Angle(a)).is_err());
        }
    }
}
