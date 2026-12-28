//! The two halves of every table: green and growing around the casino on the left, volcanic goblin wasteland
//! around the camp on the right. A lava rift runs down the middle; troops hold the line where the road crosses it.
use super::{spline, Biome, MapDef, Prop, PropKind, Track, MAPS, ROAD_W};
use crate::gfx::*;
use macroquad::prelude::*;
use std::sync::OnceLock;

const CHARRED: Color = rgb(104, 84, 88); // tint for scenery in the wasteland
const ROCK: Color = rgb(34, 26, 32);
const LAVA: Color = rgb(255, 106, 24);
const HOT: Color = rgb(255, 214, 92);
const POISON: Color = rgb(150, 205, 50);
const CELL: f32 = 5.; // the ground tint is worked out per cell this big, then smoothed
const REACH: f32 = 60.; // the road must cross the middle cleanly this far to each side

#[derive(Clone, Copy, PartialEq)]
enum Detail { Volcano, Spire, Crack, Skull, Bone, Stump, Barrel, Puddle, Grass, Flower, Clover }

/// Small decoration painted on the ground; it never blocks anything.
pub(super) struct Bit { pos: Vec2, kind: Detail, size: f32 }

/// Where a map splits into two halves: screen x of the rift, and the road distance where it's crossed.
/// None if the road wanders back over the middle, or crosses it on a steep slope.
pub fn split(map: &MapDef) -> Option<(f32, f32)> {
    // easier maps lean towards more ground for the player
    let aim = match map.difficulty { "Easy" => 680., "Medium" => 650., "Hard" => 620., _ => 600. };
    let pts = spline(&map.pts.iter().map(|&(x, y)| vec2(x, y)).collect::<Vec<_>>());
    let mut best: Option<(f32, f32, usize)> = None;
    for x in (540..=740).step_by(5).map(|x| x as f32) {
        let near = |p: &Vec2| (p.x - x).abs() <= REACH;
        let (Some(a), Some(b)) = (pts.iter().position(near), pts.iter().rposition(near)) else { continue };
        let stretch = pts[a..=b].windows(2).map(|w| w[0].distance(w[1])).sum::<f32>() / (pts[b].x - pts[a].x);
        if !pts[a..=b].iter().all(near) || !(1. ..1.25).contains(&stretch.max(1.)) || pts[b].x - pts[a].x < REACH * 1.6 {
            continue;
        }
        let cost = (stretch - 1.) * 2. + (x - aim).abs() / 300.;
        if best.is_none_or(|(c, ..)| cost < c) {
            let i = (a..=b).min_by(|&i, &j| (pts[i].x - x).abs().total_cmp(&(pts[j].x - x).abs())).unwrap();
            best = Some((cost, x, i));
        }
    }
    best.map(|(_, x, i)| (x, pts[..=i].windows(2).map(|w| w[0].distance(w[1])).sum()))
}

/// The maps you can pick: only those with two clean halves (user request). The rest stay in `MAPS`, so
/// saved records keep their places and a run already under way on one can be finished.
pub fn tables() -> &'static [usize] {
    static TABLES: OnceLock<Vec<usize>> = OnceLock::new();
    TABLES.get_or_init(|| (0..MAPS.len()).filter(|&i| split(&MAPS[i]).is_some()).collect())
}

/// Smooth random blobs, 0 to 1.
fn noise(p: Vec2) -> f32 {
    let at = |x: f32, y: f32| ((x * 127.1 + y * 311.7).sin() * 43758.547).rem_euclid(1.);
    let (c, f) = (p.floor(), p - p.floor());
    let f = f * f * (Vec2::splat(3.) - 2. * f);
    let row = |y: f32| at(c.x, y) * (1. - f.x) + at(c.x + 1., y) * f.x;
    row(c.y) * (1. - f.y) + row(c.y + 1.) * f.y
}

/// The rift's x at height `y`: a jagged line around `middle`.
pub(super) fn rift(middle: f32, y: f32) -> f32 {
    middle + (noise(vec2(middle, y / 46.)) - 0.5) * 34. + (noise(vec2(middle + 9., y / 13.)) - 0.5) * 12.
}

