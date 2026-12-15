//! Mission patterns (drone/mission-patterns spec): the serpentine survey grid
//! over a polygon with holes, the image count that uses the same sweep
//! (photogrammetry "Image count and survey size"), corridor lines that follow
//! a centerline, and orbits with camera heading and gimbal pitch.
//!
//! Geometry is planned on a transverse Mercator plane centered on the area
//! (Krüger series, k0 = 1): conformal, with scale error under 1e-7 within a few
//! kilometers of the center, and mapped back to latitude and longitude.

use geographiclib_rs::{DirectGeodesic, Geodesic, InverseGeodesic};
use gp_base::ErrorCode;
use gp_base::display;
use gp_base::error::{ToolError, Warning};
use gp_base::json::Json;
use gp_base::tool::{
    Assumption, Ctx, Example, Field, Kind, Layer, Precision, Q, Reference, Related, ToolDef,
};
use gp_base::units::{self, Quantity as QT};
use gp_geo::tm::Tm;
use libm::{atan, atan2, cos, hypot, sin};

const WGS84_A: f64 = 6_378_137.0;
const WGS84_F: f64 = 1.0 / 298.257_223_563;

const PIX4D: Reference = Reference {
    title: "Elements of Photogrammetry with Applications in GIS",
    issuer: "Wolf, P. R., Dewitt, B. A., and Wilkinson, B. E., McGraw-Hill",
    year: 2014,
    edition: "4th edition",
    locator: "Chapter 18 (flight planning: flight lines, photo spacing, number of photos)",
    url: "https://www.mheducation.com/highered/product/elements-photogrammetry-applications-gis-wolf-dewitt/9780071761123.html",
};
const PSU_FLIGHT_ROUTE: Reference = Reference {
    title: "GEOG 892: Geospatial Applications of Unmanned Aerial Systems",
    issuer: "Abdullah, Q., Penn State College of Earth and Mineral Sciences",
    year: 2026,
    edition: "online course text, retrieved 2026-09-23",
    locator: "Lesson 4, Designing a Flight Route (number of flight lines; number of images)",
    url: "https://courses.ems.psu.edu/geog892/node/658",
};
pub(crate) const KARNEY: Reference = Reference {
    title: "Algorithms for geodesics",
    issuer: "Karney, C. F. F., Journal of Geodesy",
    year: 2013,
    edition: "Vol. 87, No. 1",
    locator: "pp. 43-55 (direct and inverse geodesic problems)",
    url: "https://doi.org/10.1007/s00190-012-0578-z",
};
const MISSION_PATTERNS_SPEC: Reference = Reference {
    title: "GeoPrims mission-patterns specification",
    issuer: "GeoPrims",
    year: 2026,
    edition: "repository specification, accessed 2026-10-12",
    locator: "Orbit and point of interest",
    url: "https://github.com/clay-good/geoprims/blob/main/openspec/changes/add-drone-suite/specs/drone/mission-patterns/spec.md",
};

/// The local plane: TM centered at (lat0, lon0).
pub struct Plane {
    tm: Tm,
    lat0: f64,
    lon0: f64,
    y0: f64,
}

impl Plane {
    pub fn new(lat0: f64, lon0: f64) -> Plane {
        let tm = Tm::new(WGS84_A, WGS84_F, 1.0);
        let (_, y0, _, _) = tm.forward(lat0, 0.0);
        Plane { tm, lat0, lon0, y0 }
    }

    /// (x east, y north) in meters.
    pub fn fwd(&self, lat: f64, lon: f64) -> (f64, f64) {
        let dl = (lon - self.lon0 + 540.0).rem_euclid(360.0) - 180.0;
        let (x, y, _, _) = self.tm.forward(lat, dl);
        (x, y - self.y0)
    }

    pub fn inv(&self, x: f64, y: f64) -> (f64, f64) {
        let (lat, dl) = self.tm.inverse(x, y + self.y0);
        let lon = (self.lon0 + dl + 540.0).rem_euclid(360.0) - 180.0;
        (lat, lon)
    }

    pub fn center(&self) -> (f64, f64) {
        (self.lat0, self.lon0)
    }
}

pub(crate) type P = (f64, f64);
/// The plane, the outer ring, and the holes.
pub(crate) type Polygon = (Plane, Vec<P>, Vec<Vec<P>>);

fn rot(p: P, a: f64) -> P {
    (p.0 * cos(a) - p.1 * sin(a), p.0 * sin(a) + p.1 * cos(a))
}

fn cross(o: P, a: P, b: P) -> f64 {
    (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
}

/// Convex hull (Andrew's monotone chain), counterclockwise.
pub fn hull(pts: &[P]) -> Vec<P> {
    let mut p: Vec<P> = pts.to_vec();
    p.sort_by(|a, b| a.partial_cmp(b).expect("finite"));
    p.dedup();
    if p.len() < 3 {
        return p;
    }
    let mut lower: Vec<P> = Vec::new();
    for &q in &p {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], q) <= 0.0 {
            lower.pop();
        }
        lower.push(q);
    }
    let mut upper: Vec<P> = Vec::new();
    for &q in p.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], q) <= 0.0 {
            upper.pop();
        }
        upper.push(q);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// The line direction (radians, math angle from +x) that gives the fewest
/// lines: parallel to the hull edge with the smallest width.
pub fn min_width_angle(outer: &[P]) -> f64 {
    let h = hull(outer);
    let mut best = (f64::INFINITY, 0.0);
    for i in 0..h.len() {
        let (a, b) = (h[i], h[(i + 1) % h.len()]);
        let len = hypot(b.0 - a.0, b.1 - a.1);
        if len == 0.0 {
            continue;
        }
        let w = h
            .iter()
            .map(|&q| cross(a, b, q).abs() / len)
            .fold(0.0, f64::max);
        if w < best.0 - 1e-9 {
            best = (w, atan2(b.1 - a.1, b.0 - a.0));
        }
    }
    best.1
}

/// Buffered convex hull of a hole: the hole's points pushed out by `buf` in 16 directions.
fn buffered(hole: &[P], buf: f64) -> Vec<P> {
    let mut pts = Vec::with_capacity(hole.len() * 16);
    for &p in hole {
        for k in 0..16 {
            let a = k as f64 * core::f64::consts::PI / 8.0;
            // Circumscribe the circle so the polygon contains every point within buf.
            let r = buf / cos(core::f64::consts::PI / 16.0);
            pts.push((p.0 + r * cos(a), p.1 + r * sin(a)));
        }
    }
    hull(&pts)
}

/// x-intervals where the horizontal line y = `y` is inside `rings` (even-odd).
fn intervals(rings: &[Vec<P>], y: f64) -> Vec<(f64, f64)> {
    let mut xs = Vec::new();
    for r in rings {
        for i in 0..r.len() {
            let (a, b) = (r[i], r[(i + 1) % r.len()]);
            if (a.1 > y) != (b.1 > y) {
                xs.push(a.0 + (y - a.1) * (b.0 - a.0) / (b.1 - a.1));
            }
        }
    }
    xs.sort_by(|a, b| a.partial_cmp(b).expect("finite"));
    xs.chunks(2)
        .filter(|c| c.len() == 2 && c[1] > c[0])
        .map(|c| (c[0], c[1]))
        .collect()
}

/// The swept lines: for each line (in the rotated frame), its y and inside intervals.
pub struct Sweep {
    pub angle: f64,
    pub lines: Vec<(f64, Vec<(f64, f64)>)>,
    pub obstacles: Vec<Vec<P>>,
}

/// Slack on a count of spacings, so plane round-off and the slight tilt of a
/// block's ends on the plane (millimeters) do not add a line or a photo: a
/// 1,000 m extent at 100 m spacing is 10 spacings, not 11. It lets a spacing
/// run over by at most 0.01% of itself.
const SLACK: f64 = 1e-4;

/// The x-intervals of `outer` anywhere in the strip `lo..=hi` (lo ≤ hi, both
/// inside the ring's extent): the union of its intervals at the strip's edges
/// and just either side of every corner inside it, where the extent turns.
fn strip(outer: &[P], lo: f64, hi: f64, eps: f64) -> Vec<(f64, f64)> {
    let ring = [outer.to_vec()];
    let mut ys = vec![lo, hi];
    for q in outer {
        if q.1 > lo && q.1 < hi {
            ys.push((q.1 - eps).max(lo));
            ys.push((q.1 + eps).min(hi));
        }
    }
    let mut all: Vec<(f64, f64)> = ys.iter().flat_map(|&y| intervals(&ring, y)).collect();
    all.sort_by(|a, b| a.partial_cmp(b).expect("finite"));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (a, b) in all {
        match out.last_mut() {
            Some(last) if a <= last.1 => last.1 = last.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out
}

/// `iv` minus the intervals in `cut`.
fn subtract(iv: Vec<(f64, f64)>, cut: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut out = iv;
    for &(c, d) in cut {
        out = out
            .into_iter()
            .flat_map(|(a, b)| {
                if d <= a || c >= b {
                    vec![(a, b)]
                } else {
                    [(a, c), (d, b)]
                        .into_iter()
                        .filter(|(x, y)| y > x)
                        .collect()
                }
            })
            .collect();
    }
    out
}

/// Sweeps lines at `spacing` over the outer ring minus buffered holes, lines at
/// `angle` (radians from +x). Published flight planning puts the first and last
/// lines on the edges, so the lines are ⌈width / spacing⌉ + 1, centered: they
/// reach the edges or just past them. Each line covers its strip, half a
/// spacing to either side, so it runs across the area's full extent in that
/// strip (a line on or past an edge flies the extent along that edge), and is
/// cut where it would cross a buffered hole.
pub fn sweep(outer: &[P], holes: &[Vec<P>], angle: f64, spacing: f64, buffer: f64) -> Sweep {
    let obstacles: Vec<Vec<P>> = holes.iter().map(|h| buffered(h, buffer)).collect();
    let r = |p: &P| rot(*p, -angle);
    let ring: Vec<P> = outer.iter().map(r).collect();
    let cuts: Vec<Vec<P>> = obstacles
        .iter()
        .map(|h| h.iter().map(r).collect::<Vec<_>>())
        .collect();
    let (ymin, ymax) = ring
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p.1), hi.max(p.1))
        });
    let n = ((ymax - ymin) / spacing - SLACK).ceil().max(0.0) as usize + 1;
    // Center the lines on the extent: n lines span (n - 1)·spacing ≥ the extent.
    let first = ymin + ((ymax - ymin) - (n as f64 - 1.0) * spacing) / 2.0;
    let eps = 1e-9 * (ymax - ymin).max(1.0);
    let (inner_lo, inner_hi) = (ymin + eps, (ymax - eps).max(ymin + eps));
    let lines = (0..n)
        .map(|k| {
            let y = first + k as f64 * spacing;
            let lo = (y - spacing / 2.0).clamp(inner_lo, inner_hi);
            let hi = (y + spacing / 2.0).clamp(inner_lo, inner_hi);
            let cut: Vec<(f64, f64)> = cuts
                .iter()
                .flat_map(|c| intervals(core::slice::from_ref(c), y))
                .collect();
            (y, subtract(strip(&ring, lo, hi, eps), &cut))
        })
        .filter(|(_, iv)| !iv.is_empty())
        .collect();
    Sweep {
        angle,
        lines,
        obstacles,
    }
}

