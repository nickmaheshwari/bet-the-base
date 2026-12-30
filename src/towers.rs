//! Placeable casino-themed towers (BTD style) with two upgrade paths each.
use crate::gfx::*;
use crate::fig::Fig;
use crate::sprites;
use crate::units::{person, Body, Hat};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq)]
pub enum Fire { Card, Dice, Frost, Farm, Shot, Pulse }

#[derive(Clone, Copy)]
pub struct Up {
    pub name: &'static str,
    pub cost: i32,
    pub dmg: f32,
    pub rate: f32, // cooldown multiplier
    pub range: f32,
    pub splash: f32,
    pub slow: f32,
    pub multi: u32,
    pub income: i32,
    pub xp: i32,
    pub jackpot: f32,
}
impl Up {
    /// What the upgrade does, in plain words, built from its stat changes (e.g. "+20 damage, fires 25% faster").
    pub fn describe(&self) -> String {
        let pct = |f: f32| (f * 100.).round() as i32;
        let mut parts = vec![];
        if self.dmg > 0. { parts.push(format!("+{} damage", self.dmg.round())); }
        if self.rate < 1. { parts.push(format!("fires {}% faster", pct(1. / self.rate - 1.))); }
        if self.range > 0. { parts.push(format!("+{} range", self.range.round())); }
        if self.splash > 0. { parts.push(format!("+{} blast radius", self.splash.round())); }
        if self.slow > 0. { parts.push(format!("slows goblins {}% more", pct(self.slow))); }
        if self.multi > 0 { parts.push(format!("hits {} more target{}", self.multi, if self.multi > 1 { "s" } else { "" })); }
        if self.income > 0 { parts.push(format!("+{} gold per wave", self.income)); }
        if self.xp > 0 { parts.push(format!("+{} XP per wave", self.xp)); }
        if self.jackpot > 0. { parts.push(format!("+{}% jackpot chance", pct(self.jackpot))); }
        parts.join(", ")
    }
}

const NO: Up = Up { name: "", cost: 0, dmg: 0., rate: 1., range: 0., splash: 0., slow: 0., multi: 0, income: 0, xp: 0, jackpot: 0. };