impl Track {
    /// Finds the rift and the front. Maps without two clean halves just split where the road last crosses the middle.
    pub(super) fn find_split(&mut self, map: &MapDef) {
        (self.middle, self.front) = split(map).unwrap_or_else(|| {
            let i = self.pts.iter().rposition(|p| p.x < W / 2.).unwrap_or(0);
            (W / 2., self.cum[i])
        });
        self.water.lava_from = self.middle;
    }

    /// Whether `p` is on the goblins' half.
    pub fn wasteland(&self, p: Vec2) -> bool {
        p.x > rift(self.middle, p.y)
    }

    /// Chars the scenery in the wasteland and scatters small decoration on both halves.
    pub(super) fn settle(&mut self, seed: u64) {
        let middle = self.middle; // nothing grows in the rift (lakes stay: every map needs its water)
        self.props.retain(|p| matches!(p.kind, PropKind::Pond | PropKind::Fountain | PropKind::Fixture(_)) || (p.pos.x - rift(middle, p.pos.y)).abs() > p.r + 12.);
        let sides: Vec<bool> = self.props.iter().map(|p| self.wasteland(p.pos)).collect();
        for (p, side) in self.props.iter_mut().zip(sides) {
            p.charred = side;
        }
        let mut rng = Lcg(seed.wrapping_mul(0xD1B54A32D192ED03) | 1); // its own, so the scenery stays where it was
        // the volcano goes as far back as there's room for it
        let spots: Vec<Vec2> = (0..400).map(|_| vec2(rng.range(self.middle + 90., W - 170.), rng.range(130., 330.))).collect();
        if let Some(&pos) = spots.iter().filter(|&&p| self.open(p, 46.) && self.open(p - vec2(0., 34.), 26.)).min_by(|a, b| a.y.total_cmp(&b.y)) {
            self.bits.push(Bit { pos, kind: Detail::Volcano, size: 1. });
        }
        for _ in 0..1800 {
            if self.bits.len() >= 160 {
                break;
            }
            let (p, roll, size) = (vec2(rng.range(14., W - 14.), rng.range(70., FIELD_H - 14.)), rng.f(), rng.range(0.8, 1.3));
            use Detail::*;
            let kind = if self.wasteland(p) {
                match roll { r if r < 0.3 => Spire, r if r < 0.6 => Crack, r if r < 0.68 => Skull, r if r < 0.77 => Bone, r if r < 0.88 => Stump, r if r < 0.93 => Barrel, _ => Puddle }
            } else if self.biome == Biome::Casino {
                continue; // your half of the casino floor is simply clean
            } else {
                match roll { r if r < 0.55 => Grass, r if r < 0.85 => Flower, _ => Clover }
            };
            let r = if matches!(kind, Puddle | Crack) { 17. * size } else { 9. * size };
            if (p.x - self.middle).abs() > 34. + r && self.open(p, r) {
                self.bits.push(Bit { pos: p, kind, size });
            }
        }
        self.bits.sort_by(|a, b| a.pos.y.total_cmp(&b.pos.y));
    }

    /// Whether a circle is clear of the road, water, scenery and other decoration.
    fn open(&self, p: Vec2, r: f32) -> bool {
        self.dist_to(p) > ROAD_W / 2. + r + 6. && !self.water.touches(p, r + 8.)
            && self.props.iter().all(|q| q.pos.distance(p) > q.r + r)
            && self.bits.iter().all(|b| b.pos.distance(p) > r + if b.kind == Detail::Volcano { 52. } else { 14. })
    }

