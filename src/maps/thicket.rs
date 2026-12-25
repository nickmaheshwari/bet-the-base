use super::{MapDef, Terrain};

#[rustfmt::skip]
pub(super) const THICKET: [MapDef; 5] = [
    MapDef {
        name: "Foxglove Falls", tagline: "Cover the lone notch by the casino.", difficulty: "Hard", terrain: Terrain::Blossom,
        water: &[
            &[(824., -32., 36.), (787., 97., 25.), (794., 190., 28.), (764., 268., 37.), (794., 322., 50.), (738., 374., 47.), (721., 507., 32.)],
        ],
        pts: &[(61., 230.), (182., 230.), (282., 128.), (366., 145.), (393., 373.), (445., 425.),
               (517., 384.), (596., 227.), (737., 163.), (889., 186.), (1098., 313.), (1219., 313.)],
        hp_mul: 1.85, speed_mul: 1.1, chip_mul: 1.7,
    },
    MapDef {
        name: "Hustler's Hollow", tagline: "Slow the pack at the far bend.", difficulty: "Hard", terrain: Terrain::Ruins,
        water: &[
            &[(290., 179., 46.), (392., 192., 83.), (498., 159., 62.), (568., 201., 59.), (686., 191., 37.)],
        ],
        pts: &[(61., 370.), (355., 370.), (621., 350.), (831., 408.), (942., 410.), (983., 350.),
               (847., 202.), (865., 126.), (1006., 140.), (1112., 243.), (1219., 243.)],
        hp_mul: 1.85, speed_mul: 1.1, chip_mul: 1.7,
    },
    MapDef {
        name: "Deadwood Cut", tagline: "Catch both banks at the narrow pass.", difficulty: "Hard", terrain: Terrain::Timber,
        water: &[
            &[(743., -40., 65.), (747., 85., 48.), (704., 205., 32.), (609., 283., 26.), (528., 304., 29.), (457., 383., 40.), (446., 522., 52.)],
        ],
        pts: &[(61., 390.), (174., 390.), (444., 150.), (513., 121.), (597., 174.), (688., 377.),
               (766., 431.), (836., 406.), (1106., 221.), (1219., 221.)],
        hp_mul: 1.8, speed_mul: 1.1, chip_mul: 1.7,
    },
    MapDef {
        name: "Rookery Ridge", tagline: "Trap the high ledge before the dive.", difficulty: "Hard", terrain: Terrain::Autumn,
        water: &[],
        pts: &[(61., 353.), (209., 353.), (339., 203.), (482., 210.), (588., 326.), (660., 306.),
               (712., 151.), (824., 127.), (923., 173.), (995., 382.), (1083., 412.), (1219., 380.)],
        hp_mul: 1.9, speed_mul: 1.1, chip_mul: 1.7,
    },
    MapDef {
        name: "Last Call Lodge", tagline: "Defend the last turn from the inside.", difficulty: "Hard", terrain: Terrain::Ruins,
        water: &[],
        pts: &[(61., 311.), (179., 311.), (286., 403.), (459., 425.), (562., 337.), (507., 186.),
               (574., 127.), (714., 134.), (898., 275.), (1034., 280.), (1137., 217.), (1219., 217.)],
        hp_mul: 1.85, speed_mul: 1.1, chip_mul: 1.7,
    },
];