pub struct TowerDef {
    pub name: &'static str,
    pub blurb: &'static str,
    pub cost: i32,
    pub fire: Fire,
    pub range: f32,
    pub cooldown: f32,
    pub dmg: f32,
    pub splash: f32,
    pub slow: f32,
    pub income: i32,
    #[cfg_attr(not(test), allow(dead_code))] // only the balance bot still reads it: unlocked towers ignore eras
    pub unlock: usize, // age index
    pub path_names: [&'static str; 2],
    pub paths: [[Up; 3]; 2],
}

#[rustfmt::skip]
/// Casino staff towers (indices into `TOWERS`): they shoot cards and give an aura over their range.
pub const LADY_LUCK: usize = 6; // nearby towers hit 25% harder
pub const PIT_BOSS: usize = 7; // nearby goblins walk 30% slower
pub const CARD_SHARK: usize = 8; // nearby towers can hit Thieves
pub const CROUPIER: usize = 9; // goblins killed nearby pay +50% gold
pub const ORACLE: usize = 10; // goblins in range take 20% more damage (Bronze)
pub const JESTER: usize = 11; // goblins in range attack 30% slower (Medieval)
pub const GUNSLINGER: usize = 12; // a fast, hard-hitting revolver (Gunpowder)
pub const MOBSTER: usize = 13; // a tommy gun that sprays three goblins (Modern)
pub const SHOWGIRL: usize = 14; // goblins in range deal 30% less damage (Modern)
pub const ROBO_DEALER: usize = 15; // towers in range fire 20% faster (Future)
pub const WHALE: usize = 16; // a high-rolling whale in a lake: big coin-splash throws (Medieval)

/// Towers that live in lakes instead of on dry land.
pub fn in_water(def: usize) -> bool {
    def == CARD_SHARK || def == WHALE
}

#[rustfmt::skip]
pub static TOWERS: [TowerDef; 17] = [
    TowerDef {
        name: "Card Dealer", blurb: "Fast cards", cost: 150, fire: Fire::Card, range: 125., cooldown: 0.55, dmg: 10., splash: 0., slow: 0., income: 0, unlock: 0,
        path_names: ["Sharp Cards", "Fast Hands"],
        paths: [
            [Up { name: "Razor Edges", cost: 160, dmg: 6., ..NO }, Up { name: "Double Deal", cost: 380, multi: 1, ..NO }, Up { name: "Full House", cost: 1800, dmg: 14., multi: 3, ..NO }],
            [Up { name: "Quick Shuffle", cost: 150, rate: 0.8, ..NO }, Up { name: "Long Reach", cost: 280, range: 45., ..NO }, Up { name: "Card Storm", cost: 1600, rate: 0.45, ..NO }],
        ],
    },
    TowerDef {
        name: "Dice Cannon", blurb: "Splash dice", cost: 320, fire: Fire::Dice, range: 180., cooldown: 1.7, dmg: 28., splash: 48., slow: 0., income: 0, unlock: 0,
        path_names: ["Loaded Dice", "Big Rolls"],
        paths: [
            [Up { name: "Weighted", cost: 260, dmg: 16., ..NO }, Up { name: "Heavy Dice", cost: 520, dmg: 25., splash: 10., ..NO }, Up { name: "Snake Eyes", cost: 2400, dmg: 90., ..NO }],
            [Up { name: "Quick Reload", cost: 240, rate: 0.8, ..NO }, Up { name: "Big Dice", cost: 420, splash: 22., ..NO }, Up { name: "Double Six", cost: 2100, multi: 1, rate: 0.85, ..NO }],
        ],
    },
    TowerDef {
        name: "Slot Machine", blurb: "Gold per wave", cost: 520, fire: Fire::Farm, range: 0., cooldown: 0., dmg: 0., splash: 0., slow: 0., income: 70, unlock: 0,
        path_names: ["Bigger Payouts", "Comp Points"],
        paths: [
            [Up { name: "Lucky Reels", cost: 480, income: 40, ..NO }, Up { name: "Hot Machine", cost: 1200, income: 90, ..NO }, Up { name: "Jackpot King", cost: 3800, income: 160, jackpot: 2., ..NO }],
            [Up { name: "Comp Points", cost: 300, xp: 60, ..NO }, Up { name: "Players Club", cost: 850, xp: 150, ..NO }, Up { name: "VIP Suite", cost: 2600, xp: 350, jackpot: 1., ..NO }],
        ],
    },
    TowerDef {
        name: "Cold Deck", blurb: "Slows goblins", cost: 260, fire: Fire::Frost, range: 95., cooldown: 1.1, dmg: 4., splash: 0., slow: 0.35, income: 0, unlock: 0,
        path_names: ["Deep Freeze", "Wide Chill"],
        paths: [
            [Up { name: "Frostbite", cost: 220, dmg: 8., ..NO }, Up { name: "Deep Freeze", cost: 450, slow: 0.15, ..NO }, Up { name: "Absolute Zero", cost: 1900, slow: 0.15, dmg: 30., ..NO }],
            [Up { name: "Chill Zone", cost: 200, range: 25., ..NO }, Up { name: "Fast Freeze", cost: 380, rate: 0.75, ..NO }, Up { name: "Blizzard", cost: 1700, range: 45., rate: 0.75, ..NO }],
        ],
    },
    TowerDef {
        name: "High Roller", blurb: "Long range", cost: 480, fire: Fire::Shot, range: 330., cooldown: 2.1, dmg: 75., splash: 0., slow: 0., income: 0, unlock: 0,
        path_names: ["Big Bets", "Quick Draw"],
        paths: [
            [Up { name: "Raise", cost: 450, dmg: 55., ..NO }, Up { name: "Re-raise", cost: 1100, dmg: 130., ..NO }, Up { name: "All In", cost: 4600, dmg: 420., ..NO }],
            [Up { name: "Steady Aim", cost: 380, rate: 0.75, ..NO }, Up { name: "Scope", cost: 480, range: 220., ..NO }, Up { name: "Rapid Fire", cost: 3900, rate: 0.4, ..NO }],
        ],
    },
    TowerDef {
        name: "Roulette Wheel", blurb: "Area damage", cost: 700, fire: Fire::Pulse, range: 92., cooldown: 1.5, dmg: 32., splash: 0., slow: 0., income: 0, unlock: 0,
        path_names: ["Red Hot", "Spin Cycle"],
        paths: [
            [Up { name: "Red Hot", cost: 650, dmg: 22., ..NO }, Up { name: "Double Zero", cost: 1500, dmg: 45., ..NO }, Up { name: "Wheel of Fate", cost: 5200, dmg: 140., ..NO }],
            [Up { name: "Wide Wheel", cost: 520, range: 26., ..NO }, Up { name: "Spin Faster", cost: 1300, rate: 0.7, ..NO }, Up { name: "Perpetual Spin", cost: 4400, rate: 0.5, ..NO }],
        ],
    },
    TowerDef {
        name: "Lady Luck", blurb: "+25% dmg aura", cost: 400, fire: Fire::Card, range: 130., cooldown: 0.9, dmg: 10., splash: 0., slow: 0., income: 0, unlock: 0,
        path_names: ["Charm", "Fortune"],
        paths: [
            [Up { name: "Wide Charm", cost: 250, range: 20., ..NO }, Up { name: "Lucky Aura", cost: 450, range: 25., ..NO }, Up { name: "Fortune Smiles", cost: 1600, range: 35., dmg: 15., ..NO }],
            [Up { name: "Quick Flip", cost: 220, rate: 0.8, ..NO }, Up { name: "Loaded Deck", cost: 400, dmg: 8., ..NO }, Up { name: "Hot Hand", cost: 1500, rate: 0.6, ..NO }],
        ],
    },
    TowerDef {
        name: "Pit Boss", blurb: "Slows goblins", cost: 350, fire: Fire::Card, range: 120., cooldown: 1.0, dmg: 12., splash: 0., slow: 0., income: 0, unlock: 1,
        path_names: ["Intimidate", "Muscle"],
        paths: [
            [Up { name: "Stare Down", cost: 230, range: 20., ..NO }, Up { name: "Floor Patrol", cost: 420, range: 25., ..NO }, Up { name: "No Way Out", cost: 1500, range: 40., ..NO }],
            [Up { name: "Brass Knuckles", cost: 250, dmg: 10., ..NO }, Up { name: "Bouncer Bulk", cost: 450, dmg: 14., rate: 0.85, ..NO }, Up { name: "Kingpin", cost: 1700, dmg: 40., ..NO }],
        ],
    },
    TowerDef {
        // one big chomp on a long cooldown (`Game` bites instantly instead of throwing a card): ~23 dmg/s vs the Dealer's ~18
        name: "Card Shark", blurb: "Lakes only", cost: 300, fire: Fire::Card, range: 130., cooldown: 2.6, dmg: 60., splash: 0., slow: 0., income: 0, unlock: 0,
        path_names: ["Bigger Bite", "Feeding Frenzy"],
        paths: [
            [Up { name: "Sharp Teeth", cost: 250, dmg: 30., ..NO }, Up { name: "Jaws", cost: 550, dmg: 50., ..NO }, Up { name: "Megalodon", cost: 1700, dmg: 150., ..NO }],
            [Up { name: "Hungry", cost: 220, rate: 0.8, ..NO }, Up { name: "Long Lunge", cost: 400, range: 40., ..NO }, Up { name: "Frenzy", cost: 1600, rate: 0.6, multi: 1, ..NO }],
        ],
    },
    TowerDef {
        name: "Croupier", blurb: "+50% gold", cost: 450, fire: Fire::Card, range: 130., cooldown: 0.9, dmg: 10., splash: 0., slow: 0., income: 0, unlock: 2,
        path_names: ["Big Table", "House Cut"],
        paths: [
            [Up { name: "Long Rake", cost: 250, range: 20., ..NO }, Up { name: "High Stakes Table", cost: 450, range: 25., ..NO }, Up { name: "Grand Casino", cost: 1600, range: 40., ..NO }],
            [Up { name: "Sharp Rake", cost: 240, dmg: 8., ..NO }, Up { name: "Quick Spin", cost: 420, rate: 0.75, ..NO }, Up { name: "House Always Wins", cost: 1600, dmg: 30., ..NO }],
        ],
    },
    TowerDef {
        name: "Oracle", blurb: "Marks goblins", cost: 380, fire: Fire::Card, range: 125., cooldown: 1.0, dmg: 10., splash: 0., slow: 0., income: 0, unlock: 1,
        path_names: ["Prophecy", "Omens"],
        paths: [
            [Up { name: "Far Sight", cost: 230, range: 20., ..NO }, Up { name: "Sacred Smoke", cost: 420, range: 25., ..NO }, Up { name: "Voice of Delphi", cost: 1500, range: 40., ..NO }],
            [Up { name: "Dark Omen", cost: 240, dmg: 8., ..NO }, Up { name: "Quick Reading", cost: 420, rate: 0.75, ..NO }, Up { name: "Doom Foretold", cost: 1600, dmg: 30., ..NO }],
        ],
    },
    TowerDef {
        name: "Jester", blurb: "Distracts", cost: 360, fire: Fire::Card, range: 120., cooldown: 0.8, dmg: 10., splash: 0., slow: 0., income: 0, unlock: 2,
        path_names: ["Pratfalls", "Juggling"],
        paths: [
            [Up { name: "Big Show", cost: 220, range: 20., ..NO }, Up { name: "Royal Court", cost: 420, range: 25., ..NO }, Up { name: "Fool's Gold", cost: 1500, range: 40., ..NO }],
            [Up { name: "Two Balls", cost: 230, multi: 1, ..NO }, Up { name: "Knife Juggling", cost: 430, dmg: 12., ..NO }, Up { name: "Grand Finale", cost: 1600, multi: 2, rate: 0.7, ..NO }],
        ],
    },
    TowerDef {
        name: "Gunslinger", blurb: "Quick draw", cost: 520, fire: Fire::Shot, range: 190., cooldown: 0.9, dmg: 38., splash: 0., slow: 0., income: 0, unlock: 3,
        path_names: ["Sharpshooter", "Six-Shooter"],
        paths: [
            [Up { name: "Steady Hand", cost: 380, dmg: 25., ..NO }, Up { name: "Long Barrel", cost: 520, range: 60., ..NO }, Up { name: "Dead Eye", cost: 2600, dmg: 120., ..NO }],
            [Up { name: "Fan the Hammer", cost: 400, rate: 0.75, ..NO }, Up { name: "Two Guns", cost: 700, multi: 1, ..NO }, Up { name: "Fastest in the West", cost: 2400, rate: 0.5, ..NO }],
        ],
    },
    TowerDef {
        name: "Mobster", blurb: "Tommy gun", cost: 900, fire: Fire::Shot, range: 160., cooldown: 0.35, dmg: 14., splash: 0., slow: 0., income: 0, unlock: 4,
        path_names: ["The Outfit", "Drum Mag"],
        paths: [
            [Up { name: "Heavy Rounds", cost: 600, dmg: 10., ..NO }, Up { name: "Made Man", cost: 1200, dmg: 18., ..NO }, Up { name: "Boss of Chicago", cost: 4200, dmg: 50., ..NO }],
            [Up { name: "Drum Magazine", cost: 650, rate: 0.8, ..NO }, Up { name: "Spray and Pray", cost: 1200, multi: 2, ..NO }, Up { name: "Valentine's Day", cost: 4000, rate: 0.5, ..NO }],
        ],
    },
    TowerDef {
        name: "Showgirl", blurb: "Dazzles", cost: 700, fire: Fire::Card, range: 130., cooldown: 0.8, dmg: 16., splash: 0., slow: 0., income: 0, unlock: 4,
        path_names: ["Spotlight", "Encore"],
        paths: [
            [Up { name: "Feather Fans", cost: 450, range: 20., ..NO }, Up { name: "Big Number", cost: 900, range: 30., ..NO }, Up { name: "Headliner", cost: 3000, range: 45., dmg: 30., ..NO }],
            [Up { name: "High Kicks", cost: 450, rate: 0.8, ..NO }, Up { name: "Sequins", cost: 900, dmg: 16., ..NO }, Up { name: "Standing Ovation", cost: 3200, rate: 0.5, ..NO }],
        ],
    },
    TowerDef {
        name: "Robo-Dealer", blurb: "Speeds towers", cost: 1500, fire: Fire::Card, range: 140., cooldown: 0.4, dmg: 22., splash: 0., slow: 0., income: 0, unlock: 5,
        path_names: ["Network", "Overclock"],
        paths: [
            [Up { name: "Wi-Fi", cost: 900, range: 25., ..NO }, Up { name: "Cloud Sync", cost: 1800, range: 35., ..NO }, Up { name: "Casino Mainframe", cost: 6000, range: 60., ..NO }],
            [Up { name: "Faster Chips", cost: 1000, rate: 0.8, ..NO }, Up { name: "Laser Cards", cost: 2000, dmg: 30., ..NO }, Up { name: "Singularity", cost: 6500, multi: 2, rate: 0.6, ..NO }],
        ],
    },
    TowerDef {
        name: "The Whale", blurb: "Lakes only", cost: 650, fire: Fire::Dice, range: 140., cooldown: 1.6, dmg: 30., splash: 60., slow: 0., income: 0, unlock: 2,
        path_names: ["Deep Pockets", "Make It Rain"],
        paths: [
            [Up { name: "Gold Coins", cost: 420, dmg: 20., ..NO }, Up { name: "Money Bags", cost: 800, dmg: 30., splash: 15., ..NO }, Up { name: "Old Money", cost: 3200, dmg: 110., ..NO }],
            [Up { name: "Big Spender", cost: 400, rate: 0.8, ..NO }, Up { name: "Spray Tip", cost: 750, splash: 25., ..NO }, Up { name: "Make It Rain", cost: 3000, multi: 2, rate: 0.75, ..NO }],
        ],
    },
];

/// Saved runs store the index, so new modes go at the end.
pub const MODES: [&str; 4] = ["First", "Last", "Strong", "Flying first"];

pub struct Stats { pub range: f32, pub cooldown: f32, pub dmg: f32, pub splash: f32, pub slow: f32, pub multi: u32, pub income: i32, pub xp: i32, pub jackpot: f32 }

/// `special` = time left on the sprite's special frame (upgrade "powered up", Slot Machine jackpot).
/// `stun` = seconds left knocked out by a Saboteur (no firing, drawn grey).
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Tower { pub pos: Vec2, pub def: usize, pub tiers: [usize; 2], pub cd: f32, pub anim: f32, pub aim: f32, pub spent: i32, pub mode: usize, pub spin: f32, pub pop: f32, pub special: f32, pub stun: f32 }

pub const POP: f32 = 0.35; // placement/upgrade bounce duration

/// Which sprite frame a tower shows: 0-3 idle loop, 4 charge, 5 fire, 6 recoil, 7 special.
/// The Slot Machine instead plays lever (4) -> spinning (5) -> payout (6) during its end-of-wave payout (`anim` 0.8 -> 0).
pub fn sprite_frame(fire: Fire, anim: f32, cd: f32, special: f32, time: f32) -> usize {
    if special > 0. {
        return 7;
    }
    if fire == Fire::Farm {
        if anim > 0. {
            let e = 0.8 - anim;
            return if e < 0.2 { 4 } else if e < 0.45 { 5 } else { 6 };
        }
    } else if anim > 0.18 {
        return 5;
    } else if anim > 0. {
        return 6;
    } else if cd > 0. && cd < 0.25 {
        return 4; // about to fire (cd only counts down toward a shot while targets are around)
    }
    (time * 4.) as usize % 4
}

impl Tower {
    pub fn new(pos: Vec2, def: usize, spent: i32) -> Self {
        Tower { pos, def, tiers: [0, 0], cd: 0., anim: 0., aim: 0., spent, mode: 0, spin: 0., pop: POP, special: 0., stun: 0. }
    }