    fn bake_territory(&self) -> Texture2D {
        let (w, h) = ((W / CELL) as usize, (FIELD_H / CELL) as usize);
        // (greenery, how strong): deserts and snow turn green in patches, the forest just gets lusher
        let (green, much) = match self.biome {
            Biome::Forest => (rgb(92, 178, 74), 0.3),
            Biome::Desert => (rgb(122, 178, 84), 0.62),
            Biome::Arctic => (rgb(128, 196, 128), 0.55),
            Biome::Casino => (WHITE, 0.),
        };
        let mut image = Image::gen_image_color(w as u16, h as u16, BLANK);
        for i in 0..w * h {
            let p = vec2((i % w) as f32 + 0.5, (i / w) as f32 + 0.5) * CELL;
            let blotch = noise(p / 48.) * 0.65 + noise(p / 17. + 31.) * 0.35;
            let into = p.x - rift(self.middle, p.y); // how deep into the wasteland
            let c = if into > 0. {
                let ash = mix(rgb(44, 36, 42), rgb(86, 66, 64), ((blotch - 0.3) * 2.2).clamp(0., 1.));
                // glowing veins in the rock, and heat from the rift
                let vein = (1. - (noise(p / 58. + 91.) - 0.5).abs() * 26.).clamp(0., 1.) * noise(p / 40. + 13.);
                let heat = (0.6 * (1. - into / 70.)).max(0.75 * vein).clamp(0., 1.);
                alpha(mix(ash, rgb(196, 58, 22), heat), 0.96)
            } else {
                alpha(green, much * (0.35 + 0.65 * ((blotch - 0.25) * 2.5).clamp(0., 1.)))
            };
            image.set_pixel((i % w) as u32, (i / w) as u32, c);
        }
        let tex = Texture2D::from_image(&image);
        tex.set_filter(FilterMode::Linear);
        tex
    }

    /// Paints both halves, the rift between them and their decoration, over the plain ground and under the road.
    pub(super) fn draw_territory(&self) {
        let tex = self.tint.get_or_init(|| self.bake_territory());
        draw_texture_ex(tex, 0., 0., WHITE, DrawTextureParams { dest_size: Some(vec2(W, FIELD_H)), ..Default::default() });
        const STEP: f32 = 6.;
        let at = |i: i32| vec2(rift(self.middle, i as f32 * STEP), i as f32 * STEP);
        let rows = (FIELD_H / STEP) as i32 + 1;
        for (width, color) in [(30., ROCK), (22., rgb(74, 48, 46)), (15., rgb(176, 44, 18)), (9., LAVA), (3.5, HOT)] {
            for i in 0..rows {
                let (a, b) = (at(i), at(i + 1));
                // swells and pinches along the way
                let k = width * (0.7 + 0.6 * noise(vec2(3., i as f32 / 5.)));
                draw_line(a.x, a.y - 1., b.x, b.y + 1., k, color);
                draw_circle(b.x, b.y, k / 2., color);
            }
        }
        for i in (3..rows).step_by(5) {
            let p = at(i) + vec2(24. + 8. * noise(vec2(i as f32, 1.7)), 6.);
            if self.dist_to(p) > ROAD_W / 2. + 14. && !self.water.touches(p, 12.) {
                spire(p, 0.9 + 0.7 * noise(vec2(i as f32, 5.3)));
            }
        }
        for b in &self.bits {
            b.draw();
        }
    }

    /// What moves in the wasteland: bubbles, lava glow, volcano smoke and embers on the wind.
    pub(super) fn draw_embers(&self, time: f32) {
        for b in &self.bits {
            match b.kind {
                Detail::Puddle => for k in 0..2 {
                    let t = (time * 0.45 + b.pos.x * 0.37 + k as f32 * 0.5).fract();
                    let p = b.pos + vec2((b.pos.y + k as f32 * 2.4).sin() * 8. * b.size, -7. * t);
                    draw_circle(p.x, p.y, 1. + 2.2 * t, alpha(rgb(205, 245, 110), 0.85 * (1. - t)));
                },
                Detail::Volcano => for k in 0..6 {
                    let t = (time * 0.13 + k as f32 / 6.).fract();
                    let p = b.pos + vec2(16. * t + (time + k as f32).sin() * 3., -62. - 46. * t);
                    draw_circle(p.x, p.y, 5. + 13. * t, alpha(rgb(132, 116, 120), 0.55 * (1. - t)));
                },
                _ => {}
            }
        }
        for i in 0..26 {
            let (a, b) = (i as f32 * 0.618, i as f32 * 0.377);
            let t = (time * (0.09 + 0.05 * b.fract()) + a).fract();
            let x = self.middle + 14. + a.fract() * (W - self.middle - 20.) + (time * 0.9 + b * 9.).sin() * 10.;
            let y = FIELD_H * (1. - t);
            draw_circle(x, y, 1.2 + 1.2 * b.fract(), alpha(mix(HOT, LAVA, t), 0.8 * (t * std::f32::consts::PI).sin()));
        }
    }

