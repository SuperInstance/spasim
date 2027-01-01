//! Three-dimensional helpers: SPASIM's heading convention and its projection.
//!
//! SPASIM does not use rotation matrices. A heading is two angles — `ro` ("roll", the
//! polar angle measured from +z) and `thta` ("theta", the azimuth in the xy-plane) — and
//! the `move` unit advances an object by
//!
//! ```text
//!   x += crot*ctht*r ;  y += crot*stht*r ;  z += srot*r          (lines 462–464)
//! ```
//!
//! with `crot = cos(90-ro) = sin(ro)` and `srot = sin(90-ro) = cos(ro)`. That is a
//! spherical-coordinate forward vector. The listing hand-rolled `asin`, `atan2`, `min`
//! and `max` (`max(i,j)=(i+j+abs(i-j))/2 $$note, no < or > ops`) because TUTOR lacked
//! them; Rust's standard library supplies them, so the port is shorter and exact.

use core::ops::{Add, AddAssign, Div, Mul, Neg, Sub};

/// A point or direction in universe units. The universe spans ±100,000 units
/// (`randu wx1,10&5\2` then centre on zero, line 216–217).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec3 {
    /// x
    pub x: f64,
    /// y
    pub y: f64,
    /// z
    pub z: f64,
}

impl Vec3 {
    /// Construct.
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }
    /// The origin.
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);
    /// From the `xoc/yoc/zoc` triple.
    pub fn from_array(a: [f64; 3]) -> Self {
        Self::new(a[0], a[1], a[2])
    }
    /// As an array.
    pub const fn to_array(self) -> [f64; 3] {
        [self.x, self.y, self.z]
    }
    /// Squared norm.
    pub fn dot(self, o: Self) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    /// Squared length (`rads(i,j)` in the listing).
    pub fn norm2(self) -> f64 {
        self.dot(self)
    }
    /// Length.
    pub fn norm(self) -> f64 {
        self.norm2().sqrt()
    }
    /// Unit vector, or `None` at the origin (TUTOR would have produced `.` here).
    pub fn normalized(self) -> Option<Self> {
        let n = self.norm();
        if n > 0.0 && n.is_finite() {
            Some(self / n)
        } else {
            None
        }
    }
    /// Cross product.
    pub fn cross(self, o: Self) -> Self {
        Self::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }
    /// Linear interpolation.
    pub fn lerp(self, o: Self, t: f64) -> Self {
        self * (1.0 - t) + o * t
    }
    /// Are all components finite?
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
    /// Component-wise `min` (the listing's `min` was scalar-only).
    pub fn min(self, o: Self) -> Self {
        Self::new(self.x.min(o.x), self.y.min(o.y), self.z.min(o.z))
    }
    /// Component-wise `max`.
    pub fn max(self, o: Self) -> Self {
        Self::new(self.x.max(o.x), self.y.max(o.y), self.z.max(o.z))
    }
}

impl Add for Vec3 {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl AddAssign for Vec3 {
    fn add_assign(&mut self, o: Self) {
        *self = *self + o;
    }
}
impl Sub for Vec3 {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Mul<f64> for Vec3 {
    type Output = Self;
    fn mul(self, s: f64) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }
}
impl Mul<Vec3> for f64 {
    type Output = Vec3;
    fn mul(self, v: Vec3) -> Vec3 {
        v * self
    }
}
impl Div<f64> for Vec3 {
    type Output = Self;
    fn div(self, s: f64) -> Self {
        Self::new(self.x / s, self.y / s, self.z / s)
    }
}
impl Neg for Vec3 {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y, -self.z)
    }
}

/// A heading: `ro` is the polar angle from +z in degrees, `thta` the azimuth in degrees.
/// TUTOR normalised both to `[0, 360)` each tick (`finro←360.frac(finro/360.)`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Heading {
    /// Polar angle from +z, degrees.
    pub ro: f64,
    /// Azimuth in the xy-plane, degrees.
    pub thta: f64,
}

impl Default for Heading {
    /// Sign-on orientation: `ro←finro←90` (line 207) — pointing along +x.
    fn default() -> Self {
        Self {
            ro: 90.0,
            thta: 0.0,
        }
    }
}

