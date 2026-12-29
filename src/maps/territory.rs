//! The two halves of every table: green and growing around the casino on the left, volcanic goblin wasteland
//! around the camp on the right. A lava river runs down the middle; troops hold the line where the road crosses it.
use super::{spline, water::bubble, Biome, MapDef, Prop, PropKind, Track, MAPS, ROAD_W};
use crate::{gfx::*, sprites};
use macroquad::prelude::*;
use std::sync::OnceLock;

const LAVA: Color = rgb(255, 106, 24);
const HOT: Color = rgb(255, 214, 92);
const CELL: f32 = 5.; // the ground tint is worked out per cell this big, then smoothed
pub(super) const LAVA_R: f32 = 24.; // half the lava river's width
const REACH: f32 = 60.; // the road must cross the middle cleanly this far to each side

#[derive(Clone, Copy, PartialEq)]
enum Detail { Wilted, Mushroom, Grass, Flower, Clover }

/// Small decoration painted on the ground; it never blocks anything.
pub(super) struct Bit { pos: Vec2, kind: Detail, size: f32 }

/// Where a map splits into two halves: screen x of the lava river.
/// None if the road wanders back over the middle, or crosses it on a steep slope.
pub fn split(map: &MapDef) -> Option<f32> {
    // easier maps lean towards more ground for the player
    let aim = match map.difficulty { "Easy" => 680., "Medium" => 650., "Hard" => 620., _ => 600. };
    let pts = spline(&map.pts.iter().map(|&(x, y)| vec2(x, y)).collect::<Vec<_>>());
    let mut best: Option<(f32, f32)> = None;
    for x in (540..=740).step_by(5).map(|x| x as f32) {
        let near = |p: &Vec2| (p.x - x).abs() <= REACH;
        let (Some(a), Some(b)) = (pts.iter().position(near), pts.iter().rposition(near)) else { continue };
        let stretch = pts[a..=b].windows(2).map(|w| w[0].distance(w[1])).sum::<f32>() / (pts[b].x - pts[a].x);
        if !pts[a..=b].iter().all(near) || !(1. ..1.25).contains(&stretch.max(1.)) || pts[b].x - pts[a].x < REACH * 1.6 {
            continue;
        }
        let cost = (stretch - 1.) * 2. + (x - aim).abs() / 300.;
        if best.is_none_or(|(c, _)| cost < c) {
            best = Some((cost, x));
        }
    }
    best.map(|(_, x)| x)
}

/// The maps you can pick: only those with two clean halves (user request). The rest stay in `MAPS`, so
/// saved records keep their places and a run already under way on one can be finished.
pub fn tables() -> &'static [usize] {
    static TABLES: OnceLock<Vec<usize>> = OnceLock::new();
    TABLES.get_or_init(|| (0..MAPS.len()).filter(|&i| split(&MAPS[i]).is_some() && !RETIRED.contains(&MAPS[i].name)).collect())
}

/// Maps that split but aren't offered any more (user request: Sidewinder Stake looked just like Cactus Crown).
const RETIRED: [&str; 1] = ["Sidewinder Stake"];

/// Smooth random blobs, 0 to 1.
fn noise(p: Vec2) -> f32 {
    let at = |x: f32, y: f32| ((x * 127.1 + y * 311.7).sin() * 43758.547).rem_euclid(1.);
    let (c, f) = (p.floor(), p - p.floor());
    let f = f * f * (Vec2::splat(3.) - 2. * f);
    let row = |y: f32| at(c.x, y) * (1. - f.x) + at(c.x + 1., y) * f.x;
    row(c.y) * (1. - f.y) + row(c.y + 1.) * f.y
}

/// The lava river's x at height `y`: it winds gently around `middle`.
pub(super) fn rift(middle: f32, y: f32) -> f32 {
    middle + (noise(vec2(middle, y / 95.)) - 0.5) * 52.
}

impl Track {
    /// Finds the rift and the front. Maps without two clean halves just split where the road last crosses the middle.
    pub(super) fn find_split(&mut self, map: &MapDef) {
        self.middle = split(map).unwrap_or(W / 2.);
        self.front = self.cum[self.pts.iter().rposition(|&p| !self.wasteland(p)).unwrap_or(0)];
        self.water.foul_from = self.middle;
    }

    /// Whether `p` is on the goblins' half.
    pub fn wasteland(&self, p: Vec2) -> bool {
        p.x > rift(self.middle, p.y)
    }

    /// Whether a circle touches the lava river.
    pub fn in_lava(&self, p: Vec2, margin: f32) -> bool {
        (p.x - rift(self.middle, p.y)).abs() < LAVA_R + margin
    }

