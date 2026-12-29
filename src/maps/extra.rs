//! Easy maps added after the packs (user request: Easy needed more tables that look unlike Cactus Crown).
//! Each road crosses the middle once, level, so it splits cleanly at the lava river (`territory::split`).
use super::{MapDef, Terrain};

#[rustfmt::skip]
pub(super) const EXTRA: [MapDef; 4] = [
    MapDef {
        name: "Maple Rows", tagline: "Stack towers between the long rows.", difficulty: "Easy", terrain: Terrain::Autumn,
        water: &[],
        pts: &[(61., 300.), (115., 300.), (150., 250.), (170., 165.), (215., 125.), (480., 125.), (535., 160.), (535., 210.),
               (490., 245.), (300., 245.), (255., 285.), (255., 350.), (300., 400.), (560., 410.), (780., 410.), (1010., 405.),
               (1055., 360.), (1055., 300.), (1010., 262.), (850., 258.), (805., 218.), (805., 165.), (850., 125.), (1095., 125.),
               (1160., 160.), (1180., 235.), (1219., 300.)],
        hp_mul: 1.0, speed_mul: 1.0, chip_mul: 1.0,
    },
    MapDef {
        name: "Blossom Arches", tagline: "Fill the hollows under the two arches.", difficulty: "Easy", terrain: Terrain::Blossom,
        water: &[],
        pts: &[(61., 400.), (180., 400.), (225., 355.), (225., 165.), (270., 115.), (470., 115.), (515., 160.), (520., 230.),
               (560., 265.), (600., 270.), (780., 270.), (840., 265.), (880., 220.), (885., 160.), (930., 118.), (1110., 118.),
               (1160., 160.), (1165., 260.), (1219., 320.)],
        hp_mul: 1.0, speed_mul: 1.0, chip_mul: 1.0,
    },
    MapDef {
        name: "Frostbite Zigzag", tagline: "Catch them at every sharp turn.", difficulty: "Easy", terrain: Terrain::Tundra,
        water: &[],
        pts: &[(61., 260.), (130., 260.), (200., 410.), (260., 430.), (320., 380.), (380., 140.), (430., 115.), (480., 150.),
               (540., 300.), (600., 320.), (770., 320.), (830., 300.), (880., 150.), (930., 115.), (990., 150.), (1050., 400.),
               (1100., 430.), (1150., 400.), (1219., 280.)],
        hp_mul: 1.0, speed_mul: 1.0, chip_mul: 1.0,
    },
    MapDef {
        name: "Amethyst Coils", tagline: "Two coils, one tower can guard both turns.", difficulty: "Easy", terrain: Terrain::Amethyst,
        water: &[],
        pts: &[(61., 240.), (140., 240.), (180., 290.), (180., 400.), (230., 440.), (420., 440.), (470., 400.), (470., 330.),
               (420., 290.), (330., 290.), (290., 250.), (290., 170.), (330., 125.), (500., 125.), (545., 170.), (550., 245.),
               (590., 270.), (770., 270.), (820., 260.), (840., 200.), (870., 140.), (920., 120.), (1100., 120.), (1150., 165.),
               (1150., 230.), (1100., 270.), (960., 275.), (920., 315.), (920., 390.), (960., 435.), (1120., 435.), (1165., 395.),
               (1219., 350.)],
        hp_mul: 1.0, speed_mul: 1.0, chip_mul: 1.0,
    },
];
