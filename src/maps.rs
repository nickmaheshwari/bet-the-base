//! Maps: winding roads, biome palettes and scenery props.
use crate::gfx::*;
use macroquad::prelude::*;

pub const ROAD_W: f32 = 46.;

#[derive(Clone, Copy, PartialEq)]
pub enum Biome { Forest, Desert, Arctic }

pub struct MapDef {
    pub name: &'static str,
    pub tagline: &'static str,
    pub difficulty: &'static str,
    pub biome: Biome,
    /// Road control points from the casino door (left) to the goblin camp (right).
    pub pts: &'static [(f32, f32)],
    pub hp_mul: f32,
    pub speed_mul: f32,
    pub chip_mul: f32,
}

#[rustfmt::skip]
pub static MAPS: [MapDef; 3] = [
    MapDef {
        name: "Royal Flush Forest", tagline: "A long, lazy road through the pines.", difficulty: "Easy", biome: Biome::Forest,
        pts: &[(61., 290.), (190., 292.), (238., 200.), (246., 118.), (320., 92.), (395., 130.), (410., 300.), (420., 395.),
               (490., 435.), (570., 415.), (600., 320.), (610., 160.), (660., 100.), (750., 105.), (795., 190.), (800., 350.),
               (845., 428.), (945., 432.), (995., 350.), (1005., 170.), (1055., 105.), (1135., 115.), (1170., 210.), (1219., 290.)],
        hp_mul: 1.0, speed_mul: 1.0, chip_mul: 1.0,
    },
    MapDef {
        name: "Snake Eyes Sands", tagline: "Faster goblins, a road that coils like a snake.", difficulty: "Medium", biome: Biome::Desert,
        pts: &[(61., 215.), (200., 165.), (600., 118.), (1000., 112.), (1150., 135.), (1185., 200.), (1120., 262.), (800., 268.),
               (400., 262.), (210., 280.), (165., 350.), (230., 420.), (500., 432.), (900., 430.), (1120., 410.), (1219., 345.)],
        hp_mul: 1.15, speed_mul: 1.08, chip_mul: 1.3,
    },
    MapDef {
        name: "Cold Deck Glacier", tagline: "Short, icy and brutal. Big chip payouts.", difficulty: "Hard", biome: Biome::Arctic,
        pts: &[(61., 380.), (190., 405.), (320., 345.), (310., 225.), (360., 120.), (500., 105.), (575., 200.), (600., 330.),
               (700., 420.), (830., 405.), (890., 300.), (840., 190.), (890., 105.), (1050., 110.), (1110., 210.), (1219., 235.)],
        hp_mul: 1.35, speed_mul: 1.12, chip_mul: 1.7,
    },
];

pub struct Palette { pub ground: Color, pub patch: Color, pub tick: Color, pub road: Color, pub edge: Color, pub curb: Color, pub line: Color }