/// Photo spacings along an interval of length `l` at most `p` apart:
/// ⌈l / p⌉, so the photos are ⌈l / p⌉ + 1 with one at each end.
pub fn spacings(l: f64, p: f64) -> usize {
    (l / p - SLACK).ceil().max(0.0) as usize
}

fn seg_hits(a: P, b: P, c: P, d: P) -> Option<f64> {
    let r = (b.0 - a.0, b.1 - a.1);
    let s = (d.0 - c.0, d.1 - c.1);
    let den = r.0 * s.1 - r.1 * s.0;
    if den.abs() < 1e-12 {
        return None;
    }
    let t = ((c.0 - a.0) * s.1 - (c.1 - a.1) * s.0) / den;
    let u = ((c.0 - a.0) * r.1 - (c.1 - a.1) * r.0) / den;
    // Endpoints count: a line split by a hole ends exactly on its boundary.
    ((-1e-9..=1.0 + 1e-9).contains(&t) && (-1e-9..=1.0 + 1e-9).contains(&u))
        .then_some(t.clamp(0.0, 1.0))
}

/// Strictly inside a counterclockwise convex polygon.
fn inside_convex(h: &[P], p: P) -> bool {
    (0..h.len()).all(|i| cross(h[i], h[(i + 1) % h.len()], p) > 1e-7)
}

/// A transit from a to b that goes around any obstacle along its boundary (shorter side).
fn route(a: P, b: P, obstacles: &[Vec<P>]) -> Vec<P> {
    for h in obstacles {
        let mut hits: Vec<(f64, usize)> = Vec::new();
        for i in 0..h.len() {
            if let Some(t) = seg_hits(a, b, h[i], h[(i + 1) % h.len()]) {
                hits.push((t, i));
            }
        }
        if hits.len() < 2 {
            continue;
        }
        hits.sort_by(|x, y| x.0.partial_cmp(&y.0).expect("finite"));
        let (t_in, e_in) = hits[0];
        let (t_out, e_out) = hits[hits.len() - 1];
        let tm = (t_in + t_out) / 2.0;
        if t_out - t_in < 1e-9
            || !inside_convex(h, (a.0 + tm * (b.0 - a.0), a.1 + tm * (b.1 - a.1)))
        {
            continue; // touches the obstacle without crossing it
        }
        let pin = (a.0 + t_in * (b.0 - a.0), a.1 + t_in * (b.1 - a.1));
        let pout = (a.0 + t_out * (b.0 - a.0), a.1 + t_out * (b.1 - a.1));
        let n = h.len();
        // Walk forward (edge e_in+1 .. e_out) or backward, whichever is shorter.
        let walk = |fwd: bool| -> Vec<P> {
            let mut v = vec![pin];
            let mut i = if fwd { (e_in + 1) % n } else { e_in };
            let stop = if fwd { (e_out + 1) % n } else { e_out };
            let mut guard = 0;
            while i != stop && guard <= n {
                v.push(h[i]);
                i = if fwd { (i + 1) % n } else { (i + n - 1) % n };
                guard += 1;
            }
            v.push(pout);
            v
        };
        let len = |v: &Vec<P>| {
            v.windows(2)
                .map(|w| hypot(w[1].0 - w[0].0, w[1].1 - w[0].1))
                .sum::<f64>()
        };
        let (f, bk) = (walk(true), walk(false));
        let path = if len(&f) <= len(&bk) { f } else { bk };
        let mut out = route(a, pin, obstacles);
        out.extend(path.into_iter().skip(1));
        out.extend(route(pout, b, obstacles).into_iter().skip(1));
        return out;
    }
    vec![a, b]
}