    /// Draw scale including the placement bounce.
    pub fn scale(&self) -> f32 {
        1. + 0.28 * (self.pop / POP * PI).sin().max(0.)
    }

    pub fn def(&self) -> &'static TowerDef {
        &TOWERS[self.def]
    }

    pub fn stats(&self, dmg_mul: f32) -> Stats {
        let d = self.def();
        let mut s = Stats { range: d.range, cooldown: d.cooldown, dmg: d.dmg, splash: d.splash, slow: d.slow, multi: 1, income: d.income, xp: 0, jackpot: 0. };
        for p in 0..2 {
            for u in &d.paths[p][..self.tiers[p]] {
                s.dmg += u.dmg;
                s.cooldown *= u.rate;
                s.range += u.range;
                s.splash += u.splash;
                s.slow += u.slow;
                s.multi += u.multi;
                s.income += u.income;
                s.xp += u.xp;
                s.jackpot += u.jackpot;
            }
        }
        s.dmg *= dmg_mul;
        s.slow = s.slow.min(0.8);
        s
    }

    /// BTD-style crosspathing: one path may reach tier 3, the other stops at tier 2.
    pub fn can_upgrade(&self, p: usize) -> bool {
        let (t, o) = (self.tiers[p], self.tiers[1 - p]);
        t < 3 && !(t == 2 && o == 3)
    }
}

