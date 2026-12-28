//! The two sides of every map: green and growing around the casino, trashed and poisoned around the goblin
//! camp. They meet at the front (`Track::front`), where troops hold the line.
use super::{Biome, Prop, PropKind, Track, ROAD_W};
use crate::gfx::*;
use macroquad::prelude::*;

/// Tint for scenery on the goblin side: withered plants, sludge for ponds.
const WITHERED: Color = rgb(172, 146, 160);
const SLUDGE: Color = rgb(190, 226, 84);
const POISON: Color = rgb(150, 205, 50);
const CELL: f32 = 5.; // the territory tint is worked out per cell this big, then smoothed

#[derive(Clone, Copy, PartialEq)]
enum Litter { Puddle, Crack, Can, Barrel, Bone, Stump, Grass, Flower, Clover }

/// Small decoration painted on the ground; it never blocks anything.
pub(super) struct Bit { pos: Vec2, kind: Litter, size: f32 }

/// How far along the road the front aims for: the easier the map, the more ground is yours.
pub fn front_share(difficulty: &str) -> f32 {
    match difficulty {
        "Easy" => 0.6,
        "Medium" => 0.52,
        "Hard" => 0.45,
        _ => 0.4,
    }
}

/// Smooth random blobs, 0 to 1.
fn noise(p: Vec2) -> f32 {
    let at = |x: f32, y: f32| ((x * 127.1 + y * 311.7).sin() * 43758.547).rem_euclid(1.);
    let (c, f) = (p.floor(), p - p.floor());
    let f = f * f * (Vec2::splat(3.) - 2. * f);
    let row = |y: f32| at(c.x, y) * (1. - f.x) + at(c.x + 1., y) * f.x;
    row(c.y) * (1. - f.y) + row(c.y + 1.) * f.y
}

impl Track {
    /// How level the road is around `d`: 1 = it runs straight across the screen for 90px each way.
    pub(super) fn level(&self, d: f32) -> f32 {
        let flat = |x: f32| (self.pos(x + 6.) - self.pos(x - 6.)).normalize_or_zero().x.abs();
        (-5..=5).map(|i| flat(d + i as f32 * 18.).powi(2)).sum::<f32>() / 11.
    }

    /// Where the two sides meet: the most level stretch of road near the share this difficulty aims for.
    pub(super) fn find_front(&self, difficulty: &str) -> f32 {
        let (len, share) = (self.len(), front_share(difficulty));
        let score = |f: f32| self.level(f * len) - (f - share).abs();
        (0..=80).map(|i| share - 0.2 + 0.005 * i as f32).filter(|f| f * len < len - 260.)
            .max_by(|a, b| score(*a).total_cmp(&score(*b))).unwrap_or(0.5) * len
    }

    /// Whether `p` is goblin ground: the road nearest to it is past the front.
    pub fn poisoned(&self, p: Vec2) -> bool {
        let near = (0..self.pts.len()).step_by(4).min_by(|&a, &b| self.pts[a].distance_squared(p).total_cmp(&self.pts[b].distance_squared(p)));
        near.is_some_and(|i| self.cum[i] > self.front)
    }

    /// Withers the scenery on the goblin side and scatters small decoration on both.
    pub(super) fn settle(&mut self, seed: u64) {
        let sides: Vec<bool> = self.props.iter().map(|p| self.poisoned(p.pos)).collect();
        for (p, side) in self.props.iter_mut().zip(sides) {
            p.poisoned = side;
        }
        let mut rng = Lcg(seed.wrapping_mul(0xD1B54A32D192ED03) | 1); // its own, so the scenery stays where it was
        for _ in 0..1500 {
            if self.bits.len() >= 150 {
                break;
            }
            let (p, roll, size) = (vec2(rng.range(14., W - 14.), rng.range(70., FIELD_H - 14.)), rng.f(), rng.range(0.8, 1.25));
            use Litter::*;
            let kind = if self.poisoned(p) {
                match roll { r if r < 0.2 => Puddle, r if r < 0.45 => Crack, r if r < 0.62 => Can, r if r < 0.72 => Barrel, r if r < 0.86 => Bone, _ => Stump }
            } else if self.biome == Biome::Casino {
                continue; // your half of the casino floor is simply clean
            } else {
                match roll { r if r < 0.55 => Grass, r if r < 0.85 => Flower, _ => Clover }
            };
            let r = if kind == Puddle { 20. * size } else { 9. };
            let clear = self.dist_to(p) > ROAD_W / 2. + r + 6. && !self.water.touches(p, r + 8.)
                && self.props.iter().all(|q| q.pos.distance(p) > q.r + r) && self.bits.iter().all(|b| b.pos.distance(p) > r + 14.);
            if clear {
                self.bits.push(Bit { pos: p, kind, size });
            }
        }
        self.bits.sort_by(|a, b| a.pos.y.total_cmp(&b.pos.y));
    }