    /// The road's colour at distance `d`: scorched past the front.
    pub(super) fn scorch(&self, c: Color, d: f32) -> Color {
        mix(c, mix(c, rgb(62, 48, 50), 0.68), ((d - self.front) / 24. + 0.5).clamp(0., 1.))
    }
}

/// Tint for a prop's art, by side.
pub(super) fn prop_tint(p: &Prop) -> Color {
    if p.charred { CHARRED } else { WHITE }
}

/// A lake in the wasteland.
pub(super) fn lava_lake(c: Vec2, r: f32, time: f32) {
    let (rx, ry) = (r * 1.15, r * 0.7);
    draw_ellipse(c.x, c.y + 2., rx + 4., ry + 4., 0., ROCK);
    draw_ellipse(c.x, c.y, rx + 1., ry + 1., 0., rgb(82, 54, 50));
    draw_ellipse(c.x, c.y + 1.5, rx - 3., ry - 3., 0., rgb(186, 48, 18));
    draw_ellipse(c.x, c.y + 2., rx - 6., ry - 5., 0., LAVA);
    let glow = 0.55 + 0.25 * (time * 1.4 + c.x).sin();
    draw_ellipse(c.x - rx * 0.2, c.y - ry * 0.1, rx * 0.45, ry * 0.3, 0., alpha(HOT, glow));
    for (dx, dy, k) in [(0.45, 0.25, 0.2), (-0.5, 0.35, 0.16), (0.3, -0.4, 0.14)] {
        draw_ellipse(c.x + rx * dx, c.y + ry * dy, rx * k, ry * k, 0., rgb(110, 40, 28)); // floating crust
    }
}

/// A shard of black rock.
fn spire(p: Vec2, s: f32) {
    shadow(p.x + 2., p.y + 1., 10. * s, 3.4 * s);
    for (dx, w, h) in [(-6., 5., 13.), (6., 4.5, 11.), (0., 6.5, 25.)] {
        let (x, top) = (p.x + dx * s, vec2(p.x + (dx * 1.25 + 1.5) * s, p.y - h * s));
        let (l, r) = (vec2(x - w * s, p.y + 1.), vec2(x + w * s, p.y + 1.));
        draw_triangle(l - vec2(1.5, -1.), r + vec2(1.5, 1.), top - vec2(0., 2.5), INK);
        draw_triangle(l, r, top, rgb(58, 46, 56));
        draw_triangle(l, vec2(x - w * 0.1 * s, p.y + 1.), top, rgb(94, 76, 86));
    }
}

fn volcano(p: Vec2) {
    let (x, y) = (p.x, p.y);
    shadow(x + 4., y + 2., 54., 13.);
    let quad = |k: f32, color| {
        let (l, r) = (vec2(x - 48. * k, y + 3. * k), vec2(x + 48. * k, y + 3. * k));
        let (tl, tr) = (vec2(x - 14. * k, y - 62.), vec2(x + 14. * k, y - 62.));
        draw_triangle(l, r, tl, color);
        draw_triangle(tl, r, tr, color);
    };
    quad(1.05, INK);
    quad(1., rgb(104, 82, 86));
    draw_triangle(vec2(x - 48., y + 3.), vec2(x - 16., y + 3.), vec2(x - 13., y - 61.), rgb(146, 116, 112));
    draw_triangle(vec2(x + 18., y + 3.), vec2(x + 48., y + 3.), vec2(x + 13., y - 61.), rgb(70, 54, 64));
    for (path, w) in [([(0., -60.), (-5., -40.), (3., -22.), (-3., 0.)], 7.), ([(7., -60.), (13., -40.), (11., -26.), (22., -10.)], 4.5)] {
        for (width, color) in [(w, rgb(190, 50, 20)), (w * 0.55, LAVA), (w * 0.2, HOT)] {
            for s in path.windows(2) {
                draw_line(x + s[0].0, y + s[0].1, x + s[1].0, y + s[1].1, width, color);
                draw_circle(x + s[1].0, y + s[1].1, width / 2., color);
            }
        }
    }
    draw_ellipse(x, y - 62., 16., 5.5, 0., INK);
    draw_ellipse(x, y - 62., 13.5, 4., 0., LAVA);
    draw_ellipse(x - 2., y - 62., 7., 2., 0., HOT);
}

