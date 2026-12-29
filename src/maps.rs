//! Maps: winding roads, biome palettes and scenery props.
use crate::gfx::*;
use crate::sprites;
use macroquad::prelude::*;

pub const ROAD_W: f32 = 46.;
/// The casino is drawn this far right of the road's start so it isn't cut off by the field's left edge
/// (the road simply runs in under it).
const CASINO_NUDGE: f32 = 14.;
/// (map, x, y, radius) lakes added on top of the two `Track::add_lakes` picks.
const EXTRA_LAKES: [(&str, f32, f32, f32); 2] = [("Royal Flush Forest", 930., 447., 38.), ("Royal Flush Forest", 880., 320., 34.)];
const SPLINE_STEPS: usize = 32;

#[derive(Clone, Copy, PartialEq)]
pub enum Biome { Forest, Desert, Arctic, Casino }

mod floor;
mod terrain;
mod territory;
pub use territory::tables;
use territory::LAVA_R;
mod water;
use floor::Fixture;
use terrain::{Landmark, Style, Terrain};
use water::Water;

#[derive(Clone, Copy)]
pub struct MapDef {
    pub name: &'static str,
    pub tagline: &'static str,
    pub difficulty: &'static str,
    pub terrain: Terrain,
    /// Each waterway follows (x, y, radius) samples, with ends outside the field for rivers and inlets
    pub water: &'static [&'static [(f32, f32, f32)]],
    /// Road control points from the casino door (left) to the goblin camp (right).
    pub pts: &'static [(f32, f32)],
    pub hp_mul: f32,
    pub speed_mul: f32,
    pub chip_mul: f32,
}

#[rustfmt::skip]
const CLASSICS: [MapDef; 3] = [
    // Easy: a maze. Five tight vertical switchbacks, then a three-row snake. The longest road by far, and the
    // pockets between lanes let one tower cover two or three lanes, so beginners have time and great spots.
    MapDef {
        name: "Royal Flush Forest", tagline: "A winding maze. Plenty of time to build.", difficulty: "Easy", terrain: Terrain::Classic(Biome::Forest),
        water: &[],
        pts: &[(61., 300.), (150., 300.), (190., 260.), (190., 160.), (220., 115.), (270., 115.), (300., 160.), (300., 390.),
               (330., 435.), (380., 435.), (410., 390.), (410., 160.), (440., 115.), (490., 115.), (520., 160.), (520., 390.),
               (550., 435.), (600., 435.), (630., 390.), (630., 180.), (665., 140.), (720., 135.), (1040., 135.), (1085., 165.),
               (1085., 230.), (1040., 260.), (760., 260.), (715., 290.), (715., 350.), (760., 380.), (1100., 380.), (1219., 380.)],
        hp_mul: 1.0, speed_mul: 1.0, chip_mul: 1.0,
    },
    // Medium: a wide three-row snake. Roomier lanes mean fewer multi-lane spots, so placement starts to matter.
    MapDef {
        name: "Snake Eyes Sands", tagline: "A long snake with fewer sweet spots.", difficulty: "Medium", terrain: Terrain::Classic(Biome::Desert),
        water: &[],
        pts: &[(61., 230.), (180., 230.), (260., 160.), (420., 120.), (760., 120.), (960., 140.), (1080., 220.), (1060., 300.),
               (900., 330.), (560., 300.), (380., 330.), (300., 400.), (420., 440.), (800., 440.), (1100., 420.), (1219., 330.)],
        hp_mul: 1.9, speed_mul: 1.05, chip_mul: 1.3,
    },
    // Hard: one short sweeping S with long straights hugging the edges. Goblins arrive fast and almost no
    // spot covers more than one stretch of road.
    MapDef {
        name: "Cold Deck Glacier", tagline: "Short, icy and brutal. Big chip payouts.", difficulty: "Hard", terrain: Terrain::Classic(Biome::Arctic),
        water: &[],
        pts: &[(61., 380.), (260., 410.), (470., 380.), (600., 300.), (700., 190.), (820., 120.), (1020., 115.), (1140., 160.),
               (1219., 240.)],
        hp_mul: 2.3, speed_mul: 1.1, chip_mul: 1.7,
    },
];