    /// How much of each cell is goblin ground (0 to 1), with a ragged, soft border between the sides.
    fn territory(&self) -> (usize, usize, Vec<f32>) {
        let (w, h) = ((W / CELL) as usize, (FIELD_H / CELL) as usize);
        let mut side: Vec<f32> = (0..w * h).map(|i| {
            let p = vec2((i % w) as f32 + 0.5, (i / w) as f32 + 0.5) * CELL;
            let jag = vec2(noise(p / 22.), noise(p / 22. + 57.)) - 0.5;
            if self.poisoned(p + jag * 34.) { 1. } else { 0. }
        }).collect();
        for _ in 0..2 {
            side = (0..w * h).map(|i| {
                let (x, y) = (i % w, i / w);
                let (mut sum, mut n) = (0., 0.);
                for yy in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                    for xx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                        sum += side[yy * w + xx];
                        n += 1.;
                    }
                }
                sum / n
            }).collect();
        }
        (w, h, side)
    }

    fn bake_territory(&self) -> Texture2D {
        let (w, h, side) = self.territory();
        // (greenery, how strong): deserts and snow turn green in patches, the forest just gets lusher
        let (green, much) = match self.biome {
            Biome::Forest => (rgb(92, 178, 74), 0.3),
            Biome::Desert => (rgb(122, 178, 84), 0.62),
            Biome::Arctic => (rgb(128, 196, 128), 0.55),
            Biome::Casino => (WHITE, 0.),
        };
        let mut image = Image::gen_image_color(w as u16, h as u16, BLANK);
        for (i, k) in side.into_iter().enumerate() {
            let p = vec2((i % w) as f32, (i / w) as f32) * CELL;
            let blotch = noise(p / 48.) * 0.65 + noise(p / 17. + 31.) * 0.35;
            let foul = mix(rgb(70, 52, 78), rgb(104, 122, 44), ((blotch - 0.42) * 4.).clamp(0., 1.));
            let (a, b) = (much * (0.35 + 0.65 * ((blotch - 0.25) * 2.5).clamp(0., 1.)) * (1. - k), 0.66 * k);
            let c = mix(green, foul, if a + b > 0. { b / (a + b) } else { 0. });
            image.set_pixel((i % w) as u32, (i / w) as u32, alpha(c, a + b));
        }
        let tex = Texture2D::from_image(&image);
        tex.set_filter(FilterMode::Linear);
        tex
    }

    /// Tints both sides and paints their decoration, over the plain ground and under the road.
    pub(super) fn draw_territory(&self) {
        let tex = self.tint.get_or_init(|| self.bake_territory());
        draw_texture_ex(tex, 0., 0., WHITE, DrawTextureParams { dest_size: Some(vec2(W, FIELD_H)), ..Default::default() });
        for b in &self.bits {
            b.draw();
        }
    }

    /// Bubbles rising in the puddles of poison.
    pub(super) fn draw_bubbles(&self, time: f32) {
        for b in self.bits.iter().filter(|b| b.kind == Litter::Puddle) {
            for k in 0..2 {
                let t = (time * 0.45 + b.pos.x * 0.37 + k as f32 * 0.5).fract();
                let p = b.pos + vec2((b.pos.y + k as f32 * 2.4).sin() * 9. * b.size, -7. * t);
                draw_circle(p.x, p.y, 1. + 2.2 * t, alpha(rgb(205, 245, 110), 0.85 * (1. - t)));
            }
        }
    }

    /// The road's colour at distance `d`: grimy past the front.
    pub(super) fn grime(&self, c: Color, d: f32) -> Color {
        mix(c, mix(c, rgb(66, 52, 70), 0.5), ((d - self.front) / 40. + 0.5).clamp(0., 1.))
    }
}

/// Tint for a prop's art, by side.
pub(super) fn prop_tint(p: &Prop) -> Color {
    match p.kind {
        _ if !p.poisoned => WHITE,
        PropKind::Pond | PropKind::IcePond => SLUDGE,
        _ => WITHERED,
    }
}