pub fn palette(b: Biome) -> Palette {
    match b {
        Biome::Forest => Palette {
            ground: rgb(156, 184, 126), patch: rgb(144, 175, 116), tick: rgb(126, 156, 102),
            road: rgb(166, 162, 174), edge: rgb(96, 90, 108), curb: rgb(190, 186, 196), line: rgb(212, 208, 216),
        },
        Biome::Desert => Palette {
            ground: rgb(232, 204, 146), patch: rgb(222, 190, 132), tick: rgb(204, 170, 115),
            road: rgb(198, 160, 112), edge: rgb(132, 96, 66), curb: rgb(218, 186, 140), line: rgb(228, 198, 152),
        },
        Biome::Arctic => Palette {
            ground: rgb(226, 236, 246), patch: rgb(210, 225, 240), tick: rgb(186, 204, 224),
            road: rgb(156, 182, 206), edge: rgb(90, 112, 142), curb: rgb(252, 253, 255), line: rgb(206, 224, 242),
        },
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum PropKind { Tree, Pine, Bush, Rock, Pond, Flowers, Mushroom, Cactus, Mesa, Bones, SnowPine, Snowman, IceRock, IcePond, Tuft }

pub struct Prop { pub pos: Vec2, pub r: f32, pub kind: PropKind }

impl Prop {
    /// Big props block tower placement, like obstacles in BTD.
    pub fn blocks(&self) -> bool {
        !matches!(self.kind, PropKind::Flowers | PropKind::Mushroom | PropKind::Bones | PropKind::Tuft)
    }
}

pub struct Track {
    pub pts: Vec<Vec2>,
    cum: Vec<f32>,
    pub props: Vec<Prop>,
    pub biome: Biome,
    ticks: Vec<Vec2>,
    patches: Vec<(Vec2, f32, f32)>,
    curbs: Vec<Vec2>,
    dashes: Vec<(Vec2, Vec2)>,
    marks: Vec<(Vec2, f32)>,       // road surface detail: cobbles / pebbles / ice glints (pos, angle)
    tracks: Vec<(Vec2, Vec2)>,     // desert tire tracks
}

/// Catmull-Rom spline through the control points.
fn spline(ctrl: &[Vec2]) -> Vec<Vec2> {
    let n = ctrl.len();
    let mut out = vec![];
    for i in 0..n - 1 {
        let (p0, p1, p2, p3) = (ctrl[i.saturating_sub(1)], ctrl[i], ctrl[i + 1], ctrl[(i + 2).min(n - 1)]);
        for k in 0..32 {
            let t = k as f32 / 32.;
            let (t2, t3) = (t * t, t * t * t);
            out.push(0.5 * ((2. * p1) + (p2 - p0) * t + (2. * p0 - 5. * p1 + 4. * p2 - p3) * t2 + (3. * p1 - p0 - 3. * p2 + p3) * t3));
        }
    }
    out.push(ctrl[n - 1]);
    out
}

impl Track {
    pub fn new(map: &MapDef, seed: u64) -> Self {
        let ctrl: Vec<Vec2> = map.pts.iter().map(|&(x, y)| vec2(x, y)).collect();
        let pts = spline(&ctrl);
        let mut cum = vec![0.];
        for w in pts.windows(2) {
            cum.push(cum[cum.len() - 1] + w[0].distance(w[1]));
        }
        let mut t = Track {
            pts, cum, props: vec![], biome: map.biome, ticks: vec![], patches: vec![], curbs: vec![], dashes: vec![], marks: vec![], tracks: vec![],
        };
        let mut rng = Lcg(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
        let len = t.len();

        let mut d = 6.;
        while d < len - 6. {
            let p = t.pos(d);
            let tan = (t.pos(d + 2.) - t.pos(d - 2.)).normalize_or_zero();
            let n = vec2(-tan.y, tan.x);
            for side in [-1., 1.] {
                let c = p + n * side * (ROAD_W / 2. + 6.);
                if t.dist_to(c) > ROAD_W / 2. + 3. && c.x > 100. && c.x < W - 100. {
                    t.curbs.push(c);
                }
            }
            if (d / 18.) as i32 % 2 == 0 {
                t.dashes.push((p, t.pos(d + 9.)));
            }
            for _ in 0..3 {
                let (side, along) = (rng.range(-0.38, 0.38) * ROAD_W, rng.range(-9., 9.));
                t.marks.push((p + n * side + tan * along, tan.y.atan2(tan.x)));
            }
            let next = t.pos(d + 13.);
            for side in [-9., 9.] {
                t.tracks.push((p + n * side, next + n * side));
            }
            d += 18.;
        }

        let rnd = |rng: &mut Lcg| vec2(rng.range(10., W - 10.), rng.range(64., FIELD_H - 8.));
        for _ in 0..14 {
            let p = rnd(&mut rng);
            t.patches.push((p, rng.range(60., 140.), rng.range(25., 55.)));
        }
        for _ in 0..420 {
            let p = rnd(&mut rng);
            if t.dist_to(p) > ROAD_W / 2. + 10. {
                t.ticks.push(p);
            }
        }

        let (big, small): (&[(PropKind, f32, f32, f32)], &[PropKind]) = match map.biome {
            Biome::Forest => (&[(PropKind::Tree, 5., 17., 23.), (PropKind::Pine, 3., 14., 18.), (PropKind::Bush, 2., 10., 13.), (PropKind::Rock, 2., 9., 13.), (PropKind::Pond, 0.6, 26., 32.)], &[PropKind::Flowers, PropKind::Mushroom]),
            Biome::Desert => (&[(PropKind::Cactus, 5., 12., 16.), (PropKind::Mesa, 2., 20., 27.), (PropKind::Rock, 2., 9., 14.)], &[PropKind::Bones, PropKind::Flowers]),
            Biome::Arctic => (&[(PropKind::SnowPine, 5., 14., 18.), (PropKind::IceRock, 2., 10., 15.), (PropKind::Snowman, 1., 12., 13.), (PropKind::IcePond, 0.7, 26., 32.)], &[PropKind::Tuft]),
        };
        let total: f32 = big.iter().map(|b| b.1).sum();
        let (mut nbig, mut nsmall) = (0, 0);
        for _ in 0..900 {
            let p = rnd(&mut rng);
            let is_big = nbig < 20 && (nsmall >= 26 || rng.f() < 0.5);
            let (kind, r) = if is_big {
                let mut pick = rng.range(0., total);
                let b = big.iter().find(|b| { pick -= b.1; pick <= 0. }).unwrap_or(&big[0]);
                (b.0, rng.range(b.2, b.3))
            } else if nsmall < 26 {
                (small[(rng.f() * small.len() as f32) as usize % small.len()], 6.)
            } else {
                break;
            };
            let near_base = p.x < 130. || p.x > W - 130.;
            if p.y < 80. + r || near_base || t.dist_to(p) < ROAD_W / 2. + r + 10. || t.props.iter().any(|q| q.pos.distance(p) < q.r + r + 14.) {
                continue;
            }
            t.props.push(Prop { pos: p, r, kind });
            if is_big { nbig += 1 } else { nsmall += 1 }
        }
        t.props.sort_by(|a, b| a.pos.y.total_cmp(&b.pos.y));
        t
    }

    pub fn len(&self) -> f32 {
        *self.cum.last().unwrap()
    }

    pub fn start(&self) -> Vec2 {
        self.pts[0]
    }

    pub fn end(&self) -> Vec2 {
        self.pts[self.pts.len() - 1]
    }

    /// Screen position at distance `d` along the road.
    pub fn pos(&self, d: f32) -> Vec2 {
        let d = d.clamp(0., self.len());
        let i = self.cum.partition_point(|&c| c < d).clamp(1, self.pts.len() - 1);
        let span = (self.cum[i] - self.cum[i - 1]).max(1e-4);
        self.pts[i - 1].lerp(self.pts[i], (d - self.cum[i - 1]) / span)
    }

    /// Distance from `p` to the road's centerline.
    pub fn dist_to(&self, p: Vec2) -> f32 {
        self.pts.windows(2).map(|w| {
            let ab = w[1] - w[0];
            let t = ((p - w[0]).dot(ab) / ab.length_squared().max(1e-4)).clamp(0., 1.);
            p.distance(w[0] + ab * t)
        }).fold(f32::INFINITY, f32::min)
    }

    pub fn draw_ground(&self, time: f32) {
        let pal = palette(self.biome);
        draw_rectangle(0., 0., W, FIELD_H, pal.ground);
        for &(c, w, h) in &self.patches {
            draw_ellipse(c.x, c.y, w, h, 0., pal.patch);
        }
        for (i, p) in self.ticks.iter().enumerate() {
            match self.biome {
                Biome::Forest => {
                    draw_line(p.x - 3., p.y - 4., p.x, p.y, 1.5, pal.tick);
                    draw_line(p.x + 3., p.y - 4., p.x, p.y, 1.5, pal.tick);
                }
                Biome::Desert => {
                    draw_line(p.x - 7., p.y, p.x, p.y - 2., 1.5, pal.tick);
                    draw_line(p.x, p.y - 2., p.x + 7., p.y, 1.5, pal.tick);
                }
                Biome::Arctic => {
                    let glint = (time * 0.7 + i as f32 * 0.618) % 4. < 0.25;
                    if glint {
                        draw_line(p.x - 4., p.y, p.x + 4., p.y, 1.5, WHITE);
                        draw_line(p.x, p.y - 4., p.x, p.y + 4., 1.5, WHITE);
                    } else {
                        draw_circle(p.x, p.y, 1.3, pal.tick);
                    }
                }
            }
        }
    }

    pub fn draw_road(&self) {
        let pal = palette(self.biome);
        let r = ROAD_W / 2.;
        for q in &self.pts {
            draw_circle(q.x, q.y + 4., r + 5., Color::new(0., 0., 0., 0.08));
        }
        for q in &self.pts {
            draw_circle(q.x, q.y, r + 5., pal.edge);
        }
        for q in &self.pts {
            draw_circle(q.x, q.y, r + 1., shade(pal.road, 0.88));
        }
        for q in &self.pts {
            draw_circle(q.x, q.y - 1.5, r - 2., pal.road);
        }
        match self.biome {
            Biome::Forest => {
                for &(p, a) in &self.marks {
                    draw_ellipse(p.x, p.y, 5., 3.4, a.to_degrees(), shade(pal.road, 0.86));
                    draw_ellipse(p.x - 0.5, p.y - 0.8, 3.8, 2.4, a.to_degrees(), shade(pal.road, 1.06));
                }
            }
            Biome::Desert => {
                for &(a, b) in &self.tracks {
                    draw_line(a.x, a.y, b.x, b.y, 3., shade(pal.road, 0.9));
                }
                for &(p, _) in self.marks.iter().step_by(2) {
                    draw_circle(p.x, p.y, 1.6, shade(pal.road, 0.78));
                }
            }
            Biome::Arctic => {
                for &(p, a) in self.marks.iter().step_by(3) {
                    let d = vec2((a + 0.8).cos(), (a + 0.8).sin()) * 5.;
                    draw_line(p.x - d.x, p.y - d.y, p.x + d.x, p.y + d.y, 1.5, Color::new(1., 1., 1., 0.55));
                }
            }
        }
        for &(a, b) in &self.dashes {
            draw_line(a.x, a.y - 1., b.x, b.y - 1., 3., pal.line);
        }
        for c in &self.curbs {
            match self.biome {
                Biome::Forest => blob(c.x, c.y, 3., pal.curb),
                Biome::Desert => panel(c.x - 3.5, c.y - 2.5, 7., 5., 2., pal.curb),
                Biome::Arctic => {
                    draw_circle(c.x, c.y + 1.5, 5.5, rgb(190, 208, 228));
                    draw_circle(c.x, c.y, 5., pal.curb);
                }
            }
        }
    }
}

pub fn draw_prop(pr: &Prop, time: f32) {
    let (x0, y, r) = (pr.pos.x, pr.pos.y, pr.r);
    let sway = (time * 1.3 + x0 * 0.07).sin() * 1.6; // canopies drift in the breeze
    let x = x0;
    match pr.kind {
        PropKind::Tree => {
            shadow(x + 3., y + r * 0.9, r * 0.9, r * 0.32);
            boxy(x - 3., y + r * 0.3, 6., r * 0.6, rgb(125, 90, 65));
            let x = x + sway;
            blob(x, y, r, rgb(82, 138, 74));
            draw_circle(x + r * 0.25, y + r * 0.2, r * 0.6, rgb(72, 125, 66));
            draw_circle(x - r * 0.3, y - r * 0.3, r * 0.45, rgb(110, 165, 95));
            draw_circle(x - r * 0.45, y - r * 0.45, r * 0.18, rgb(140, 190, 115));
        }
        PropKind::Pine | PropKind::SnowPine => {
            shadow(x + 3., y + r * 1.0, r * 0.8, r * 0.28);
            boxy(x - 2.5, y + r * 0.5, 5., r * 0.5, rgb(115, 82, 60));
            let x = x + sway * 0.6;
            let g = if pr.kind == PropKind::Pine { rgb(70, 125, 80) } else { rgb(70, 115, 95) };
            for (i, k) in [1.0f32, 0.78, 0.55].iter().enumerate() {
                let ty = y + r * 0.55 - i as f32 * r * 0.55;
                let (a, b, c) = (vec2(x - r * k, ty), vec2(x + r * k, ty), vec2(x, ty - r * 1.0));
                tri(a, b, c, g);
                if pr.kind == PropKind::SnowPine {
                    draw_triangle(c, vec2(x - r * k * 0.45, ty - r * 0.55), vec2(x + r * k * 0.45, ty - r * 0.55), WHITE);
                }
            }
        }
        PropKind::Bush => {
            shadow(x, y + r * 0.6, r * 1.3, r * 0.35);
            for (dx, dy, k) in [(-0.6, 0.1, 0.7), (0.6, 0.15, 0.7), (0., -0.2, 0.85)] {
                blob(x + dx * r, y + dy * r, r * k, rgb(92, 150, 80));
            }
            draw_circle(x - r * 0.25, y - r * 0.45, r * 0.3, rgb(125, 180, 105));
            for (dx, dy) in [(-0.4, 0.2), (0.3, -0.1), (0.55, 0.35)] {
                draw_circle(x + dx * r, y + dy * r, 2., rgb(210, 70, 80));
            }
        }
        PropKind::Rock | PropKind::IceRock => {
            let c = if pr.kind == PropKind::Rock { rgb(150, 146, 150) } else { rgb(170, 210, 235) };
            shadow(x + 2., y + r * 0.6, r * 1.1, r * 0.35);
            blob(x, y, r, c);
            draw_circle(x - r * 0.3, y - r * 0.3, r * 0.45, shade(c, 1.15));
            if pr.kind == PropKind::IceRock {
                draw_triangle(vec2(x - r * 0.2, y - r * 0.7), vec2(x + r * 0.4, y - r * 0.2), vec2(x - r * 0.1, y), Color::new(1., 1., 1., 0.6));
            }
        }
        PropKind::Pond | PropKind::IcePond => {
            let (rim, water) = if pr.kind == PropKind::Pond { (rgb(120, 150, 100), rgb(110, 170, 200)) } else { (rgb(190, 210, 230), rgb(175, 220, 240)) };
            draw_ellipse(x, y, r + 5., r * 0.6 + 5., 0., INK);
            draw_ellipse(x, y, r + 2.5, r * 0.6 + 2.5, 0., rim);
            draw_ellipse(x, y, r, r * 0.6, 0., water);
            if pr.kind == PropKind::Pond {
                let wob = (time * 1.5).sin() * 2.;
                draw_ellipse(x - r * 0.3 + wob, y - r * 0.1, 6., 3., 0., rgb(95, 160, 85));
                draw_ellipse(x + r * 0.35, y + r * 0.15 - wob * 0.5, 5., 2.5, 0., rgb(95, 160, 85));
                let k = (time * 0.8 + x * 0.01) % 1.;
                draw_ellipse_lines(x, y, r * (0.3 + 0.5 * k), r * (0.15 + 0.25 * k), 0., 1., Color::new(1., 1., 1., 0.45 * (1. - k)));
            } else {
                draw_line(x - r * 0.5, y - r * 0.1, x + r * 0.1, y + r * 0.2, 1.5, WHITE);
                draw_line(x + r * 0.1, y + r * 0.2, x + r * 0.5, y - r * 0.15, 1.5, WHITE);
            }
        }
        PropKind::Flowers => {
            let cols = [rgb(250, 250, 250), rgb(245, 205, 80), rgb(235, 140, 170), rgb(240, 120, 90)];
            for k in 0..4 {
                let a = k as f32 * 1.7 + x * 0.1;
                let (fx, fy) = (x + a.cos() * 5., y + a.sin() * 3.5);
                draw_circle(fx, fy, 2.6, cols[(k + x as usize) % 4]);
                draw_circle(fx, fy, 1., rgb(240, 200, 60));
            }
        }
        PropKind::Mushroom => {
            boxy(x - 1.5, y - 2., 3., 6., CREAM);
            blob(x, y - 3., 5., rgb(210, 70, 70));
            draw_circle(x - 2., y - 4., 1.2, CREAM);
            draw_circle(x + 2., y - 2.5, 1., CREAM);
        }
        PropKind::Cactus => {
            let g = rgb(110, 160, 95);
            shadow(x + 3., y + r * 1.1, r * 0.8, r * 0.3);
            panel(x - r * 0.3, y - r, r * 0.6, r * 2.1, r * 0.3, g);
            panel(x - r * 0.95, y - r * 0.35, r * 0.4, r * 0.7, r * 0.2, g);
            panel(x + r * 0.55, y - r * 0.6, r * 0.4, r * 0.75, r * 0.2, g);
            draw_rectangle(x - r * 0.6, y + r * 0.05, r * 0.35, r * 0.18, g);
            draw_rectangle(x + r * 0.25, y - r * 0.15, r * 0.35, r * 0.18, g);
            draw_line(x, y - r * 0.8, x, y + r * 0.9, 1., shade(g, 0.8));
            draw_circle(x - r * 0.1, y - r * 1.0, 2.5, rgb(240, 130, 160));
        }
        PropKind::Mesa => {
            shadow(x + 4., y + r * 0.5, r * 1.2, r * 0.35);
            panel(x - r, y - r * 0.6, r * 2., r * 1.1, 6., rgb(200, 120, 80));
            draw_rectangle(x - r, y - r * 0.6, r * 2., r * 0.3, rgb(220, 145, 100));
            draw_line(x - r, y - r * 0.05, x + r, y - r * 0.05, 2., rgb(175, 100, 65));
            draw_line(x - r, y + r * 0.25, x + r, y + r * 0.25, 2., rgb(175, 100, 65));
        }
        PropKind::Bones => {
            stick(x - 5., y + 2., x + 5., y - 1., 1.5, CREAM);
            blob(x + 6., y - 3., 3., CREAM);
            draw_circle(x + 5., y - 3.5, 0.9, INK);
        }
        PropKind::Snowman => {
            shadow(x, y + r * 0.9, r, r * 0.3);
            blob(x, y + r * 0.3, r * 0.7, WHITE);
            blob(x, y - r * 0.55, r * 0.5, WHITE);
            draw_circle(x - 2.5, y - r * 0.62, 1.4, INK);
            draw_circle(x + 2.5, y - r * 0.62, 1.4, INK);
            draw_triangle(vec2(x, y - r * 0.5), vec2(x + 7., y - r * 0.45), vec2(x, y - r * 0.4), rgb(240, 140, 50));
            draw_rectangle(x - r * 0.5, y - r * 0.15, r, 3., RED_C);
        }
        PropKind::Tuft => {
            draw_circle(x - 3., y, 4., rgb(240, 246, 252));
            draw_circle(x + 3., y + 1., 3.5, rgb(240, 246, 252));
            draw_circle(x, y - 2., 3.5, WHITE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roads_run_from_casino_to_camp() {
        for (i, m) in MAPS.iter().enumerate() {
            let t = Track::new(m, i as u64 + 1);
            assert!(t.start().x < 100. && t.end().x > W - 100., "{}", m.name);
            assert!(t.pos(0.).distance(t.start()) < 0.01);
            assert!(t.pos(t.len()).distance(t.end()) < 0.01);
            assert!(t.len() > 1500., "{} road too short: {}", m.name, t.len());
            assert!(t.pts.iter().all(|p| p.y > 70. && p.y < FIELD_H - 20.), "{} road leaves the field", m.name);
            assert!(t.props.iter().filter(|p| p.blocks()).count() >= 8);
        }
    }
}