    /// Blights the scenery in the wasteland and scatters small decoration on both halves.
    pub(super) fn settle(&mut self, seed: u64) {
        let mut props = std::mem::take(&mut self.props); // nothing grows in the lava
        props.retain(|p| matches!(p.kind, PropKind::Fountain | PropKind::Fixture(_)) || !self.in_lava(p.pos, p.r + 6.));
        self.props = props;
        let sides: Vec<bool> = self.props.iter().map(|p| self.wasteland(p.pos)).collect();
        for (p, side) in self.props.iter_mut().zip(sides) {
            p.blighted = side;
        }
        let mut rng = Lcg(seed.wrapping_mul(0xD1B54A32D192ED03) | 1); // its own, so the scenery stays where it was
        let (mut wild, mut waste) = (50, 18); // how many still to place on each half (fewer: the maps looked cluttered)
        for _ in 0..1800 {
            let (p, roll, size) = (vec2(rng.range(14., W - 14.), rng.range(20., FIELD_H - 14.)), rng.f(), rng.range(0.8, 1.3));
            use Detail::*;
            let kind = if self.wasteland(p) {
                match roll { r if r < 0.55 => Wilted, _ => Mushroom }
            } else if self.biome == Biome::Casino {
                continue; // your half of the casino floor is simply clean
            } else {
                // clover only grows in the forest: on sand or snow it looked out of place
                match roll { r if r < 0.55 => Grass, r if r < 0.85 || self.biome != Biome::Forest => Flower, _ => Clover }
            };
            let r = if matches!(kind, Wilted | Mushroom) { 15. * size } else { 9. * size };
            if !self.in_lava(p, r + 8.) && self.open(p, r) {
                let left = if self.wasteland(p) { &mut waste } else { &mut wild };
                if *left > 0 {
                    *left -= 1;
                    self.bits.push(Bit { pos: p, kind, size });
                }
            }
        }
        self.bits.sort_by(|a, b| a.pos.y.total_cmp(&b.pos.y));
    }

    /// Whether a circle is clear of the road, water, scenery and other decoration.
    fn open(&self, p: Vec2, r: f32) -> bool {
        self.dist_to(p) > ROAD_W / 2. + r + 6. && !self.water.touches(p, r + 8.)
            && self.props.iter().all(|q| q.pos.distance(p) > q.r + r)
            && self.bits.iter().all(|b| b.pos.distance(p) > r + 14.)
    }

    fn bake_territory(&self) -> Texture2D {
        let (w, h) = ((W / CELL) as usize, (FIELD_H / CELL) as usize);
        // your half's (greenery, how strong): the forest gets a little lusher; deserts, snow and autumn keep their
        // own ground (user request: the map should look like its name, and the green patches hid the sand and snow)
        let autumn = self.style.as_ref().is_some_and(|s| s.autumn());
        let (green, much) = match self.biome {
            Biome::Forest if !autumn => (rgb(92, 178, 74), 0.3),
            _ => (WHITE, 0.),
        };
        let mut image = Image::gen_image_color(w as u16, h as u16, BLANK);
        for i in 0..w * h {
            let p = vec2((i % w) as f32 + 0.5, (i / w) as f32 + 0.5) * CELL;
            let blotch = noise(p / 48.) * 0.65 + noise(p / 17. + 31.) * 0.35;
            let k = if self.wasteland(p) { 0. } else { much * (0.35 + 0.65 * ((blotch - 0.25) * 2.5).clamp(0., 1.)) };
            let c = alpha(green, k);
            image.set_pixel((i % w) as u32, (i / w) as u32, c);
        }
        let tex = Texture2D::from_image(&image);
        tex.set_filter(FilterMode::Linear);
        tex
    }

    /// Paints both halves, the lava between them and their decoration, over the plain ground and under the road.
    pub(super) fn draw_territory(&self) {
        let tex = self.tint.get_or_init(|| self.bake_territory());
        draw_texture_ex(tex, 0., 0., WHITE, DrawTextureParams { dest_size: Some(vec2(W, FIELD_H)), ..Default::default() });
        sprites::draw_wasteland(|y| rift(self.middle, y), (self.middle * 0.618).fract());
        sprites::draw_lava(|y| rift(self.middle, y));
        for b in &self.bits {
            b.draw();
        }
    }

    /// Glints drifting down the lava, and embers on the wind.
    pub(super) fn draw_embers(&self, time: f32) {
        for i in 0..14 {
            let (a, b) = (i as f32 * 0.618, i as f32 * 0.377);
            let t = (time * 0.045 + a).fract();
            let y = FIELD_H * t;
            let x = rift(self.middle, y) + (b.fract() - 0.5) * 26.;
            let glow = 0.5 + 0.5 * (time * 2.2 + a * 7.).sin();
            draw_ellipse(x, y, 2.6, 6. + 4. * b.fract(), 0., alpha(HOT, 0.5 * glow * (t * std::f32::consts::PI).sin().min(0.4) / 0.4));
        }
        for i in 0..26 {
            let (a, b) = (i as f32 * 0.618, i as f32 * 0.377);
            let t = (time * (0.09 + 0.05 * b.fract()) + a).fract();
            let x = self.middle + 30. + a.fract() * (W - self.middle - 36.) + (time * 0.9 + b * 9.).sin() * 10.;
            let y = FIELD_H * (1. - t);
            draw_circle(x, y, 1.2 + 1.2 * b.fract(), alpha(mix(HOT, LAVA, t), 0.8 * (t * std::f32::consts::PI).sin()));
        }
    }