impl Bit {
    fn draw(&self) {
        let (x, y, s) = (self.pos.x, self.pos.y, self.size);
        match self.kind {
            Litter::Puddle => {
                draw_ellipse(x, y, 19. * s, 9.5 * s, 0., rgb(58, 62, 34));
                draw_ellipse(x, y, 17. * s, 8. * s, 0., POISON);
                draw_ellipse(x + 11. * s, y + 6. * s, 7. * s, 3.5 * s, 0., POISON);
                draw_ellipse(x - 4. * s, y - 2. * s, 7. * s, 2.6 * s, 0., rgb(200, 240, 96));
            }
            Litter::Crack => {
                let c = rgb(46, 34, 52);
                draw_line(x - 9. * s, y - 2., x - 2., y + 1., 2., c);
                draw_line(x - 2., y + 1., x + 3., y - 3., 1.6, c);
                draw_line(x - 2., y + 1., x + 8. * s, y + 4., 1.6, c);
            }
            Litter::Can => {
                shadow(x, y + 3., 7. * s, 2.4);
                boxy(x - 5. * s, y - 3. * s, 9. * s, 6. * s, rgb(172, 82, 66));
                draw_ellipse(x + 4. * s, y, 2. * s, 3. * s, 0., rgb(196, 192, 188));
            }
            Litter::Barrel => {
                shadow(x, y + 7. * s, 8. * s, 3.);
                panel(x - 6. * s, y - 9. * s, 12. * s, 16. * s, 3., rgb(214, 176, 52));
                draw_rectangle(x - 6. * s, y - 4. * s, 12. * s, 2., rgb(120, 92, 36));
                draw_rectangle(x - 6. * s, y + 2. * s, 12. * s, 2., rgb(120, 92, 36));
                draw_circle(x, y - s, 2.4 * s, INK);
                draw_ellipse(x + 5. * s, y + 8. * s, 7. * s, 2.6 * s, 0., POISON);
            }
            Litter::Bone => {
                stick(x - 6. * s, y + 2., x + 6. * s, y - 2., 2., rgb(226, 214, 190));
                for (dx, dy) in [(-6., 3.4), (-7., 0.6), (6., -3.4), (7., -0.6)] {
                    draw_circle(x + dx * s, y + dy, 1.9, rgb(226, 214, 190));
                }
            }
            Litter::Stump => {
                shadow(x, y + 3., 8. * s, 2.8);
                stick(x, y + 3., x - s, y - 12. * s, 2.6, rgb(78, 62, 66));
                stick(x - s, y - 6. * s, x + 7. * s, y - 13. * s, 1.7, rgb(78, 62, 66));
                stick(x - s, y - 8. * s, x - 7. * s, y - 13. * s, 1.5, rgb(78, 62, 66));
            }
            Litter::Grass => {
                for (dx, lean, tall) in [(-4., -3., 7.), (-1.5, -1., 10.), (1.5, 1.5, 9.), (4., 3.5, 6.)] {
                    draw_line(x + dx * s, y, x + (dx + lean) * s, y - tall * s, 2., if tall > 8. { rgb(86, 168, 70) } else { rgb(62, 138, 62) });
                }
            }
            Litter::Flower => {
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
            Litter::Clover => {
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
    use crate::maps::MAPS;

    #[test]
    fn the_front_is_on_a_level_stretch_with_room_on_every_map() {
        let mut level = 0;
        for (i, m) in MAPS.iter().enumerate() {
            let t = Track::new(m, i as u64 + 1);
            let share = t.front / t.len();
            assert!((share - front_share(m.difficulty)).abs() < 0.21, "{}: {share}", m.name);
            assert!(t.front > 300. && t.front < t.len() - 250., "{}: room on both sides ({} of {})", m.name, t.front, t.len());
            // a few zigzag maps have no long level stretch near the middle: there it's the top or bottom of a bend
            assert!(t.level(t.front) > 0.3, "{}: the road is too steep at the front ({})", m.name, t.level(t.front));
            level += (t.level(t.front) > 0.75) as usize;
        }
        assert!(level * 4 > MAPS.len() * 3, "only {level} maps have a level front");
        assert!(front_share("Easy") > front_share("Medium") && front_share("Medium") > front_share("Hard") && front_share("Hard") > front_share("Expert"));
    }

    #[test]
    fn the_casino_is_green_and_the_camp_is_poisoned() {
        for (i, m) in MAPS.iter().enumerate() {
            let t = Track::new(m, i as u64 + 1);
            assert!(!t.poisoned(t.start()) && t.poisoned(t.end()), "{}", m.name);
            let foul = t.bits.iter().filter(|b| t.poisoned(b.pos)).count();
            assert!(foul >= 10, "{}: only {foul} bits of trash", m.name);
            assert!(t.biome == Biome::Casino || t.bits.len() - foul >= 10, "{}: too bare", m.name);
        }
    }
}