impl Heading {
    /// Normalise both angles into `[0, 360)`.
    pub fn normalized(self) -> Self {
        // `finro←360.frac(finro/360.)` — keep the fractional turn, in [0, 360).
        let n = |a: f64| 360.0 * (a / 360.0).rem_euclid(1.0);
        Self {
            ro: n(self.ro),
            thta: n(self.thta),
        }
    }
    /// The forward unit vector `(sin ro cos thta, sin ro sin thta, cos ro)` — the
    /// `(crot*ctht, crot*stht, srot)` of line 462–464.
    pub fn forward(self) -> Vec3 {
        let (sr, cr) = self.ro.to_radians().sin_cos();
        let (st, ct) = self.thta.to_radians().sin_cos();
        Vec3::new(sr * ct, sr * st, cr)
    }
    /// Recover a heading from a direction (the inverse of [`Heading::forward`]).
    pub fn from_forward(v: Vec3) -> Option<Self> {
        let u = v.normalized()?;
        let ro = u.z.clamp(-1.0, 1.0).acos().to_degrees();
        let thta = u.y.atan2(u.x).to_degrees();
        Some(Self { ro, thta }.normalized())
    }
    /// The listing's turn step: move each angle toward the target by at most `wr`,
    /// snapping when already within `wr` (lines 421–424).
    pub fn turn_toward(self, target: Self, wr: f64) -> Self {
        let step = |from: f64, to: f64| -> f64 {
            let mut d = to - from;
            // Choose the shorter way round the circle.
            if d > 180.0 {
                d -= 360.0;
            } else if d < -180.0 {
                d += 360.0;
            }
            if d.abs() < wr {
                to
            } else {
                from + wr * d.signum()
            }
        };
        Self {
            ro: step(self.ro, target.ro),
            thta: step(self.thta, target.thta),
        }
        .normalized()
    }
    /// Signed angular difference (target − self) in degrees, in (−180, 180].
    pub fn angular_distance(self, target: Self) -> f64 {
        (target.forward() - self.forward())
            .norm()
            .asin()
            .to_degrees()
            .max(0.0)
    }
}

/// A camera derived exactly as the `setup`/`setup1` units derive it (lines 472–491).
///
/// The eye sits at the controlled object; the view point is `dist` units ahead along the
/// object's heading; the view direction is the unit vector from eye to view point. The
/// screen's half-width in world units at the view point is 5, so the view cone's
/// cosine is `vr = dist/sqrt(25+dist^2)` (line 204) — the test `teams` uses to decide
/// whether an object is on screen (`branch wr_vr,1obj,x`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// Eye position (`ox,oy,oz`).
    pub eye: Vec3,
    /// View point (`vpx,vpy,vpz`).
    pub view_point: Vec3,
    /// Unit view direction (`cx,cy,cz`).
    pub dir: Vec3,
    /// Eye-to-view-point distance (`dist`), the magnification.
    pub dist: f64,
    /// `1/sqrt(1-cz^2)` — the reciprocal of the sine of the view direction's polar angle.
    pub rs3: f64,
    /// Screen sign (`dirflg`), +1 or −1 depending on whether the viewer is "upside down".
    pub dirflg: f64,
}

impl Camera {
    /// Build the camera from an eye, a heading and a view distance (`setup` + `setup1`).
    pub fn new(eye: Vec3, heading: Heading, dist: f64, magdir: f64) -> Self {
        // wx1 = magdir*5*cro ; vpz = magdir*5*sro + oz ; vpx = wx1*cth + ox ; vpy = wx1*sth + oy
        let f = heading.forward();
        let view_point = eye + f * (magdir * 5.0);
        let dir = (view_point - eye)
            .normalized()
            .unwrap_or(Vec3::new(1.0, 0.0, 0.0));
        let rs3 = 1.0 / (1.0 - dir.z * dir.z).sqrt().max(f64::MIN_POSITIVE);
        // dirflg = 1 + 2*((ro<0 & ro>-180) | ro>180)  — after normalisation ro is in [0,360),
        // so the flag is −1 when the viewer has rolled past vertical.
        let upside = heading.ro > 180.0;
        let dirflg = if upside { -1.0 } else { 1.0 };
        Self {
            eye,
            view_point: eye + dir * dist,
            dir,
            dist,
            rs3,
            dirflg,
        }
    }

