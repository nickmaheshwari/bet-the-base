//! Waterways, shoreline detail and timber crossings
use super::{spline, territory::rift, Biome, Track, ROAD_W, SPLINE_STEPS};
use crate::gfx::*;
use macroquad::prelude::*;
use std::cell::OnceCell;

#[derive(Default)]
pub(super) struct Water {
    pools: Vec<(Vec2, f32)>,
    ripples: Vec<(Vec2, f32)>,
    bridges: Vec<(f32, f32)>,
    surface: OnceCell<Texture2D>,
    pub(super) foul_from: f32, // past the rift here, it's toxic sludge
}

impl Water {
    pub(super) fn new(paths: &[&[(f32, f32, f32)]], seed: u64) -> Self {
        let mut water = Self::default();
        if paths.is_empty() {
            return water;
        }
        for path in paths {
            let ctrl: Vec<_> = path.iter().map(|&(x, y, _)| vec2(x, y)).collect();
            for (i, p) in spline(&ctrl).into_iter().enumerate() {
                let k = i / SPLINE_STEPS;
                let r = path[k].2;
                let next = path[(k + 1).min(path.len() - 1)].2;
                let t = (i % SPLINE_STEPS) as f32 / SPLINE_STEPS as f32;
                water.pools.push((p, r + (next - r) * t));
            }
        }
        let mut rng = Lcg(seed);
        for _ in 0..680 {
            let p = vec2(rng.range(10., W - 10.), rng.range(0., FIELD_H));
            if water.touches(p, -13.) && water.ripples.iter().all(|(q, _)| q.distance(p) > 15.) {
                water.ripples.push((p, rng.range(0., std::f32::consts::TAU)));
            }
        }
        water
    }

    pub(super) fn touches(&self, p: Vec2, margin: f32) -> bool {
        self.pools.iter().any(|&(center, r)| center.distance_squared(p) < (r + margin).max(0.).powi(2))
    }

    /// Bake the union of the pools once, using distance to the bank to shade shallows and foam
    fn bake(&self, biome: Biome) -> Texture2D {
        let (bank, shallows, deep) = match biome {
            Biome::Forest => (rgb(186, 164, 104), rgb(95, 216, 188), rgb(29, 116, 158)),
            Biome::Desert | Biome::Casino => (rgb(255, 224, 152), rgb(100, 234, 211), rgb(18, 139, 170)),
            Biome::Arctic => (rgb(238, 251, 255), rgb(133, 218, 247), rgb(51, 91, 161)),
        };
        let (w, h) = (W as usize, FIELD_H as usize);
        let mut depth = vec![-10.0f32; w * h];
        for &(p, r) in &self.pools {
            let pad = r + 10.;
            for y in (p.y - pad) as usize..((p.y + pad) as usize + 1).min(h) {
                for x in (p.x - pad) as usize..((p.x + pad) as usize + 1).min(w) {
                    let d = &mut depth[y * w + x];
                    *d = d.max(r - p.distance(vec2(x as f32, y as f32)));
                }
            }
        }
        let mut img = Image::gen_image_color(w as u16, h as u16, BLANK);
        for (i, &d) in depth.iter().enumerate() {
            if d <= -10. {
                continue;
            }
            let (x, y) = ((i % w) as f32, (i / w) as f32);
            let wave = (x * 0.11 + (y * 0.23).sin()).sin() + (y * 0.16 - x * 0.07).cos();
            let edge = d + wave * 0.9;
            // the colours of the goblins' toxic pool
            let foul = x > rift(self.foul_from, y);
            let (bank, shallows, deep) = if foul { (rgb(104, 72, 48), rgb(134, 208, 54), rgb(48, 128, 48)) } else { (bank, shallows, deep) };
            let color = if edge < -6. {
                alpha(shade(bank, 0.48), ((edge + 9.) * 0.28).clamp(0., 0.75))
            } else if edge < -1. {
                shade(bank, 0.95 + wave * 0.05)
            } else if edge < 1.5 {
                mix(shallows, WHITE, 0.8)
            } else {
                let streak = (y * 0.49 + wave + x * 0.055).sin();
                let t = (1. - (-edge / 21.).exp() + streak * 0.032 + wave * 0.024).clamp(0., 1.);
                let blue = mix(shallows, deep, t);
                if (edge - 6. + wave).abs() < 0.85 && wave > -0.3 { mix(blue, WHITE, 0.55) } else { blue }
            };
            img.set_pixel(x as u32, y as u32, color);
        }
        Texture2D::from_image(&img)
    }

    pub(super) fn draw(&self, biome: Biome, time: f32) {
        self.draw_surface(biome);
        self.draw_ripples(biome, time);
    }

    pub(super) fn draw_surface(&self, biome: Biome) {
        if !self.pools.is_empty() {
            draw_texture(self.surface.get_or_init(|| self.bake(biome)), 0., 0., WHITE);
        }
    }