/// Slot Machine tower payout roll for a uniform `r` in 0..1. Returns (multiplier, jackpot?).
/// Mean is about 1.5x before jackpot bonuses.
pub fn farm_roll(r: f32, jackpot_bonus: f32) -> (f32, bool) {
    let jp = 0.01 * (1. + jackpot_bonus);
    if r < jp {
        return (20., true);
    }
    let r = (r - jp) / (1. - jp);
    let m = if r < 0.30 { 0.5 } else if r < 0.65 { 1. } else if r < 0.85 { 1.5 } else if r < 0.96 { 3. } else { 5. };
    (m, false)
}

fn pad_color(tiers: usize) -> Color {
    match tiers {
        0..=1 => rgb(168, 162, 152),
        2..=3 => rgb(196, 202, 212),
        _ => rgb(236, 196, 92),
    }
}

fn pips(tiers: [usize; 2], x: f32, y: f32, s: f32) {
    for (path, col) in [(0, GOLD_C), (1, TEAL)] {
        for i in 0..tiers[path] {
            let px = x + if path == 0 { -15. + i as f32 * 5. } else { 5. + i as f32 * 5. } * s;
            draw_circle(px, y + 9. * s, 2.6 * s, INK);
            draw_circle(px, y + 9. * s, 1.7 * s, col);
        }
    }
}