mod grove;
mod oasis;
mod fjord;
mod canopy;
mod mesa;
mod shelf;
mod thicket;
mod canyon;
mod summit;
mod vault;
mod extra;

const PACKS: [[MapDef; 5]; 10] = [
    grove::GROVE, oasis::OASIS, fjord::FJORD,
    canopy::CANOPY, mesa::MESA, shelf::SHELF,
    thicket::THICKET, canyon::CANYON, summit::SUMMIT,
    vault::VAULT,
];

// Indices are save keys and scenery seeds, so append new maps after the original packs
const PACK_END: usize = CLASSICS.len() + PACKS.len() * PACKS[0].len();
pub const MAP_COUNT: usize = PACK_END + 1 + extra::EXTRA.len();
pub static MAPS: [MapDef; MAP_COUNT] = {
    let mut maps = [CLASSICS[0]; MAP_COUNT];
    let mut i = 0;
    while i < PACK_END {
        maps[i] = if i < CLASSICS.len() {
            CLASSICS[i]
        } else {
            let n = i - CLASSICS.len();
            PACKS[n / PACKS[0].len()][n % PACKS[0].len()]
        };
        i += 1;
    }
    maps[PACK_END] = floor::VELVET_ROYALE;
    let mut k = 0;
    while k < extra::EXTRA.len() {
        maps[PACK_END + 1 + k] = extra::EXTRA[k];
        k += 1;
    }
    maps
};

pub struct Palette { pub ground: Color, pub patch: Color, pub tick: Color, pub road: Color, pub edge: Color, pub line: Color }

