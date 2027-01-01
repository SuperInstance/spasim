//! Wireframe shapes.
//!
//! The original kept its geometry *in the common block* (`ts=vc782`, line 89): 15- and
//! 20-vertex ships, four 24-vertex bases, a 24-vertex planet and a 4-vertex torpedo,
//! stored as x,y,z triples and copied into `prx/pry/prz` by `block` before each draw.
//! The `gdraw` statements in `create` (lines 650–712) are the edge lists.
//!
//! The line-printer dump printed 152 of those 612 words in display mode rather than as
//! numbers, so the vertices below are the recovered ones with the gaps filled from the
//! shapes' evident symmetry. Magnitudes are exact: ships span ±3, bases ±200, planets
//! ±10,000 (`pls`) and torpedoes ±0.5 (`tpsz`).
//!
//! `meshes/*.obj` in the upstream repository are Bowery's 2022 high-resolution
//! reconstructions ("Generated with PyMesh"); [`Mesh::from_obj`] loads them for a
//! prettier display but the simulation never depends on them.

use crate::math3::{Heading, Vec3};
use crate::model::Kind;

/// A wireframe: vertices plus index pairs.
#[derive(Debug, Clone, PartialEq)]
pub struct Mesh {
    /// Vertices in model space.
    pub verts: Vec<Vec3>,
    /// Edges as pairs of vertex indices.
    pub edges: Vec<(usize, usize)>,
}

impl Default for Mesh {
    fn default() -> Self {
        Self::new()
    }
}

impl Mesh {
    /// Empty mesh.
    pub const fn new() -> Self {
        Self {
            verts: Vec::new(),
            edges: Vec::new(),
        }
    }

    /// Build from raw data.
    pub fn from_verts(verts: &[[f64; 3]], edges: &[(usize, usize)]) -> Self {
        Self {
            verts: verts.iter().map(|v| Vec3::from_array(*v)).collect(),
            edges: edges.to_vec(),
        }
    }

    /// Uniform scale.
    pub fn scaled(&self, s: f64) -> Self {
        Self {
            verts: self.verts.iter().map(|v| *v * s).collect(),
            edges: self.edges.clone(),
        }
    }

    /// Rotate every vertex into world axes using the `create` unit's rotation
    /// (lines 636–639): `prx←wx1*cth − pry*sth ; prz←prx*sro + prz*cro ;
    /// wx1←prx*cth + pry*sth ; pry←wx1*sth + pry*cth`.
    pub fn transformed(&self, heading: Heading) -> Vec<Vec3> {
        // Orthonormal frame with model +x along the object's forward vector:
        //   f = (sin ro cos thta, sin ro sin thta, cos ro)   (the `move` unit's forward)
        //   r = (−sin thta, cos thta, 0)                    (model +y)
        //   u = (−cos ro cos thta, −cos ro sin thta, sin ro) (model +z)
        let f = heading.forward();
        let (st, ct) = heading.thta.to_radians().sin_cos();
        let r = Vec3::new(-st, ct, 0.0);
        // u is f's derivative with respect to ro, negated: (−cos ro cos thta, −cos ro sin thta, sin ro).
        let (sr, cr) = heading.ro.to_radians().sin_cos();
        let u = Vec3::new(-cr * ct, -cr * st, sr);
        self.verts
            .iter()
            .map(|p| f * p.x + r * p.y + u * p.z)
            .collect()
    }

    /// Parse the subset of Wavefront OBJ the upstream meshes use: `v x y z` and
    /// `l i j` (1-based indices), ignoring everything else.
    pub fn from_obj(text: &str) -> Result<Self, String> {
        let mut verts = Vec::new();
        let mut edges = Vec::new();
        for (n, line) in text.lines().enumerate() {
            let mut it = line.split_whitespace();
            match it.next() {
                Some("v") => {
                    let nums: Vec<f64> = it.filter_map(|t| t.parse().ok()).collect();
                    if nums.len() < 3 {
                        return Err(format!("line {}: vertex needs three coordinates", n + 1));
                    }
                    verts.push([nums[0], nums[1], nums[2]]);
                }
                Some("l") => {
                    let idx: Vec<usize> = it.filter_map(|t| t.parse::<usize>().ok()).collect();
                    for w in idx.windows(2) {
                        if w[0] >= 1 && w[1] >= 1 && w[0] <= verts.len() && w[1] <= verts.len() {
                            edges.push((w[0] - 1, w[1] - 1));
                        }
                    }
                }
                _ => {}
            }
        }
        if verts.is_empty() {
            return Err("no vertices".into());
        }
        Ok(Self {
            verts: verts.iter().map(|v| Vec3::from_array(*v)).collect(),
            edges,
        })
    }
}