impl Bit {
    fn draw(&self) {
        let (x, y, s) = (self.pos.x, self.pos.y, self.size);
        let bone = rgb(222, 208, 184);
        match self.kind {
            Detail::Volcano => volcano(self.pos),
            Detail::Spire => spire(self.pos, s),
            Detail::Crack => {
                let path = [(-14., -2.), (-5., 2.), (2., -3.), (13., 2.)].map(|(a, b)| vec2(x + a * s, y + b * s));
                let fork = [path[1], vec2(x - 1., y + 9. * s)];
                for (w, c) in [(6., ROCK), (3., rgb(210, 62, 20)), (1.3, HOT)] {
                    for l in path.windows(2).chain([&fork[..]]) {
                        draw_line(l[0].x, l[0].y, l[1].x, l[1].y, w, c);
                    }
                }
            }
            Detail::Skull => {
                shadow(x, y + 5. * s, 7. * s, 2.4);
                draw_circle(x, y - 1., 6.6 * s, INK);
                draw_rectangle(x - 4.2 * s, y + 2. * s, 8.4 * s, 5.4 * s, INK);
                draw_circle(x, y - 1., 5.3 * s, bone);
                draw_rectangle(x - 3. * s, y + 2. * s, 6. * s, 4. * s, bone);
                draw_circle(x - 2.2 * s, y - 0.5, 1.6 * s, INK);
                draw_circle(x + 2.2 * s, y - 0.5, 1.6 * s, INK);
            }
            Detail::Bone => {
                stick(x - 6. * s, y + 2., x + 6. * s, y - 2., 2., bone);
                for (dx, dy) in [(-6., 3.4), (-7., 0.6), (6., -3.4), (7., -0.6)] {
                    draw_circle(x + dx * s, y + dy, 1.9, bone);
                }
            }
            Detail::Stump => {
                shadow(x, y + 3., 8. * s, 2.8);
                let bark = rgb(40, 30, 34);
                stick(x, y + 3., x - s, y - 15. * s, 3., bark);
                stick(x - s, y - 7. * s, x + 8. * s, y - 17. * s, 1.9, bark);
                stick(x - s, y - 10. * s, x - 8. * s, y - 17. * s, 1.7, bark);
            }
            Detail::Barrel => {
                shadow(x, y + 7. * s, 8. * s, 3.);
                panel(x - 6. * s, y - 9. * s, 12. * s, 16. * s, 3., rgb(150, 116, 48));
                draw_rectangle(x - 6. * s, y - 4. * s, 12. * s, 2., rgb(84, 62, 34));
                draw_rectangle(x - 6. * s, y + 2. * s, 12. * s, 2., rgb(84, 62, 34));
                draw_ellipse(x + 5. * s, y + 8. * s, 7. * s, 2.6 * s, 0., POISON);
            }
            Detail::Puddle => {
                draw_ellipse(x, y, 17. * s, 8.5 * s, 0., ROCK);
                draw_ellipse(x, y, 15. * s, 7. * s, 0., POISON);
                draw_ellipse(x - 4. * s, y - 2. * s, 6. * s, 2.2 * s, 0., rgb(200, 240, 96));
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
            assert!((t.pos(t.front).x - t.middle).abs() < 8., "{}: the front is at the rift", m.name);
            assert!(t.front > 260. && t.front < t.len() - 250., "{}: room on both sides ({} of {})", m.name, t.front, t.len());
            // the road never wanders back over the rift
            for (p, &d) in t.pts.iter().zip(&t.cum).filter(|(p, _)| (p.x - t.middle).abs() > 30.) {
                assert_eq!(t.wasteland(*p), d > t.front, "{} at {p:?}", m.name);
            }
            let waste = t.bits.iter().filter(|b| t.wasteland(b.pos)).count();
            assert!(waste >= 10 && t.bits.len() - waste >= 10, "{}: too bare", m.name);
        }
    }
}