    /// The road's colour at distance `d`: scorched past the front.
    pub(super) fn scorch(&self, c: Color, d: f32) -> Color {
        mix(c, mix(c, rgb(84, 70, 68), 0.72), ((d - self.front) / 24. + 0.5).clamp(0., 1.))
    }
}

/// Draws a prop on the goblins' half with their own art, whatever grew there before. False if the art isn't loaded.
pub(super) fn draw_blighted(p: &Prop, sway: f32, time: f32) -> bool {
    use PropKind::*;
    // goblin prop cell, width / r, ground line / r, sways?
    let (cell, wide, base, sways) = match p.kind {
        Fixture(_) | Fountain => return false,
        Tree | Cactus => (0, 3., 0.9, true),
        Pine | SnowPine => (1, 2.3, 1., true),
        Bush | Barrel | Tumbleweed | Drift => (2, 2.5, 0.7, true),
        Rock | Mesa | Sandstone | IceRock | Snowman => (3, 2.5, 0.7, false),
        Pond | IcePond => (4, 2.4, 0.66, false),
        Flowers | Tuft => (5, 3., 0.5, false),
        Mushroom | Skull | Bones => (6, 2.6, 0.5, false),
        Dice | Chips | Card => (7, 2.4, 0.8, false),
    };
    let (x, y, r) = (p.pos.x, p.pos.y, p.r);
    let gy = y + base * r;
    if cell < 4 {
        shadow(x + 2., gy - 1., r * 0.95, r * 0.3);
    }
    if !sprites::draw_blight(cell, x, gy, wide * r, if sways { sway * 0.01 } else { 0. }) {
        return false;
    }
    if cell == 4 {
        for (i, (dx, dy)) in [(-0.62, 0.08), (-0.1, 0.42), (0.02, 0.02), (0.72, 0.12), (0.38, 0.36)].into_iter().enumerate() {
            let k = i as f32;
            bubble(vec2(x + dx * r, y + dy * r), r * (0.07 + 0.03 * (k * 2.4).sin().abs()), time * (0.3 + 0.05 * k) + k * 0.37 + x * 0.01);
        }
    }
    true
}

impl Bit {
    fn draw(&self) {
        let (x, y, s) = (self.pos.x, self.pos.y, self.size);
        match self.kind {
            Detail::Wilted => {
                sprites::draw_blight(5, x, y + 9. * s, 34. * s, 0.);
            }
            Detail::Mushroom => {
                sprites::draw_blight(6, x, y + 10. * s, 29. * s, 0.);
            }
            Detail::Grass => {
                for (dx, lean, tall) in [(-4., -3., 7.), (-1.5, -1., 10.), (1.5, 1.5, 9.), (4., 3.5, 6.)] {
                    draw_line(x + dx * s, y, x + (dx + lean) * s, y - tall * s, 2., if tall > 8. { rgb(86, 168, 70) } else { rgb(62, 138, 62) });
                }
            }
            Detail::Flower => {
                let petal = [rgb(255, 250, 245), rgb(250, 208, 76), rgb(244, 140, 176), rgb(170, 140, 235)][(x as usize) % 4];
                for (dx, dy) in [(-5., 1.), (4., -2.), (1., 5.)] {
                    let (fx, fy) = (x + dx * s, y + dy * s);
                    draw_line(fx, fy, fx, fy + 5., 1.4, rgb(72, 148, 66));
                    for a in 0..5 {
                        let a = a as f32 * 1.257;
                        draw_circle(fx + a.cos() * 2.1, fy + a.sin() * 2.1, 1.5, petal);
                    }
                    draw_circle(fx, fy, 1.2, rgb(238, 178, 48));
                }
            }
            Detail::Clover => {
                draw_ellipse(x, y + 1., 11. * s, 5. * s, 0., alpha(rgb(70, 150, 70), 0.75));
                for (dx, dy) in [(-5., 0.), (0., -2.), (5., 0.5), (-1., 3.)] {
                    draw_circle(x + dx * s, y + dy * s, 2.3 * s, rgb(104, 188, 88));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_table_has_two_clean_halves() {
        for &i in tables() {
            let (m, t) = (&MAPS[i], Track::new(&MAPS[i], i as u64 + 1));
            assert!((540. ..=740.).contains(&t.middle), "{}: the rift is near the middle", m.name);
            assert!(t.in_lava(t.pos(t.front), 0.), "{}: the front is at the rift", m.name);
            assert!(t.front > 260. && t.front < t.len() - 250., "{}: room on both sides ({} of {})", m.name, t.front, t.len());
            // the road never wanders back over the rift
            for (p, &d) in t.pts.iter().zip(&t.cum).filter(|(p, _)| !t.in_lava(**p, 0.)) {
                assert_eq!(t.wasteland(*p), d > t.front, "{} at {p:?}", m.name);
            }
            assert!(t.props.iter().all(|p| !t.in_lava(p.pos, p.r)), "{}: scenery in the lava", m.name);
            let waste = t.bits.iter().filter(|b| t.wasteland(b.pos)).count();
            assert!(waste >= 10 && t.bits.len() - waste >= 10, "{}: too bare", m.name);
        }
    }
}