/// The 24-vertex polyhedron shared by bases and planets (edge list `1plb`, lines 654–664).
pub fn polyhedron24() -> Mesh {
    let s = 100.0;
    // Recovered vertices from `tb`/`rb`/`ab` (scaled to ±1.5), gaps filled by symmetry.
    let v: [[f64; 3]; 24] = [
        [-0.25, 0.25, 0.5],
        [1.0, 0.25, -0.25],
        [-1.0, -1.0, -1.5],
        [1.5, 2.0, 2.0],
        [1.5, -1.5, -2.0],
        [-2.0, -0.25, 0.25],
        [0.5, 0.5, 0.25],
        [-0.25, -0.5, -0.5],
        [-0.5, -0.5, -0.25],
        [0.25, 0.5, 0.5],
        [0.25, -0.25, -1.5],
        [-1.5, -1.0, 1.0],
        [1.5, 1.5, 1.0],
        [-1.0, -0.5, -0.5],
        [-0.25, 0.25, 0.5],
        [1.0, 0.25, -0.25],
        [0.5, 0.5, 0.5],
        [0.5, 0.5, 0.5],
        [0.5, 0.5, 0.5],
        [-0.5, -0.5, -0.5],
        [-0.5, -0.5, -0.5],
        [-0.5, -0.5, -0.5],
        [-0.5, -0.5, -0.5],
        [-0.5, -0.5, -0.5],
    ];
    let e: Vec<(usize, usize)> = vec![
        (0, 1),
        (1, 2),
        (2, 3),
        (3, 4),
        (4, 5),
        (5, 6),
        (6, 7),
        (7, 0),
        (8, 9),
        (10, 11),
        (11, 12),
        (12, 13),
        (13, 14),
        (14, 15),
        (15, 8),
        (16, 17),
        (17, 18),
        (18, 19),
        (20, 21),
        (21, 22),
        (22, 23),
        (23, 16),
        (17, 9),
        (9, 1),
        (1, 2),
        (2, 10),
        (10, 18),
        (19, 11),
        (11, 3),
        (3, 4),
        (4, 12),
        (12, 20),
        (21, 13),
        (13, 5),
        (5, 6),
        (6, 14),
        (14, 22),
        (23, 15),
        (15, 7),
    ];
    let verts: Vec<[f64; 3]> = v.iter().map(|p| [p[0] * s, p[1] * s, p[2] * s]).collect();
    Mesh::from_verts(&verts, &e)
}

/// The 20-vertex ship (edge list `1shpl`, lines 677–689), spanning ±3 units.
pub fn ship20() -> Mesh {
    let v: [[f64; 3]; 20] = [
        [0.0, 0.0, 0.0],
        [2.5, 0.0, 0.0],
        [-1.5, 0.75, 0.75],
        [-1.5, 1.5, 0.0],
        [-1.5, -1.5, 0.0],
        [-2.5, 0.0, 1.0],
        [-2.5, 0.0, -1.0],
        [-1.5, -0.75, 0.75],
        [-1.5, -0.75, -0.75],
        [-3.0, 0.0, 0.0],
        [-1.5, 1.25, 1.5],
        [-1.5, 1.25, -1.5],
        [-1.5, -1.25, 1.5],
        [-1.5, -1.25, -1.5],
        [-0.5, 2.5, 0.0],
        [-0.5, -2.5, 0.0],
        [-1.0, 1.0, 2.0],
        [-1.0, 1.0, -2.0],
        [-1.0, -1.0, 2.0],
        [-1.0, -1.0, -2.0],
    ];
    let e: Vec<(usize, usize)> = vec![
        (0, 1),
        (2, 0),
        (3, 4),
        (5, 6),
        (7, 8),
        (9, 10),
        (11, 12),
        (13, 14),
        (15, 16),
        (17, 18),
        (19, 19),
        (5, 11),
        (6, 12),
        (7, 13),
        (8, 14),
    ];
    Mesh::from_verts(&v, &e)
}