    pub(super) fn draw_ripples(&self, biome: Biome, time: f32) {
        for (i, &(p, phase)) in self.ripples.iter().enumerate() {
            let t = phase + time * 1.6;
            let x = p.x + t.sin() * 2.5;
            if p.x > rift(self.foul_from, p.y) {
                if i % 2 == 0 {
                    bubble(p, 2.5 + phase * 0.6, time * 0.35 + phase);
                }
                continue;
            }
            if i % 8 == 2 && biome != Biome::Desert {
                let y = p.y + 0.8 * t.cos();
                if biome == Biome::Arctic {
                    let r = 6. + phase * 0.75;
                    draw_poly(x, y + 2., 6, r, phase * 8., rgb(107, 188, 226));
                    draw_poly(x, y, 6, r, phase * 8., rgb(225, 249, 255));
                    draw_poly(x - 1., y - 1., 6, r * 0.72, phase * 8., WHITE);
                } else {
                    for (dx, dy, r) in [(0., 0., 7.), (7., 4., 4.), (-8., 4., 3.)] {
                        draw_ellipse(x + dx, y + dy + 1.5, r, r * 0.68, 0., rgb(35, 116, 92));
                        draw_ellipse(x + dx, y + dy, r, r * 0.68, 0., rgb(155, 201, 91));
                    }
                    draw_circle(x, y - 2., 3., rgb(255, 157, 183));
                    draw_circle(x, y - 3., 1.5, CREAM);
                }
                continue;
            }
            let light = mix(rgb(96, 198, 221), WHITE, 0.44 + t.cos() * 0.35);
            draw_ellipse(x, p.y, 5. + phase * 0.6, 1.1, 0., light);
            if phase > 3.5 {
                draw_ellipse(x + 4., p.y + 3., 3., 0.9, 0., light);
            }
        }
    }
}

/// A bubble in toxic sludge: it swells, pops into a ring, and starts again.
pub(super) fn bubble(p: Vec2, size: f32, t: f32) {
    let t = t.fract();
    if t < 0.75 {
        let r = size * (0.25 + t);
        draw_ellipse(p.x, p.y + r * 0.5, r * 1.7, r * 0.7, 0., rgb(76, 164, 48));
        draw_circle(p.x, p.y, r, rgb(66, 140, 38));
        draw_circle(p.x, p.y, r * 0.84, rgb(158, 236, 58));
        draw_circle(p.x - r * 0.3, p.y - r * 0.35, r * 0.28, rgb(236, 255, 176));
    } else {
        let k = (t - 0.75) * 4.;
        draw_ellipse_lines(p.x, p.y + size * 0.4, size * (1.4 + k), size * (0.6 + 0.45 * k), 0., 1.5, alpha(rgb(190, 250, 96), 1. - k));
    }
}

impl Track {
    pub fn touches_water(&self, p: Vec2, radius: f32) -> bool {
        self.water.touches(p, radius)
    }

    /// Store crossings in road distance so the deck bends with the original route
    pub(super) fn find_bridges(&mut self) {
        let mut start = None;
        for (&p, &d) in self.pts.iter().zip(&self.cum) {
            if self.water.touches(p, 12.) || self.in_lava(p, 6.) {
                start.get_or_insert(d);
            } else if let Some(a) = start.take() {
                self.water.bridges.push(((a - 6.).max(0.), d));
            }
        }
    }

    pub(super) fn draw_bridges(&self) {
        let timber = rgb(91, 56, 45);
        for &(from, to) in &self.water.bridges {
            let count = ((to - from) / 11.).ceil() as usize;
            let section = |i: usize| {
                let d = from + (to - from) * i as f32 / count as f32;
                let normal = (self.pos(d + 2.) - self.pos(d - 2.)).normalize_or_zero().perp();
                let offset = normal * (ROAD_W / 2. + 4.);
                [self.pos(d) - offset, self.pos(d) + offset]
            };
            let mut a = section(0);
            for i in 1..=count {
                let b = section(i);
                let board = if i % 2 == 0 { rgb(191, 126, 72) } else { rgb(207, 147, 88) };
                draw_triangle(a[0], a[1], b[1], board);
                draw_triangle(a[0], b[1], b[0], board);
                draw_line(a[0].x, a[0].y, a[1].x, a[1].y, 2., timber);
                let [u, v] = [a[0].lerp(b[0], 0.25), a[1].lerp(b[1], 0.25)];
                draw_line(u.x, u.y, v.x, v.y, 1.5, rgb(244, 185, 117));
                for side in 0..2 {
                    let (p, q) = (a[side], b[side]);
                    draw_line(p.x, p.y, q.x, q.y, 7., timber);
                    draw_line(p.x, p.y, q.x, q.y, 3., rgb(219, 161, 90));
                }
                a = b;
            }
            for i in (0..count).step_by(4).chain([count]) {
                for p in section(i) {
                    draw_circle(p.x, p.y, 5.5, timber);
                    draw_circle(p.x, p.y - 1., 3.6, rgb(241, 190, 120));
                    draw_circle(p.x, p.y - 1., 1.4, timber);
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
    fn waterways_leave_bases_and_scenery_on_land_and_bridge_every_crossing() {
        let mut crossings = 0;
        for (i, map) in MAPS.iter().enumerate() {
            let track = Track::new(map, i as u64 + 1);
            assert!(!track.touches_water(track.start(), 90.), "{}", map.name);
            assert!(!track.touches_water(track.end(), 90.), "{}", map.name);
            assert!(track.props.iter().all(|p| !track.touches_water(p.pos, p.r)), "{}", map.name);
            for (&p, &d) in track.pts.iter().zip(&track.cum) {
                if track.touches_water(p, 0.) {
                    assert!(track.water.bridges.iter().any(|&(a, b)| a <= d && d <= b), "{}", map.name);
                }
            }
            for &(a, b) in &track.water.bridges {
                let middle = track.pos((a + b) / 2.);
                assert!(track.touches_water(middle, 0.) || track.in_lava(middle, 12.), "dry bridge on {}", map.name);
                crossings += 1;
            }
        }
        assert!(crossings > 0);
    }
}