pub fn palette(b: Biome) -> Palette {
    match b {
        Biome::Forest => Palette {
            ground: rgb(156, 184, 126), patch: rgb(144, 175, 116), tick: rgb(126, 156, 102),
            road: rgb(166, 162, 174), edge: rgb(96, 90, 108), line: rgb(212, 208, 216),
        },
        Biome::Desert => Palette {
            ground: rgb(232, 204, 146), patch: rgb(222, 190, 132), tick: rgb(204, 170, 115),
            road: rgb(198, 160, 112), edge: rgb(132, 96, 66), line: rgb(228, 198, 152),
        },
        Biome::Arctic => Palette {
            ground: rgb(226, 236, 246), patch: rgb(210, 225, 240), tick: rgb(186, 204, 224),
            road: rgb(156, 182, 206), edge: rgb(90, 112, 142), line: rgb(206, 224, 242),
        },
        Biome::Casino => floor::PALETTE,
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum PropKind {
    Tree, Pine, Bush, Rock, Pond, Flowers, Mushroom, Dice,
    Cactus, Mesa, Barrel, Sandstone, Skull, Bones, Tumbleweed, Chips,
    SnowPine, Snowman, IceRock, IcePond, Tuft, Drift, Card,
    Fixture(Fixture),
    Fountain, // Velvet Royale's water: sharks and whales swim in it
}

pub struct Prop { pub pos: Vec2, pub r: f32, pub kind: PropKind, landmark: Option<Landmark>, blighted: bool }

impl Prop {
    /// Big props block tower placement, like obstacles in BTD.
    pub fn blocks(&self) -> bool {
        !matches!(self.kind, PropKind::Flowers | PropKind::Mushroom | PropKind::Bones | PropKind::Tuft | PropKind::Skull | PropKind::Tumbleweed | PropKind::Chips)
    }

    /// Whether a tower at `p` would sit on this prop. Only casino furniture (its full rectangular footprint)
    /// and ponds/lakes get in the way; trees, bushes, rocks and landmarks are scenery (user request).
    pub fn overlaps(&self, p: Vec2, radius: f32) -> bool {
        match self.kind {
            PropKind::Fixture(item) => {
                let delta = (p - self.pos).abs() - item.size() * 0.5;
                delta.max(Vec2::ZERO).length_squared() <= radius * radius
            }
            PropKind::Pond | PropKind::Fountain => self.pos.distance(p) <= self.r + radius,
            _ => false,
        }
    }
}

pub struct Track {
    pub pts: Vec<Vec2>,
    cum: Vec<f32>,
    pub props: Vec<Prop>,
    pub biome: Biome,
    /// Road distance where your side ends and the goblins' begins: troops hold the line here (`territory`).
    pub front: f32,
    middle: f32, // screen x of the rift between the two halves
    bits: Vec<territory::Bit>,
    tint: std::cell::OnceCell<Texture2D>, // both halves' colours (see `draw_territory`)
    style: Option<Style>,
    water: Water,
    ticks: Vec<Vec2>,
    patches: Vec<(Vec2, f32, f32)>,
    dashes: Vec<(Vec2, Vec2)>,
    marks: Vec<(Vec2, f32)>,       // road surface detail: cobbles / pebbles / ice glints (pos, angle)
    tracks: Vec<(Vec2, Vec2)>,     // desert tire tracks
    baked: std::cell::OnceCell<RenderTarget>, // ground, water and road in one image (see `bake`)
}

/// The baked field is drawn at twice the game's resolution so it stays sharp on big and high-DPI screens.
const BAKE_SCALE: f32 = 2.;

/// Catmull-Rom spline through the control points.
fn spline(ctrl: &[Vec2]) -> Vec<Vec2> {
    let n = ctrl.len();
    let mut out = vec![];
    for i in 0..n - 1 {
        let (p0, p1, p2, p3) = (ctrl[i.saturating_sub(1)], ctrl[i], ctrl[i + 1], ctrl[(i + 2).min(n - 1)]);
        for k in 0..SPLINE_STEPS {
            let t = k as f32 / SPLINE_STEPS as f32;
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
        let (biome, style) = map.terrain.style(seed);
        let water = Water::new(map.water, seed);
        let mut t = Track {
            pts, cum, props: vec![], biome, front: 0., middle: 0., bits: vec![], tint: Default::default(), style, water, ticks: vec![], patches: vec![], dashes: vec![], marks: vec![], tracks: vec![],
            baked: Default::default(),
        };
        t.find_split(map);
        t.find_bridges();
        if biome == Biome::Casino {
            t.props = floor::furniture();
            // two fountains for sharks and whales, beside (not on) the build gaps between the tables
            for (x, y) in [(450., 205.), (830., 335.)] {
                t.props.push(Prop { pos: vec2(x, y), r: 36., kind: PropKind::Fountain, landmark: None, blighted: false });
            }
            t.settle(seed);
            return t;
        }
        let mut rng = Lcg(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
        let len = t.len();

        let mut d = 6.;
        while d < len - 6. {
            let p = t.pos(d);
            let tan = (t.pos(d + 2.) - t.pos(d - 2.)).normalize_or_zero();
            let n = vec2(-tan.y, tan.x);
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
        // Consume the same ground samples on every style to keep obstacle positions stable
        for _ in 0..14 {
            let p = rnd(&mut rng);
            let patch = (p, rng.range(60., 140.), rng.range(25., 55.));
            if t.style.is_none() {
                t.patches.push(patch);
            }
        }
        let ticks = t.style.is_none() || biome == Biome::Arctic;
        for _ in 0..420 {
            let p = rnd(&mut rng);
            if ticks && t.dist_to(p) > ROAD_W / 2. + 10. {
                t.ticks.push(p);
            }
        }

        let (big, small): (&[(PropKind, f32, f32, f32)], &[PropKind]) = match biome {
            Biome::Casino => unreachable!(),
            Biome::Forest => (&[(PropKind::Tree, 5., 17., 23.), (PropKind::Pine, 3., 14., 18.), (PropKind::Bush, 2., 10., 13.), (PropKind::Rock, 2., 9., 13.), (PropKind::Pond, 0.6, 26., 32.), (PropKind::Dice, 0.5, 10., 12.)], &[PropKind::Flowers, PropKind::Mushroom]),
            Biome::Desert => (&[(PropKind::Cactus, 5., 12., 16.), (PropKind::Mesa, 2., 20., 27.), (PropKind::Sandstone, 2., 9., 14.), (PropKind::Barrel, 2., 9., 11.)], &[PropKind::Bones, PropKind::Skull, PropKind::Tumbleweed, PropKind::Chips]),
            Biome::Arctic => (&[(PropKind::SnowPine, 5., 13., 18.), (PropKind::IceRock, 2., 10., 15.), (PropKind::Snowman, 1., 12., 13.), (PropKind::IcePond, 0.7, 26., 32.), (PropKind::Drift, 1.5, 12., 16.), (PropKind::Card, 0.5, 11., 13.)], &[PropKind::Tuft]),
        };
        t.add_lakes();
        // hand-placed extra lakes where a map needs more water for sharks and whales
        for &(_, x, y, r) in EXTRA_LAKES.iter().filter(|l| l.0 == map.name) {
            t.props.push(Prop { pos: vec2(x, y), r, kind: PropKind::Pond, landmark: None, blighted: false });
        }
        let total: f32 = big.iter().map(|b| b.1).sum();
        let (mut nbig, mut nsmall) = (0, 0);
        for _ in 0..900 {
            let p = rnd(&mut rng);
            let is_big = nbig < 12 && (nsmall >= 14 || rng.f() < 0.5);
            let (kind, r) = if is_big {
                let mut pick = rng.range(0., total);
                let b = big.iter().find(|b| { pick -= b.1; pick <= 0. }).unwrap_or(&big[0]);
                (b.0, rng.range(b.2, b.3))
            } else if nsmall < 14 {
                (small[(rng.f() * small.len() as f32) as usize % small.len()], 6.)
            } else {
                break;
            };
            let near_base = p.x < 130. || p.x > W - 130.;
            if p.y < 30. + r || near_base || t.water.touches(p, r + 8.) || t.dist_to(p) < ROAD_W / 2. + r + 10. || t.props.iter().any(|q| q.pos.distance(p) < q.r + r + 14.) {
                continue;
            }
            t.props.push(Prop { pos: p, r, kind, landmark: None, blighted: false });
            if is_big { nbig += 1 } else { nsmall += 1 }
        }
        t.props.sort_by(|a, b| a.pos.y.total_cmp(&b.pos.y));
        if let Some(style) = &t.style {
            style.dress(&mut t.props);
        }
        t.settle(seed);
        t
    }

    /// Two lakes (big ponds) in the most open spots away from the road, the bases and the HUD,
    /// each as large as its spot allows. Card Sharks live in them.
    fn add_lakes(&mut self) {
        let fit = |t: &Track, p: Vec2| {
            // the pond art is ~2.4r wide and ~1.3r tall around its centre
            let r = ((t.dist_to(p) - ROAD_W / 2. - 10.) / 1.2).min(60.);
            let r = r.min(((p.x - territory::rift(t.middle, p.y)).abs() - LAVA_R - 6.) / 1.25);
            let r = r.min((p.y - 95.) / 0.7).min((FIELD_H - 12. - p.y) / 0.7);
            let clear = p.x > 150. && p.x < W - 150. && !t.water.touches(p, r * 1.3 + 10.) && t.props.iter().all(|q| q.pos.distance(p) > q.r * 1.2 + r * 1.2 + 10.);
            if clear { r } else { 0. }
        };
        for _ in 0..2 {
            let best = (0..60).flat_map(|i| (0..20).map(move |j| vec2(160. + i as f32 * 16., 100. + j as f32 * 18.)))
                .map(|p| (p, fit(self, p)))
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((pos, r)) = best.filter(|b| b.1 >= 24.) {
                self.props.push(Prop { pos, r, kind: PropKind::Pond, landmark: None, blighted: false });
            }
        }
    }

    /// Whether `p` is on the open water of a pond or lake (not its rim).
    /// Covers our lakes and the maps' rivers, pools and inlets (`water`), but not their banks or the road's bridges.
    pub fn in_water(&self, p: Vec2) -> bool {
        self.props.iter().filter(|q| matches!(q.kind, PropKind::Pond | PropKind::Fountain)).any(|q| {
            let d = p - q.pos;
            (d.x / (q.r * 0.95)).powi(2) + (d.y / (q.r * 0.5)).powi(2) <= 1.
        }) || (self.water.touches(p, -8.) && self.dist_to(p) > ROAD_W / 2. + 14.)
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

    /// `camp_frame`: 0 idle, 1 archer winding up, 2 throwing, 3 destroyed (painted camps only).
    pub fn draw_bases(&self, age: usize, goblin_age: usize, time: f32, camp_frame: usize) {
        if self.biome == Biome::Casino {
            floor::entrance(self.start(), false, age, time);
            floor::entrance(self.end(), true, goblin_age, time);
        } else {
            let snow = self.biome == Biome::Arctic;
            crate::bases::casino(self.start() + vec2(CASINO_NUDGE, 0.), age, time, snow);
            crate::bases::camp(self.end(), goblin_age, time, snow, camp_frame);
        }
    }

    /// Draws the static ground, water and road once into an image. The road alone is thousands of
    /// overlapping circles, which was most of every frame's cost. Call outside any camera; it leaves the
    /// screen camera set. The casino floor keeps drawing live (its border lights chase).
    pub fn bake(&self) {
        if self.biome == Biome::Casino || self.baked.get().is_some() {
            return;
        }
        let rt = render_target((W * BAKE_SCALE) as u32, (FIELD_H * BAKE_SCALE) as u32);
        rt.texture.set_filter(FilterMode::Linear);
        let mut cam = Camera2D::from_display_rect(Rect::new(0., 0., W, FIELD_H));
        cam.render_target = Some(rt.clone());
        set_camera(&cam);
        clear_background(BLACK);
        self.draw_ground_layer(0., false);
        self.draw_road();
        use_screen();
        let _ = self.baked.set(rt);
    }

    /// Ground and road: the baked image plus what moves (ice glints, ripples, with bridges back over them).
    pub fn draw_field(&self, time: f32) {
        let Some(rt) = self.baked.get() else {
            self.draw_ground(time);
            self.draw_road();
            self.draw_embers(time);
            return;
        };
        draw_texture_ex(&rt.texture, 0., 0., WHITE, DrawTextureParams { dest_size: Some(vec2(W, FIELD_H)), flip_y: true, ..Default::default() });
        if self.biome == Biome::Arctic {
            for (i, p) in self.ticks.iter().enumerate() {
                if (time * 0.7 + i as f32 * 0.618) % 4. < 0.25 && !self.wasteland(*p) {
                    draw_circle(p.x, p.y, 2., palette(self.biome).ground);
                    draw_line(p.x - 4., p.y, p.x + 4., p.y, 1.5, WHITE);
                    draw_line(p.x, p.y - 4., p.x, p.y + 4., 1.5, WHITE);
                }
            }
        }
        self.draw_embers(time);
        self.water.draw_ripples(self.biome, time);
        self.draw_bridges();
    }

    pub fn draw_ground(&self, time: f32) {
        self.draw_ground_layer(time, true);
    }

    fn draw_ground_layer(&self, time: f32, ripples: bool) {
        if self.biome == Biome::Casino {
            floor::carpet(time);
            self.draw_territory();
            return;
        }
        let pal = palette(self.biome);
        if let Some(style) = &self.style {
            style.draw_ground();
        } else {
            draw_rectangle(0., 0., W, FIELD_H, pal.ground);
            for &(c, w, h) in &self.patches {
                draw_ellipse(c.x, c.y, w, h, 0., pal.patch);
            }
        }
        for (i, p) in self.ticks.iter().enumerate() {
            match self.biome {
                Biome::Casino => unreachable!(),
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
        self.draw_territory();
        if ripples {
            self.water.draw(self.biome, time);
        } else {
            self.water.draw_surface(self.biome);
        }
    }

    pub fn draw_road(&self) {
        let mut pal = palette(self.biome);
        if let Some(style) = &self.style {
            pal = style.road_palette(pal);
        }
        let r = ROAD_W / 2.;
        for q in &self.pts {
            draw_circle(q.x, q.y + 4., r + 5., Color::new(0., 0., 0., 0.08));
        }
        for (q, &d) in self.pts.iter().zip(&self.cum) {
            draw_circle(q.x, q.y, r + 5., self.scorch(pal.edge, d));
        }
        for (q, &d) in self.pts.iter().zip(&self.cum) {
            draw_circle(q.x, q.y, r + 1., self.scorch(shade(pal.road, 0.88), d));
        }
        for (q, &d) in self.pts.iter().zip(&self.cum) {
            draw_circle(q.x, q.y - 1.5, r - 2., self.scorch(pal.road, d));
        }
        match self.biome {
            Biome::Casino => floor::runner(self),
            Biome::Forest => {
                for (i, &(p, a)) in self.marks.iter().enumerate() {
                    let road = self.scorch(pal.road, 6. + (i / 3) as f32 * 18.); // three marks every 18px of road
                    draw_ellipse(p.x, p.y, 5., 3.4, a.to_degrees(), shade(road, 0.86));
                    draw_ellipse(p.x - 0.5, p.y - 0.8, 3.8, 2.4, a.to_degrees(), shade(road, 1.06));
                }
            }
            Biome::Desert => {
                for (i, &(a, b)) in self.tracks.iter().enumerate() {
                    draw_line(a.x, a.y, b.x, b.y, 3., shade(self.scorch(pal.road, 6. + (i / 2) as f32 * 18.), 0.9));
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
        self.draw_bridges();
    }
}

/// Painted art for a prop: (biome sheet, cell, width / r, ground line below center / r, sways?, casts a shadow?).
fn painted(kind: PropKind, r: f32) -> (Biome, u8, f32, f32, bool, bool) {
    use PropKind::*;
    match kind {
        Fixture(_) | Fountain => unreachable!(),
        Tree => (Biome::Forest, 0, 2.6, 0.9, true, true),
        Pine => (Biome::Forest, 1, 2.2, 1.0, true, true),
        Bush => (Biome::Forest, 2, 2.4, 0.6, true, true),
        Rock => (Biome::Forest, 3, 2.3, 0.6, false, true),
        Pond => (Biome::Forest, 4, 2.4, 0.66, false, false),
        Flowers => (Biome::Forest, 5, 3., 0.5, true, false),
        Mushroom => (Biome::Forest, 6, 3., 0.5, false, false),
        Dice => (Biome::Forest, 7, 2.2, 0.7, false, true),
        Cactus => (Biome::Desert, 0, 2.2, 1.1, false, true),
        Mesa => (Biome::Desert, 1, 2.4, 0.5, false, true),
        Barrel => (Biome::Desert, 2, 2.2, 0.6, false, true),
        Sandstone => (Biome::Desert, 3, 2.3, 0.6, false, true),
        Skull => (Biome::Desert, 4, 3.2, 0.5, false, false),
        Bones => (Biome::Desert, 5, 3.2, 0.5, false, false),
        Tumbleweed => (Biome::Desert, 6, 3.4, 0.5, true, false),
        Chips => (Biome::Desert, 7, 3., 0.5, false, false),
        SnowPine => (Biome::Arctic, if r < 15.5 { 1 } else { 0 }, 2.3, 1.0, true, true),
        Snowman => (Biome::Arctic, 2, 2.2, 0.9, false, true),
        IceRock => (Biome::Arctic, 3, 2.3, 0.6, false, true),
        IcePond => (Biome::Arctic, 4, 2.4, 0.66, false, false),
        Tuft => (Biome::Arctic, 5, 3., 0.5, true, false),
        Drift => (Biome::Arctic, 6, 2.6, 0.4, false, false),
        Card => (Biome::Arctic, 7, 1.8, 0.8, false, true),
    }
}

/// A marble casino fountain in 3/4 view: rim, rippling pool, and a tiered spout with falling droplets.
fn fountain(c: Vec2, r: f32, t: f32) {
    let (rx, ry) = (r * 1.15, r * 0.68);
    draw_ellipse(c.x + 3., c.y + 6., rx + 3., ry + 3., 0., Color::new(0., 0., 0., 0.25));
    draw_ellipse(c.x, c.y, rx + 2., ry + 2., 0., rgb(52, 42, 55));
    draw_ellipse(c.x, c.y, rx, ry, 0., rgb(236, 226, 205));
    draw_ellipse_lines(c.x, c.y, rx - 3., ry - 2., 0., 2., rgb(212, 170, 70));
    draw_ellipse(c.x, c.y + 1., r * 0.95, r * 0.53, 0., rgb(60, 140, 205));
    for k in 0..2 {
        let f = (t * 0.5 + k as f32 * 0.5).fract();
        draw_ellipse_lines(c.x, c.y + 1., r * (0.3 + 0.6 * f), r * (0.17 + 0.33 * f), 0., 1.5, Color::new(0.85, 0.95, 1., 0.6 * (1. - f)));
    }
    draw_ellipse(c.x, c.y - 2., r * 0.28, r * 0.15, 0., rgb(220, 208, 185));
    draw_rectangle(c.x - 3., c.y - r * 0.55, 6., r * 0.53, rgb(220, 208, 185));
    draw_ellipse(c.x, c.y - r * 0.55, r * 0.3, r * 0.12, 0., rgb(236, 226, 205));
    draw_ellipse(c.x, c.y - r * 0.57, r * 0.24, r * 0.08, 0., rgb(110, 180, 230));
    for k in 0..6 {
        let f = (t * 1.2 + k as f32 / 6.).fract();
        let dir = if k % 2 == 0 { 1. } else { -1. };
        let p = vec2(c.x + dir * r * 0.35 * f, c.y - r * 0.6 + r * 0.55 * f * f);
        draw_circle(p.x, p.y, 1.8, Color::new(0.8, 0.93, 1., 1. - f * 0.6));
    }
}

pub fn draw_prop(pr: &Prop, time: f32) {
    if let PropKind::Fixture(item) = pr.kind {
        item.draw(pr.pos, time);
        return;
    }
    if pr.kind == PropKind::Fountain {
        fountain(pr.pos, pr.r, time);
        return;
    }
    let (x0, y, r) = (pr.pos.x, pr.pos.y, pr.r);
    let sway = (time * 1.3 + x0 * 0.07).sin() * 1.6; // canopies drift in the breeze
    if pr.blighted && territory::draw_blighted(pr, sway, time) {
        return;
    }
    if let Some(landmark) = pr.landmark {
        landmark.draw(pr.pos, r, sway);
        return;
    }
    let (biome, cell, wk, base, sways, shadowed) = painted(pr.kind, r);
    let gy = y + base * r;
    if shadowed {
        shadow(x0 + 2., gy - 1., r * 0.9, r * 0.28);
    }
    if sprites::draw_prop(biome, cell, x0, gy, wk * r, if sways { sway * 0.018 } else { 0. }) {
        return;
    }
    let x = x0;
    match pr.kind {
        PropKind::Fixture(_) | PropKind::Fountain => unreachable!(),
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
        PropKind::Rock | PropKind::IceRock | PropKind::Sandstone | PropKind::Dice | PropKind::Card => {
            let c = if pr.kind == PropKind::IceRock || pr.kind == PropKind::Card { rgb(170, 210, 235) } else { rgb(150, 146, 150) };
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
        PropKind::Cactus | PropKind::Barrel => {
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
        PropKind::Bones | PropKind::Skull | PropKind::Chips => {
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
        PropKind::Tuft | PropKind::Drift | PropKind::Tumbleweed => {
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
    fn terrain_keeps_build_sites_and_uses_every_landmark() {
        let mut seen = [false; 12];
        for (i, map) in MAPS.iter().enumerate() {
            let seed = i as u64 + 1;
            let track = Track::new(map, seed);
            if i < CLASSICS.len() {
                assert!(track.style.is_none() && track.props.iter().all(|p| p.landmark.is_none()));
                continue;
            }
            if track.biome == Biome::Casino {
                assert!(track.props.iter().all(|p| matches!(p.kind, PropKind::Fixture(_) | PropKind::Fountain)));
                continue;
            }
            let plain = MapDef { terrain: Terrain::Classic(track.biome), ..*map };
            let base = Track::new(&plain, seed);
            assert_eq!(track.props.len(), base.props.len(), "{}", map.name);
            assert!(track.props.iter().any(|p| p.landmark.is_some()), "{}", map.name);
            for (p, q) in track.props.iter().zip(&base.props) {
                assert_eq!((p.pos, p.r, p.blocks()), (q.pos, q.r, q.blocks()), "{}", map.name);
                if let Some(cell) = p.landmark {
                    assert!(p.blocks());
                    let row = match track.biome { Biome::Forest => 0, Biome::Desert => 1, Biome::Arctic => 2, Biome::Casino => unreachable!() };
                    assert_eq!(cell as usize / 4, row, "{}", map.name);
                    seen[cell as usize] = true;
                }
            }
        }
        assert!(seen.into_iter().all(|used| used));
    }

    #[test]
    fn every_table_has_water_for_sharks_and_whales() {
        for (i, m) in tables().iter().map(|&i| (i, &MAPS[i])) {
            let t = Track::new(m, i as u64 + 1);
            let river = m.water.iter().any(|p| p.iter().any(|&(x, y, _)| x < 0. || x > W || y < 0. || y > FIELD_H));
            // visible (not dressed as a landmark) and at least medium-sized
            let bodies = t.props.iter().filter(|p| matches!(p.kind, PropKind::Pond | PropKind::Fountain) && p.r >= 36. && p.landmark.is_none()).count();
            assert!(river || bodies >= 2, "{} needs a river or two medium lakes/fountains (has {bodies})", m.name);
        }
    }

    #[test]
    fn roads_run_from_casino_to_camp() {
        for (i, m) in MAPS.iter().enumerate() {
            let t = Track::new(m, i as u64 + 1);
            assert!(t.start().x < 100. && t.end().x > W - 100., "{}", m.name);
            assert!(t.pos(0.).distance(t.start()) < 0.01);
            assert!(t.pos(t.len()).distance(t.end()) < 0.01);
            assert!(t.len() > 1100., "{} road too short: {}", m.name, t.len());
            assert!(t.pts.iter().all(|p| p.y > 90. && p.y < FIELD_H - 20.), "{} road runs under the HUD or off the field", m.name);
            assert!(t.props.iter().filter(|p| p.blocks()).count() >= 6, "{} has too little scenery", m.name);
            // the bases stand ~150px tall above their door; keep them clear of the HUD bars
            assert!(t.start().y > 200. && t.end().y > 200., "{} base would overlap the HUD", m.name);
            // the road must never cross or graze itself: points far apart along it stay at least a road width apart
            let step = 6;
            for (i, a) in t.pts.iter().enumerate().step_by(step) {
                for (j, b) in t.pts.iter().enumerate().step_by(step) {
                    if j > i + 40 && (t.cum[j] - t.cum[i]) > 140. {
                        assert!(a.distance(*b) > ROAD_W + 8., "{}: road overlaps itself near {a:?} / {b:?}", m.name);
                    }
                }
            }
        }
    }

    #[test]
    fn every_map_has_lakes_off_the_road() {
        for (i, m) in MAPS.iter().enumerate().filter(|(_, m)| !matches!(m.terrain, Terrain::CasinoFloor)) { // the casino floor has no outdoors
            let t = Track::new(m, i as u64 + 1);
            let lakes: Vec<&Prop> = t.props.iter().filter(|p| p.kind == PropKind::Pond && p.r >= 24.).collect();
            assert!(lakes.len() >= 2, "{} needs at least two lakes", m.name);
            assert!(lakes.iter().all(|l| t.in_water(l.pos) && t.dist_to(l.pos) > ROAD_W / 2. + l.r), "{}: a lake touches the road", m.name);
        }
    }

    #[test]
    fn the_new_easy_maps_are_pickable_and_sidewinder_is_not() {
        let names: Vec<&str> = tables().iter().map(|&i| MAPS[i].name).collect();
        for m in &extra::EXTRA {
            assert!(names.contains(&m.name), "{} doesn't split cleanly", m.name);
        }
        assert!(!names.contains(&"Sidewinder Stake"));
    }

    #[test]
    fn difficulty_curve_shortens_the_road() {
        let lens: Vec<f32> = CLASSICS.iter().enumerate().map(|(i, m)| Track::new(m, i as u64 + 1).len()).collect();
        assert!(lens[0] > lens[1] * 1.15 && lens[1] > lens[2] * 1.3, "easy > medium > hard road length: {lens:?}");
    }
}