/// A serpentine path: waypoints (plane coordinates) with a kind, the photo
/// positions in flight order, and totals.
pub struct Path {
    pub points: Vec<(P, &'static str)>,
    pub shots: Vec<P>,
    pub lines: usize,
    pub survey_length: f64,
}

/// Joins the swept lines in serpentine order. Each line (or piece of a line
/// split by a hole) takes ⌈length / photo spacing⌉ + 1 photos, evenly spaced
/// from end to end at no more than the photo spacing, plus `end_photos` more
/// past each outer end of the line at that same step (Penn State GEOG 892:
/// length / B + 1, rounded up, then two more at each end). The line is flown
/// past its outer ends by the overshoot or far enough to take those photos,
/// whichever is longer.
pub fn serpentine(s: &Sweep, overshoot: f64, photo_spacing: f64, end_photos: usize) -> Path {
    let mut pts: Vec<(P, &'static str)> = Vec::new();
    let mut shots: Vec<P> = Vec::new();
    let mut survey = 0.0;
    for (k, (y, iv)) in s.lines.iter().enumerate() {
        let mut segs: Vec<(f64, f64)> = iv.clone();
        if k % 2 == 1 {
            segs.reverse();
            segs = segs.into_iter().map(|(a, b)| (b, a)).collect();
        }
        for (j, &(x0, x1)) in segs.iter().enumerate() {
            let dir = (x1 - x0).signum();
            let len = (x1 - x0).abs();
            let gaps = spacings(len, photo_spacing);
            let step = if gaps == 0 {
                photo_spacing
            } else {
                len / gaps as f64
            };
            let (head, tail) = (
                if j == 0 { end_photos } else { 0 },
                if j + 1 == segs.len() { end_photos } else { 0 },
            );
            let reach = |extra: usize| overshoot.max(extra as f64 * step);
            let (xs, xe) = (
                if j == 0 { x0 - dir * reach(head) } else { x0 },
                if j + 1 == segs.len() {
                    x1 + dir * reach(tail)
                } else {
                    x1
                },
            );
            let a = rot((xs, *y), s.angle);
            let b = rot((xe, *y), s.angle);
            if let Some(&(last, _)) = pts.last() {
                for p in route(last, a, &s.obstacles).into_iter().skip(1) {
                    pts.push((p, "transit"));
                }
                pts.pop();
            }
            pts.push((a, "line_start"));
            pts.push((b, "line_end"));
            survey += len;
            // Photos from `head` steps before the start to `tail` steps past the end.
            let first = x0 - dir * head as f64 * step;
            for i in 0..head + gaps + 1 + tail {
                shots.push(rot((first + dir * i as f64 * step, *y), s.angle));
            }
        }
    }
    Path {
        points: pts,
        shots,
        lines: s.lines.len(),
        survey_length: survey,
    }
}

pub fn path_length(pts: &[(P, &str)]) -> f64 {
    pts.windows(2)
        .map(|w| hypot(w[1].0.0 - w[0].0.0, w[1].0.1 - w[0].0.1))
        .sum()
}

/// Distance along a flight path for samples already ordered along it.
fn distances_along_path(pts: &[(P, &str)], samples: &[P]) -> Vec<f64> {
    let (mut segment, mut before) = (0usize, 0.0);
    samples
        .iter()
        .map(|&(x, y)| {
            loop {
                let (a, b) = (pts[segment].0, pts[segment + 1].0);
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let length2 = dx * dx + dy * dy;
                let length = hypot(dx, dy);
                if length == 0.0 {
                    segment += 1;
                    assert!(segment + 1 < pts.len(), "photo is not on its flight path");
                    continue;
                }
                let t = ((x - a.0) * dx + (y - a.1) * dy) / length2;
                let u = t.clamp(0.0, 1.0);
                let off = hypot(x - (a.0 + u * dx), y - (a.1 + u * dy));
                if (-1e-9..=1.0 + 1e-9).contains(&t) && off <= 1e-6 {
                    break before + u * length;
                }
                before += length;
                segment += 1;
                assert!(segment + 1 < pts.len(), "photo is not on its flight path");
            }
        })
        .collect()
}

/// The path prefix and point at a distance from its start, all on the local plane.
fn path_at(pts: &[(P, &'static str)], distance: f64) -> Vec<(P, &'static str)> {
    let mut out = vec![pts[0]];
    let mut remaining = distance;
    for window in pts.windows(2) {
        let (a, b) = (window[0].0, window[1].0);
        let length = hypot(b.0 - a.0, b.1 - a.1);
        if length == 0.0 {
            continue;
        }
        if remaining >= length || length - remaining <= length.max(1.0) * 1e-9 {
            out.push(window[1]);
            remaining = (remaining - length).max(0.0);
            if remaining <= length.max(1.0) * 1e-9 {
                break;
            }
            continue;
        }
        if remaining > 0.0 {
            let t = remaining / length;
            out.push(((a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1)), "aircraft"));
        }
        break;
    }
    out
}

// ---------------------------------------------------------------- inputs

pub(crate) const VERTEX: &[Field] = &[
    Field::new(
        "lat",
        "Latitude",
        "Decimal degrees, like 40.4406",
        Kind::Quantity {
            q: QT::Angle,
            unit: "deg",
        },
    )
    .required(),
    Field::new(
        "lon",
        "Longitude",
        "Decimal degrees, like -80.002",
        Kind::Quantity {
            q: QT::Angle,
            unit: "deg",
        },
    )
    .required(),
    Field::new(
        "ring",
        "Ring",
        "0 for the area, 1, 2, … for holes (no-fly areas)",
        Kind::Number {
            min: 0.0,
            max: 100.0,
        },
    ),
];

const fn qty(
    name: &'static str,
    title: &'static str,
    help: &'static str,
    q: QT,
    u: &'static str,
) -> Field {
    Field::new(name, title, help, Kind::Quantity { q, unit: u })
}

fn m(v: f64) -> Q {
    Q {
        value: v,
        unit: units::by_symbol(QT::Length, "m").expect("m"),
    }
}

/// Reads the polygon rows into the plane: outer ring and holes.
pub(crate) fn read_polygon(ctx: &mut Ctx) -> Result<Polygon, ToolError> {
    let rows = ctx.rows("area")?;
    let deg = units::by_symbol(QT::Angle, "deg").expect("deg");
    let mut rings: Vec<Vec<(f64, f64)>> = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        let lat = ctx
            .row_quantity("area", i, r, "lat")?
            .expect("required")
            .to(deg);
        let lon = ctx
            .row_quantity("area", i, r, "lon")?
            .expect("required")
            .to(deg);
        if !(-85.0..=85.0).contains(&lat) {
            return Err(ToolError::new(
                ErrorCode::OutOfDomain,
                "Mission areas must be between 85° S and 85° N.",
            )
            .at(&format!("/area/{i}/lat")));
        }
        let ring = match r.get("ring") {
            None | Some(serde_json::Value::Null) => 0,
            Some(v) => match v.as_f64() {
                Some(x) if x.fract() == 0.0 && (0.0..=100.0).contains(&x) => x as usize,
                _ => {
                    return Err(ToolError::invalid(
                        &format!("/area/{i}/ring"),
                        "Ring must be a whole number from 0 (the area) to 100.",
                    ));
                }
            },
        };
        if rings.len() <= ring {
            rings.resize(ring + 1, Vec::new());
        }
        rings[ring].push((lat, lon));
    }
    if rings.first().is_none_or(|r| r.len() < 3) {
        return Err(ToolError::invalid(
            "/area",
            "The area needs at least 3 corners (ring 0).",
        ));
    }
    let n = rings[0].len() as f64;
    let lat0 = rings[0].iter().map(|p| p.0).sum::<f64>() / n;
    // Mean longitude about the first vertex (safe across ±180°).
    let lon_ref = rings[0][0].1;
    let lon0 = lon_ref
        + rings[0]
            .iter()
            .map(|p| (p.1 - lon_ref + 540.0).rem_euclid(360.0) - 180.0)
            .sum::<f64>()
            / n;
    let plane = Plane::new(lat0, lon0);
    let proj = |r: &Vec<(f64, f64)>| r.iter().map(|&(a, b)| plane.fwd(a, b)).collect::<Vec<P>>();
    let outer = proj(&rings[0]);
    if outer.iter().any(|p| hypot(p.0, p.1) > 50_000.0) {
        return Err(ToolError::new(
            ErrorCode::OutOfDomain,
            "Mission areas must fit within 50 km of their center.",
        )
        .at("/area"));
    }
    let holes = rings[1..]
        .iter()
        .filter(|r| r.len() >= 3)
        .map(proj)
        .collect();
    Ok((plane, outer, holes))
}

fn read_angle(ctx: &mut Ctx, outer: &[P]) -> Result<(f64, f64), ToolError> {
    // Returns (plane angle from +x in radians, azimuth in degrees).
    match ctx.raw("direction").and_then(|v| v.as_str()).map(str::trim) {
        None | Some("auto") => {
            let a = min_width_angle(outer);
            Ok((a, (90.0 - a.to_degrees()).rem_euclid(180.0)))
        }
        Some(_) => {
            let az = ctx
                .quantity("direction")?
                .expect("set")
                .to(units::by_symbol(QT::Angle, "deg").expect("deg"));
            Ok(((90.0 - az).to_radians(), az.rem_euclid(360.0)))
        }
    }
}

fn positive(ctx: &mut Ctx, name: &str, what: &str) -> Result<f64, ToolError> {
    let v = ctx.req_quantity(name)?.base();
    if v <= 0.0 {
        return Err(ToolError::invalid(
            &format!("/{name}"),
            format!("{what} must be positive."),
        ));
    }
    Ok(v)
}

const AREA: Field = Field::new(
    "area",
    "Area",
    "Corners of the area (ring 0) and any no-fly holes (ring 1, 2, …), in order",
    Kind::List {
        items: VERTEX,
        min: 3,
        max: 2000,
    },
);
const SPACING: Field = qty(
    "line_spacing",
    "Line spacing",
    "From the photogrammetry trigger tool, like 52.5 m",
    QT::Length,
    "m",
);
const PHOTO: Field = qty(
    "photo_spacing",
    "Photo spacing",
    "Along-track distance between photos, like 30 m",
    QT::Length,
    "m",
);
const DIRECTION: Field = Field::new(
    "direction",
    "Line direction",
    "auto (fewest lines, default) or an azimuth like 45 deg",
    Kind::Quantity {
        q: QT::Angle,
        unit: "deg",
    },
);
const OVERSHOOT: Field = qty(
    "overshoot",
    "Overshoot",
    "Extra length past each line end, default 0 m",
    QT::Length,
    "m",
);

const END_PHOTOS: Field = Field::new(
    "end_photos",
    "Extra photos per line end",
    "Photos past each end of every line, like 2 (the default); 0 for none",
    Kind::Number {
        min: 0.0,
        max: 10.0,
    },
);

const WAYPOINT: &[Field] = &[
    Field::new(
        "lat",
        "Latitude",
        "Degrees",
        Kind::Quantity {
            q: QT::Angle,
            unit: "deg",
        },
    )
    .precision(Precision::Decimals(7)),
    Field::new(
        "lon",
        "Longitude",
        "Degrees",
        Kind::Quantity {
            q: QT::Angle,
            unit: "deg",
        },
    )
    .precision(Precision::Decimals(7)),
    Field::new(
        "kind",
        "Kind",
        "line_start, line_end, or transit",
        Kind::Text { max_len: 12 },
    ),
];

/// The survey grid's waypoints, which carry the flight height when one is given.
const GRID_WAYPOINT: &[Field] = &[
    Field::new(
        "lat",
        "Latitude",
        "Degrees",
        Kind::Quantity {
            q: QT::Angle,
            unit: "deg",
        },
    )
    .precision(Precision::Decimals(7)),
    Field::new(
        "lon",
        "Longitude",
        "Degrees",
        Kind::Quantity {
            q: QT::Angle,
            unit: "deg",
        },
    )
    .precision(Precision::Decimals(7)),
    Field::new(
        "kind",
        "Kind",
        "line_start, line_end, or transit",
        Kind::Text { max_len: 12 },
    ),
    Field::new(
        "height",
        "Height",
        "Above ground level, when a flight height is given, like 120 m",
        Kind::Quantity {
            q: QT::Length,
            unit: "m",
        },
    )
    .precision(Precision::Decimals(1))
    .optional(),
];

/// The waypoints in flight order, each at `height` (meters above ground) when one is given.
fn waypoints(plane: &Plane, pts: &[(P, &str)], height: Option<f64>) -> Json {
    let deg = |v: f64| {
        Q {
            value: v,
            unit: units::by_symbol(QT::Angle, "deg").expect("deg"),
        }
        .to_json()
    };
    Json::Arr(
        pts.iter()
            .map(|((x, y), k)| {
                let (la, lo) = plane.inv(*x, *y);
                let mut row = vec![("lat", deg(la)), ("lon", deg(lo)), ("kind", Json::str(*k))];
                if let Some(h) = height {
                    row.push(("height", m(h).to_json()));
                }
                Json::obj(row)
            })
            .collect(),
    )
}

/// The camera trigger points, in flight order, one per photo the plan counts.
/// Returns the points and how many were left out when the cap is reached.
fn trigger_points(plane: &Plane, shots: &[P], cap: usize) -> (Json, usize) {
    let deg = |v: f64| {
        Q {
            value: v,
            unit: units::by_symbol(QT::Angle, "deg").expect("deg"),
        }
        .to_json()
    };
    let out: Vec<Json> = shots
        .iter()
        .take(cap)
        .enumerate()
        .map(|(i, &(x, y))| {
            let (la, lo) = plane.inv(x, y);
            Json::obj([
                ("lat", deg(la)),
                ("lon", deg(lo)),
                ("photo", Json::Num((i + 1) as f64)),
            ])
        })
        .collect();
    (Json::Arr(out), shots.len().saturating_sub(cap))
}

/// A camera trigger point of a survey grid, as the map layer reads it.
const PHOTO_ROW: &[Field] = &[
    Field::new(
        "lat",
        "Latitude",
        "Degrees",
        Kind::Quantity {
            q: QT::Angle,
            unit: "deg",
        },
    )
    .precision(Precision::Decimals(7)),
    Field::new(
        "lon",
        "Longitude",
        "Degrees",
        Kind::Quantity {
            q: QT::Angle,
            unit: "deg",
        },
    )
    .precision(Precision::Decimals(7)),
    Field::new(
        "photo",
        "Photo",
        "Its number in flight order",
        Kind::Number {
            min: 1.0,
            max: 2000.0,
        },
    )
    .precision(Precision::Decimals(0)),
];

pub static SURVEY_GRID: ToolDef = ToolDef {
    id: "drone.mission.survey-grid",
    version: "1.3.1",
    stability: gp_base::tool::Stability::Stable,
    title: "Survey grid (lawnmower pattern)",
    summary: "A serpentine mapping pattern over an area, with no-fly holes routed around, the fewest lines by default, overshoot, and an optional crosshatch: waypoints, line count, path length, turns, photo count, and flight time.",
    aliases: &[
        "drone survey grid",
        "lawnmower pattern",
        "mapping flight plan",
        "crosshatch grid",
    ],
    keywords: &[
        "survey grid",
        "lawnmower",
        "serpentine",
        "flight lines",
        "crosshatch",
        "mapping mission",
        "waypoints",
        "photogrammetry",
    ],
    inputs: &[
        AREA.required().core(),
        SPACING.required().core(),
        PHOTO.required().core(),
        DIRECTION.core(),
        OVERSHOOT,
        END_PHOTOS,
        qty(
            "hole_buffer",
            "Hole buffer",
            "Distance kept from no-fly holes, default 10 m",
            QT::Length,
            "m",
        ),
        Field::new(
            "crosshatch",
            "Crosshatch",
            "no (default) or yes for a second, perpendicular grid",
            Kind::Choice(&["no", "yes"]),
        ),
        qty(
            "groundspeed",
            "Groundspeed",
            "For flight time, like 10 m/s",
            QT::Speed,
            "m/s",
        )
        .core(),
        qty(
            "at_time",
            "Scene time",
            "Time after launch, like 2 min; drives the mission animation",
            QT::Time,
            "s",
        ),
        qty(
            "height",
            "Height above ground",
            "Like 120 m AGL (constant)",
            QT::Length,
            "m",
        ),
        qty(
            "footprint_across",
            "Photo footprint across the line",
            "Ground width one photo covers, from the ground sample distance tool, like 75 m",
            QT::Length,
            "m",
        ),
        qty(
            "footprint_along",
            "Photo footprint along the line",
            "Ground length one photo covers in the direction of flight, like 50 m",
            QT::Length,
            "m",
        ),
    ],
    outputs: &[
        Field::new(
            "lines",
            "Flight lines",
            "Number of lines",
            Kind::Number { min: 0.0, max: 1e6 },
        )
        .precision(Precision::Decimals(0)),
        Field::new(
            "photos",
            "Photos",
            "One at each line end, no farther apart than the photo spacing, plus the extras past each end",
            Kind::Number { min: 0.0, max: 1e9 },
        )
        .precision(Precision::Decimals(0)),
        qty(
            "path_length",
            "Path length",
            "Lines, overshoot, and transits",
            QT::Distance,
            "km",
        )
        .precision(Precision::Decimals(2)),
        qty(
            "survey_length",
            "Line length over the area",
            "Inside the area only",
            QT::Distance,
            "km",
        )
        .precision(Precision::Decimals(2)),
        Field::new(
            "turns",
            "Turns",
            "Changes of direction",
            Kind::Number { min: 0.0, max: 1e6 },
        )
        .precision(Precision::Decimals(0)),
        qty(
            "flight_time",
            "Flight time",
            "Path length / groundspeed, without turns or climbs",
            QT::Time,
            "min",
        )
        .precision(Precision::Decimals(1))
        .optional(),
        qty(
            "direction",
            "Line direction",
            "Azimuth of the lines",
            QT::Angle,
            "deg",
        )
        .precision(Precision::Decimals(1)),
        Field::new(
            "height_reference",
            "Height",
            "Every waypoint's height and reference",
            Kind::Text { max_len: 60 },
        )
        .optional(),
        Field::new(
            "photo_points",
            "Trigger points",
            "Where each photo is taken, in flight order",
            Kind::List {
                items: PHOTO_ROW,
                min: 0,
                max: 2_000,
            },
        ),
        Field::new(
            "forward_overlap",
            "Forward overlap",
            "Percent of each photo the next one on the line repeats, with a footprint",
            Kind::Number {
                min: -1e9,
                max: 100.0,
            },
        )
        .precision(Precision::Decimals(1))
        .optional(),
        Field::new(
            "side_overlap",
            "Side overlap",
            "Percent of each photo the next line's repeats, with a footprint",
            Kind::Number {
                min: -1e9,
                max: 100.0,
            },
        )
        .precision(Precision::Decimals(1))
        .optional(),
        Field::new(
            "footprints",
            "Photo footprints",
            "Each photo's ground rectangle, four corners per photo, with a footprint",
            Kind::List {
                items: FOOTPRINT_ROW,
                min: 0,
                max: 8_000,
            },
        )
        .optional(),
        Field::new(
            "waypoints",
            "Waypoints",
            "In flight order",
            Kind::List {
                items: GRID_WAYPOINT,
                min: 0,
                max: 100_000,
            },
        ),
        qty(
            "scene_end",
            "Mission time",
            "Time to fly the path at the entered groundspeed",
            QT::Time,
            "s",
        )
        .precision(Precision::Decimals(1))
        .optional(),
        qty(
            "scene_time",
            "Scene time",
            "Time after launch shown on the map",
            QT::Time,
            "s",
        )
        .precision(Precision::Decimals(1))
        .optional(),
        Field::new(
            "photos_at",
            "Photos captured",
            "Photos reached by the playhead",
            Kind::Number { min: 0.0, max: 1e9 },
        )
        .precision(Precision::Decimals(0))
        .optional(),
        Field::new(
            "flown_path",
            "Path flown",
            "The mission path through the playhead position",
            Kind::List {
                items: GRID_WAYPOINT,
                min: 1,
                max: 100_000,
            },
        )
        .optional(),
        Field::new(
            "position_at",
            "Position at scene time",
            "The core-computed aircraft position at the playhead",
            Kind::List {
                items: GRID_WAYPOINT,
                min: 1,
                max: 1,
            },
        )
        .optional(),
        Field::new(
            "photo_points_at",
            "Photos captured",
            "Trigger points reached by the playhead",
            Kind::List {
                items: PHOTO_ROW,
                min: 0,
                max: 2_000,
            },
        )
        .optional(),
        Field::new(
            "footprints_at",
            "Footprints captured",
            "Photo footprints reached by the playhead",
            Kind::List {
                items: FOOTPRINT_ROW,
                min: 0,
                max: 8_000,
            },
        )
        .optional(),
    ],
    errors: &[ErrorCode::OutOfDomain, ErrorCode::LimitExceeded],
    warnings: &["OUTPUT_TRUNCATED", "COVERAGE_GAP", "UNIT_ASSUMED"],
    when_to_use: "Use this to lay out a mapping flight over an area: parallel lines at your spacing, joined end to end, with photo points along them, routed around no-fly holes, and optionally crossed by a second set for a crosshatch. It gives the waypoints to load and the line count, path length, turns, photos, and flight time to plan batteries around. Add the camera’s ground footprint to see each photo on the map, darker where photos overlap, with the forward and side overlap the spacing gives.",
    limitations: "Lines are laid on a local plane, which is exact enough for a survey block but not for one hundreds of kilometers across. The pattern assumes flat ground and a constant height: over hills the overlap and ground sample distance change along each line. Turns are drawn as corners, so the path length and time leave out how the aircraft actually turns and accelerates.",
    model: "Lines swept on a local transverse Mercator plane, ⌈width / spacing⌉ + 1 of them centered so the outer lines reach the edges (Penn State GEOG 892), each covering its strip of the area and cut at buffered holes, joined in serpentine order; ⌈length / photo spacing⌉ + 1 photos per line plus the extras past each end; transits that would cross a hole follow its buffered boundary",
    accuracy: "Line spacing is true to within 1e-7 across a few kilometers (checked geodesically). Flight time ignores turns, climbs, and wind.",
    references: &[PSU_FLIGHT_ROUTE, PIX4D, KARNEY],
    examples: &[Example {
        id: "primary",
        title: "A 602 m by 150 m field at 52.5 m line spacing",
        input: r#"{"area":[{"lat":40.0,"lon":-105.0},{"lat":40.0,"lon":-104.99295},{"lat":40.00135,"lon":-104.99295},{"lat":40.00135,"lon":-105.0}],"line_spacing":"52.5 m","photo_spacing":"30 m","groundspeed":"10 m/s","height":"120 m"}"#,
        source: "add-drone-suite survey-grid scenario: lines run along the long axis, ⌈150 / 52.5⌉ + 1 = 4 lines",
    }],
    primary_example: "primary",
    visualization: &[
        Layer {
            kind: "point",
            map: &[("points", "photo_points_at")],
        },
        Layer {
            kind: "line-geodesic",
            map: &[
                ("path", "waypoints"),
                ("flown", "flown_path"),
                ("position", "position_at"),
            ],
        },
        Layer {
            kind: "polygon",
            map: &[("coverage", "footprints_at")],
        },
    ],
    timeline: Some(gp_base::tool::Timeline {
        input: "at_time",
        end: "scene_end",
        key: "scene_end",
    }),
    related: &[
        Related {
            id: "drone.photogrammetry.trigger",
            reason: "parent",
        },
        Related {
            id: "drone.photogrammetry.image-count",
            reason: "alternative",
        },
        Related {
            id: "drone.mission.export",
            reason: "next",
        },
    ],
    assumptions: &[Assumption {
        name: "Default extra photos before and after each flight line",
        value: "2",
        unit: "photos per end",
        source: "psu-geog892",
    }],
    sentence: "Fly {lines} {plural lines \"line\" \"lines\"} for {path_length} and about {photos} photos.{if flight_time > 0} That takes about {flight_time}.{/if}",
    limits: &[("batchRows", 100)],
    run: run_grid,
    ..ToolDef::BLANK
};

pub static CROSSHATCH: ToolDef = ToolDef {
    id: "drone.mission.crosshatch",
    version: "1.0.1",
    title: "Crosshatch survey grid (double grid)",
    summary: "A mapping pattern flown twice over an area, the second pass at right angles to the first, with the lines, photos, path length, and waypoints of both passes.",
    aliases: &[
        "double grid mission",
        "crosshatch flight pattern",
        "cross grid for 3D mapping",
    ],
    keywords: &[
        "crosshatch",
        "double grid",
        "cross grid",
        "3D model",
        "facades",
        "perpendicular passes",
        "mapping",
    ],
    inputs: &[
        SURVEY_GRID.inputs[0],
        SURVEY_GRID.inputs[1],
        SURVEY_GRID.inputs[2],
        SURVEY_GRID.inputs[3],
        SURVEY_GRID.inputs[4],
        SURVEY_GRID.inputs[5],
        SURVEY_GRID.inputs[6],
        SURVEY_GRID.inputs[8],
        SURVEY_GRID.inputs[9],
        SURVEY_GRID.inputs[10],
        SURVEY_GRID.inputs[11],
        SURVEY_GRID.inputs[12],
    ],
    outputs: SURVEY_GRID.outputs,
    errors: SURVEY_GRID.errors,
    warnings: SURVEY_GRID.warnings,
    model: "Two serpentine passes over the area on a local plane, the second with its lines turned 90° from the first, each with lines at the spacing given and photo points along them; the totals are the sums of the two passes",
    accuracy: SURVEY_GRID.accuracy,
    when_to_use: "Use this when one pass of parallel lines will not see enough: buildings, stockpiles, quarry walls, or any site where you want the sides of things in a 3D model. Enter the area, the line spacing, and the photo spacing as for a single grid. The tool lays a second pass at right angles to the first and returns the combined lines, photos, path length, and waypoints, with the flight time when you give a groundspeed.",
    limitations: "A crosshatch about doubles the flight time and the photo count of a single grid, so check the battery plan. The second pass is exactly perpendicular to the first, over the same boundary and at the same spacing and height. It plans the lines only: gimbal tilt, which a crosshatch for 3D work usually needs, is set on the aircraft. Heights are above the takeoff point unless your flight app follows terrain.",
    references: SURVEY_GRID.references,
    examples: &[Example {
        id: "primary",
        title: "A 200 m by 270 m site at 45 m line spacing",
        input: r#"{"area":[{"lat":35,"lon":-100},{"lat":35,"lon":-99.99704},{"lat":35.0018,"lon":-99.99704},{"lat":35.0018,"lon":-100}],"line_spacing":"45 m","photo_spacing":"25 m","groundspeed":"9 m/s","height":"100 m"}"#,
        source: "add-drone-suite mission patterns: a second pass perpendicular to the first",
    }],
    primary_example: "primary",
    visualization: SURVEY_GRID.visualization,
    related: &[
        Related {
            id: "drone.mission.survey-grid",
            reason: "parent",
        },
        Related {
            id: "drone.photogrammetry.line-spacing",
            reason: "parent",
        },
        Related {
            id: "drone.mission.sorties",
            reason: "next",
        },
    ],
    assumptions: SURVEY_GRID.assumptions,
    sentence: SURVEY_GRID.sentence,
    limits: SURVEY_GRID.limits,
    run: run_crosshatch,
    ..ToolDef::BLANK
};

fn grid_paths(
    ctx: &mut Ctx,
    force_crosshatch: bool,
) -> Result<(Plane, Vec<Path>, f64, f64), ToolError> {
    let (plane, outer, holes) = read_polygon(ctx)?;
    let s = positive(ctx, "line_spacing", "Line spacing")?;
    let p = positive(ctx, "photo_spacing", "Photo spacing")?;
    if s < 0.5 || p < 0.1 {
        return Err(ToolError::new(
            ErrorCode::OutOfDomain,
            "Line spacing must be at least 0.5 m and photo spacing at least 0.1 m.",
        )
        .at(if s < 0.5 {
            "/line_spacing"
        } else {
            "/photo_spacing"
        }));
    }
    if p > 10_000.0 {
        return Err(ToolError::new(
            ErrorCode::OutOfDomain,
            "Photo spacing must be at most 10 km.",
        )
        .at("/photo_spacing"));
    }
    let over = ctx
        .quantity("overshoot")?
        .map_or(0.0, |q| q.base())
        .max(0.0);
    if over > 10_000.0 {
        return Err(
            ToolError::new(ErrorCode::OutOfDomain, "Overshoot must be at most 10 km.")
                .at("/overshoot"),
        );
    }
    let end_photos = match ctx.number("end_photos")? {
        None => 2,
        Some(x) if x.fract() == 0.0 => x as usize,
        Some(_) => {
            return Err(ToolError::invalid(
                "/end_photos",
                "Extra photos per line end must be a whole number, like 2.",
            ));
        }
    };
    let buf = if ctx.declares("hole_buffer") {
        ctx.quantity("hole_buffer")?
            .map_or(10.0, |q| q.base())
            .max(0.0)
    } else {
        10.0
    };
    let (angle, az) = read_angle(ctx, &outer)?;
    let (xmin, xmax, ymin, ymax) = outer
        .iter()
        .fold((f64::MAX, f64::MIN, f64::MAX, f64::MIN), |a, q| {
            (a.0.min(q.0), a.1.max(q.0), a.2.min(q.1), a.3.max(q.1))
        });
    if (xmax - xmin).max(ymax - ymin) / s > 5_000.0 {
        return Err(ToolError::new(
            ErrorCode::LimitExceeded,
            "That spacing would need more than 5,000 lines. Use a wider spacing or a smaller area.",
        )
        .at("/line_spacing"));
    }
    let mut paths = vec![serpentine(
        &sweep(&outer, &holes, angle, s, buf),
        over,
        p,
        end_photos,
    )];
    if force_crosshatch || (ctx.declares("crosshatch") && ctx.choice("crosshatch")? == Some("yes"))
    {
        paths.push(serpentine(
            &sweep(&outer, &holes, angle + core::f64::consts::FRAC_PI_2, s, buf),
            over,
            p,
            end_photos,
        ));
    }
    let twice: f64 = (0..outer.len())
        .map(|i| {
            let (a, b) = (outer[i], outer[(i + 1) % outer.len()]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum();
    Ok((plane, paths, az, twice.abs() / 2.0))
}

fn run_crosshatch(ctx: &mut Ctx) -> Result<Json, ToolError> {
    grid(ctx, true)
}

fn run_grid(ctx: &mut Ctx) -> Result<Json, ToolError> {
    grid(ctx, false)
}

fn grid(ctx: &mut Ctx, force_crosshatch: bool) -> Result<Json, ToolError> {
    let (plane, paths, az, _) = grid_paths(ctx, force_crosshatch)?;
    let mut pts: Vec<(P, &'static str)> = Vec::new();
    for p in &paths {
        pts.extend(p.points.iter().copied());
    }
    let mut shots: Vec<P> = Vec::new();
    for p in &paths {
        shots.extend(p.shots.iter().copied());
    }
    let (lines, survey): (usize, f64) = paths
        .iter()
        .fold((0, 0.0), |a, p| (a.0 + p.lines, a.1 + p.survey_length));
    let photos = shots.len();
    let length = path_length(&pts);
    let turns = pts.len().saturating_sub(2);
    let groundspeed = ctx.quantity("groundspeed")?.map(|q| q.base());
    if groundspeed.is_some_and(|speed| speed <= 0.0) {
        return Err(ToolError::invalid(
            "/groundspeed",
            "Groundspeed must be positive.",
        ));
    }
    if groundspeed.is_none() && ctx.quantity("at_time")?.is_some() {
        return Err(ToolError::invalid(
            "/at_time",
            "Give a groundspeed to place the mission at a scene time.",
        ));
    }
    let scene_end = groundspeed.map(|speed| length / speed);
    let scene_time = match scene_end {
        Some(end) => {
            let time = ctx.quantity("at_time")?.map_or(end, |q| q.base());
            if !(0.0..=end).contains(&time) {
                return Err(ToolError::new(
                    ErrorCode::OutOfDomain,
                    format!("The scene time must be between 0 and {end} s."),
                )
                .at("/at_time"));
            }
            Some(time)
        }
        None => None,
    };
    let flown_distance = groundspeed
        .zip(scene_time)
        .map_or(length, |(speed, time)| speed * time);
    let flown = path_at(&pts, flown_distance);
    let shot_distances = distances_along_path(&pts, &shots);
    let captured = shot_distances
        .iter()
        .take_while(|&&distance| distance <= flown_distance + 1e-6)
        .count();
    let mut o = vec![
        ("lines", Json::Num(lines as f64)),
        ("photos", Json::Num(photos as f64)),
        ("path_length", ctx.out("path_length", m(length))),
        ("survey_length", ctx.out("survey_length", m(survey))),
        ("turns", Json::Num(turns as f64)),
    ];
    if let Some(gs) = groundspeed {
        o.push((
            "flight_time",
            ctx.out(
                "flight_time",
                Q {
                    value: length / gs,
                    unit: units::by_symbol(QT::Time, "s").expect("s"),
                },
            ),
        ));
    }
    o.push((
        "direction",
        ctx.out(
            "direction",
            Q {
                value: az,
                unit: units::by_symbol(QT::Angle, "deg").expect("deg"),
            },
        ),
    ));
    let height = ctx.quantity("height")?.map(|h| h.base());
    if let Some(h) = ctx.quantity("height")? {
        o.push((
            "height_reference",
            Json::str(format!(
                "{} above ground level (constant) at every waypoint",
                display::quantity(h.base(), "m", Precision::Decimals(1), ctx.options.format)
            )),
        ));
    }
    o.push(("waypoints", waypoints(&plane, &pts, height)));
    o.push(("flown_path", waypoints(&plane, &flown, height)));
    o.push((
        "position_at",
        waypoints(
            &plane,
            &[*flown.last().expect("mission starts with one point")],
            height,
        ),
    ));
    if let (Some(end), Some(time)) = (scene_end, scene_time) {
        let seconds = |value| Q {
            value,
            unit: units::by_symbol(QT::Time, "s").expect("s"),
        };
        o.push(("scene_end", ctx.out("scene_end", seconds(end))));
        o.push(("scene_time", ctx.out("scene_time", seconds(time))));
    }
    o.push(("photos_at", Json::Num(captured as f64)));
    let (triggers, dropped) = trigger_points(&plane, &shots, 2_000);
    if dropped > 0 {
        ctx.warnings.push(Warning::new(
            "OUTPUT_TRUNCATED",
            format!(
                "The plan has {photos} photos; the first 2,000 trigger points are drawn and {dropped} are left out."
            ),
        ));
    }
    o.push(("photo_points", triggers));
    o.push((
        "photo_points_at",
        trigger_points(&plane, &shots[..captured], 2_000).0,
    ));
    let across = ctx.quantity("footprint_across")?.map(|q| q.base());
    let along = ctx.quantity("footprint_along")?.map(|q| q.base());
    match (across, along) {
        (None, None) => {}
        (Some(across), Some(along)) => {
            if !(across > 0.0 && along > 0.0 && across <= 50_000.0 && along <= 50_000.0) {
                return Err(ToolError::new(
                    ErrorCode::OutOfDomain,
                    "A photo footprint must be more than 0 and at most 50 km.",
                )
                .at("/footprint_across"));
            }
            let s = ctx.req_quantity("line_spacing")?.base();
            let p = ctx.req_quantity("photo_spacing")?.base();
            let (fwd, side) = (100.0 * (1.0 - p / along), 100.0 * (1.0 - s / across));
            if fwd < 0.0 || side < 0.0 {
                ctx.warnings.push(Warning::new(
                    "COVERAGE_GAP",
                    format!(
                        "The photos leave gaps: the {} is wider than the footprint {}.",
                        if fwd < 0.0 {
                            "photo spacing"
                        } else {
                            "line spacing"
                        },
                        if fwd < 0.0 {
                            "along the line"
                        } else {
                            "across it"
                        }
                    ),
                ));
            }
            o.push(("forward_overlap", Json::Num(fwd)));
            o.push(("side_overlap", Json::Num(side)));
            // Each path's lines run at the grid's azimuth; a crosshatch's
            // second set runs a quarter turn from it.
            let mut rows = Vec::new();
            let mut n = 0usize;
            'paths: for (i, path) in paths.iter().enumerate() {
                let a = (az + 90.0 * i as f64).to_radians();
                let (u, v) = ((sin(a), cos(a)), (cos(a), -sin(a)));
                for &(x, y) in &path.shots {
                    if n == 2_000 {
                        break 'paths;
                    }
                    n += 1;
                    for (ku, kv) in [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)] {
                        let (cx, cy) = (
                            x + ku * along / 2.0 * u.0 + kv * across / 2.0 * v.0,
                            y + ku * along / 2.0 * u.1 + kv * across / 2.0 * v.1,
                        );
                        let (la, lo) = plane.inv(cx, cy);
                        rows.push(Json::obj([
                            ("part", Json::Num(n as f64)),
                            ("lat", deg_json(la)),
                            ("lon", deg_json(lo)),
                        ]));
                    }
                }
            }
            let shown = captured.min(2_000) * 4;
            o.push(("footprints_at", Json::Arr(rows[..shown].to_vec())));
            o.push(("footprints", Json::Arr(rows)));
        }
        _ => {
            return Err(ToolError::invalid(
                "/footprint_along",
                "Give the footprint both across and along the line, or neither.",
            ));
        }
    }
    Ok(Json::obj(o))
}

fn deg_json(v: f64) -> Json {
    Q {
        value: v,
        unit: units::by_symbol(QT::Angle, "deg").expect("deg"),
    }
    .to_json()
}

/// A corner of a photo's ground footprint, grouped by photo.
const FOOTPRINT_ROW: &[Field] = &[
    Field::new(
        "part",
        "Photo",
        "In flight order",
        Kind::Number { min: 1.0, max: 1e9 },
    )
    .precision(Precision::Decimals(0)),
    Field::new(
        "lat",
        "Latitude",
        "Degrees",
        Kind::Quantity {
            q: QT::Angle,
            unit: "deg",
        },
    )
    .precision(Precision::Decimals(7)),
    Field::new(
        "lon",
        "Longitude",
        "Degrees",
        Kind::Quantity {
            q: QT::Angle,
            unit: "deg",
        },
    )
    .precision(Precision::Decimals(7)),
];

// ---------------------------------------------------------------- image count

pub static IMAGE_COUNT: ToolDef = ToolDef {
    id: "drone.photogrammetry.image-count",
    version: "1.1.1",
    stability: gp_base::tool::Stability::Stable,
    title: "Image count and survey size",
    summary: "How many photos, flight lines, and kilometers a mapping survey of an area takes at your line and photo spacing, counted the way published flight planning counts them and from the same sweep the survey-grid tool flies.",
    aliases: &[
        "how many photos drone survey",
        "image count calculator",
        "drone mapping photo count",
    ],
    keywords: &[
        "image count",
        "photos",
        "flight lines",
        "survey size",
        "mapping",
        "overlap",
        "coverage",
    ],
    inputs: &[
        AREA.required().core(),
        SPACING.required().core(),
        PHOTO.required().core(),
        DIRECTION.core(),
        OVERSHOOT,
        END_PHOTOS,
        qty(
            "groundspeed",
            "Groundspeed",
            "Like 10 m/s",
            QT::Speed,
            "m/s",
        )
        .core(),
    ],
    outputs: &[
        Field::new(
            "photos",
            "Photos",
            "Every line’s photos, with the extras past each end",
            Kind::Number { min: 0.0, max: 1e9 },
        )
        .precision(Precision::Decimals(0)),
        Field::new(
            "lines",
            "Flight lines",
            "Number of lines",
            Kind::Number { min: 0.0, max: 1e6 },
        )
        .precision(Precision::Decimals(0)),
        qty(
            "survey_length",
            "Line length over the area",
            "Inside the area",
            QT::Distance,
            "km",
        )
        .precision(Precision::Decimals(2)),
        qty(
            "path_length",
            "Path length",
            "With overshoot and turns between lines",
            QT::Distance,
            "km",
        )
        .precision(Precision::Decimals(2)),
        qty("area_size", "Area", "Of the area polygon", QT::Area, "ha")
            .precision(Precision::Decimals(2)),
        qty(
            "flight_time",
            "Flight time",
            "Path length / groundspeed",
            QT::Time,
            "min",
        )
        .precision(Precision::Decimals(1))
        .optional(),
    ],
    errors: &[ErrorCode::OutOfDomain, ErrorCode::LimitExceeded],
    warnings: &["UNIT_ASSUMED"],
    model: "Published flight planning (Penn State GEOG 892) on the survey-grid sweep: lines = ⌈width / line spacing⌉ + 1, centered so the outer lines reach the edges; photos per line = ⌈length / photo spacing⌉ + 1, plus the extra photos past each end (2 by default)",
    accuracy: "Matches the published block counts exactly (Penn State GEOG 892: 10 lines, 430 photos; King Saud University SE 321: 45 lines, 6,120 photos) and the survey-grid pattern for the same settings. Photos a camera takes during turns are not counted.",
    when_to_use: "Use this when you are sizing a mapping job before you plan it in detail: how many photos the camera will take, how many flight lines it will fly, and how many kilometers of flying that is, so you can estimate batteries, storage, processing time, and a price for the work.",
    limitations: "It counts photos the way published flight planning does, with the outer lines on the edges and extra photos past each end, but your flight app may place lines, margins, and extra photos its own way, so its count can differ by a line or a few photos. It assumes a constant photo spacing over flat ground. It cuts lines at no-fly holes but does not count the detours around them; the survey grid plans those.",
    references: &[PSU_FLIGHT_ROUTE, PIX4D],
    examples: &[
        Example {
            id: "primary",
            title: "A 602 m by 150 m field",
            input: r#"{"area":[{"lat":40.0,"lon":-105.0},{"lat":40.0,"lon":-104.99295},{"lat":40.00135,"lon":-104.99295},{"lat":40.00135,"lon":-105.0}],"line_spacing":"52.5 m","photo_spacing":"30 m"}"#,
            source: "4 lines (⌈150 / 52.5⌉ + 1) of 602 m, each with ⌈602 / 30⌉ + 1 = 22 photos plus 2 past each end: 104 photos",
        },
        Example {
            id: "psu-geog892",
            title: "A 20 by 13 mile block at 8,400 ft line spacing and 2,800 ft air base",
            input: r#"{"area":[{"lat":-0.094604,"lon":-0.14457},{"lat":-0.094604,"lon":0.14457},{"lat":0.094604,"lon":0.14457},{"lat":0.094604,"lon":-0.14457}],"line_spacing":"8400 ft","photo_spacing":"2800 ft"}"#,
            source: "Penn State GEOG 892, Designing a Flight Route: 13 × 5,280 / 8,400 + 1 = 9.171, so 10 lines; 105,600 / 2,800 + 1 = 38.7, so 39, plus 4 = 43 per line; 430 photos",
        },
    ],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "polygon",
        map: &[("area", "area_size")],
    }],
    related: &[
        Related {
            id: "drone.mission.survey-grid",
            reason: "alternative",
        },
        Related {
            id: "drone.photogrammetry.trigger",
            reason: "parent",
        },
        Related {
            id: "drone.sensors.dataset-size",
            reason: "next",
        },
        Related {
            id: "drone.power.endurance",
            reason: "next",
        },
    ],
    assumptions: &[Assumption {
        name: "Default extra photos before and after each flight line",
        value: "2",
        unit: "photos per end",
        source: "psu-geog892",
    }],
    sentence: "Plan on about {photos} photos over {lines} {plural lines \"line\" \"lines\"} and {path_length} of flying.",
    limits: &[("batchRows", 1_000)],
    run: run_count,
    ..ToolDef::BLANK
};

fn run_count(ctx: &mut Ctx) -> Result<Json, ToolError> {
    let (_, paths, _, area_m2) = grid_paths(ctx, false)?;
    let p = &paths[0];
    let len = path_length(&p.points);
    if ctx.explaining() {
        let fmt = ctx.options.format;
        let n = move |x: f64, d: u8| gp_base::display::number(x, Precision::Decimals(d), fmt);
        ctx.step(
            "Area to cover",
            "the polygon you gave, in the plane the grid is flown on",
            format!("{} corners", p.points.len()),
            format!("{} ha", n(area_m2 / 10_000.0, 3)),
        );
        ctx.step(
            "Flight lines",
            "the area's width divided by the spacing between lines, rounded up, plus one so the outer lines reach both edges",
            format!("{} m of survey line", n(p.survey_length, 0)),
            format!("{} lines", n(p.lines as f64, 0)),
        );
        ctx.step(
            "Photos",
            "each line's length divided by the distance between photos, rounded up, plus one, plus the extra photos past each end",
            format!(
                "{} m along {} lines",
                n(p.survey_length, 0),
                n(p.lines as f64, 0)
            ),
            // The card prints the count bare; the last step reads the same.
            n(p.shots.len() as f64, 0),
        );
    }
    let mut o = vec![
        ("photos", Json::Num(p.shots.len() as f64)),
        ("lines", Json::Num(p.lines as f64)),
        (
            "survey_length",
            ctx.out("survey_length", m(p.survey_length)),
        ),
        ("path_length", ctx.out("path_length", m(len))),
        (
            "area_size",
            ctx.out(
                "area_size",
                Q {
                    value: area_m2,
                    unit: units::by_symbol(QT::Area, "m2").expect("m2"),
                },
            ),
        ),
    ];
    if let Some(gs) = ctx.quantity("groundspeed")? {
        let gs = gs.base();
        if gs <= 0.0 {
            return Err(ToolError::invalid(
                "/groundspeed",
                "Groundspeed must be positive.",
            ));
        }
        o.push((
            "flight_time",
            ctx.out(
                "flight_time",
                Q {
                    value: len / gs,
                    unit: units::by_symbol(QT::Time, "s").expect("s"),
                },
            ),
        ));
    }
    Ok(Json::obj(o))
}

// ---------------------------------------------------------------- corridor

pub(crate) const CENTER_ROW: &[Field] = &[
    Field::new(
        "lat",
        "Latitude",
        "Decimal degrees, like 40.4406",
        Kind::Quantity {
            q: QT::Angle,
            unit: "deg",
        },
    )
    .required(),
    Field::new(
        "lon",
        "Longitude",
        "Decimal degrees, like -80.002",
        Kind::Quantity {
            q: QT::Angle,
            unit: "deg",
        },
    )
    .required(),
];

const LINE_ROW: &[Field] = &[
    qty(
        "offset",
        "Offset",
        "From the centerline, right positive",
        QT::Length,
        "m",
    )
    .precision(Precision::Decimals(1)),
    Field::new(
        "waypoints",
        "Waypoints",
        "Along this line",
        Kind::List {
            items: WAYPOINT,
            min: 0,
            max: 10_000,
        },
    ),
];

pub static CORRIDOR: ToolDef = ToolDef {
    id: "drone.mission.corridor",
    stability: gp_base::tool::Stability::Stable,
    title: "Corridor mapping lines",
    summary: "Parallel flight lines that follow a centerline (a pipeline, road, or river) across a corridor width, with the line count from your spacing, flown back and forth.",
    aliases: &[
        "corridor mapping",
        "pipeline survey",
        "linear corridor flight plan",
    ],
    keywords: &[
        "corridor",
        "pipeline",
        "road",
        "powerline",
        "offset lines",
        "linear mapping",
    ],
    inputs: &[
        Field::new(
            "centerline",
            "Centerline",
            "Points along the corridor, in order, like 40, -105",
            Kind::List {
                items: CENTER_ROW,
                min: 2,
                max: 5000,
            },
        )
        .required()
        .core(),
        qty("width", "Corridor width", "Like 120 m", QT::Length, "m")
            .required()
            .core(),
        SPACING.required().core(),
    ],
    outputs: &[
        Field::new(
            "line_count",
            "Lines",
            "⌈width / spacing⌉",
            Kind::Number { min: 1.0, max: 1e4 },
        )
        .precision(Precision::Decimals(0)),
        qty(
            "centerline_length",
            "Centerline length",
            "Geodesic",
            QT::Distance,
            "km",
        )
        .precision(Precision::Decimals(3)),
        qty(
            "path_length",
            "Path length",
            "All lines and end turns",
            QT::Distance,
            "km",
        )
        .precision(Precision::Decimals(2)),
        Field::new(
            "lines",
            "Lines",
            "Offsets and waypoints, in flight order",
            Kind::List {
                items: LINE_ROW,
                min: 0,
                max: 10_000,
            },
        ),
    ],
    errors: &[ErrorCode::OutOfDomain, ErrorCode::DegenerateGeometry],
    warnings: &["UNIT_ASSUMED"],
    model: "Offset polylines on a local transverse Mercator plane, mitered at bends (miter length limited to 4× the offset), offsets (k − (n − 1)/2)·spacing",
    accuracy: "Offsets are exact on the plane, true to within 1e-7 across a few kilometers.",
    when_to_use: "Use this to plan a mapping flight along something long and narrow, like a pipeline, road, river, or power line. Give the centerline points in order, the corridor width, and your line spacing, and it lays parallel lines that follow the bends, flown back and forth. It returns each line's offset and waypoints, the centerline length, and the total path, so you can plan batteries and flight time around it.",
    limitations: "The lines are offsets on a local flat plane, so a corridor must stay within 50 km of its middle point; split a longer one. At sharp bends the offset corners are capped at four times the offset, so lines there may not keep an even distance from the centerline. It places no photo points, sets no height, and assumes flat ground. The lines are centered at your spacing, so check that the outer images still cover the full width.",
    references: &[PIX4D],
    examples: &[Example {
        id: "primary",
        title: "A 120 m corridor at 52.5 m spacing",
        input: r#"{"centerline":[{"lat":40.0,"lon":-105.0},{"lat":40.02,"lon":-104.98},{"lat":40.03,"lon":-104.95}],"width":"120 m","line_spacing":"52.5 m"}"#,
        source: "add-drone-suite corridor scenario: three lines at -52.5, 0, and +52.5 m",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "line-geodesic",
        map: &[("path", "lines")],
    }],
    related: &[
        Related {
            id: "drone.mission.survey-grid",
            reason: "alternative",
        },
        Related {
            id: "drone.mission.geofence",
            reason: "next",
        },
        Related {
            id: "drone.mission.export",
            reason: "next",
        },
    ],
    sentence: "Fly {line_count} {plural line_count \"line\" \"lines\"} along {centerline_length} of centerline, {path_length} in all.",
    limits: &[("batchRows", 100)],
    run: run_corridor,
    ..ToolDef::BLANK
};

/// Offsets a polyline by `d` (right positive) with mitered joins.
pub fn offset_line(pts: &[P], d: f64) -> Vec<P> {
    let n = pts.len();
    let normal = |a: P, b: P| {
        let l = hypot(b.0 - a.0, b.1 - a.1);
        ((b.1 - a.1) / l, -(b.0 - a.0) / l) // right-hand normal
    };
    (0..n)
        .map(|i| {
            if i == 0 {
                let nm = normal(pts[0], pts[1]);
                (pts[0].0 + d * nm.0, pts[0].1 + d * nm.1)
            } else if i == n - 1 {
                let nm = normal(pts[n - 2], pts[n - 1]);
                (pts[i].0 + d * nm.0, pts[i].1 + d * nm.1)
            } else {
                let (n1, n2) = (normal(pts[i - 1], pts[i]), normal(pts[i], pts[i + 1]));
                let b = (n1.0 + n2.0, n1.1 + n2.1);
                let bl = hypot(b.0, b.1);
                if bl < 1e-12 {
                    return (pts[i].0 + d * n1.0, pts[i].1 + d * n1.1);
                }
                let cos_half = (b.0 * n1.0 + b.1 * n1.1) / bl;
                let k = (d / cos_half).clamp(-4.0 * d.abs(), 4.0 * d.abs());
                (pts[i].0 + k * b.0 / bl, pts[i].1 + k * b.1 / bl)
            }
        })
        .collect()
}

fn run_corridor(ctx: &mut Ctx) -> Result<Json, ToolError> {
    let rows = ctx.rows("centerline")?;
    let deg = units::by_symbol(QT::Angle, "deg").expect("deg");
    let mut ll = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        let la = ctx
            .row_quantity("centerline", i, r, "lat")?
            .expect("required")
            .to(deg);
        let lo = ctx
            .row_quantity("centerline", i, r, "lon")?
            .expect("required")
            .to(deg);
        ll.push((la, lo));
    }
    let w = positive(ctx, "width", "Corridor width")?;
    let s = positive(ctx, "line_spacing", "Line spacing")?;
    let mid = ll[ll.len() / 2];
    let plane = Plane::new(mid.0, mid.1);
    let pts: Vec<P> = ll.iter().map(|&(a, b)| plane.fwd(a, b)).collect();
    if pts
        .windows(2)
        .any(|w| hypot(w[1].0 - w[0].0, w[1].1 - w[0].1) < 1e-6)
    {
        return Err(ToolError::new(
            ErrorCode::DegenerateGeometry,
            "Two consecutive centerline points are the same.",
        )
        .at("/centerline"));
    }
    if pts.iter().any(|p| hypot(p.0, p.1) > 50_000.0) {
        return Err(ToolError::new(
            ErrorCode::OutOfDomain,
            "Corridors must stay within 50 km of their midpoint; split longer ones.",
        )
        .at("/centerline"));
    }
    let geod = Geodesic::wgs84();
    let center_len: f64 = ll
        .windows(2)
        .map(|w| {
            let d: f64 = geod.inverse(w[0].0, w[0].1, w[1].0, w[1].1);
            d
        })
        .sum();
    let lines_needed = (w / s - 1e-9).ceil().max(1.0);
    if lines_needed > 1_000.0 || lines_needed * pts.len() as f64 > 100_000.0 {
        return Err(ToolError::new(
            ErrorCode::LimitExceeded,
            "That corridor would need more than 1,000 lines or 100,000 waypoints. Use a wider spacing, a narrower corridor, or fewer centerline points.",
        )
        .at("/width"));
    }
    let n = lines_needed as usize;
    let mut lines = Vec::new();
    let mut flown: Vec<(P, &'static str)> = Vec::new();
    for k in 0..n {
        let off = (k as f64 - (n as f64 - 1.0) / 2.0) * s;
        let mut line = offset_line(&pts, off);
        if k % 2 == 1 {
            line.reverse();
        }
        let wp: Vec<(P, &'static str)> = line
            .iter()
            .enumerate()
            .map(|(j, p)| {
                (
                    *p,
                    if j == 0 {
                        "line_start"
                    } else if j + 1 == line.len() {
                        "line_end"
                    } else {
                        "transit"
                    },
                )
            })
            .collect();
        flown.extend(wp.iter().copied());
        lines.push(Json::obj([
            ("offset", m(off).to_json()),
            ("waypoints", waypoints(&plane, &wp, None)),
        ]));
    }
    Ok(Json::obj(vec![
        ("line_count", Json::Num(n as f64)),
        (
            "centerline_length",
            ctx.out("centerline_length", m(center_len)),
        ),
        (
            "path_length",
            ctx.out("path_length", m(path_length(&flown))),
        ),
        ("lines", Json::Arr(lines)),
    ]))
}

// ---------------------------------------------------------------- orbit

const ORBIT_ROW: &[Field] = &[
    Field::new(
        "lat",
        "Latitude",
        "Degrees",
        Kind::Quantity {
            q: QT::Angle,
            unit: "deg",
        },
    )
    .precision(Precision::Decimals(7)),
    Field::new(
        "lon",
        "Longitude",
        "Degrees",
        Kind::Quantity {
            q: QT::Angle,
            unit: "deg",
        },
    )
    .precision(Precision::Decimals(7)),
    Field::new(
        "heading",
        "Heading",
        "Toward the center",
        Kind::Quantity {
            q: QT::Angle,
            unit: "deg",
        },
    )
    .precision(Precision::Decimals(1)),
    Field::new(
        "gimbal_pitch",
        "Gimbal pitch",
        "Negative is down",
        Kind::Quantity {
            q: QT::Angle,
            unit: "deg",
        },
    )
    .precision(Precision::Decimals(1)),
];

pub static ORBIT: ToolDef = ToolDef {
    id: "drone.mission.orbit",
    version: "1.1.0",
    stability: gp_base::tool::Stability::Stable,
    title: "Orbit around a point of interest",
    summary: "Waypoints on a geodesic circle around a point, each with the heading toward the center and the gimbal pitch that keeps a target height centered, like the top of a tower.",
    aliases: &[
        "drone orbit",
        "point of interest orbit",
        "circle mission",
        "tower inspection orbit",
    ],
    keywords: &[
        "orbit",
        "POI",
        "point of interest",
        "circle",
        "gimbal pitch",
        "tower",
        "inspection",
    ],
    inputs: &[
        Field::new(
            "lat",
            "Center latitude",
            "Decimal degrees, like 40.4406",
            Kind::Quantity {
                q: QT::Angle,
                unit: "deg",
            },
        )
        .required()
        .core()
        .angle_range("[-90,90]"),
        Field::new(
            "lon",
            "Center longitude",
            "Decimal degrees, like -80.002",
            Kind::Quantity {
                q: QT::Angle,
                unit: "deg",
            },
        )
        .required()
        .core()
        .angle_range("[-180,180)"),
        qty("radius", "Radius", "Like 50 m", QT::Length, "m")
            .required()
            .core(),
        qty(
            "height",
            "Flight height",
            "Above the center's ground, like 80 m",
            QT::Length,
            "m",
        )
        .required()
        .core(),
        qty(
            "target_height",
            "Target height",
            "What to keep centered, like 60 m (the tower top); default 0 (the base)",
            QT::Length,
            "m",
        )
        .core(),
        Field::new(
            "photos",
            "Photos",
            "Waypoints around the circle; use this or angular step; default 36",
            Kind::Number {
                min: 3.0,
                max: 3600.0,
            },
        ),
        qty(
            "angular_step",
            "Angular step",
            "Largest angle between waypoints; use this or photos, 0.1 to 120 deg",
            QT::Angle,
            "deg",
        )
        .angle_range("[0.1,120]"),
        Field::new(
            "rotation",
            "Direction",
            "clockwise (default) or counterclockwise",
            Kind::Choice(&["clockwise", "counterclockwise"]),
        ),
    ],
    outputs: &[
        qty(
            "gimbal_pitch",
            "Gimbal pitch",
            "−atan((height − target) / radius)",
            QT::Angle,
            "deg",
        )
        .precision(Precision::Decimals(1)),
        qty(
            "circumference",
            "Circumference",
            "Geodesic",
            QT::Length,
            "m",
        )
        .precision(Precision::Decimals(1)),
        qty(
            "photo_spacing",
            "Photo spacing",
            "Along the circle",
            QT::Length,
            "m",
        )
        .precision(Precision::Decimals(1)),
        Field::new(
            "photo_count",
            "Photo count",
            "Number of waypoints and photos",
            Kind::Number {
                min: 3.0,
                max: 3600.0,
            },
        )
        .precision(Precision::Decimals(0)),
        qty(
            "angular_step_used",
            "Angular step used",
            "Equal angle between waypoints",
            QT::Angle,
            "deg",
        )
        .precision(Precision::Decimals(3)),
        Field::new(
            "waypoints",
            "Waypoints",
            "In flight order",
            Kind::List {
                items: ORBIT_ROW,
                min: 0,
                max: 3600,
            },
        ),
    ],
    errors: &[ErrorCode::InvalidInput, ErrorCode::OutOfDomain],
    warnings: &["UNIT_ASSUMED"],
    model: "Geodesic direct from the center at equal azimuth steps (Karney 2013); heading = reverse azimuth; pitch = −atan(Δh / r)",
    accuracy: "Exact geodesic positions; heights are relative to the center's ground level.",
    when_to_use: "Use this to plan a circle around a tower, chimney, statue, or building for inspection photos or a 3D model. Give the center, the radius, your flight height, and the height you want centered in the frame, and it returns evenly spaced waypoints with the heading toward the center and the gimbal pitch at each one. It also gives the length of the circle and the spacing between photos.",
    limitations: "Every waypoint shares one height and one gimbal pitch, so a tall object may need several orbits at different heights. Heights are above the ground at the center, and ground that slopes under the circle changes your real clearance. Positions are geodesic on the WGS84 ellipsoid, but nothing checks for guy wires, trees, or other obstacles along the path. It plans no speed or flight time.",
    references: &[KARNEY, MISSION_PATTERNS_SPEC],
    examples: &[Example {
        id: "primary",
        title: "A 60 m tower, 50 m radius, flying at 80 m",
        input: r#"{"lat":40.0,"lon":-105.0,"radius":"50 m","height":"80 m","target_height":"60 m","photos":12}"#,
        source: "add-drone-suite orbit scenario: gimbal pitch -21.8° (atan(20/50)), heading toward the center",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "line-geodesic",
        map: &[("path", "waypoints")],
    }],
    related: &[
        Related {
            id: "drone.mission.survey-grid",
            reason: "alternative",
        },
        Related {
            id: "drone.mission.facade",
            reason: "alternative",
        },
        Related {
            id: "drone.mission.export",
            reason: "next",
        },
    ],
    sentence: "Point the camera {gimbal_pitch} and fly the {circumference} circle.",
    limits: &[("batchRows", 100)],
    assumptions: &[Assumption {
        name: "Default orbit waypoint and photo count (product choice)",
        value: "36",
        unit: "photos",
        source: "geoprims-mission-patterns-spec",
    }],
    run: run_orbit,
    ..ToolDef::BLANK
};

fn run_orbit(ctx: &mut Ctx) -> Result<Json, ToolError> {
    let deg = units::by_symbol(QT::Angle, "deg").expect("deg");
    let lat = ctx.req_quantity("lat")?.to(deg);
    let lon = ctx.req_quantity("lon")?.to(deg);
    if !(-89.0..=89.0).contains(&lat) {
        return Err(ToolError::new(
            ErrorCode::OutOfDomain,
            "The center must be between 89° S and 89° N.",
        )
        .at("/lat"));
    }
    let r = positive(ctx, "radius", "Radius")?;
    let h = ctx.req_quantity("height")?.base();
    let t = ctx.quantity("target_height")?.map_or(0.0, |q| q.base());
    let photos = ctx.number("photos")?;
    let angular_step = ctx.quantity("angular_step")?;
    let n = match (photos, angular_step) {
        (Some(_), Some(_)) => {
            return Err(ToolError::invalid(
                "/angular_step",
                "Give the photo count or the angular step, not both.",
            ));
        }
        (Some(photos), None) => photos.round() as usize,
        (None, Some(step)) => {
            let step = step.to(deg);
            if !(0.1..=120.0).contains(&step) {
                return Err(ToolError::invalid(
                    "/angular_step",
                    "The angular step must be between 0.1° and 120°.",
                ));
            }
            (360.0 / step).ceil() as usize
        }
        (None, None) => 36,
    };
    let cw = ctx.choice("rotation")? != Some("counterclockwise");
    let pitch = -atan((h - t) / r).to_degrees();
    let geod = Geodesic::wgs84();
    let dq = |v: f64| {
        Q {
            value: v,
            unit: deg,
        }
        .to_json()
    };
    let mut wps = Vec::new();
    let mut circ = 0.0;
    let mut prev: Option<(f64, f64)> = None;
    for k in 0..=n {
        let az = if cw {
            360.0 * k as f64 / n as f64
        } else {
            -360.0 * k as f64 / n as f64
        };
        let (la, lo, az2): (f64, f64, f64) = geod.direct(lat, lon, az, r);
        if let Some((pla, plo)) = prev {
            let d: f64 = geod.inverse(pla, plo, la, lo);
            circ += d;
        }
        prev = Some((la, lo));
        if k < n {
            let heading = (az2 + 180.0).rem_euclid(360.0);
            wps.push(Json::obj([
                ("lat", dq(la)),
                ("lon", dq((lo + 540.0).rem_euclid(360.0) - 180.0)),
                ("heading", dq(heading)),
                ("gimbal_pitch", dq(pitch)),
            ]));
        }
    }
    // Chords undercount the arc slightly; use the geodesic circle's arc length.
    let arc = circ * (core::f64::consts::PI / n as f64) / sin(core::f64::consts::PI / n as f64);
    Ok(Json::obj(vec![
        (
            "gimbal_pitch",
            ctx.out(
                "gimbal_pitch",
                Q {
                    value: pitch,
                    unit: deg,
                },
            ),
        ),
        ("circumference", ctx.out("circumference", m(arc))),
        ("photo_spacing", ctx.out("photo_spacing", m(arc / n as f64))),
        ("photo_count", Json::Num(n as f64)),
        (
            "angular_step_used",
            ctx.out(
                "angular_step_used",
                Q {
                    value: 360.0 / n as f64,
                    unit: deg,
                },
            ),
        ),
        ("waypoints", Json::Arr(wps)),
    ]))
}