    /// Is a world point inside the view cone? `wr >= vr` where `wr` is the cosine of the
    /// angle between the view direction and the point (line 526).
    pub fn in_view(&self, point: Vec3) -> bool {
        let rel = point - self.eye;
        let n = rel.norm();
        if n == 0.0 {
            return false;
        }
        let wr = rel.dot(self.dir) / n;
        let vr = self.dist / (25.0 + self.dist * self.dist).sqrt();
        wr >= vr
    }

    /// Perspective projection in the spirit of `create` (lines 640–645): returns
    /// screen coordinates in plotter units (x ∈ [−255,255], y ∈ [−176,173]; the PLATO
    /// screen was 512×512 with `scalex 5`, `scaley 3.5`) and the depth `k`.
    ///
    /// Returns `None` when the point is behind the eye.
    pub fn project(&self, point: Vec3) -> Option<(f64, f64, f64)> {
        let t = point - self.eye;
        let depth = t.dot(self.dir);
        if depth <= 1e-9 {
            return None;
        }
        let k = self.dist / depth;
        let scaled = self.eye + t * k;
        let d = scaled - self.view_point;
        // screen x: (dx*cy - dy*cx)*rs3 ; screen y: dz*rs3*dirflg  (lines 619–620, 644–645)
        let sx = (d.x * self.dir.y - d.y * self.dir.x) * self.rs3;
        let sy = d.z * self.rs3 * self.dirflg;
        Some((sx, sy, k))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forward_matches_tutor_convention() {
        // ro=90, thta=0 → (1,0,0): the sign-on heading points along +x.
        let f = Heading::default().forward();
        assert!((f - Vec3::new(1.0, 0.0, 0.0)).norm() < 1e-12);
        // ro=0 → +z.
        let f = Heading { ro: 0.0, thta: 0.0 }.forward();
        assert!((f - Vec3::new(0.0, 0.0, 1.0)).norm() < 1e-12);
        // ro=90, thta=90 → +y.
        let f = Heading {
            ro: 90.0,
            thta: 90.0,
        }
        .forward();
        assert!((f - Vec3::new(0.0, 1.0, 0.0)).norm() < 1e-12);
    }

    #[test]
    fn heading_round_trips() {
        for h in [
            Heading::default(),
            Heading {
                ro: 37.0,
                thta: 200.0,
            },
            Heading {
                ro: 179.0,
                thta: 359.0,
            },
        ] {
            let back = Heading::from_forward(h.forward()).unwrap();
            assert!(
                (back.forward() - h.forward()).norm() < 1e-9,
                "{h:?} -> {back:?}"
            );
        }
    }

    #[test]
    fn turn_moves_toward_target_by_at_most_wr() {
        let h = Heading {
            ro: 90.0,
            thta: 0.0,
        };
        let t = Heading {
            ro: 90.0,
            thta: 50.0,
        };
        let one = h.turn_toward(t, 10.0);
        assert!((one.thta - 10.0).abs() < 1e-9);
        let snap = h.turn_toward(t, 60.0);
        assert!((snap.thta - 50.0).abs() < 1e-9);
        // Shorter way round the circle.
        let back = Heading {
            ro: 90.0,
            thta: 350.0,
        }
        .turn_toward(
            Heading {
                ro: 90.0,
                thta: 10.0,
            },
            10.0,
        );
        assert!((back.thta - 0.0).abs() < 1e-9);
    }

    #[test]
    fn camera_view_cone() {
        let cam = Camera::new(Vec3::ZERO, Heading::default(), 10.0, 1.0);
        assert!(cam.in_view(Vec3::new(100.0, 0.0, 0.0)));
        assert!(cam.in_view(Vec3::new(100.0, 40.0, 0.0)));
        assert!(!cam.in_view(Vec3::new(-100.0, 0.0, 0.0)));
        assert!(!cam.in_view(Vec3::new(100.0, 400.0, 0.0)));
        // World +y is screen-left: the listing's x is (Δx·cy − Δy·cx)·rs3.
        let (sx, _sy, _k) = cam.project(Vec3::new(100.0, 10.0, 0.0)).unwrap();
        assert!(sx < 0.0);
        assert!(cam.project(Vec3::new(-100.0, 0.0, 0.0)).is_none());
    }

    #[test]
    fn listing_max_equals_std_max() {
        for (a, b) in [(3.0f64, 9.0f64), (-5.0, 2.0), (0.0, 0.0), (1e10, -1e10)] {
            assert_eq!((a + b + (a - b).abs()) / 2.0, a.max(b));
        }
    }
}
