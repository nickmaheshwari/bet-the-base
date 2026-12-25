use super::{MapDef, Terrain};

#[rustfmt::skip]
pub(super) const CANYON: [MapDef; 5] = [
    MapDef {
        name: "Red Rock Drop", tagline: "Cover the drop beside the high plateau.", difficulty: "Hard", terrain: Terrain::Badlands,
        water: &[],
        pts: &[(61., 311.), (148., 311.), (215., 156.), (298., 120.), (720., 123.), (778., 166.), (804., 365.), (858., 423.),
               (1032., 414.), (1132., 287.), (1219., 287.)],
        hp_mul: 1.8, speed_mul: 1.1, chip_mul: 1.7,
    },
    MapDef {
        name: "Busted Bluff", tagline: "Hold the bend at the bottom of the pit.", difficulty: "Hard", terrain: Terrain::Scrub,
        water: &[],
        pts: &[(61., 242.), (148., 242.), (237., 126.), (319., 163.), (397., 395.), (453., 427.), (501., 385.), (529., 196.),
               (626., 130.), (790., 180.), (992., 363.), (1219., 390.)],
        hp_mul: 1.85, speed_mul: 1.1, chip_mul: 1.7,
    },
    MapDef {
        name: "Copper Cut", tagline: "Guard the narrow hook on the ridge.", difficulty: "Hard", terrain: Terrain::Goldfield,
        water: &[],
        pts: &[(61., 381.), (216., 381.), (376., 344.), (570., 327.), (737., 327.), (811., 274.), (776., 222.), (608., 212.),
               (555., 169.), (606., 119.), (909., 123.), (1046., 175.), (1130., 283.), (1219., 283.)],
        hp_mul: 1.9, speed_mul: 1.1, chip_mul: 1.7,
    },
    MapDef {
        name: "Dune Breaker", tagline: "Defend the sharp peak between dunes.", difficulty: "Hard", terrain: Terrain::Oasis,
        water: &[
            &[(264., 182., 32.), (340., 216., 77.), (430., 189., 52.), (474., 202., 23.)],
            &[(892., 247., 28.), (945., 236., 49.), (997., 210., 33.)],
        ],
        pts: &[(61., 275.), (202., 352.), (379., 412.), (529., 380.), (656., 175.), (711., 122.), (758., 161.), (820., 380.),
               (897., 424.), (1018., 372.), (1136., 257.), (1219., 257.)],
        hp_mul: 1.8, speed_mul: 1.1, chip_mul: 1.7,
    },
    MapDef {
        name: "Gold Rush Gap", tagline: "Concentrate fire below the last ledge.", difficulty: "Hard", terrain: Terrain::Goldfield,
        water: &[
            &[(777., -20., 47.), (693., 92., 35.), (733., 176., 24.), (706., 259., 27.), (678., 350., 33.), (720., 437., 43.), (693., 507., 42.)],
        ],
        pts: &[(61., 352.), (178., 352.), (255., 161.), (328., 125.), (404., 224.), (554., 260.), (850., 260.), (953., 216.),
               (1045., 126.), (1076., 152.), (1062., 250.), (957., 362.), (983., 423.), (1105., 381.), (1219., 376.)],
        hp_mul: 1.9, speed_mul: 1.1, chip_mul: 1.7,
    },
];
