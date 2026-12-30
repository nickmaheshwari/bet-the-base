//! Painted sprite strips made by `cargo run --release --example sprites` (frame counts in assets/sprites/manifest.txt).
//! Unit frames: 0-3 walk cycle, 4 idle, 5 attack windup, 6 attack release, 7 hurt, 8 dying, 9 dead.
//! Tower frames: 0-3 idle loop, 4 charge, 5 fire, 6 recoil, 7 special.
//! Anything without a strip falls back to its procedural drawing.
use crate::gfx::{BASE_STATUS_H, FIELD_H, HUD_BOTTOM, W};
use crate::heroes::HeroKind;
use crate::maps::Biome;
use crate::units::Look;
use macroquad::prelude::*;
use std::cell::RefCell;

mod alignment;

#[derive(Clone, Copy, PartialEq)]
pub enum Key {
    Unit(Look, bool), // (look, goblin version?)
    Tower(usize),     // index into towers::TOWERS
    TowerUpgrade(usize, [usize; 2]), // tower index and tiers for its two paths
    Base(bool, usize), // (goblin camp?, age)
    Prop(Biome, u8),   // map scenery: cell of that biome's 4x2 prop sheet
    Wasteland,         // the goblins' half: painted ash
    Lava,              // the river between the halves, running top to bottom
    Blight(u8),        // the goblins' half: cell of the goblin prop sheet
    Legend(HeroKind),  // one frame per pose, in sheet order (`legend_frames` says which plays when)
    CriticalMass,
    Meteor,
    Terrain,
    AutumnGround, // the Autumn style's own painted ground (autumn_ground.png, from autumn_terrain.jpeg)
    Landmarks,
    CasinoFloor,
    Chip(u8),     // chips_<i>: 1, 5, 10, 50, 100, then stacks of each
    SlotIcon(u8), // slot_icons_<i>: 7, star, bell, bomb, cherry, coin
    Lock, // lock_and_coin_0: the padlock on locked shop cards
    Coin, // lock_and_coin_1: the gold coin (`gfx::coin`)
    Card(u8, u8), // (suit as in gfx::suit, rank - 1): <suit>_cards_<rank - 1>
    Lever,        // the big slot machine lever: up, tilting, level, tilting down, down
}

struct Sheet { key: Key, tex: Texture2D, frames: f32, scale: f32 }

