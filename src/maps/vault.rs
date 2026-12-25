use super::{MapDef, Terrain};

#[rustfmt::skip]
pub(super) const VAULT: [MapDef; 5] = [
    MapDef {
        name: "The Needle", tagline: "Cover the tip before the long home run.", difficulty: "Expert", terrain: Terrain::Ruins,
        water: &[],
        pts: &[(61., 348.), (185., 348.), (520., 349.), (634., 326.), (735., 209.), (806., 119.),
               (862., 142.), (886., 258.), (943., 338.), (1080., 351.), (1219., 350.)],
        hp_mul: 2.0, speed_mul: 1.15, chip_mul: 2.0,
    },
    MapDef {
        name: "Copper Bowl", tagline: "Stack fire along the floor of the pit.", difficulty: "Expert", terrain: Terrain::Goldfield,
        water: &[
            &[(550., 230., 30.), (600., 205., 65.), (674., 237., 70.), (758., 215., 42.)],
        ],
        pts: &[(61., 228.), (168., 222.), (285., 137.), (368., 131.), (412., 215.), (436., 367.),
               (507., 418.), (765., 420.), (844., 372.), (873., 214.), (932., 134.), (1020., 156.), (1120., 243.), (1219., 245.)],
        hp_mul: 2.05, speed_mul: 1.15, chip_mul: 2.0,
    },
    MapDef {
        name: "Split Decision", tagline: "Pick a bank or cover the diagonal.", difficulty: "Expert", terrain: Terrain::Amethyst,
        water: &[
            &[(759., -57., 109.), (743., 109., 55.), (675., 183., 26.), (632., 266., 27.), (617., 354., 34.), (540., 463., 75.), (474., 542., 116.)],
        ],
        pts: &[(61., 326.), (183., 324.), (283., 173.), (368., 133.), (491., 168.), (805., 393.),
               (910., 420.), (995., 384.), (1100., 233.), (1219., 232.)],
        hp_mul: 2.0, speed_mul: 1.18, chip_mul: 2.0,
    },
    MapDef {
        name: "Sawtooth Bluff", tagline: "Catch the drop behind each ridge.", difficulty: "Expert", terrain: Terrain::Timber,
        water: &[],
        pts: &[(61., 370.), (156., 368.), (361., 142.), (416., 127.), (445., 253.), (495., 279.),
               (728., 129.), (786., 127.), (809., 257.), (844., 361.), (917., 358.), (1113., 237.), (1219., 238.)],
        hp_mul: 2.05, speed_mul: 1.16, chip_mul: 2.0,
    },
    MapDef {
        name: "Last Call", tagline: "One short dash. Slow them early.", difficulty: "Expert", terrain: Terrain::Oasis,
        water: &[
            &[(352., -27., 88.), (408., 110., 57.), (524., 128., 47.), (562., 164., 24.)],
            &[(810., 338., 24.), (858., 393., 56.), (967., 437., 84.), (1006., 512., 116.)],
        ],
        pts: &[(61., 265.), (180., 265.), (455., 323.), (579., 317.), (687., 217.), (805., 201.),
               (1115., 278.), (1219., 278.)],
        hp_mul: 2.0, speed_mul: 1.2, chip_mul: 2.0,
    },
];