/// Draws a tower centered on its pad at `p`. Also used for shop icons. `frame` picks the sprite frame
/// (see `sprite_frame`); towers without a sprite strip use their procedural drawing.
#[allow(clippy::too_many_arguments)]
/// `gray` = knocked out by a Saboteur.
pub fn draw_tower(def: usize, tiers: [usize; 2], p: Vec2, aim: f32, anim: f32, spin: f32, time: f32, s: f32, frame: usize, gray: bool) {
    let (x, y) = (p.x, p.y);
    let face = if aim.cos() >= 0. { 1. } else { -1. };
    if in_water(def) {
        let tint = if gray { Color::new(0.6, 0.6, 0.65, 0.85) } else { WHITE };
        if !sprites::draw_tower(def, tiers, frame, x, y + 4. * s, 60. * s, aim.cos() < 0., tint) {
            shark(x, y, s, face, anim, time, gray);
        }
        pips(tiers, x, y, s);
        return;
    }
    if !sprites::silhouetted() { // a locked card's silhouette has no pad
        shadow(x + 2., y + 6. * s, 20. * s, 7. * s);
        draw_ellipse(x, y + 3. * s, 19. * s, 10. * s, 0., INK);
        draw_ellipse(x, y + 1. * s, 16.5 * s, 8. * s, 0., shade(pad_color(tiers[0] + tiers[1]), 0.8));
        draw_ellipse(x, y - 1. * s, 16.5 * s, 7.5 * s, 0., pad_color(tiers[0] + tiers[1]));
    }
    let accent = if tiers[0] + tiers[1] >= 4 { rgb(250, 205, 60) } else { CREAM };
    let flip = aim.cos() < 0. && TOWERS[def].fire != Fire::Farm;
    let tint = if gray { Color::new(0.6, 0.6, 0.65, 0.85) } else { WHITE };
    // the High Roller's idle loop keeps his hand up at the monocle (frames 0 and 2 drop it, which looked odd)
    let frame = if def == 4 && (frame == 0 || frame == 2) { 1 } else { frame };
    if sprites::draw_tower(def, tiers, frame, x, y + 3. * s, 60. * s, flip, tint) {
        pips(tiers, x, y, s);
        return;
    }
    if def >= LADY_LUCK {
        staff(def, x, y, s, face, anim, gray);
        pips(tiers, x, y, s);
        return;
    }
    match TOWERS[def].fire {
        Fire::Card => {
            let body = Body { skin: rgb(240, 200, 165), shirt: rgb(185, 45, 60), pants: rgb(50, 45, 58), hat: Hat::Visor, goblin: false };
            let arm = if anim > 0. { -0.2 } else { 0.7 };
            let hand = person(x, y - 1. * s, s * 0.9, face, &body, 0., arm, false);
            draw_line(x - 1. * s, y - 24. * s, x + face * 4. * s, y - 24. * s, 1.6 * s, accent); // bow tie / trim
            for c in 0..=tiers[0].min(3) {
                let off = c as f32 * 2.2 * s;
                panel(hand.x - 2.5 * s + off * face, hand.y - 8. * s - off * 0.5, 6. * s, 8.5 * s, 1.5 * s, CREAM);
                draw_circle(hand.x + 0.5 * s + off * face, hand.y - 3.8 * s - off * 0.5, 1.4 * s, RED_C);
            }
        }
        Fire::Dice => {
            let recoil = anim * 10. * s;
            let (dx, dy) = (aim.cos(), aim.sin() * 0.6);
            let barrel = if tiers[0] >= 2 { rgb(185, 140, 70) } else { rgb(80, 80, 92) };
            let n = if tiers[1] >= 3 { 2 } else { 1 };
            for b in 0..n {
                let off = if n == 2 { (b as f32 - 0.5) * 7. * s } else { 0. };
                let (ox, oy) = (-dy * off, dx * off);
                let base = vec2(x + ox, y - 14. * s + oy);
                stick(base.x, base.y, base.x + dx * (24. * s - recoil), base.y + dy * (24. * s - recoil) - 3. * s, 7. * s, barrel);
            }
            gloss(x, y - 12. * s, 12. * s, rgb(70, 70, 84));
            panel(x - 6. * s, y - 18. * s, 12. * s, 12. * s, 2.5 * s, CREAM);
            for (px, py) in [(-3., -3.), (0., 0.), (3., 3.)] {
                draw_circle(x + px * s, y - 12. * s + py * s, 1.3 * s, RED_C);
            }
            if anim > 0.2 {
                blob(x + dx * 27. * s, y - 17. * s + dy * 27. * s, 5. * s, rgb(250, 220, 120));
            }
        }
        Fire::Farm => {
            let cab = rgb(200, 45, 60);
            panel(x - 13. * s, y - 34. * s, 26. * s, 32. * s, 4. * s, cab);
            panel(x - 14. * s, y - 40. * s, 28. * s, 9. * s, 4. * s, accent);
            for i in 0..4 {
                let on = ((time * 6.) as i32 + i) % 2 == 0;
                draw_circle(x - 9. * s + i as f32 * 6. * s, y - 35.5 * s, 1.5 * s, if on { WHITE } else { rgb(200, 120, 60) });
            }
            for i in 0..3 {
                let rx = x - 10. * s + i as f32 * 7. * s;
                draw_rectangle(rx, y - 27. * s, 6. * s, 9. * s, CREAM);
                let sym = if anim > 0. { ((time * 20.) as usize + i) % 4 } else { (def + i * 2) % 4 };
                draw_circle(rx + 3. * s, y - 22.5 * s, 2. * s, [RED_C, GOLD_C, GREEN_C, rgb(90, 130, 210)][sym]);
            }
            draw_rectangle(x - 9. * s, y - 13. * s, 18. * s, 5. * s, shade(cab, 0.7));
            let lever = if anim > 0. { y - 14. * s } else { y - 32. * s };
            stick(x + 15. * s, y - 18. * s, x + 18. * s, lever, 1.5 * s, rgb(170, 170, 180));
            gloss(x + 18. * s, lever, 3. * s, RED_C);
            if tiers[1] > 0 {
                draw_poly(x, y - 6. * s, 5, 3. * s, -90., GOLD_C);
            }
        }
        Fire::Frost => {
            let ice = rgb(150, 205, 235);
            for i in 0..(1 + tiers[0] + tiers[1]).min(5) {
                let a = i as f32 * TAU / 5. + 0.6;
                draw_poly(x + a.cos() * 11. * s, y - 4. * s + a.sin() * 4. * s, 6, 4. * s, 0., shade(ice, 0.9));
            }
            let bob = (time * 2.).sin() * 2. * s;
            draw_poly(x, y - 14. * s, 6, 12.5 * s, 90., INK);
            draw_poly(x, y - 14. * s, 6, 10. * s, 90., ice);
            draw_poly(x - 2. * s, y - 16. * s, 6, 5. * s, 90., rgb(215, 240, 252));
            panel(x - 6. * s, y - 42. * s + bob, 12. * s, 16. * s, 2. * s, CREAM);
            let (fx, fy) = (x, y - 34. * s + bob);
            for k in 0..3 {
                let a = k as f32 * PI / 3.;
                draw_line(fx - a.cos() * 5. * s, fy - a.sin() * 5. * s, fx + a.cos() * 5. * s, fy + a.sin() * 5. * s, 1.5 * s, rgb(70, 140, 200));
            }
        }
        Fire::Shot => {
            let body = Body { skin: rgb(240, 200, 165), shirt: rgb(45, 42, 55), pants: rgb(35, 32, 42), hat: Hat::TopHat, goblin: false };
            // arm angle so the rifle points at the target on either facing
            let arm = (aim.sin() * 0.6).atan2(aim.cos().abs());
            let hand = person(x, y - 1. * s, s * 0.9, face, &body, 0., arm, false);
            draw_line(x + face * 1. * s, y - 25. * s, x + face * 1. * s, y - 18. * s, 1.6 * s, accent);
            let d = vec2(face * arm.cos(), arm.sin());
            let (back, tip) = (hand - d * 8. * s, hand + d * 24. * s);
            stick(back.x, back.y, tip.x, tip.y, 2. * s, rgb(60, 50, 45));
            stick(back.x, back.y, hand.x, hand.y, 3.2 * s, rgb(150, 100, 60));
            draw_line(hand.x + d.x * 8. * s, hand.y + d.y * 8. * s - 3. * s, hand.x + d.x * 14. * s, hand.y + d.y * 14. * s - 3. * s, 2. * s, INK); // scope
            if anim > 0.2 {
                draw_circle(tip.x + d.x * 4. * s, tip.y + d.y * 4. * s, 7. * s, Color::new(1., 0.85, 0.4, 0.45));
                blob(tip.x + d.x * 4. * s, tip.y + d.y * 4. * s, 3.5 * s, rgb(255, 230, 140));
            }
        }
        Fire::Pulse => {
            // round sticker-style wheel on a stand (no painted art yet)
            let mut f = Fig::new(x, y, 1., s);
            f.cap((0., 2.), (0., 12.), 5., rgb(120, 85, 60));
            f.cap((-12., 2.), (12., 2.), 3., rgb(120, 85, 60));
            let (cy, r) = (20., 17.);
            let ell = |a: f32, k: f32| (a.cos() * r * k, cy + a.sin() * r * k * 0.55);
            let rim: Vec<(f32, f32)> = (0..16).map(|i| ell(i as f32 * TAU / 16., 1.15)).collect();
            f.poly(&rim, rgb(150, 100, 65));
            for i in 0..12 {
                let a = spin * 3. + i as f32 * TAU / 12.;
                let c = if i % 6 == 0 { GREEN_C } else if i % 2 == 0 { RED_C } else { rgb(50, 42, 55) };
                f.poly(&[(0., cy), ell(a, 1.), ell(a + TAU / 12., 1.)], c);
            }
            f.dot(0., cy, 4.5, accent);
            let ba = -spin * 5.;
            let (bx, by) = ell(ba, 0.8);
            f.dot(bx, by, 2., WHITE);
            f.draw(0., 1., gray);
        }
    }
    pips(tiers, x, y, s);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_upgrade_says_what_it_does() {
        for t in TOWERS.iter() {
            for u in t.paths.iter().flatten() {
                assert!(!u.describe().is_empty(), "{} / {} has no effect to describe", t.name, u.name);
            }
        }
        let u = Up { dmg: 20., rate: 0.8, ..NO };
        assert_eq!(u.describe(), "+20 damage, fires 25% faster");
    }

    #[test]
    fn crosspath_rule() {
        let mut t = Tower::new(Vec2::ZERO, 0, 0);
        t.tiers = [3, 2];
        assert!(!t.can_upgrade(0) && !t.can_upgrade(1));
        t.tiers = [2, 2];
        assert!(t.can_upgrade(0) && t.can_upgrade(1));
        t.tiers = [3, 1];
        assert!(t.can_upgrade(1));
    }

    #[test]
    fn upgrades_stack() {
        let mut t = Tower::new(Vec2::ZERO, 0, 0);
        let base = t.stats(1.);
        t.tiers = [3, 0];
        let up = t.stats(1.);
        assert_eq!(up.multi, 5);
        assert!(up.dmg > base.dmg);
    }

    #[test]
    fn farm_roll_mean_and_jackpot() {
        let n = 100_000;
        let mean: f32 = (0..n).map(|i| farm_roll(i as f32 / n as f32, 0.).0).sum::<f32>() / n as f32;
        assert!((1.4..1.8).contains(&mean), "mean {mean}");
        assert!(farm_roll(0.0, 0.).1);
        assert!(farm_roll(0.025, 2.).1 && !farm_roll(0.025, 0.).1);
    }
}