/// A strip's compressed PNG, decoded into a texture only while the game needs it (see `plan`).
struct Slot { key: Key, png: &'static [u8], frames: f32, scale: f32, sheet: Option<Sheet> }

thread_local! {
    static SHEETS: RefCell<Vec<Slot>> = const { RefCell::new(Vec::new()) };
    static QUEUE: RefCell<Vec<Key>> = const { RefCell::new(Vec::new()) };
    static TITLE: RefCell<Option<Texture2D>> = const { RefCell::new(None) };
    static MENU: RefCell<Option<Texture2D>> = const { RefCell::new(None) };
}

/// The full-screen title art (assets/singles/logo, cut to 1280x720 as title_art.png).
pub fn title_art() -> Option<Texture2D> {
    TITLE.with(|l| l.borrow().clone())
}

/// The main menu's backdrop: the title art across the top, its grass, lava and ash running down behind the buttons (menu_art.png).
pub fn menu_art() -> Option<Texture2D> {
    MENU.with(|l| l.borrow().clone())
}

macro_rules! strip {
    ($name:literal) => {
        ($name, include_bytes!(concat!("../assets/sprites/", $name, ".png")) as &[u8])
    };
}

#[rustfmt::skip]
const DEALER_UPGRADES: [([usize; 2], (&str, &[u8])); 14] = [
    ([0, 1], strip!("upgrades/card_dealer_v2/dealer_tower_0_1")),
    ([0, 2], strip!("upgrades/card_dealer_v2/dealer_tower_0_2")),
    ([0, 3], strip!("upgrades/card_dealer_v2/dealer_tower_0_3")),
    ([1, 0], strip!("upgrades/card_dealer_v2/dealer_tower_1_0")),
    ([1, 1], strip!("upgrades/card_dealer_v2/dealer_tower_1_1")),
    ([1, 2], strip!("upgrades/card_dealer_v2/dealer_tower_1_2")),
    ([1, 3], strip!("upgrades/card_dealer_v2/dealer_tower_1_3")),
    ([2, 0], strip!("upgrades/card_dealer_v2/dealer_tower_2_0")),
    ([2, 1], strip!("upgrades/card_dealer_v2/dealer_tower_2_1")),
    ([2, 2], strip!("upgrades/card_dealer_v2/dealer_tower_2_2")),
    ([2, 3], strip!("upgrades/card_dealer_v2/dealer_tower_2_3")),
    ([3, 0], strip!("upgrades/card_dealer_v2/dealer_tower_3_0")),
    ([3, 1], strip!("upgrades/card_dealer_v2/dealer_tower_3_1")),
    ([3, 2], strip!("upgrades/card_dealer_v2/dealer_tower_3_2")),
];

const DICE_CANNON_SCALE: f32 = 1.15;

#[rustfmt::skip]
const DICE_CANNON_UPGRADES: [([usize; 2], (&str, &[u8])); 14] = [
    ([0, 1], strip!("upgrades/dice_cannon/dice_cannon_tower_0_1")),
    ([0, 2], strip!("upgrades/dice_cannon/dice_cannon_tower_0_2")),
    ([0, 3], strip!("upgrades/dice_cannon/dice_cannon_tower_0_3")),
    ([1, 0], strip!("upgrades/dice_cannon/dice_cannon_tower_1_0")),
    ([1, 1], strip!("upgrades/dice_cannon/dice_cannon_tower_1_1")),
    ([1, 2], strip!("upgrades/dice_cannon/dice_cannon_tower_1_2")),
    ([1, 3], strip!("upgrades/dice_cannon/dice_cannon_tower_1_3")),
    ([2, 0], strip!("upgrades/dice_cannon/dice_cannon_tower_2_0")),
    ([2, 1], strip!("upgrades/dice_cannon/dice_cannon_tower_2_1")),
    ([2, 2], strip!("upgrades/dice_cannon/dice_cannon_tower_2_2")),
    ([2, 3], strip!("upgrades/dice_cannon/dice_cannon_tower_2_3")),
    ([3, 0], strip!("upgrades/dice_cannon/dice_cannon_tower_3_0")),
    ([3, 1], strip!("upgrades/dice_cannon/dice_cannon_tower_3_1")),
    ([3, 2], strip!("upgrades/dice_cannon/dice_cannon_tower_3_2")),
];

const CARD_SHARK_SCALE: f32 = 0.95;

#[rustfmt::skip]
const CARD_SHARK_UPGRADES: [([usize; 2], (&str, &[u8])); 14] = [
    ([0, 1], strip!("upgrades/card_shark/card_shark_tower_0_1")),
    ([0, 2], strip!("upgrades/card_shark/card_shark_tower_0_2")),
    ([0, 3], strip!("upgrades/card_shark/card_shark_tower_0_3")),
    ([1, 0], strip!("upgrades/card_shark/card_shark_tower_1_0")),
    ([1, 1], strip!("upgrades/card_shark/card_shark_tower_1_1")),
    ([1, 2], strip!("upgrades/card_shark/card_shark_tower_1_2")),
    ([1, 3], strip!("upgrades/card_shark/card_shark_tower_1_3")),
    ([2, 0], strip!("upgrades/card_shark/card_shark_tower_2_0")),
    ([2, 1], strip!("upgrades/card_shark/card_shark_tower_2_1")),
    ([2, 2], strip!("upgrades/card_shark/card_shark_tower_2_2")),
    ([2, 3], strip!("upgrades/card_shark/card_shark_tower_2_3")),
    ([3, 0], strip!("upgrades/card_shark/card_shark_tower_3_0")),
    ([3, 1], strip!("upgrades/card_shark/card_shark_tower_3_1")),
    ([3, 2], strip!("upgrades/card_shark/card_shark_tower_3_2")),
];

const COLD_DECK_SCALE: f32 = 1.05;

#[rustfmt::skip]
const COLD_DECK_UPGRADES: [([usize; 2], (&str, &[u8])); 14] = [
    ([0, 1], strip!("upgrades/cold_deck/cold_deck_tower_0_1")),
    ([0, 2], strip!("upgrades/cold_deck/cold_deck_tower_0_2")),
    ([0, 3], strip!("upgrades/cold_deck/cold_deck_tower_0_3")),
    ([1, 0], strip!("upgrades/cold_deck/cold_deck_tower_1_0")),
    ([1, 1], strip!("upgrades/cold_deck/cold_deck_tower_1_1")),
    ([1, 2], strip!("upgrades/cold_deck/cold_deck_tower_1_2")),
    ([1, 3], strip!("upgrades/cold_deck/cold_deck_tower_1_3")),
    ([2, 0], strip!("upgrades/cold_deck/cold_deck_tower_2_0")),
    ([2, 1], strip!("upgrades/cold_deck/cold_deck_tower_2_1")),
    ([2, 2], strip!("upgrades/cold_deck/cold_deck_tower_2_2")),
    ([2, 3], strip!("upgrades/cold_deck/cold_deck_tower_2_3")),
    ([3, 0], strip!("upgrades/cold_deck/cold_deck_tower_3_0")),
    ([3, 1], strip!("upgrades/cold_deck/cold_deck_tower_3_1")),
    ([3, 2], strip!("upgrades/cold_deck/cold_deck_tower_3_2")),
];

#[rustfmt::skip]
const HIGH_ROLLER_UPGRADES: [([usize; 2], (&str, &[u8])); 14] = [
    ([0, 1], strip!("upgrades/high_roller/high_roller_tower_0_1")),
    ([0, 2], strip!("upgrades/high_roller/high_roller_tower_0_2")),
    ([0, 3], strip!("upgrades/high_roller/high_roller_tower_0_3")),
    ([1, 0], strip!("upgrades/high_roller/high_roller_tower_1_0")),
    ([1, 1], strip!("upgrades/high_roller/high_roller_tower_1_1")),
    ([1, 2], strip!("upgrades/high_roller/high_roller_tower_1_2")),
    ([1, 3], strip!("upgrades/high_roller/high_roller_tower_1_3")),
    ([2, 0], strip!("upgrades/high_roller/high_roller_tower_2_0")),
    ([2, 1], strip!("upgrades/high_roller/high_roller_tower_2_1")),
    ([2, 2], strip!("upgrades/high_roller/high_roller_tower_2_2")),
    ([2, 3], strip!("upgrades/high_roller/high_roller_tower_2_3")),
    ([3, 0], strip!("upgrades/high_roller/high_roller_tower_3_0")),
    ([3, 1], strip!("upgrades/high_roller/high_roller_tower_3_1")),
    ([3, 2], strip!("upgrades/high_roller/high_roller_tower_3_2")),
];

#[rustfmt::skip]
const LADY_LUCK_UPGRADES: [([usize; 2], (&str, &[u8])); 14] = [
    ([0, 1], strip!("upgrades/lady_luck/lady_luck_tower_0_1")),
    ([0, 2], strip!("upgrades/lady_luck/lady_luck_tower_0_2")),
    ([0, 3], strip!("upgrades/lady_luck/lady_luck_tower_0_3")),
    ([1, 0], strip!("upgrades/lady_luck/lady_luck_tower_1_0")),
    ([1, 1], strip!("upgrades/lady_luck/lady_luck_tower_1_1")),
    ([1, 2], strip!("upgrades/lady_luck/lady_luck_tower_1_2")),
    ([1, 3], strip!("upgrades/lady_luck/lady_luck_tower_1_3")),
    ([2, 0], strip!("upgrades/lady_luck/lady_luck_tower_2_0")),
    ([2, 1], strip!("upgrades/lady_luck/lady_luck_tower_2_1")),
    ([2, 2], strip!("upgrades/lady_luck/lady_luck_tower_2_2")),
    ([2, 3], strip!("upgrades/lady_luck/lady_luck_tower_2_3")),
    ([3, 0], strip!("upgrades/lady_luck/lady_luck_tower_3_0")),
    ([3, 1], strip!("upgrades/lady_luck/lady_luck_tower_3_1")),
    ([3, 2], strip!("upgrades/lady_luck/lady_luck_tower_3_2")),
];

#[rustfmt::skip]
const SLOT_MACHINE_UPGRADES: [([usize; 2], (&str, &[u8])); 14] = [
    ([0, 1], strip!("upgrades/slot_machine/slot_machine_tower_0_1")),
    ([0, 2], strip!("upgrades/slot_machine/slot_machine_tower_0_2")),
    ([0, 3], strip!("upgrades/slot_machine/slot_machine_tower_0_3")),
    ([1, 0], strip!("upgrades/slot_machine/slot_machine_tower_1_0")),
    ([1, 1], strip!("upgrades/slot_machine/slot_machine_tower_1_1")),
    ([1, 2], strip!("upgrades/slot_machine/slot_machine_tower_1_2")),
    ([1, 3], strip!("upgrades/slot_machine/slot_machine_tower_1_3")),
    ([2, 0], strip!("upgrades/slot_machine/slot_machine_tower_2_0")),
    ([2, 1], strip!("upgrades/slot_machine/slot_machine_tower_2_1")),
    ([2, 2], strip!("upgrades/slot_machine/slot_machine_tower_2_2")),
    ([2, 3], strip!("upgrades/slot_machine/slot_machine_tower_2_3")),
    ([3, 0], strip!("upgrades/slot_machine/slot_machine_tower_3_0")),
    ([3, 1], strip!("upgrades/slot_machine/slot_machine_tower_3_1")),
    ([3, 2], strip!("upgrades/slot_machine/slot_machine_tower_3_2")),
];

#[rustfmt::skip]
const ROULETTE_UPGRADES: [([usize; 2], (&str, &[u8])); 14] = [
    ([0, 1], strip!("upgrades/roulette/roulette_wheel_tower_0_1")),
    ([0, 2], strip!("upgrades/roulette/roulette_wheel_tower_0_2")),
    ([0, 3], strip!("upgrades/roulette/roulette_wheel_tower_0_3")),
    ([1, 0], strip!("upgrades/roulette/roulette_wheel_tower_1_0")),
    ([1, 1], strip!("upgrades/roulette/roulette_wheel_tower_1_1")),
    ([1, 2], strip!("upgrades/roulette/roulette_wheel_tower_1_2")),
    ([1, 3], strip!("upgrades/roulette/roulette_wheel_tower_1_3")),
    ([2, 0], strip!("upgrades/roulette/roulette_wheel_tower_2_0")),
    ([2, 1], strip!("upgrades/roulette/roulette_wheel_tower_2_1")),
    ([2, 2], strip!("upgrades/roulette/roulette_wheel_tower_2_2")),
    ([2, 3], strip!("upgrades/roulette/roulette_wheel_tower_2_3")),
    ([3, 0], strip!("upgrades/roulette/roulette_wheel_tower_3_0")),
    ([3, 1], strip!("upgrades/roulette/roulette_wheel_tower_3_1")),
    ([3, 2], strip!("upgrades/roulette/roulette_wheel_tower_3_2")),
];

#[rustfmt::skip]
const PIT_BOSS_UPGRADES: [([usize; 2], (&str, &[u8])); 14] = [
    ([0, 1], strip!("upgrades/pit_boss/pitboss_tower_0_1")),
    ([0, 2], strip!("upgrades/pit_boss/pitboss_tower_0_2")),
    ([0, 3], strip!("upgrades/pit_boss/pitboss_tower_0_3")),
    ([1, 0], strip!("upgrades/pit_boss/pitboss_tower_1_0")),
    ([1, 1], strip!("upgrades/pit_boss/pitboss_tower_1_1")),
    ([1, 2], strip!("upgrades/pit_boss/pitboss_tower_1_2")),
    ([1, 3], strip!("upgrades/pit_boss/pitboss_tower_1_3")),
    ([2, 0], strip!("upgrades/pit_boss/pitboss_tower_2_0")),
    ([2, 1], strip!("upgrades/pit_boss/pitboss_tower_2_1")),
    ([2, 2], strip!("upgrades/pit_boss/pitboss_tower_2_2")),
    ([2, 3], strip!("upgrades/pit_boss/pitboss_tower_2_3")),
    ([3, 0], strip!("upgrades/pit_boss/pitboss_tower_3_0")),
    ([3, 1], strip!("upgrades/pit_boss/pitboss_tower_3_1")),
    ([3, 2], strip!("upgrades/pit_boss/pitboss_tower_3_2")),
];

#[rustfmt::skip]
const CROUPIER_UPGRADES: [([usize; 2], (&str, &[u8])); 14] = [
    ([0, 1], strip!("upgrades/croupier/croupier_tower_0_1")),
    ([0, 2], strip!("upgrades/croupier/croupier_tower_0_2")),
    ([0, 3], strip!("upgrades/croupier/croupier_tower_0_3")),
    ([1, 0], strip!("upgrades/croupier/croupier_tower_1_0")),
    ([1, 1], strip!("upgrades/croupier/croupier_tower_1_1")),
    ([1, 2], strip!("upgrades/croupier/croupier_tower_1_2")),
    ([1, 3], strip!("upgrades/croupier/croupier_tower_1_3")),
    ([2, 0], strip!("upgrades/croupier/croupier_tower_2_0")),
    ([2, 1], strip!("upgrades/croupier/croupier_tower_2_1")),
    ([2, 2], strip!("upgrades/croupier/croupier_tower_2_2")),
    ([2, 3], strip!("upgrades/croupier/croupier_tower_2_3")),
    ([3, 0], strip!("upgrades/croupier/croupier_tower_3_0")),
    ([3, 1], strip!("upgrades/croupier/croupier_tower_3_1")),
    ([3, 2], strip!("upgrades/croupier/croupier_tower_3_2")),
];

#[rustfmt::skip]
const ORACLE_UPGRADES: [([usize; 2], (&str, &[u8])); 14] = [
    ([0, 1], strip!("upgrades/oracle/oracle_tower_0_1")),
    ([0, 2], strip!("upgrades/oracle/oracle_tower_0_2")),
    ([0, 3], strip!("upgrades/oracle/oracle_tower_0_3")),
    ([1, 0], strip!("upgrades/oracle/oracle_tower_1_0")),
    ([1, 1], strip!("upgrades/oracle/oracle_tower_1_1")),
    ([1, 2], strip!("upgrades/oracle/oracle_tower_1_2")),
    ([1, 3], strip!("upgrades/oracle/oracle_tower_1_3")),
    ([2, 0], strip!("upgrades/oracle/oracle_tower_2_0")),
    ([2, 1], strip!("upgrades/oracle/oracle_tower_2_1")),
    ([2, 2], strip!("upgrades/oracle/oracle_tower_2_2")),
    ([2, 3], strip!("upgrades/oracle/oracle_tower_2_3")),
    ([3, 0], strip!("upgrades/oracle/oracle_tower_3_0")),
    ([3, 1], strip!("upgrades/oracle/oracle_tower_3_1")),
    ([3, 2], strip!("upgrades/oracle/oracle_tower_3_2")),
];

#[rustfmt::skip]
const JESTER_UPGRADES: [([usize; 2], (&str, &[u8])); 14] = [
    ([0, 1], strip!("upgrades/jester/jester_0_1")),
    ([0, 2], strip!("upgrades/jester/jester_0_2")),
    ([0, 3], strip!("upgrades/jester/jester_0_3")),
    ([1, 0], strip!("upgrades/jester/jester_1_0")),
    ([1, 1], strip!("upgrades/jester/jester_1_1")),
    ([1, 2], strip!("upgrades/jester/jester_1_2")),
    ([1, 3], strip!("upgrades/jester/jester_1_3")),
    ([2, 0], strip!("upgrades/jester/jester_2_0")),
    ([2, 1], strip!("upgrades/jester/jester_2_1")),
    ([2, 2], strip!("upgrades/jester/jester_2_2")),
    ([2, 3], strip!("upgrades/jester/jester_2_3")),
    ([3, 0], strip!("upgrades/jester/jester_3_0")),
    ([3, 1], strip!("upgrades/jester/jester_3_1")),
    ([3, 2], strip!("upgrades/jester/jester_3_2")),
];

#[rustfmt::skip]
const GUNSLINGER_UPGRADES: [([usize; 2], (&str, &[u8])); 14] = [
    ([0, 1], strip!("upgrades/gunslinger/gunslinger_0_1")),
    ([0, 2], strip!("upgrades/gunslinger/gunslinger_0_2")),
    ([0, 3], strip!("upgrades/gunslinger/gunslinger_0_3")),
    ([1, 0], strip!("upgrades/gunslinger/gunslinger_1_0")),
    ([1, 1], strip!("upgrades/gunslinger/gunslinger_1_1")),
    ([1, 2], strip!("upgrades/gunslinger/gunslinger_1_2")),
    ([1, 3], strip!("upgrades/gunslinger/gunslinger_1_3")),
    ([2, 0], strip!("upgrades/gunslinger/gunslinger_2_0")),
    ([2, 1], strip!("upgrades/gunslinger/gunslinger_2_1")),
    ([2, 2], strip!("upgrades/gunslinger/gunslinger_2_2")),
    ([2, 3], strip!("upgrades/gunslinger/gunslinger_2_3")),
    ([3, 0], strip!("upgrades/gunslinger/gunslinger_3_0")),
    ([3, 1], strip!("upgrades/gunslinger/gunslinger_3_1")),
    ([3, 2], strip!("upgrades/gunslinger/gunslinger_3_2")),
];

#[rustfmt::skip]
const MOBSTER_UPGRADES: [([usize; 2], (&str, &[u8])); 14] = [
    ([0, 1], strip!("upgrades/mobster/mobster_tower_0_1")),
    ([0, 2], strip!("upgrades/mobster/mobster_tower_0_2")),
    ([0, 3], strip!("upgrades/mobster/mobster_tower_0_3")),
    ([1, 0], strip!("upgrades/mobster/mobster_tower_1_0")),
    ([1, 1], strip!("upgrades/mobster/mobster_tower_1_1")),
    ([1, 2], strip!("upgrades/mobster/mobster_tower_1_2")),
    ([1, 3], strip!("upgrades/mobster/mobster_tower_1_3")),
    ([2, 0], strip!("upgrades/mobster/mobster_tower_2_0")),
    ([2, 1], strip!("upgrades/mobster/mobster_tower_2_1")),
    ([2, 2], strip!("upgrades/mobster/mobster_tower_2_2")),
    ([2, 3], strip!("upgrades/mobster/mobster_tower_2_3")),
    ([3, 0], strip!("upgrades/mobster/mobster_tower_3_0")),
    ([3, 1], strip!("upgrades/mobster/mobster_tower_3_1")),
    ([3, 2], strip!("upgrades/mobster/mobster_tower_3_2")),
];

#[rustfmt::skip]
const SHOWGIRL_UPGRADES: [([usize; 2], (&str, &[u8])); 14] = [
    ([0, 1], strip!("upgrades/showgirl/showgirl_tower_0_1")),
    ([0, 2], strip!("upgrades/showgirl/showgirl_tower_0_2")),
    ([0, 3], strip!("upgrades/showgirl/showgirl_tower_0_3")),
    ([1, 0], strip!("upgrades/showgirl/showgirl_tower_1_0")),
    ([1, 1], strip!("upgrades/showgirl/showgirl_tower_1_1")),
    ([1, 2], strip!("upgrades/showgirl/showgirl_tower_1_2")),
    ([1, 3], strip!("upgrades/showgirl/showgirl_tower_1_3")),
    ([2, 0], strip!("upgrades/showgirl/showgirl_tower_2_0")),
    ([2, 1], strip!("upgrades/showgirl/showgirl_tower_2_1")),
    ([2, 2], strip!("upgrades/showgirl/showgirl_tower_2_2")),
    ([2, 3], strip!("upgrades/showgirl/showgirl_tower_2_3")),
    ([3, 0], strip!("upgrades/showgirl/showgirl_tower_3_0")),
    ([3, 1], strip!("upgrades/showgirl/showgirl_tower_3_1")),
    ([3, 2], strip!("upgrades/showgirl/showgirl_tower_3_2")),
];

#[rustfmt::skip]
const WHALE_UPGRADES: [([usize; 2], (&str, &[u8])); 14] = [
    ([0, 1], strip!("upgrades/whale/whale_tower_0_1")),
    ([0, 2], strip!("upgrades/whale/whale_tower_0_2")),
    ([0, 3], strip!("upgrades/whale/whale_tower_0_3")),
    ([1, 0], strip!("upgrades/whale/whale_tower_1_0")),
    ([1, 1], strip!("upgrades/whale/whale_tower_1_1")),
    ([1, 2], strip!("upgrades/whale/whale_tower_1_2")),
    ([1, 3], strip!("upgrades/whale/whale_tower_1_3")),
    ([2, 0], strip!("upgrades/whale/whale_tower_2_0")),
    ([2, 1], strip!("upgrades/whale/whale_tower_2_1")),
    ([2, 2], strip!("upgrades/whale/whale_tower_2_2")),
    ([2, 3], strip!("upgrades/whale/whale_tower_2_3")),
    ([3, 0], strip!("upgrades/whale/whale_tower_3_0")),
    ([3, 1], strip!("upgrades/whale/whale_tower_3_1")),
    ([3, 2], strip!("upgrades/whale/whale_tower_3_2")),
];

#[rustfmt::skip]
const ROBO_DEALER_UPGRADES: [([usize; 2], (&str, &[u8])); 14] = [
    ([0, 1], strip!("upgrades/robo_dealer/robo_dealer_tower_0_1")),
    ([0, 2], strip!("upgrades/robo_dealer/robo_dealer_tower_0_2")),
    ([0, 3], strip!("upgrades/robo_dealer/robo_dealer_tower_0_3")),
    ([1, 0], strip!("upgrades/robo_dealer/robo_dealer_tower_1_0")),
    ([1, 1], strip!("upgrades/robo_dealer/robo_dealer_tower_1_1")),
    ([1, 2], strip!("upgrades/robo_dealer/robo_dealer_tower_1_2")),
    ([1, 3], strip!("upgrades/robo_dealer/robo_dealer_tower_1_3")),
    ([2, 0], strip!("upgrades/robo_dealer/robo_dealer_tower_2_0")),
    ([2, 1], strip!("upgrades/robo_dealer/robo_dealer_tower_2_1")),
    ([2, 2], strip!("upgrades/robo_dealer/robo_dealer_tower_2_2")),
    ([2, 3], strip!("upgrades/robo_dealer/robo_dealer_tower_2_3")),
    ([3, 0], strip!("upgrades/robo_dealer/robo_dealer_tower_3_0")),
    ([3, 1], strip!("upgrades/robo_dealer/robo_dealer_tower_3_1")),
    ([3, 2], strip!("upgrades/robo_dealer/robo_dealer_tower_3_2")),
];

pub fn load() {
    for (slot, png) in [(&TITLE, &include_bytes!("../assets/sprites/title_art.png")[..]), (&MENU, &include_bytes!("../assets/sprites/menu_art.png")[..])] {
        let tex = Texture2D::from_file_with_format(png, None);
        tex.set_filter(FilterMode::Linear);
        slot.with(|l| *l.borrow_mut() = Some(tex));
    }

    let manifest = include_str!("../assets/sprites/manifest.txt");
    let frames_of = |name: &str| {
        manifest.lines().find_map(|l| l.split_once(' ').filter(|(n, _)| *n == name).and_then(|(_, f)| f.trim().parse::<f32>().ok())).unwrap_or(10.)
    };
    // (key, strip, draw scale relative to a foot soldier / a standard tower)
    #[rustfmt::skip]
    let list: Vec<(Key, (&str, &[u8]), f32)> = vec![
        (Key::Base(false, 0), strip!("stone_age_casino"), 1.),
        (Key::Base(true, 0), strip!("stone_age_goblin_base_sheet"), 1.3),
        (Key::Base(false, 1), strip!("bronze_age_casino"), 1.),
        (Key::Base(true, 1), strip!("bronze_age_goblin_base_sheet"), 1.3),
        (Key::Base(false, 2), strip!("medieval_age_casino"), 1.),
        (Key::Base(true, 2), strip!("medieval_age_goblin_base_sheet"), 1.3),
        (Key::Base(false, 3), strip!("gunpowder_age_casino"), 1.),
        (Key::Base(true, 3), strip!("gunpowder_age_goblin_base_sheet"), 1.3),
        (Key::Base(false, 4), strip!("modern_age_casino"), 1.),
        (Key::Base(true, 4), strip!("modern_age_goblin_base_sheet"), 1.3),
        (Key::Base(false, 5), strip!("future_age_casino"), 1.),
        (Key::Base(true, 5), strip!("future_age_goblin_base_sheet"), 1.3),
        (Key::Legend(HeroKind::Otzi), strip!("otzi"), 1.15),
        (Key::Legend(HeroKind::Gilgamesh), strip!("gilgamesh"), 1.15),
        (Key::Legend(HeroKind::Kubaba), strip!("kubaba"), 1.15),
        (Key::Legend(HeroKind::Yu), strip!("yu_the_great"), 1.15),
        (Key::Legend(HeroKind::Cleopatra), strip!("cleopatra"), 1.15),
        (Key::Legend(HeroKind::Leonidas), strip!("leonidas"), 1.15),
        (Key::Legend(HeroKind::Ramesses), strip!("ramses"), 1.15),
        (Key::Legend(HeroKind::Hammurabi), strip!("hammurabi"), 1.15),
        (Key::Legend(HeroKind::SunTzu), strip!("sun_tzu"), 1.15),
        (Key::Legend(HeroKind::Amanirenas), strip!("amanirenas"), 1.15),
        (Key::Legend(HeroKind::Joan), strip!("joan"), 1.15),
        (Key::Legend(HeroKind::Leonardo), strip!("leonardo"), 1.15),
        (Key::Legend(HeroKind::MansaMusa), strip!("mansa_musa"), 1.15),
        (Key::Legend(HeroKind::Genghis), strip!("genghis_khan"), 1.15),
        (Key::Legend(HeroKind::RobinHood), strip!("robin_hood"), 1.15),
        (Key::Legend(HeroKind::Napoleon), strip!("napoleon"), 1.15),
        (Key::Legend(HeroKind::Lincoln), strip!("abe_lincoln"), 1.15),
        (Key::Legend(HeroKind::DocHolliday), strip!("doc_holiday"), 1.15),
        (Key::Legend(HeroKind::Musashi), strip!("miyamoto_musashi"), 1.15),
        (Key::Legend(HeroKind::ChingShih), strip!("ching_shih"), 1.15),
        (Key::Legend(HeroKind::Roosevelt), strip!("teddy"), 1.15),
        (Key::Legend(HeroKind::Capone), strip!("al_capone"), 1.15),
        (Key::Legend(HeroKind::Oppenheimer), strip!("oppenheimer"), 1.15),
        (Key::CriticalMass, strip!("critical_mass"), 1.),
        (Key::Meteor, strip!("meteor_effect"), 1.),
        (Key::Legend(HeroKind::Florence), strip!("florence_nightingale"), 1.15),
        (Key::Legend(HeroKind::Bonnie), strip!("bonnie_parker"), 1.15),
        (Key::Legend(HeroKind::Nova), strip!("nova"), 1.15),
        (Key::Legend(HeroKind::Lucky), strip!("lucky_sato"), 1.15),
        (Key::Legend(HeroKind::Raman), strip!("dr_raman"), 1.15),
        (Key::Legend(HeroKind::Dealer9), strip!("dealer9"), 1.15),
        (Key::Legend(HeroKind::Luna), strip!("luna_reyes"), 1.15),
        (Key::Unit(Look::Spear, false), strip!("spearman"), 1.),
        (Key::Unit(Look::Spear, true), strip!("goblin_spearman"), 1.),
        (Key::Unit(Look::Hoplite, false), strip!("gladiator"), 1.),
        (Key::Unit(Look::Hoplite, true), strip!("goblin_gladiator"), 1.),
        (Key::Unit(Look::Chariot, false), strip!("chariot"), 1.35),
        (Key::Unit(Look::Chariot, true), strip!("goblin_chariot"), 1.35),
        (Key::Unit(Look::Archer, false), strip!("archer"), 1.),
        (Key::Unit(Look::Archer, true), strip!("goblin_archer"), 1.),
        (Key::Unit(Look::Knight, false), strip!("human_knights"), 1.),
        (Key::Unit(Look::Knight, true), strip!("goblin_knights"), 1.),
        (Key::Unit(Look::Catapult, false), strip!("catapult"), 1.35),
        (Key::Unit(Look::Catapult, true), strip!("goblin_catapult"), 1.35),
        (Key::Prop(Biome::Forest, 0), strip!("forest_map_assets_0"), 1.),
        (Key::Prop(Biome::Forest, 1), strip!("forest_map_assets_1"), 1.),
        (Key::Prop(Biome::Forest, 2), strip!("forest_map_assets_2"), 1.),
        (Key::Prop(Biome::Forest, 3), strip!("forest_map_assets_3"), 1.),
        (Key::Prop(Biome::Forest, 4), strip!("forest_map_assets_4"), 1.),
        (Key::Prop(Biome::Forest, 5), strip!("forest_map_assets_5"), 1.),
        (Key::Prop(Biome::Forest, 6), strip!("forest_map_assets_6"), 1.),
        (Key::Prop(Biome::Forest, 7), strip!("forest_map_assets_7"), 1.),
        (Key::Prop(Biome::Desert, 0), strip!("desert_map_assets_0"), 1.),
        (Key::Prop(Biome::Desert, 1), strip!("desert_map_assets_1"), 1.),
        (Key::Prop(Biome::Desert, 2), strip!("desert_map_assets_2"), 1.),
        (Key::Prop(Biome::Desert, 3), strip!("desert_map_assets_3"), 1.),
        (Key::Prop(Biome::Desert, 4), strip!("desert_map_assets_4"), 1.),
        (Key::Prop(Biome::Desert, 5), strip!("desert_map_assets_5"), 1.),
        (Key::Prop(Biome::Desert, 6), strip!("desert_map_assets_6"), 1.),
        (Key::Prop(Biome::Desert, 7), strip!("desert_map_assets_7"), 1.),
        (Key::Prop(Biome::Arctic, 0), strip!("artic_map_assets_0"), 1.),
        (Key::Prop(Biome::Arctic, 1), strip!("artic_map_assets_1"), 1.),
        (Key::Prop(Biome::Arctic, 2), strip!("artic_map_assets_2"), 1.),
        (Key::Prop(Biome::Arctic, 3), strip!("artic_map_assets_3"), 1.),
        (Key::Prop(Biome::Arctic, 4), strip!("artic_map_assets_4"), 1.),
        (Key::Prop(Biome::Arctic, 5), strip!("artic_map_assets_5"), 1.),
        (Key::Prop(Biome::Arctic, 6), strip!("artic_map_assets_6"), 1.),
        (Key::Prop(Biome::Arctic, 7), strip!("artic_map_assets_7"), 1.),
        (Key::Blight(0), strip!("goblin_map_assets_0"), 1.),
        (Key::Blight(1), strip!("goblin_map_assets_1"), 1.),
        (Key::Blight(2), strip!("goblin_map_assets_2"), 1.),
        (Key::Blight(3), strip!("goblin_map_assets_3"), 1.),
        (Key::Blight(4), strip!("goblin_map_assets_4"), 1.),
        (Key::Blight(5), strip!("goblin_map_assets_5"), 1.),
        (Key::Blight(6), strip!("goblin_map_assets_6"), 1.),
        (Key::Blight(7), strip!("goblin_map_assets_7"), 1.),
        (Key::Wasteland, ("goblin_ground", include_bytes!("../assets/map_stuff/goblin_ground.png")), 1.),
        (Key::Lava, ("lava_river", include_bytes!("../assets/map_stuff/lava_river.png")), 1.),
        (Key::Terrain, ("terrain", include_bytes!("../assets/map_stuff/terrain.png")), 1.),
        (Key::AutumnGround, ("autumn_ground", include_bytes!("../assets/map_stuff/autumn_ground.png")), 1.),
        (Key::Landmarks, ("landmarks", include_bytes!("../assets/map_stuff/landmarks.png")), 1.),
        (Key::CasinoFloor, ("casino_floor", include_bytes!("../assets/map_stuff/casino_floor.png")), 1.),

        (Key::Card(0, 0), strip!("spades_cards_0"), 1.),
        (Key::Card(0, 1), strip!("spades_cards_1"), 1.),
        (Key::Card(0, 2), strip!("spades_cards_2"), 1.),
        (Key::Card(0, 3), strip!("spades_cards_3"), 1.),
        (Key::Card(0, 4), strip!("spades_cards_4"), 1.),
        (Key::Card(0, 5), strip!("spades_cards_5"), 1.),
        (Key::Card(0, 6), strip!("spades_cards_6"), 1.),
        (Key::Card(0, 7), strip!("spades_cards_7"), 1.),
        (Key::Card(0, 8), strip!("spades_cards_8"), 1.),
        (Key::Card(0, 9), strip!("spades_cards_9"), 1.),
        (Key::Card(0, 10), strip!("spades_cards_10"), 1.),
        (Key::Card(0, 11), strip!("spades_cards_11"), 1.),
        (Key::Card(0, 12), strip!("spades_cards_12"), 1.),
        (Key::Card(1, 0), strip!("heart_cards_0"), 1.),
        (Key::Card(1, 1), strip!("heart_cards_1"), 1.),
        (Key::Card(1, 2), strip!("heart_cards_2"), 1.),
        (Key::Card(1, 3), strip!("heart_cards_3"), 1.),
        (Key::Card(1, 4), strip!("heart_cards_4"), 1.),
        (Key::Card(1, 5), strip!("heart_cards_5"), 1.),
        (Key::Card(1, 6), strip!("heart_cards_6"), 1.),
        (Key::Card(1, 7), strip!("heart_cards_7"), 1.),
        (Key::Card(1, 8), strip!("heart_cards_8"), 1.),
        (Key::Card(1, 9), strip!("heart_cards_9"), 1.),
        (Key::Card(1, 10), strip!("heart_cards_10"), 1.),
        (Key::Card(1, 11), strip!("heart_cards_11"), 1.),
        (Key::Card(1, 12), strip!("heart_cards_12"), 1.),
        (Key::Card(2, 0), strip!("diamond_cards_0"), 1.),
        (Key::Card(2, 1), strip!("diamond_cards_1"), 1.),
        (Key::Card(2, 2), strip!("diamond_cards_2"), 1.),
        (Key::Card(2, 3), strip!("diamond_cards_3"), 1.),
        (Key::Card(2, 4), strip!("diamond_cards_4"), 1.),
        (Key::Card(2, 5), strip!("diamond_cards_5"), 1.),
        (Key::Card(2, 6), strip!("diamond_cards_6"), 1.),
        (Key::Card(2, 7), strip!("diamond_cards_7"), 1.),
        (Key::Card(2, 8), strip!("diamond_cards_8"), 1.),
        (Key::Card(2, 9), strip!("diamond_cards_9"), 1.),
        (Key::Card(2, 10), strip!("diamond_cards_10"), 1.),
        (Key::Card(2, 11), strip!("diamond_cards_11"), 1.),
        (Key::Card(2, 12), strip!("diamond_cards_12"), 1.),
        (Key::Card(3, 0), strip!("clubs_cards_0"), 1.),
        (Key::Card(3, 1), strip!("clubs_cards_1"), 1.),
        (Key::Card(3, 2), strip!("clubs_cards_2"), 1.),
        (Key::Card(3, 3), strip!("clubs_cards_3"), 1.),
        (Key::Card(3, 4), strip!("clubs_cards_4"), 1.),
        (Key::Card(3, 5), strip!("clubs_cards_5"), 1.),
        (Key::Card(3, 6), strip!("clubs_cards_6"), 1.),
        (Key::Card(3, 7), strip!("clubs_cards_7"), 1.),
        (Key::Card(3, 8), strip!("clubs_cards_8"), 1.),
        (Key::Card(3, 9), strip!("clubs_cards_9"), 1.),
        (Key::Card(3, 10), strip!("clubs_cards_10"), 1.),
        (Key::Card(3, 11), strip!("clubs_cards_11"), 1.),
        (Key::Card(3, 12), strip!("clubs_cards_12"), 1.),
        (Key::Chip(0), strip!("chips_0"), 1.),
        (Key::Chip(1), strip!("chips_1"), 1.),
        (Key::Chip(2), strip!("chips_2"), 1.),
        (Key::Chip(3), strip!("chips_3"), 1.),
        (Key::Chip(4), strip!("chips_4"), 1.),
        (Key::Lever, strip!("slot_machine_lever"), 1.),
        (Key::Lock, strip!("lock_and_coin_0"), 1.),
        (Key::Coin, strip!("lock_and_coin_1"), 1.),
        (Key::SlotIcon(0), strip!("slot_icons_0"), 1.),
        (Key::SlotIcon(1), strip!("slot_icons_1"), 1.),
        (Key::SlotIcon(2), strip!("slot_icons_2"), 1.),
        (Key::SlotIcon(4), strip!("slot_icons_4"), 1.),
        (Key::SlotIcon(5), strip!("slot_icons_5"), 1.),
        (Key::Unit(Look::Thief, true), strip!("goblin_thief"), 1.),
        (Key::Unit(Look::Saboteur, true), strip!("goblin_saboteur"), 1.),
        (Key::Unit(Look::Slinger, false), strip!("slinger_caveman"), 1.),
        (Key::Unit(Look::Slinger, true), strip!("goblin_slinger"), 1.),
        (Key::Unit(Look::Caveman, false), strip!("clubber_caveman"), 1.),
        (Key::Unit(Look::Caveman, true), strip!("goblin_caveman"), 1.),
        (Key::Unit(Look::DinoRider, false), strip!("dino_rider"), 1.25),
        (Key::Unit(Look::DinoRider, true), strip!("goblin_dino_rider"), 1.25),
        (Key::Unit(Look::Firestarter, false), strip!("firestarter_stone_age"), 1.),
        (Key::Unit(Look::BatRider, true), strip!("goblin_bat_rider"), 1.25),
        (Key::Unit(Look::Troll, true), strip!("goblin_troll"), 1.6),
        (Key::Unit(Look::TrollBoss, true), strip!("goblin_troll_boss"), 1.6),
        (Key::Unit(Look::Warchief, true), strip!("goblin_warchief"), 1.1),
        (Key::Unit(Look::Pterodactyl, false), strip!("pterodactyl_rider_stone_age"), 1.25),
        (Key::Unit(Look::Mammoth, false), strip!("mammoth_rider_stone_age"), 1.75),
        (Key::Unit(Look::Naphtha, false), strip!("naphtha_slinger"), 1.),
        (Key::Unit(Look::Elephant, false), strip!("war_elephant"), 1.75),
        (Key::Unit(Look::Griffin, false), strip!("griffen_rider"), 1.25),
        (Key::Unit(Look::Wizard, false), strip!("fire_wizard"), 1.),
        (Key::Unit(Look::Wyvern, false), strip!("kite_flyer"), 1.25),
        (Key::Unit(Look::Ram, false), strip!("armoured_horse"), 1.75),
        (Key::Unit(Look::HordeRider, false), strip!("horde_rider"), 1.35),
        (Key::Unit(Look::Musketeer, false), strip!("musketeer"), 1.),
        (Key::Unit(Look::Swashbuckler, false), strip!("swashbuckler"), 1.),
        (Key::Unit(Look::Cannon, false), strip!("cannon"), 1.35),
        (Key::Unit(Look::FireLancer, false), strip!("fire_lancer"), 1.),
        (Key::Unit(Look::Balloon, false), strip!("balloon_bomber"), 1.25),
        (Key::Unit(Look::WarWagon, false), strip!("war_wagon"), 1.75),
        (Key::Unit(Look::Gunner, false), strip!("gunner"), 1.),
        (Key::Unit(Look::Riot, false), strip!("riot_guard"), 1.),
        (Key::Unit(Look::Musketeer, true), strip!("goblin_musketeer"), 1.),
        (Key::Unit(Look::Swashbuckler, true), strip!("goblin_pirate"), 1.),
        (Key::Unit(Look::Cannon, true), strip!("goblin_siege_tower"), 1.35),
        (Key::Unit(Look::Gunner, true), strip!("goblin_trooper"), 1.),
        (Key::Unit(Look::Riot, true), strip!("goblin_brute"), 1.1),
        (Key::Unit(Look::Artillery, false), strip!("field_artillery"), 1.2), // a bit smaller (user request)
        (Key::Unit(Look::Artillery, true), strip!("goblin_junker"), 1.35),
        (Key::Unit(Look::Flamethrower, false), strip!("flamethrower"), 1.),
        (Key::Unit(Look::Biplane, false), strip!("jet_fighter"), 1.25),
        (Key::Unit(Look::Tank, false), strip!("tank"), 1.35), // it looked far too big at 1.75 (user request)
        (Key::Unit(Look::Trooper, false), strip!("laser_trooper"), 1.),
        (Key::Unit(Look::Trooper, true), strip!("goblin_ray_gun_raider"), 1.),
        (Key::Unit(Look::CyberKnight, false), strip!("cyber_knight"), 1.),
        (Key::Unit(Look::CyberKnight, true), strip!("goblin_cyborg"), 1.),
        (Key::Unit(Look::Mech, false), strip!("mech_walker"), 1.35),
        (Key::Unit(Look::Mech, true), strip!("goblin_scrap_mech"), 1.35),
        (Key::Unit(Look::PlasmaTrooper, false), strip!("plasma_trooper"), 1.),
        (Key::Unit(Look::Jetpack, false), strip!("jetpack_trooper"), 1.25),
        (Key::Unit(Look::Titan, false), strip!("titan_walker"), 1.75),
        (Key::Unit(Look::BatteringRam, true), strip!("goblin_battering_ram"), 1.6),
        (Key::Tower(crate::towers::JESTER), strip!("jester"), 1.),
        (Key::Tower(crate::towers::GUNSLINGER), strip!("gunslinger"), 1.),
        (Key::Tower(0), strip!("dealer_tower"), 1.),
        (Key::Tower(1), strip!("dice_cannon_tower"), DICE_CANNON_SCALE),
        (Key::Tower(2), strip!("slot_machine_tower"), 1.),
        (Key::Tower(3), strip!("cold_deck_tower"), COLD_DECK_SCALE),
        (Key::Tower(4), strip!("high_roller_tower"), 1.),
        (Key::Tower(5), strip!("roulette_wheel_tower"), 1.05),
        (Key::Tower(6), strip!("lady_luck_tower"), 1.),
        (Key::Tower(7), strip!("pitboss_tower"), 1.),
        (Key::Tower(8), strip!("card_shark_tower"), CARD_SHARK_SCALE),
        (Key::Tower(9), strip!("croupier_tower"), 1.),
        (Key::Tower(10), strip!("oracle_tower"), 1.),
        (Key::Tower(13), strip!("mobster_tower"), 1.),
        (Key::Tower(14), strip!("showgirl_tower"), 1.),
        (Key::Tower(15), strip!("robo_dealer_tower"), 1.05),
        (Key::Tower(16), strip!("whale_tower"), 1.1),
    ];
    // only registered here: each decodes when first drawn or when `plan` asks for it
    SHEETS.with(|s| {
        let mut s = s.borrow_mut();
        for (key, (name, png), scale) in list {
            s.push(Slot { key, png, frames: frames_of(name), scale, sheet: None });
        }
        for (def, scale, upgrades) in [
            (0, 1., DEALER_UPGRADES),
            (1, DICE_CANNON_SCALE, DICE_CANNON_UPGRADES),
            (8, CARD_SHARK_SCALE, CARD_SHARK_UPGRADES),
            (3, COLD_DECK_SCALE, COLD_DECK_UPGRADES),
            (4, 1., HIGH_ROLLER_UPGRADES),
            (6, 1., LADY_LUCK_UPGRADES),
            (2, 1., SLOT_MACHINE_UPGRADES),
            (5, 1.05, ROULETTE_UPGRADES),
            (7, 1., PIT_BOSS_UPGRADES),
            (9, 1., CROUPIER_UPGRADES),
            (10, 1., ORACLE_UPGRADES),
            (crate::towers::JESTER, 1., JESTER_UPGRADES),
            (crate::towers::GUNSLINGER, 1., GUNSLINGER_UPGRADES),
            (crate::towers::MOBSTER, 1., MOBSTER_UPGRADES),
            (crate::towers::SHOWGIRL, 1., SHOWGIRL_UPGRADES),
            (crate::towers::WHALE, 1.1, WHALE_UPGRADES),
            (crate::towers::ROBO_DEALER, 1.05, ROBO_DEALER_UPGRADES),
        ] {
            for (tiers, (_, png)) in upgrades {
                s.push(Slot { key: Key::TowerUpgrade(def, tiers), png, frames: 8., scale, sheet: None });
            }
        }
    });
}

fn decode(slot: &mut Slot) {
    if slot.sheet.is_none() {
        let tex = Texture2D::from_file_with_format(slot.png, None);
        tex.set_filter(FilterMode::Linear);
        slot.sheet = Some(Sheet { key: slot.key, tex, frames: slot.frames, scale: slot.scale });
    }
}

/// Art the game manages by era: troops, goblins, bases and legends (the rest stays loaded once used).
fn managed(key: Key) -> bool {
    matches!(key, Key::Base(..) | Key::Legend(_)) || matches!(key, Key::Unit(look, _) if crate::units::KINDS.iter().flatten().any(|k| k.look == look))
}

/// Gets `want` ready ahead of time (decoded a strip a frame by `pump`) and frees the managed art that
/// isn't in it, so a run holds about two eras of art instead of all of it. Anything drawn that isn't
/// ready yet decodes on the spot.
pub fn plan(want: &[Key]) {
    SHEETS.with(|s| {
        let mut queue = vec![];
        for slot in s.borrow_mut().iter_mut() {
            if want.contains(&slot.key) {
                if slot.sheet.is_none() {
                    queue.push(slot.key);
                }
            } else if managed(slot.key) {
                slot.sheet = None; // macroquad deletes the texture once the frame no longer uses it
            }
        }
        QUEUE.with(|q| *q.borrow_mut() = queue);
    });
}

/// Decodes one planned strip. Call once a frame.
pub fn pump() {
    let Some(key) = QUEUE.with(|q| q.borrow_mut().pop()) else { return };
    SHEETS.with(|s| {
        if let Some(slot) = s.borrow_mut().iter_mut().find(|sl| sl.key == key) {
            decode(slot);
        }
    });
}

/// Decoded strips and their memory in MB (for the profiler).
pub fn loaded() -> (usize, f32) {
    SHEETS.with(|s| {
        let s = s.borrow();
        let live = s.iter().filter_map(|sl| sl.sheet.as_ref());
        live.fold((0, 0.), |(n, mb), sh| (n + 1, mb + sh.tex.width() * sh.tex.height() * 4. / 1048576.))
    })
}

#[derive(Clone, Copy)]
pub enum Pose { Walk(f32), Idle, Windup, Release, FollowThrough, Hurt, Power }

const GOBLIN_TINT: Color = Color::new(0.68, 0.95, 0.55, 1.);

/// Finds the sheet for `key`; goblins without their own art borrow the human sheet (tinted).
fn with_sheet<R>(key: Key, f: impl FnOnce(&Sheet, bool) -> R) -> Option<R> {
    SHEETS.with(|s| {
        let i = {
            let mut s = s.borrow_mut();
            let i = s.iter().position(|sl| sl.key == key).or_else(|| match key {
                Key::Unit(look, true) => s.iter().position(|sl| sl.key == Key::Unit(look, false)),
                _ => None,
            })?;
            decode(&mut s[i]);
            i
        };
        let s = s.borrow();
        let sh = s[i].sheet.as_ref()?;
        Some(f(sh, sh.key != key))
    })
}

thread_local! {
    static SILHOUETTE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// While on, painted art draws as a dark silhouette (locked shop cards).
pub fn silhouette(on: bool) {
    SILHOUETTE.with(|s| s.set(on));
}

pub fn silhouetted() -> bool {
    SILHOUETTE.with(|s| s.get())
}

#[allow(clippy::too_many_arguments)]
fn blit(sh: &Sheet, frame: f32, x: f32, gy: f32, height: f32, flip: bool, color: Color, rotation: f32) {
    let color = if silhouetted() { Color::new(0.1, 0.05, 0.08, color.a) } else { color };
    let (fw, fh) = (sh.tex.width() / sh.frames, sh.tex.height());
    let frame = frame.min(sh.frames - 1.);
    let h = height * sh.scale;
    let w = h * fw / fh;
    let params = DrawTextureParams {
        dest_size: Some(vec2(w, h)),
        source: Some(Rect::new(frame * fw, 0., fw, fh)),
        flip_x: flip,
        rotation,
        pivot: Some(vec2(x, gy)),
        ..Default::default()
    };
    draw_texture_ex(&sh.tex, x - w / 2., gy - h, color, params);
}

/// Draws a unit with its feet at (x, gy), about `height` pixels tall, facing left when `left`.
/// Returns false when the unit has no strip yet.
pub fn draw(look: Look, x: f32, gy: f32, height: f32, enemy: bool, left: bool, pose: Pose) -> bool {
    with_sheet(Key::Unit(look, enemy), |sh, tinted| {
        // walk loops that skip frames where a weapon jumps (the goblin chariot's spear swings too fast;
        // the war elephant's rider holds his spear level only in the first walk frame)
        let walk: &[usize] = match (look, enemy) {
            (Look::Chariot, true) => &[0, 1],
            (Look::Elephant, _) => &[1, 2, 3, 2],
            _ => &[0, 1, 2, 3],
        };
        let frame = match pose {
            Pose::Walk(phase) => walk[phase.max(0.) as usize % walk.len()] as f32,
            Pose::Idle | Pose::Power => 4.,
            Pose::Windup => 5.,
            Pose::Release | Pose::FollowThrough => 6.,
            Pose::Hurt => 7.,
        };
        let mut color = if tinted { GOBLIN_TINT } else { WHITE };
        if matches!(pose, Pose::Hurt) {
            color = Color::new(color.r, color.g * 0.65, color.b * 0.65, 1.);
        }
        blit(sh, frame, x, gy, height, left, color, 0.);
    })
    .is_some()
}

/// The draw scale of a troop's painted strip (1 without one).
pub fn unit_scale(look: Look) -> f32 {
    with_sheet(Key::Unit(look, false), |sh, _| sh.scale).unwrap_or(1.)
}

/// Draws a single-image icon (`Key::Chip` / `Key::SlotIcon`) `h` px tall, centred on `c`. False without art.
pub fn draw_icon(key: Key, c: Vec2, h: f32, tint: Color) -> bool {
    with_sheet(key, |sh, _| {
        let w = h * sh.tex.width() / sh.tex.height();
        draw_texture_ex(&sh.tex, c.x - w / 2., c.y - h / 2., tint, DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() });
    })
    .is_some()
}

/// Draws the slot lever `h` px tall, its mount centred on `c`, `pull` of the way down (0 up, 1 all the way). False without art.
pub fn draw_lever(pull: f32, c: Vec2, h: f32) -> bool {
    with_sheet(Key::Lever, |sh, _| {
        let fw = sh.tex.width() / sh.frames;
        let frame = (pull.clamp(0., 1.) * (sh.frames - 1.)).round();
        let w = h * fw / sh.tex.height();
        let params = DrawTextureParams { dest_size: Some(vec2(w, h)), source: Some(Rect::new(frame * fw, 0., fw, sh.tex.height())), ..Default::default() };
        draw_texture_ex(&sh.tex, c.x - w / 2., c.y - h / 2., WHITE, params);
    })
    .is_some()
}

/// Draws a painted playing card filling `r` (as wide as `r.w` allows, keeping its shape). False without art.
pub fn draw_card(suit: u8, rank: u8, r: Rect) -> bool {
    with_sheet(Key::Card(suit, rank - 1), |sh, _| {
        draw_texture_ex(&sh.tex, r.x, r.y, WHITE, DrawTextureParams { dest_size: Some(r.size()), ..Default::default() });
    })
    .is_some()
}

/// Which strip frames each legend pose plays: (idle, walk loop, windup, attack, hurt). Strips come from the
/// converter's pose splitter, one frame per pose in sheet order.
fn legend_frames(kind: HeroKind, frames: usize) -> (usize, &'static [usize], usize, usize, usize) {
    match (kind, frames) {
        // Joan: idle, step, two run poses (the banner comes and goes), windup, attack, leap, cheer
        (HeroKind::Joan, 8) => (0, &[1, 0], 4, 5, 4),
        // Gilgamesh's separate pose images, in file-name order: attack, windup, right-foot step, power, left-foot step
        (HeroKind::Gilgamesh, 5) => (2, &[2, 4], 1, 0, 1),
        // the first sheets: idle 0-3 (only the first is used), steps 4-5, windup, attack, follow-through, power
        (HeroKind::Otzi | HeroKind::Leonidas | HeroKind::Leonardo, 10) => (0, &[4, 0, 5, 0], 6, 7, 8),
        // the layout gemini_prompts.txt asks for: idle, a 4-pose walk, windup, attack, follow-through, hurt, power
        (_, 10) => (0, &[1, 2, 3, 4], 5, 6, 8),
        _ => (0, &[0], 0, 0, 0),
    }
}

/// Draws a flight or impact frame around its shared rock or ground anchor
pub fn draw_meteor(at: Vec2, height: f32, frame: usize, flying: bool, fade: f32) -> bool {
    with_sheet(Key::Meteor, |sh, _| {
        let width = height * sh.tex.width() / sh.frames / sh.tex.height();
        let anchor = if flying { vec2(0.69, 0.69) } else { vec2(0.5, 0.85) };
        let x = at.x + (0.5 - anchor.x) * width;
        let gy = at.y + (1. - anchor.y) * height;
        blit(sh, frame.min(11) as f32, x, gy, height, false, Color { a: fade, ..WHITE }, 0.);
    }).is_some()
}

/// Draws the falling bomb or one of the seven painted blast frames
pub fn draw_critical_mass(x: f32, gy: f32, height: f32, elapsed: Option<f32>) -> bool {
    with_sheet(Key::CriticalMass, |sh, _| {
        let frame = elapsed.map_or(0., |t| 1. + (t / 1.4 * 7.).floor().min(6.));
        blit(sh, frame, x, gy, height, false, WHITE, 0.);
    }).is_some()
}

/// Draws a legend walking the road with its feet at (x, gy)
pub fn draw_legend(kind: HeroKind, x: f32, gy: f32, height: f32, left: bool, pose: Pose, color: Color) -> bool {
    with_sheet(Key::Legend(kind), |sh, _| {
        let (idle, walk, windup, attack, hurt) = legend_frames(kind, sh.frames as usize);
        let (frame, bob) = match pose {
            // step, stand, other step, stand; the body rises a little on the standing frames
            Pose::Walk(phase) => (walk[phase.max(0.) as usize % walk.len()], (phase * std::f32::consts::FRAC_PI_2).sin().abs() * height * 0.025),
            Pose::Idle => (idle, 0.),
            Pose::Windup => (windup, 0.),
            Pose::Release => (attack, 0.),
            Pose::FollowThrough => (7.min(sh.frames as usize - 1), 0.),
            Pose::Hurt => (hurt, 0.),
            Pose::Power => (9.min(sh.frames as usize - 1), 0.),
        };
        blit(sh, frame as f32, x, gy - bob, height, left, color, 0.);
    })
    .is_some()
}

/// A fallen legend tips over and fades, like strips without death frames.
pub fn draw_legend_corpse(kind: HeroKind, x: f32, gy: f32, height: f32, left: bool, t: f32) -> bool {
    with_sheet(Key::Legend(kind), |sh, _| {
        let fade = (1. - (t - 0.6) / (CORPSE_TIME - 0.6)).clamp(0., 1.);
        let tip = (t / 0.3).min(1.) * std::f32::consts::FRAC_PI_2;
        blit(sh, 0., x, gy, height, left, Color { a: fade, ..WHITE }, if left { tip } else { -tip });
    })
    .is_some()
}

/// Draws tower `def` (frame per the tower layout above) standing at (x, gy). Returns false without a strip.
#[allow(clippy::too_many_arguments)]
pub fn draw_tower(def: usize, tiers: [usize; 2], frame: usize, x: f32, gy: f32, height: f32, flip: bool, tint: Color) -> bool {
    let (frame_dx, frame_dy) = alignment::tower_frame_alignment(def, tiers, frame);
    let facing = if flip { -1. } else { 1. };
    let draw = |sh: &Sheet, _| {
        let unit = height * sh.scale / 128.;
        blit(sh, frame as f32, x + frame_dx * unit * facing, gy + frame_dy * unit, height, flip, tint, 0.);
    };
    let draw_upgrade = |sh: &Sheet, _| {
        let (scale, dx, dy) = alignment::tower_alignment(def, tiers);
        let unit = height * sh.scale / 128.;
        let x = x + (dx + frame_dx * scale) * unit * facing;
        blit(sh, frame as f32, x, gy + (dy + frame_dy * scale) * unit, height * scale, flip, tint, 0.);
    };
    if tiers != [0, 0] && with_sheet(Key::TowerUpgrade(def, tiers), draw_upgrade).is_some() {
        return true;
    }
    with_sheet(Key::Tower(def), draw).is_some()
}

/// Draws a base `height` px tall with its doorway (`door_frac` = (x, bottom y) as image fractions)
/// on the road's door point. Returns the drawn rect, or None without art.
/// Goblin camps are 4-frame strips (idle, windup, throw, destroyed), drawn mirrored so their archer faces
/// the casino; `door_frac` is measured on the unmirrored art. Casinos are single images.
pub fn draw_base(goblin: bool, age: usize, door: Vec2, height: f32, door_frac: (f32, f32), frame: usize) -> Option<Rect> {
    with_sheet(Key::Base(goblin, age), |sh, _| {
        // Leave room above high camps for the era badge and siege health without moving the doorway
        let room = door.y + 6. - HUD_BOTTOM - BASE_STATUS_H;
        let h = if goblin { (height * sh.scale).min(room / door_frac.1) } else { height * sh.scale };
        let fw = sh.tex.width() / sh.frames;
        let w = h * fw / sh.tex.height();
        let fx = if goblin { 1. - door_frac.0 } else { door_frac.0 };
        let r = Rect::new(door.x - fx * w, door.y + 6. - door_frac.1 * h, w, h);
        let source = Some(Rect::new(frame.min(sh.frames as usize - 1) as f32 * fw, 0., fw, sh.tex.height()));
        draw_texture_ex(&sh.tex, r.x, r.y, WHITE, DrawTextureParams { dest_size: Some(vec2(w, h)), source, flip_x: goblin, ..Default::default() });
        r
    })
}

/// Sample inside each strip so linear filtering never picks up a neighboring biome
pub fn draw_terrain(row: u8, tint: Color, offset: f32, flip_x: bool) {
    with_sheet(Key::Terrain, |sh, _| {
        let (w, h) = (sh.tex.width(), sh.tex.height() / 3.);
        let source = Rect::new(w * offset, row as f32 * h + 1., w * 0.76, h - 2.);
        draw_texture_ex(&sh.tex, 0., 0., tint, DrawTextureParams {
            source: Some(source), dest_size: Some(vec2(W, FIELD_H)), flip_x, ..Default::default()
        });
    });
}

/// The Autumn style's painted ground, a stretch of it (`offset` 0 to 1) filling the field.
pub fn draw_autumn_ground(offset: f32, flip_x: bool) {
    with_sheet(Key::AutumnGround, |sh, _| {
        let (w, h) = (sh.tex.width(), sh.tex.height());
        let sw = (h * W / FIELD_H).min(w); // as wide as the field's shape, so nothing stretches
        let source = Rect::new((w - sw) * offset, 0., sw, h);
        draw_texture_ex(&sh.tex, 0., 0., WHITE, DrawTextureParams { source: Some(source), dest_size: Some(vec2(W, FIELD_H)), flip_x, ..Default::default() });
    });
}

/// The goblins' ground, right of the line `edge(y)`. `offset` (0 to 1) picks which stretch of the painting shows.
pub fn draw_wasteland(edge: impl Fn(f32) -> f32, offset: f32) {
    const ROW: f32 = 5.;
    with_sheet(Key::Wasteland, |sh, _| {
        let k = sh.tex.height() / FIELD_H; // painting pixels per game pixel
        let left = offset * (sh.tex.width() / k - W / 2. - 200.);
        for i in 0..(FIELD_H / ROW) as i32 {
            let y = i as f32 * ROW;
            let x = edge(y).round();
            let source = Rect::new((left + x - W / 2. + 160.) * k, y * k, (W - x) * k, ROW * k);
            draw_texture_ex(&sh.tex, x, y, WHITE, DrawTextureParams { source: Some(source), dest_size: Some(vec2(W - x, ROW)), ..Default::default() });
        }
    });
}

/// The lava river, bent to follow `middle(y)`.
pub fn draw_lava(middle: impl Fn(f32) -> f32) {
    with_sheet(Key::Lava, |sh, _| {
        let k = sh.tex.height() / FIELD_H;
        let w = sh.tex.width() / k;
        for y in 0..FIELD_H as i32 {
            let y = y as f32;
            let source = Rect::new(0., y * k, sh.tex.width(), k);
            draw_texture_ex(&sh.tex, middle(y) - w / 2., y, WHITE, DrawTextureParams { source: Some(source), dest_size: Some(vec2(w, 1.)), ..Default::default() });
        }
    });
}

/// Draw one of the nine casino floor sprites at its display aspect ratio
pub fn draw_fixture(cell: u8, center: Vec2, size: Vec2) {
    with_sheet(Key::CasinoFloor, |sh, _| {
        let side = sh.tex.width() / 3.;
        let source = Rect::new((cell % 3) as f32 * side, (cell / 3) as f32 * side, side, side);
        let p = center - size * 0.5;
        draw_texture_ex(&sh.tex, p.x, p.y, WHITE, DrawTextureParams {
            source: Some(source), dest_size: Some(size), ..Default::default()
        });
    });
}

/// Square cutouts in a 4x3 atlas with transparent gutters
pub fn draw_landmark(cell: u8, feet: Vec2, size: f32, lean: f32) {
    with_sheet(Key::Landmarks, |sh, _| {
        let side = sh.tex.width() / 4.;
        let source = Rect::new((cell % 4) as f32 * side, (cell / 4) as f32 * side, side, side);
        draw_texture_ex(&sh.tex, feet.x - size / 2., feet.y - size, WHITE, DrawTextureParams {
            source: Some(source), dest_size: Some(vec2(size, size)), rotation: lean, pivot: Some(feet), ..Default::default()
        });
    });
}

/// Draws map prop `i` of `biome` `w` px wide, its bottom edge at `gy`, tilted by `lean` radians around
/// its base (breeze sway). Returns false without art.
pub fn draw_prop(biome: Biome, i: u8, x: f32, gy: f32, w: f32, lean: f32) -> bool {
    prop(Key::Prop(biome, i), x, gy, w, lean)
}

/// Scenery of the goblins' half (cells: tree, pine, bush, boulder, toxic pool, flowers, mushrooms, die).
pub fn draw_blight(i: u8, x: f32, gy: f32, w: f32, lean: f32) -> bool {
    prop(Key::Blight(i), x, gy, w, lean)
}

fn prop(key: Key, x: f32, gy: f32, w: f32, lean: f32) -> bool {
    with_sheet(key, |sh, _| {
        let h = w * sh.tex.height() / sh.tex.width();
        let params = DrawTextureParams { dest_size: Some(vec2(w, h)), rotation: lean, pivot: Some(vec2(x, gy)), ..Default::default() };
        draw_texture_ex(&sh.tex, x - w / 2., gy - h, WHITE, params);
    })
    .is_some()
}

/// Death animation, `t` = seconds since death (lasts `CORPSE_TIME`): the dying frame, then lying dead, then a fade.
/// Strips without death frames tip the idle frame over instead. Returns false when there is no strip.
pub const CORPSE_TIME: f32 = 1.1;
pub fn draw_corpse(look: Look, x: f32, gy: f32, height: f32, enemy: bool, left: bool, t: f32) -> bool {
    with_sheet(Key::Unit(look, enemy), |sh, tinted| {
        let fade = (1. - (t - 0.6) / (CORPSE_TIME - 0.6)).clamp(0., 1.);
        let base = if tinted { GOBLIN_TINT } else { WHITE };
        let color = Color { a: fade, ..base };
        if sh.frames >= 10. {
            blit(sh, if t < 0.28 { 8. } else { 9. }, x, gy, height, left, color, 0.);
        } else {
            let tip = (t / 0.3).min(1.) * std::f32::consts::FRAC_PI_2;
            blit(sh, 4., x, gy, height, left, color, if left { tip } else { -tip });
        }
    })
    .is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legend_frame_tables_fit_their_strips() {
        let manifest = include_str!("../assets/sprites/manifest.txt");
        let frames = |name: &str| manifest.lines().find_map(|l| l.strip_prefix(&format!("{name} "))).and_then(|f| f.trim().parse::<usize>().ok()).unwrap();
        for (kind, strip) in [(HeroKind::Otzi, "otzi"), (HeroKind::Gilgamesh, "gilgamesh"), (HeroKind::Joan, "joan"), (HeroKind::Ramesses, "ramses"), (HeroKind::Kubaba, "kubaba"),
            (HeroKind::Leonidas, "leonidas"), (HeroKind::Leonardo, "leonardo"), (HeroKind::Lincoln, "abe_lincoln"), (HeroKind::Oppenheimer, "oppenheimer"), (HeroKind::Florence, "florence_nightingale"), (HeroKind::Nova, "nova")] {
            let n = frames(strip);
            let (idle, walk, windup, attack, hurt) = legend_frames(kind, n);
            assert!(walk.len() > 1, "{strip} ({n} frames) has a real walk loop");
            assert!(walk.iter().chain(&[idle, windup, attack, hurt]).all(|&f| f < n), "{strip}: frame out of range");
        }
    }
}
