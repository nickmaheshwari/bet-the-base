//! Round "sticker" figures, in the style of the collaborator's BetTheBase (`art.rs` there):
//! a character is a list of capsules and polygons, and one dark outline is drawn under all the fills.
//! Local coordinates: y points up, feet at 0, facing right; one unit is `s` pixels.
use crate::gfx::INK;
use macroquad::prelude::*;

enum Part {
    Cap(Vec2, Vec2, f32, Color),
    Poly(Vec<Vec2>, Color),
}

pub struct Fig {
    at: Vec2,
    dir: f32,
    s: f32,
    rot: f32, // tip over around the feet (corpses), radians
    parts: Vec<Part>,
}

impl Fig {
    pub fn new(x: f32, y: f32, dir: f32, s: f32) -> Fig {
        Fig { at: vec2(x, y), dir, s, rot: 0., parts: vec![] }
    }
    pub fn tipped(mut self, rot: f32) -> Fig {
        self.rot = rot;
        self
    }
    fn p(&self, x: f32, y: f32) -> Vec2 {
        let (sn, cs) = self.rot.sin_cos();
        let (x, y) = (x * cs - y * sn, x * sn + y * cs);
        self.at + vec2(x * self.dir, -y) * self.s
    }
    pub fn cap(&mut self, a: (f32, f32), b: (f32, f32), r: f32, c: Color) {
        self.parts.push(Part::Cap(self.p(a.0, a.1), self.p(b.0, b.1), r * self.s, c));
    }
    pub fn dot(&mut self, x: f32, y: f32, r: f32, c: Color) {
        self.cap((x, y), (x, y), r, c);
    }
    pub fn poly(&mut self, pts: &[(f32, f32)], c: Color) {
        let v = pts.iter().map(|p| self.p(p.0, p.1)).collect();
        self.parts.push(Part::Poly(v, c));
    }
    pub fn legs(&mut self, walk: f32, c: Color) {
        let a = (walk * 0.16).sin() * 7.;
        self.cap((-4., 16.), (-4. + a, 3.), 3.6, c);
        self.cap((4., 16.), (4. - a, 3.), 3.6, c);
    }
    pub fn face(&mut self, x: f32, y: f32, c: Color) {
        self.dot(x, y, 9.5, c);
    }
    pub fn eye(&mut self, x: f32, y: f32) {
        self.cap((x, y - 1.2), (x, y + 1.2), 1.3, INK);
    }
    /// Only the outline, filled in: for heroes you haven't unlocked yet.
    pub fn silhouette(mut self) {
        for part in &mut self.parts {
            match part {
                Part::Cap(.., c) | Part::Poly(_, c) => *c = INK,
            }
        }
        self.draw(0., 1., false);
    }
    /// `flash` whitens (hit flash), `fade` < 1 makes it see-through (fading corpses), `dim` greys it (disabled).
    pub fn draw(self, flash: f32, fade: f32, dim: bool) {
        let o = (1.8 * self.s).clamp(1.2, 3.5);
        let ink = Color { a: fade, ..INK };
        for part in &self.parts {
            match part {
                Part::Cap(a, b, r, _) => capsule(*a, *b, r + o, ink),
                Part::Poly(v, _) => {
                    for i in 0..v.len() {
                        capsule(v[i], v[(i + 1) % v.len()], o, ink);
                    }
                }
            }
        }
        let tone = |c: Color| {
            let c = c.to_vec().lerp(WHITE.to_vec(), flash * 0.8);
            let c = if dim { c.lerp(vec4(0.6, 0.55, 0.5, 1.), 0.6) } else { c };
            Color::new(c.x, c.y, c.z, c.w * fade)
        };
        for part in &self.parts {
            match part {
                Part::Cap(a, b, r, c) => capsule(*a, *b, *r, tone(*c)),
                Part::Poly(v, c) => {
                    for i in 1..v.len() - 1 {
                        draw_triangle(v[0], v[i], v[i + 1], tone(*c));
                    }
                }
            }
        }
    }
}

pub fn capsule(a: Vec2, b: Vec2, r: f32, c: Color) {
    let n = (10. + r * 0.8).min(36.) as u8;
    draw_poly(a.x, a.y, n, r, 0., c);
    if a.distance_squared(b) > 0.01 {
        draw_line(a.x, a.y, b.x, b.y, r * 2., c);
        draw_poly(b.x, b.y, n, r, 0., c);
    }
}