/// The casino staff towers as round sticker figures (no painted art yet).
fn staff(def: usize, x: f32, y: f32, s: f32, dir: f32, anim: f32, gray: bool) {
    let mut f = Fig::new(x, y + 1., dir, s * 0.95);
    let up = if anim > 0. { 6. } else { 0. };
    let skin = rgb(232, 168, 120);
    let wood = rgb(140, 100, 65);
    let c = match def {
        LADY_LUCK => rgb(60, 170, 100),
        PIT_BOSS => rgb(45, 45, 60),
        CARD_SHARK => rgb(60, 90, 170),
        CROUPIER => rgb(170, 40, 50),
        ORACLE => rgb(235, 230, 215),
        JESTER => rgb(200, 60, 140),
        GUNSLINGER => rgb(150, 110, 70),
        MOBSTER => rgb(70, 70, 85),
        SHOWGIRL => rgb(240, 120, 170),
        _ => rgb(190, 200, 215),
    };
    f.cap((-4., 16.), (-4., 3.), 3.6, mix(c, INK, 0.45));
    f.cap((4., 16.), (4., 3.), 3.6, mix(c, INK, 0.45));
    if def == LADY_LUCK || def == SHOWGIRL || def == ORACLE {
        let hair = match def { LADY_LUCK => rgb(245, 200, 90), SHOWGIRL => rgb(150, 50, 40), _ => rgb(60, 40, 30) };
        f.cap((-8., 50.), (-11., 30.), 5., hair); // long hair
        f.poly(&[(-12., 8.), (12., 8.), (6., 30.), (-6., 30.)], c); // dress / robe
    } else if def == ROBO_DEALER {
        f.cap((0., 18.), (0., 30.), 10., c);
        f.dot(0., 24., 3.5, rgb(80, 230, 255)); // chest light
    } else {
        f.cap((0., 18.), (0., 29.), 9., c);
    }
    f.dot(2., 43., 9.5, skin);
    f.cap((7.5, 41.5), (7.5, 43.9), 1.3, INK);
    let hand = (14., 32. + up);
    match def {
        LADY_LUCK => {
            f.cap((-6., 51.), (8., 51.), 4., rgb(245, 200, 90));
            f.cap((1., 28.), hand, 3., skin);
            for (dx, dy) in [(0., 4.), (4., 0.), (0., -4.), (-4., 0.)] {
                f.dot(hand.0 + 3. + dx, hand.1 + 6. + dy, 3., rgb(80, 190, 100)); // four-leaf clover
            }
        }
        PIT_BOSS => {
            f.cap((-5., 24.), (5., 24.), 1.6, WHITE);
            f.poly(&[(-8., 51.), (10., 51.), (8., 64.), (-6., 64.)], INK); // top hat
            f.cap((-11., 51.), (13., 51.), 1.8, INK);
            f.cap((3., 44.), (11., 44.), 2.2, INK); // shades
            f.cap((10., 38.), (16., 37.), 1.4, rgb(150, 100, 60)); // cigar
            f.cap((1., 28.), hand, 3.3, c);
        }
        CARD_SHARK => {
            f.poly(&[(-8., 49.), (12., 49.), (20., 46.), (10., 53.), (-6., 53.)], rgb(70, 170, 110)); // dealer visor
            f.cap((1., 28.), hand, 3.3, c);
            for i in 0..3 {
                let a = i as f32 * 0.35 - 0.35;
                let (cx, cy) = (hand.0 + 4. + a * 6., hand.1 + 6.);
                f.poly(&[(cx - 3., cy - 4.), (cx + 3., cy - 4.), (cx + 3. + a * 3., cy + 5.), (cx - 3. + a * 3., cy + 5.)], CREAM);
            }
        }
        ORACLE => {
            f.cap((-8., 50.), (8., 52.), 3., rgb(240, 200, 80)); // laurel band
            f.cap((1., 28.), hand, 3.3, skin);
            f.dot(hand.0 + 2., hand.1 + 5., 5., rgb(160, 120, 220)); // smoking bowl of visions
            f.dot(hand.0 + 4., hand.1 + 13., 3., Color::new(0.85, 0.8, 0.95, 0.8));
        }
        JESTER => {
            f.poly(&[(-8., 49.), (12., 49.), (18., 60.), (6., 53.), (2., 62.), (-4., 53.), (-14., 58.)], rgb(240, 200, 60)); // fool's cap
            f.dot(18., 60., 2.4, rgb(200, 60, 140));
            f.dot(-14., 58., 2.4, rgb(200, 60, 140));
            f.cap((1., 28.), hand, 3.3, c);
            for (i, col) in [RED_C, GOLD_C, rgb(80, 170, 230)].into_iter().enumerate() {
                f.dot(hand.0 + i as f32 * 5. - 3., hand.1 + 9. + (i % 2) as f32 * 5., 2.6, col); // juggling balls
            }
        }
        GUNSLINGER => {
            f.cap((-12., 50.), (15., 50.), 2., rgb(90, 60, 40)); // cowboy hat
            f.poly(&[(-6., 50.), (9., 50.), (7., 59.), (-4., 59.)], rgb(90, 60, 40));
            f.cap((-6., 29.), (6., 27.), 1.4, RED_C); // bandana
            f.cap((1., 28.), (hand.0, hand.1 - 4.), 3.3, c);
            f.cap((hand.0, hand.1 - 4.), (hand.0 + 10., hand.1 - 2.), 2., rgb(93, 88, 100)); // revolver
        }
        MOBSTER => {
            f.cap((-12., 51.), (15., 51.), 2., rgb(70, 60, 50)); // fedora
            f.poly(&[(-7., 51.), (10., 51.), (8., 59.), (-5., 59.)], rgb(70, 60, 50));
            f.cap((1., 28.), (hand.0 - 2., hand.1 - 6.), 3.3, c);
            f.cap((hand.0 - 6., hand.1 - 6.), (hand.0 + 14., hand.1 - 4.), 2., rgb(93, 88, 100)); // tommy gun
            f.dot(hand.0 + 2., hand.1 - 9., 3.5, rgb(93, 88, 100));
        }
        SHOWGIRL => {
            for (dx, col) in [(-4., rgb(240, 120, 170)), (0., rgb(255, 230, 120)), (4., rgb(120, 200, 240))] {
                f.cap((dx, 52.), (dx * 2.5, 64.), 1.8, col); // feather headdress
            }
            f.cap((1., 28.), hand, 3., skin);
            f.poly(&[(hand.0, hand.1), (hand.0 + 10., hand.1 + 10.), (hand.0 + 12., hand.1 - 2.)], rgb(240, 120, 170)); // fan
        }
        ROBO_DEALER => {
            f.cap((-4., 52.), (-6., 60.), 1., rgb(140, 150, 165)); // antenna
            f.dot(-6., 61., 2., rgb(80, 230, 255));
            f.cap((4., 43.), (10., 43.), 2.2, rgb(80, 230, 255)); // visor eye
            f.cap((1., 28.), hand, 3.3, c);
            f.poly(&[(hand.0, hand.1 + 2.), (hand.0 + 6., hand.1 + 2.), (hand.0 + 6., hand.1 + 11.), (hand.0, hand.1 + 11.)], rgb(80, 230, 255)); // hologram card
        }
        _ => {
            f.cap((-4., 31.), (6., 31.), 2., INK); // bow tie
            f.dot(1., 31., 2., RED_C);
            f.cap((-7., 50.), (9., 51.), 3.6, rgb(60, 40, 30)); // slick hair
            f.cap((1., 28.), hand, 3.3, c);
            f.cap((hand.0 - 4., hand.1 - 4.), (hand.0 + 22., hand.1 + 8.), 1.2, wood); // croupier's rake
            f.cap((hand.0 + 20., hand.1 + 3.), (hand.0 + 22., hand.1 + 12.), 1.8, wood);
        }
    }
    f.draw(0., 1., gray);
}

