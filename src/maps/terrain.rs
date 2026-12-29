//! Ground and roadside scenery shared by the map picker and the battlefield
use super::{Biome, Palette, Prop, PropKind};
use crate::gfx::*;
use crate::sprites;
use macroquad::prelude::*;

#[derive(Clone, Copy)]
pub enum Terrain {
    Classic(Biome),
    CasinoFloor,
    Autumn, Timber, Blossom, Ruins,
    Oasis, Badlands, Goldfield, Scrub,
    Glacier, Tundra, HighPass, Amethyst,
}

/// Cells in landmarks.png, left to right in each biome row
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Landmark {
    Maple, Log, Cherry, Arch,
    Palm, Hoodoo, Cart, Agave,
    Spires, Igloo, Cairn, Crystal,
}

pub(super) struct Style {
    main: Landmark,
    accent: Landmark,
    tint: Color,
    road: Color,
    offset: f32,
    flip: bool,
}

impl Terrain {
    #[rustfmt::skip]
    pub(super) fn style(self, seed: u64) -> (Biome, Option<Style>) {
        use Biome::*;
        use Landmark::*;
        use Terrain::*;
        let (biome, main, accent, tint, road) = match self {
            Classic(b) => return (b, None),
            CasinoFloor => return (Casino, None),
            Autumn    => (Forest, Maple, Log,     rgb(255, 197, 145), rgb(187, 153, 130)),
            Timber    => (Forest, Log,   Arch,    rgb(149, 213, 225), rgb(151, 159, 167)),
            Blossom   => (Forest, Cherry, Maple,  rgb(224, 247, 214), rgb(193, 167, 164)),
            Ruins     => (Forest, Arch,  Cherry,  rgb(175, 199, 189), rgb(158, 163, 146)),
            Oasis     => (Desert, Palm,   Agave,  rgb(244, 255, 230), rgb(195, 152, 107)),
            Badlands  => (Desert, Hoodoo, Agave,  rgb(239, 173, 137), rgb(195, 134, 101)),
            Goldfield => (Desert, Cart,   Hoodoo, rgb(255, 218, 159), rgb(181, 137, 105)),
            Scrub     => (Desert, Agave,  Palm,   rgb(224, 230, 210), rgb(178, 146, 111)),
            Glacier   => (Arctic, Spires,  Cairn,   rgb(195, 242, 255), rgb(126, 175, 207)),
            Tundra    => (Arctic, Igloo,   Spires,  rgb(255, 253, 247), rgb(151, 172, 197)),
            HighPass  => (Arctic, Cairn,   Crystal, rgb(196, 214, 244), rgb(133, 148, 181)),
            Amethyst  => (Arctic, Crystal, Igloo,   rgb(239, 205, 255), rgb(158, 146, 194)),
        };
        let mut rng = Lcg(seed);
        let offset = rng.range(0., 0.24);
        (biome, Some(Style { main, accent, tint, road, offset, flip: rng.f() < 0.5 }))
    }
}

impl Style {
    /// Dress existing obstacles after placement so their footprints and the scenery seed stay intact
    pub(super) fn dress(&self, props: &mut [Prop]) {
        // lakes stay lakes: they're the biggest props, and dressing them hid the water sharks and whales swim in
        let mut slots: Vec<_> = props.iter_mut().filter(|p| p.blocks() && p.kind != PropKind::Pond).collect();
        slots.sort_by(|a, b| b.r.total_cmp(&a.r));
        for (i, p) in slots.into_iter().enumerate() {
            let landmark = match i % 5 {
                0 | 3 => self.main,
                2 => self.accent,
                _ => continue,
            };
            // Keep buildings and mining equipment on a few prominent sites
            if i >= 8 && matches!(landmark, Landmark::Arch | Landmark::Cart | Landmark::Igloo | Landmark::Cairn) {
                continue;
            }
            p.landmark = Some(landmark);
        }
    }

    pub(super) fn draw_ground(&self) {
        if self.autumn() {
            return sprites::draw_autumn_ground(self.offset, self.flip);
        }
        let row = self.main as u8 / 4;
        sprites::draw_terrain(row, self.tint, self.offset, self.flip);
    }

    /// The Autumn style (maples first): it has its own painted ground.
    pub(super) fn autumn(&self) -> bool {
        self.main == Landmark::Maple
    }

    pub(super) fn road_palette(&self, mut pal: Palette) -> Palette {
        pal.road = self.road;
        pal.edge = mix(pal.edge, shade(self.road, 0.55), 0.6);
        pal.line = mix(self.road, CREAM, 0.55);
        pal
    }
}

impl Landmark {
    pub(super) fn draw(self, p: Vec2, radius: f32, sway: f32) {
        use Landmark::*;
        let moving = matches!(self, Maple | Cherry | Palm);
        let size = (radius * 2.75).min(66.);
        let feet = p + vec2(0., (size * 0.32).min(FIELD_H - p.y - 2.));
        let padding = match self {
            Log | Cart => 0.15,
            Igloo => 0.19,
            _ => 0.1,
        };
        shadow(feet.x + 2., feet.y - 1., radius, radius * 0.28);
        let bottom = feet + vec2(0., padding * size);
        sprites::draw_landmark(self as u8, bottom, size, if moving { sway * 0.018 } else { 0. });
    }
}
