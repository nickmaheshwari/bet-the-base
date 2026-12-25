use super::{MapDef, Terrain};

#[rustfmt::skip]
pub(super) const SUMMIT: [MapDef; 5] = [
    MapDef {
        name: "Avalanche Run", tagline: "Anchor the last switchback by the door.", difficulty: "Hard", terrain: Terrain::HighPass,
        water: &[],
        pts: &[(61., 355.), (186., 355.), (303., 419.), (396., 389.), (392., 302.), (260., 210.), (282., 138.),
               (473., 128.), (759., 254.), (1026., 401.), (1124., 364.), (1219., 364.)],
        hp_mul: 1.85, speed_mul: 1.1, chip_mul: 1.7,
    },
    MapDef {
        name: "Aurora Circuit", tagline: "Work the bends of the northern lights.", difficulty: "Hard", terrain: Terrain::Amethyst,
        water: &[
            &[(566., 149., 29.), (627., 193., 54.), (688., 165., 29.), (704., 134., 21.)],
        ],
        pts: &[(61., 306.), (176., 306.), (304., 138.), (446., 177.), (554., 365.), (693., 412.), (838., 147.),
               (937., 129.), (1068., 298.), (1141., 306.), (1219., 306.)],
        hp_mul: 1.85, speed_mul: 1.1, chip_mul: 1.7,
    },
    MapDef {
        name: "Ace of Ice", tagline: "Place your best tower under the apex.", difficulty: "Hard", terrain: Terrain::Tundra,
        water: &[],
        pts: &[(61., 366.), (159., 366.), (406., 425.), (491., 374.), (601., 159.), (640., 117.), (679., 159.),
               (789., 374.), (874., 425.), (1121., 366.), (1219., 366.)],
        hp_mul: 1.8, speed_mul: 1.1, chip_mul: 1.7,
    },
    MapDef {
        name: "Black Ice Sprint", tagline: "Slow the rush out of the eastern hook.", difficulty: "Hard", terrain: Terrain::Glacier,
        water: &[
            &[(292., -70., 185.), (416., 40., 120.), (503., 159., 92.), (579., 199., 75.), (699., 170., 56.), (679., 236., 42.)],
        ],
        pts: &[(61., 267.), (153., 267.), (428., 395.), (660., 412.), (964., 380.), (1025., 280.), (976., 221.),
               (857., 236.), (829., 174.), (885., 124.), (1089., 165.), (1136., 281.), (1219., 281.)],
        hp_mul: 1.9, speed_mul: 1.1, chip_mul: 1.7,
    },
    MapDef {
        name: "Frostbite Falls", tagline: "Watch both drops along the cliffs.", difficulty: "Hard", terrain: Terrain::HighPass,
        water: &[
            &[(618., -50., 47.), (643., 104., 33.), (710., 174., 19.), (740., 277., 28.), (694., 362., 43.), (754., 506., 63.)],
        ],
        pts: &[(61., 221.), (177., 221.), (296., 126.), (479., 120.), (540., 167.), (512., 269.), (597., 302.),
               (801., 183.), (892., 235.), (855., 383.), (930., 431.), (1100., 315.), (1219., 315.)],
        hp_mul: 1.85, speed_mul: 1.1, chip_mul: 1.7,
    },
];
