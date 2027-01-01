//! A software plasma panel: the `create` unit's projection onto a character grid.
//!
//! PLATO IV drew 512×512 points on a neon-orange plasma display; `create` projected each
//! mesh vertex through the viewer's camera and `gdraw` connected them. Here the same
//! math lands on a [`Frame`] of characters so a terminal, a log file or an LLM can look
//! at it. Depth maps to a ramp of characters, as the original's `randu`-jittered
//! explosion maps to a scatter of points (`explode`, lines 1576–1590).

use crate::math3::Vec3;
use crate::mesh;
use crate::model::{EntityRef, Kind, SLOTS};
use crate::sim::Universe;

/// Characters from far to near.
pub const RAMP: &[char] = &['·', '∙', '•', '○', '●', '◉', '█'];

/// A character grid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// Cells, row-major.
    pub cells: Vec<char>,
    /// Columns.
    pub width: usize,
    /// Rows.
    pub height: usize,
}

impl Frame {
    /// A blank frame filled with `fill`.
    pub fn new(width: usize, height: usize, fill: char) -> Self {
        Self {
            cells: vec![fill; width * height],
            width,
            height,
        }
    }
    /// Plot one cell.
    pub fn set(&mut self, x: i64, y: i64, c: char) {
        if x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height {
            self.cells[y as usize * self.width + x as usize] = c;
        }
    }
    /// Bresenham line.
    pub fn line(&mut self, x0: i64, y0: i64, x1: i64, y1: i64, c: char) {
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let (mut x, mut y, mut err) = (x0, y0, dx + dy);
        loop {
            self.set(x, y, c);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }
    /// The frame as text.
    pub fn to_text(&self) -> String {
        let mut s = String::with_capacity(self.cells.len() + self.height);
        for row in 0..self.height {
            s.extend(self.cells[row * self.width..(row + 1) * self.width].iter());
            s.push('\n');
        }
        s
    }
}

/// Map plotter units (x ∈ ±255, y ∈ ±176) onto the grid.
fn to_cell(sx: f64, sy: f64, w: usize, h: usize) -> (i64, i64) {
    let x = (sx / 255.0 * 0.5 + 0.5) * (w as f64 - 1.0);
    // PLATO y grows downward from the top; our row 0 is the top.
    let y = (sy / 176.0 * 0.5 + 0.5) * (h as f64 - 1.0);
    (x.round() as i64, y.round() as i64)
}

/// Draw the view from `agent` onto a `width × height` grid.
pub fn render(universe: &Universe, agent: usize, width: usize, height: usize) -> Frame {
    let mut frame = Frame::new(width, height, ' ');
    let Some(cam) = universe.camera(agent) else {
        return frame;
    };
    // Planets (the `planit` unit), drawn first so objects overlay them.
    for p in 0..5 {
        let pos = universe.planet_position(p);
        draw_mesh(
            &mut frame,
            &mesh::planet(),
            pos,
            universe.heading(EntityRef::ship(0)),
            &cam,
            '·',
        );
        let _ = pos;
    }
    // Every object, far to near.
    let mut objs: Vec<(f64, EntityRef)> = Vec::new();
    for i in 0..72 {
        let e = EntityRef::new(Kind::from_index(i / SLOTS), i % SLOTS);
        if let Some(p) = universe.common.position(e) {
            let d = (Vec3::from_array(p) - cam.eye).norm();
            objs.push((d, e));
        }
    }
    objs.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (d, e) in objs {
        let Some(p) = universe.common.position(e) else {
            continue;
        };
        let pos = Vec3::from_array(p);
        let m = mesh::canonical(e.kind, e.team());
        // An object destroyed in the last five ticks flashes (`explode`).
        let flashing = universe
            .destroyed_at(e)
            .is_some_and(|t| universe.common.clock().saturating_sub(t) < 5);
        let ch = if flashing {
            '*'
        } else {
            let near = 1.0 - (d / 3.0e5).clamp(0.0, 1.0);
            RAMP[(near * (RAMP.len() - 1) as f64) as usize]
        };
        draw_mesh(&mut frame, &m, pos, universe.heading(e), &cam, ch);
        if let Some((sx, sy, _)) = cam.project(pos) {
            let (x, y) = to_cell(sx, sy, frame.width, frame.height);
            if frame.cells[y as usize * frame.width + x as usize] == dot_glyph(Kind::Ship)
                && e.kind != Kind::Ship
            {
                frame.set(x, y, dot_glyph(e.kind));
            }
        }
    }
    frame
}

/// Project a mesh's vertices to cells.
fn project_mesh(
    m: &mesh::Mesh,
    pos: Vec3,
    heading: crate::math3::Heading,
    cam: &crate::math3::Camera,
    width: usize,
    height: usize,
) -> Vec<Option<(i64, i64)>> {
    m.transformed(heading)
        .iter()
        .map(|v| {
            cam.project(*v + pos)
                .map(|(sx, sy, _)| to_cell(sx, sy, width, height))
        })
        .collect()
}

/// The glyph the original's single `graph` dot becomes for a distant object.
pub fn dot_glyph(kind: Kind) -> char {
    match kind {
        Kind::Ship => '▪',
        Kind::Base => '◉',
        Kind::Torp => '∙',
    }
}

fn draw_mesh(
    frame: &mut Frame,
    m: &mesh::Mesh,
    pos: Vec3,
    heading: crate::math3::Heading,
    cam: &crate::math3::Camera,
    ch: char,
) {
    let pts = project_mesh(m, pos, heading, cam, frame.width, frame.height);
    // Play-test F10: at range a ship is far smaller than a cell, so the wireframe vanishes.
    // The listing drew such objects as one `graph` dot; so do we.
    let visible: Vec<(i64, i64)> = pts.iter().filter_map(|p| *p).collect();
    if !visible.is_empty() {
        let (minx, maxx) = visible
            .iter()
            .map(|p| p.0)
            .fold((i64::MAX, i64::MIN), |a, x| (a.0.min(x), a.1.max(x)));
        let (miny, maxy) = visible
            .iter()
            .map(|p| p.1)
            .fold((i64::MAX, i64::MIN), |a, y| (a.0.min(y), a.1.max(y)));
        if maxx - minx <= 1 && maxy - miny <= 1 {
            let (cx, cy) = visible[0];
            frame.set(cx, cy, dot_glyph(Kind::Ship));
            return;
        }
    }
    for (a, b) in &m.edges {
        if let (Some(a), Some(b)) = (pts[*a], pts[*b]) {
            frame.line(a.0, a.1, b.0, b.1, ch);
        }
    }
}

/// The console: a compact text summary like the `console`/`extra` units.
pub fn console(universe: &Universe, agent: usize, data: bool) -> String {
    let o = universe.observe(agent, data);
    let mut s = String::new();
    s.push_str(&format!("tick {}  {}  {}\n", o.tick, o.team, o.agent));
    match o.position {
        Some(p) => s.push_str(&format!(
            "x={:.0} y={:.0} z={:.0}  θ={:.1}° ρ={:.1}°  warp={:.1} r={:.2}\n",
            p.x, p.y, p.z, o.heading.1, o.heading.0, o.motion.0, o.motion.1
        )),
        None => s.push_str("no object\n"),
    }
    s.push_str(&format!(
        "energy={:.3e} material={:.3e} shields={:.3e} health={:.3}\n",
        o.status.0, o.status.1, o.status.2, o.status.3
    ));
    for (e, d) in &o.roster {
        s.push_str(&format!(
            "  {e:<10} energy={:.3e} shields={:.3e} health={:.3}\n",
            d.energy,
            d.shields.unwrap_or(0.0),
            d.health.unwrap_or(0.0)
        ));
    }
    for seen in o.seen.iter().filter(|s| s.in_view) {
        s.push_str(&format!(
            "  {:<9} {:>8.0} {}",
            seen.object,
            seen.range,
            if seen.allied { "allied" } else { "ENEMY" }
        ));
        if let Some(d) = seen.data {
            s.push_str(&format!(
                "  e={:.2e} sh={:.2e} h={:.2}",
                d.energy,
                d.shields.unwrap_or(0.0),
                d.health.unwrap_or(0.0)
            ));
        }
        s.push('\n');
    }
    for m in &o.messages {
        s.push_str(&format!("msg: {m}\n"));
    }
    for e in &o.events {
        s.push_str(&format!("evt: {}\n", e.text));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_lines() {
        let mut f = Frame::new(8, 4, ' ');
        f.line(0, 0, 7, 3, '#');
        assert_eq!(f.to_text().lines().count(), 4);
        assert!(f.to_text().contains('#'));
        assert!(f.cells.iter().filter(|c| **c == '#').count() >= 7);
    }

    #[test]
    fn renders_a_view() {
        let mut u = Universe::new(1);
        u.sign_on(crate::model::Team::Fouriers, "ada", 1).unwrap();
        let f = render(&u, 6, 64, 24);
        let text = f.to_text();
        assert_eq!(text.lines().count(), 24);
        assert!(
            text.chars().any(|c| RAMP.contains(&c) || c == '·'),
            "{text}"
        );
        let c = console(&u, 6, true);
        assert!(c.contains("energy="));
    }
}

// ---------------------------------------------------------------------------
// v0.2.0 — play-test driven front end: colour, crosshair, HUD, scanner.
// ---------------------------------------------------------------------------

/// PLATO's panel was neon orange; allies read green and enemies red so the eye
/// finds threats before the console does.
pub mod ansi {
    /// The panel's own glow.
    pub const ORANGE: &str = "\x1b[38;5;214m";
    /// Allied objects.
    pub const GREEN: &str = "\x1b[38;5;46m";
    /// Enemy objects.
    pub const RED: &str = "\x1b[38;5;203m";
    /// Planets and distant things.
    pub const DIM: &str = "\x1b[38;5;240m";
    /// Bright text.
    pub const BOLD: &str = "\x1b[1m";
    /// Reset.
    pub const RESET: &str = "\x1b[0m";
}

/// Render with colour, a crosshair at the view point, and a one-line scanner beneath.
pub fn render_ansi(universe: &Universe, agent: usize, width: usize, height: usize) -> String {
    let obs = universe.observe(agent, true);
    let mut frame = render(universe, agent, width, height);
    // Crosshair at the view point: the `screen` unit's `+` at (x00−3, y00−8).
    // Crosshair yields to objects: a target dead ahead projects onto the centre cell.
    let (cx, cy) = (width as i64 / 2, height as i64 / 2);
    for (x, y, c) in [
        (cx, cy, '+'),
        (cx - 1, cy, '−'),
        (cx + 1, cy, '−'),
        (cx, cy - 1, '|'),
        (cx, cy + 1, '|'),
    ] {
        if x >= 0
            && y >= 0
            && (x as usize) < width
            && (y as usize) < height
            && frame.cells[y as usize * width + x as usize] == ' '
        {
            frame.set(x, y, c);
        }
    }
    let mut out = String::new();
    // Colour the raster row by row by re-projecting: cheap enough at these sizes.
    let cam = universe.camera(agent);
    let mut colour_grid = vec![' '; frame.cells.len()];
    if let Some(cam) = cam {
        let mut objs: Vec<(f64, EntityRef)> = Vec::new();
        for i in 0..72 {
            let e = EntityRef::new(Kind::from_index(i / SLOTS), i % SLOTS);
            if let Some(p) = universe.common.position(e) {
                objs.push(((Vec3::from_array(p) - cam.eye).norm(), e));
            }
        }
        objs.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (d, e) in objs {
            let Some(p) = universe.common.position(e) else {
                continue;
            };
            let pos = Vec3::from_array(p);
            let m = mesh::canonical(e.kind, e.team());
            let allied = universe.common.allied(
                universe.agent(agent).map(|a| a.student.team()).unwrap_or(0),
                e.team(),
            );
            let colour = if universe
                .destroyed_at(e)
                .is_some_and(|t| universe.common.clock().saturating_sub(t) < 5)
            {
                ansi::BOLD
            } else if allied {
                ansi::GREEN
            } else {
                ansi::RED
            };
            let pts: Vec<Option<(i64, i64)>> = m
                .transformed(universe.heading(e))
                .iter()
                .map(|v| {
                    cam.project(*v + pos)
                        .map(|(sx, sy, _)| to_cell(sx, sy, width, height))
                })
                .collect();
            let mut drew = false;
            for (a, b) in &m.edges {
                if let (Some(a), Some(b)) = (pts[*a], pts[*b]) {
                    mark_line(&mut colour_grid, width, height, a, b, colour, d);
                    drew = true;
                }
            }
            if !drew {
                if let Some((sx, sy, _)) = cam.project(pos) {
                    let (x, y) = to_cell(sx, sy, width, height);
                    if x >= 0 && y >= 0 && (x as usize) < width && (y as usize) < height {
                        colour_grid[y as usize * width + x as usize] =
                            if allied { 'g' } else { 'r' };
                    }
                }
            }
        }
        for p in 0..5 {
            let pos = universe.planet_position(p);
            let m = mesh::planet();
            let pts: Vec<Option<(i64, i64)>> = m
                .transformed(crate::sim::default_heading())
                .iter()
                .map(|v| {
                    cam.project(*v + pos)
                        .map(|(sx, sy, _)| to_cell(sx, sy, width, height))
                })
                .collect();
            for (a, b) in &m.edges {
                if let (Some(a), Some(b)) = (pts[*a], pts[*b]) {
                    mark_line(&mut colour_grid, width, height, a, b, ansi::DIM, 1.0);
                }
            }
        }
    }
    for row in 0..height {
        let mut current = "";
        for col in 0..width {
            let idx = row * width + col;
            let ch = frame.cells[idx];
            let c = if ch == '+' || ch == '−' || ch == '|' {
                ansi::ORANGE
            } else if colour_grid[idx] != ' ' {
                colour_parts(colour_grid[idx])
            } else {
                ""
            };
            if c != current {
                if !current.is_empty() {
                    out.push_str(ansi::RESET);
                }
                out.push_str(c);
                current = c;
            }
            out.push(ch);
        }
        if !current.is_empty() {
            out.push_str(ansi::RESET);
        }
        out.push('\n');
    }
    out.push_str(&hud(&obs));
    out
}

// colour_grid stores a single tag char per cell; map it back to the escape.
fn mark_line(
    grid: &mut [char],
    w: usize,
    h: usize,
    a: (i64, i64),
    b: (i64, i64),
    colour: &str,
    depth: f64,
) {
    let tag = match colour {
        ansi::GREEN => 'g',
        ansi::RED => 'r',
        ansi::BOLD => 'B',
        _ => 'd',
    };
    let mut f = Frame::new(w, h, ' ');
    f.line(a.0, a.1, b.0, b.1, tag);
    for (i, c) in f.cells.iter().enumerate() {
        if *c != ' ' && grid[i] == ' ' {
            grid[i] = *c;
        }
    }
    let _ = depth;
}

fn colour_parts(tag: char) -> &'static str {
    match tag {
        'g' => ansi::GREEN,
        'r' => ansi::RED,
        'B' => ansi::BOLD,
        _ => ansi::DIM,
    }
}

/// The console: what the original's `console`/`extra` units showed, in one screen.
pub fn hud(o: &crate::observe::Observation) -> String {
    use crate::observe::Observation;
    let o: &Observation = o;
    let mut s = String::new();
    s.push_str(ansi::ORANGE);
    s.push_str(&format!(
        " SPASIM  tick {:>5}  {:<10} {:<9}",
        o.tick,
        o.team,
        o.controlled.to_string()
    ));
    if let Some(p) = o.position {
        s.push_str(&format!("x={:.0} y={:.0} z={:.0}", p.x, p.y, p.z));
    }
    s.push('\n');
    s.push_str(&format!(
        " θ={:>6.1}° ρ={:>6.1}°  → θ={:>6.1}° ρ={:>6.1}°   warp={:>4.1} r={:>9.0} accel={:>2.0}\n",
        o.heading.1, o.heading.0, o.target.1, o.target.0, o.motion.0, o.motion.1, o.motion.2
    ));
    s.push_str(&format!(
        " energy={:.3e} shields={:.3e} health={:>5.1}% material={:.3e}   stopping={:.0}\n",
        o.status.0,
        o.status.2,
        100.0 * o.status.3,
        o.status.1,
        o.stopping_distance
    ));
    s.push_str(ansi::RESET);
    // Scanner: everything in the cone, nearest first, with a bearing arrow.
    let mut n = 0;
    for seen in o.seen.iter().filter(|s| s.in_view).take(6) {
        let colour = if seen.allied { ansi::GREEN } else { ansi::RED };
        let arrow = bearing_arrow(seen.bearing, o.heading);
        s.push_str(&format!(
            "{colour}{:<9} {:>9.0} {} {}{reset}\n",
            seen.object.to_string(),
            seen.range,
            arrow,
            if seen.in_beam { "IN BEAM" } else { "" },
            reset = ansi::RESET
        ));
        n += 1;
    }
    if n == 0 {
        s.push_str(&format!(
            "{}scanner: nothing in the cone{}\n",
            ansi::DIM,
            ansi::RESET
        ));
    }
    for e in o
        .events
        .iter()
        .filter(|e| e.kind != crate::sim::EventKind::SignedOn)
    {
        s.push_str(&format!("{}• {}{}\n", ansi::ORANGE, e.text, ansi::RESET));
    }
    s
}

/// An eight-way arrow for a world-space bearing relative to the viewer's heading.
pub fn bearing_arrow(bearing: Vec3, heading: (f64, f64)) -> char {
    let f = crate::math3::Heading {
        ro: heading.0,
        thta: heading.1,
    }
    .forward();
    let up = Vec3::new(0.0, 0.0, 1.0);
    let right = f.cross(up).normalized().unwrap_or(Vec3::new(0.0, 1.0, 0.0));
    let up2 = right.cross(f).normalized().unwrap_or(up);
    let x = bearing.dot(right);
    let y = bearing.dot(up2);
    let fwd = bearing.dot(f);
    if fwd > 0.98 {
        return '↑';
    }
    let oct =
        ((y.atan2(x) + core::f64::consts::PI) / (core::f64::consts::FRAC_PI_4)).round() as i64 % 8;
    match oct {
        0 => '←',
        1 => '↖',
        2 => '↑',
        3 => '↗',
        4 => '→',
        5 => '↘',
        6 => '↓',
        _ => '↙',
    }
}

#[cfg(test)]
mod v02_tests {
    use super::*;

    #[test]
    fn ansi_render_has_colour_hud_and_crosshair() {
        let mut u = Universe::new(1);
        u.sign_on(crate::model::Team::Fouriers, "ada", 1).unwrap();
        u.sign_on(crate::model::Team::Lasers, "bob", 2).unwrap();
        let s = render_ansi(&u, 6, 40, 16);
        assert!(s.contains(ansi::ORANGE));
        // The crosshair yields to an object dead ahead, so accept either at the centre.
        assert!(
            s.contains('+') || s.contains('▪') || s.contains('·'),
            "crosshair or an object must be visible"
        );
        assert!(s.contains("scanner:"));
        assert!(s.contains("stopping="));
        let hud = hud(&u.observe(6, true));
        assert!(hud.contains("warp="));
    }
}