/// The Card Shark: a real shark in a lake, fin up, a playing card in its teeth.
fn shark(x: f32, y: f32, s: f32, dir: f32, anim: f32, t: f32, gray: bool) {
    for k in 0..2 {
        let r = ((t * 0.7 + k as f32 * 0.5) % 1.) * 14. + 14.;
        draw_ellipse_lines(x, y + 2., r * s, r * 0.45 * s, 0., 1.5, Color::new(1., 1., 1., 0.5 * (1. - (r - 14.) / 14.)));
    }
    let bob = (t * 2.).sin() * 1.5;
    let bite = if anim > 0. { 4. } else { 0. };
    let grey = rgb(110, 130, 150);
    let mut f = Fig::new(x, y + 2., dir, s);
    f.poly(&[(-14., 2. + bob), (-4., 2. + bob), (-12., 22. + bob)], grey); // dorsal fin
    f.cap((-6., 4. + bob), (12., 6. + bob), 8., grey); // head out of the water
    f.cap((0., 2. + bob), (16., 3. + bob), 3.5, rgb(235, 235, 230)); // white belly
    f.dot(10., 10. + bob, 1.6, INK);
    for i in 0..3 {
        let tx = 8. + i as f32 * 4.;
        f.poly(&[(tx, 4. + bob), (tx + 2., 4. + bob), (tx + 1., 1.5 + bob - bite * 0.2)], WHITE); // teeth
    }
    f.poly(&[(17. + bite, 1. + bob), (24. + bite, 2. + bob), (23. + bite, 11. + bob), (16. + bite, 10. + bob)], CREAM); // card
    f.dot(20. + bite, 6. + bob, 1.6, RED_C);
    f.draw(0., 1., gray);
}
