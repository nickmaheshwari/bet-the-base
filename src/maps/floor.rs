//! Velvet Royale, a fixed indoor layout with a red carpet between the gaming pits
use super::{MapDef, Palette, Prop, PropKind, Terrain, Track};
use crate::gfx::*;
use crate::sprites;
use macroquad::prelude::*;

#[rustfmt::skip]
pub(super) const VELVET_ROYALE: MapDef = MapDef {
    name: "Velvet Royale", tagline: "Build between the tables and slot banks.", difficulty: "Medium", terrain: Terrain::CasinoFloor,
    water: &[],
    pts: &[(61., 270.), (164., 270.), (210., 249.), (246., 160.), (292., 126.), (365., 119.),
           (550., 119.), (724., 119.), (795., 126.), (838., 160.), (838., 229.), (795., 263.),
           (724., 270.), (556., 270.), (485., 277.), (442., 311.), (442., 380.), (485., 414.),
           (556., 421.), (730., 421.), (915., 421.), (988., 414.), (1034., 380.), (1070., 291.),
           (1116., 270.), (1219., 270.)],
    hp_mul: 1.55, speed_mul: 1.05, chip_mul: 1.3,
};

pub(super) const PALETTE: Palette = Palette {
    ground: rgb(46, 27, 65), patch: rgb(77, 43, 87), tick: rgb(109, 70, 102),
    road: rgb(177, 32, 61), edge: rgb(246, 184, 81), line: rgb(255, 209, 113),
};

/// Cell indices in casino_floor.png, with the two entrance facades in cells 6 and 7
#[derive(Clone, Copy, PartialEq)]
pub enum Fixture { Poker, Roulette, Blackjack, Sevens, Cherries, Palm, Rope = 8 }

impl Fixture {
    pub(super) fn size(self) -> Vec2 {
        match self {
            Self::Poker => vec2(94., 86.),
            Self::Roulette => vec2(114., 74.),
            Self::Blackjack => vec2(105., 81.),
            Self::Sevens | Self::Cherries => vec2(58., 70.),
            Self::Palm => vec2(54., 58.),
            Self::Rope => vec2(65., 48.),
        }
    }

    pub(super) fn draw(self, p: Vec2, time: f32) {
        let size = self.size();
        shadow(p.x + 2., p.y + size.y * 0.38, size.x * 0.48, size.y * 0.15);
        sprites::draw_fixture(self as u8, p, size);
        if matches!(self, Self::Sevens | Self::Cherries) {
            let pulse = 0.12 + 0.09 * (time * 4. + p.x * 0.04).sin();
            draw_ellipse(p.x - 3., p.y - 14., 18., 7., 0., alpha(GOLD_C, pulse));
        }
    }
}

/// The two slot banks are scenery and never participate in tower payouts
pub(super) fn furniture() -> Vec<Prop> {
    use Fixture::*;
    let layout = [
        (Palm, 161., 125.), (Palm, 1119., 125.),
        (Sevens, 931., 164.), (Cherries, 995., 164.), (Sevens, 1059., 164.),
        (Rope, 995., 224.), (Rope, 285., 316.),
        (Poker, 355., 216.), (Roulette, 637., 194.),
        (Blackjack, 643., 346.), (Poker, 925., 324.),
        (Cherries, 221., 376.), (Sevens, 285., 376.), (Cherries, 349., 376.),
        (Palm, 1119., 415.), (Palm, 161., 415.),
    ];
    let mut props: Vec<_> = layout.into_iter().map(|(item, x, y)| Prop {
        pos: vec2(x, y), r: item.size().x / 2., kind: PropKind::Fixture(item), landmark: None, blighted: false,
    }).collect();
    props.sort_by(|a, b| a.pos.y.total_cmp(&b.pos.y));
    props
}

pub(super) fn carpet(time: f32) {
    let pal = PALETTE;
    quad_grad(0., 0., W, FIELD_H, [pal.ground, pal.patch, pal.ground, pal.patch]);
    for row in 0..=10 {
        let y = row as f32 * 48.;
        for col in -1..=13 {
            let x = col as f32 * 96. + (row % 2) as f32 * 48.;
            for dx in [-48., 48.] {
                draw_line(x, y, x + dx, y + 48., 1.5, alpha(pal.tick, 0.56));
            }
            draw_poly(x, y, 4, 3., 0., pal.tick);
            suit(((row + col + 4) % 4) as u8, x + 48., y, 8., alpha(pal.tick, 0.62));
        }
    }
    for y in [8., FIELD_H - 8.] {
        draw_rectangle(0., y - 8., W, 16., rgb(49, 24, 45));
        for dy in [-7., 7.] {
            draw_rectangle(0., y + dy, W, 1.5, rgb(189, 131, 77));
        }
        for i in 0..40 {
            let x = 16. + 32. * i as f32;
            let light = (i as f32 * 1.57 - time * 4.).cos() * 0.5 + 0.5;
            draw_circle(x, y, 6., alpha(GOLD_C, light * 0.18));
            draw_circle(x, y, 2.6, mix(rgb(189, 111, 58), CREAM, light));
        }
    }
    // Brass edging around the recessed slot banks
    for (x, y) in [(995., 164.), (285., 376.)] {
        for (pad, color) in [(5., DARK), (3., rgb(190, 136, 72)), (1., rgb(70, 22, 54))] {
            rrect(x - 91. - pad, y - 36. - pad, 182. + 2. * pad, 72. + 2. * pad, 10. + pad, color);
        }
    }
}

pub(super) fn runner(track: &Track) {
    let mut d = 12.;
    while d < track.len() {
        let p = track.pos(d);
        let i = (d / 10.) as usize;
        if i % 6 == 0 && d > 90. && d < track.len() - 90. {
            suit((i / 6 % 4) as u8, p.x, p.y - 1., 6., rgb(198, 48, 71));
        }
        let n = (track.pos(d + 2.) - track.pos(d - 2.)).normalize_or_zero().perp();
        for side in [-17., 17.] {
            let q = p + n * side;
            draw_circle(q.x, q.y - 1., 1.4, PALETTE.line);
        }
        d += 10.;
    }
}

pub(super) fn entrance(door: Vec2, enemy: bool, age: usize, time: f32) {
    let center = vec2(if enemy { W - 69. } else { 69. }, door.y - 56.);
    shadow(center.x, door.y + 8., 70., 11.);
    sprites::draw_fixture(if enemy { 7 } else { 6 }, center, vec2(142., 145.));
    let light = if enemy { rgb(144, 227, 87) } else { GOLD_C };
    for i in 0..=age {
        let x = center.x + (i as f32 - age as f32 * 0.5) * 13.;
        let y = center.y - 77.;
        draw_circle(x, y, 7., alpha(light, 0.21 + 0.1 * (time * 3.).sin()));
        draw_poly(x, y, 4, 4.5, 0., light);
    }
}