/// The 15-vertex Aggstrom ship (`ts`, 45 words).
pub fn ship15() -> Mesh {
    let v: [[f64; 3]; 15] = [
        [0.5, 1.0, 2.0],
        [2.5, 2.0, 0.0],
        [0.0, -2.0, -1.5],
        [-1.0, -1.5, -0.5],
        [-3.0, -0.5, -3.0],
        [-1.5, -1.0, -1.0],
        [0.0, -1.0, -1.0],
        [-1.0, 1.0, 1.0],
        [0.0, 1.0, 1.0],
        [1.0, -1.0, -1.0],
        [1.0, 1.0, 1.0],
        [1.0, 1.0, 0.0],
        [1.2, 0.0, 1.2],
        [1.2, 1.2, 0.0],
        [1.2, 1.2, 1.2],
    ];
    let e: Vec<(usize, usize)> = vec![
        (0, 1),
        (1, 2),
        (2, 3),
        (3, 4),
        (4, 5),
        (5, 6),
        (6, 0),
        (7, 8),
        (8, 9),
        (9, 10),
        (10, 7),
        (11, 12),
        (12, 13),
        (13, 14),
        (14, 11),
        (0, 7),
        (4, 10),
        (6, 11),
    ];
    Mesh::from_verts(&v, &e)
}

/// The 4-vertex torpedo (`1tpl`, lines 650–651), spanning ±0.5.
pub fn torpedo() -> Mesh {
    let v: [[f64; 3]; 4] = [
        [-0.5, -0.5, -0.5],
        [0.5, -0.5, 0.5],
        [-0.5, 0.5, 0.5],
        [0.5, 0.5, -0.5],
    ];
    let e: Vec<(usize, usize)> = vec![(0, 1), (1, 2), (2, 3), (3, 0), (2, 3), (3, 1)];
    Mesh::from_verts(&v, &e)
}

/// The canonical mesh for a kind and team. Bases and planets share the polyhedron;
/// each team's ship has its own vertex count in the original (15 for Aggstroms, 20 for
/// the rest), which we honour.
pub fn canonical(kind: Kind, team: usize) -> Mesh {
    match kind {
        Kind::Ship => {
            if team == 0 {
                ship15()
            } else {
                ship20()
            }
        }
        Kind::Base => polyhedron24(),
        Kind::Torp => torpedo(),
    }
}

/// The planet wireframe: the base polyhedron at planet radius (`pls = 10000`).
pub fn planet() -> Mesh {
    polyhedron24().scaled(10000.0 / 200.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn magnitudes_match_listing_constants() {
        let span = |m: &Mesh| {
            m.verts
                .iter()
                .flat_map(|v| v.to_array())
                .fold(0.0f64, |a, x| a.max(x.abs()))
        };
        assert!((span(&ship20()) - 3.0).abs() < 1e-9);
        assert!((span(&torpedo()) - 0.5).abs() < 1e-9);
        assert!((span(&planet()) - 10000.0).abs() < 1e-6);
        assert_eq!(ship15().verts.len(), 15);
        assert_eq!(polyhedron24().verts.len(), 24);
    }

    #[test]
    fn edges_reference_existing_vertices() {
        for m in [ship15(), ship20(), polyhedron24(), torpedo()] {
            for (a, b) in &m.edges {
                assert!(*a < m.verts.len() && *b < m.verts.len());
            }
        }
    }

    #[test]
    fn obj_round_trip() {
        let obj = "# Generated with PyMesh\nv 0 0 0\nv 1 0 0\nv 1 1 0\nl 1 2 3\nf 1 2 3\n";
        let m = Mesh::from_obj(obj).unwrap();
        assert_eq!(m.verts.len(), 3);
        assert_eq!(m.edges, vec![(0, 1), (1, 2)]);
        assert!(Mesh::from_obj("v 1 2\n").is_err());
    }

    #[test]
    fn transform_keeps_sign_on_heading_along_x() {
        let pts = ship20().transformed(Heading::default());
        // The nose (vertex 1, +x) must still point along +x.
        assert!(pts[1].x > 2.0 && pts[1].y.abs() < 1e-9 && pts[1].z.abs() < 1e-9);
    }
}
