//! One run on one map: endless waves, marching troops, placed towers, shop, HUD.
use crate::casino::{Casino, Prize};
use crate::prof;
use crate::sfx::{self, Sfx};
use crate::gfx::*;
use crate::heroes::{self, HeroKind, HEROES};
use crate::maps::{draw_prop, Biome, Prop, PropKind, Track, MAPS, ROAD_W};
use crate::save::{chips_for, Boosts, Save};
use crate::sprites;
use crate::towers::{self, draw_tower, farm_roll, sprite_frame, Fire, Tower, CARD_SHARK, CROUPIER, GUNSLINGER, JESTER, LADY_LUCK, MOBSTER, MODES, ORACLE, PIT_BOSS, POP, ROBO_DEALER, SHOWGIRL, TOWERS};
use crate::unlocks::{self, Feat, Item, Life, UNLOCKS};
use crate::units::{draw_fallen, draw_figure, horde_rider_scale, Kind, Look, Shot, BATTERING_RAM, BAT_RIDER, BOMB_LEGEND, HORDE_RIDER, KINDS, LEGEND, SABOTEUR, THIEF, TROLL, TROLL_BOSS, WARCHIEF};
use macroquad::camera::Camera;
use macroquad::prelude::*;
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

mod checkpoint;
mod tutorial;

const GOLD_ICON: Vec2 = Vec2::new(30., 500.);

/// Same projection as macroquad's default screen camera, nudged by an offset for screen shake.
struct ShakeCam(Vec2);
impl Camera for ShakeCam {
    fn viewport(&self) -> Option<(i32, i32, i32, i32)> {
        ScreenCam(self.0).viewport()
    }
    fn matrix(&self) -> Mat4 {
        Mat4::orthographic_rh_gl(self.0.x, W + self.0.x, H + self.0.y, self.0.y, -1., 1.)
    }
    fn depth_enabled(&self) -> bool {
        false
    }
    fn render_pass(&self) -> Option<RenderPass> {
        None
    }
}

pub const AGES: [&str; 6] = ["Stone Age", "Bronze Age", "Medieval", "Gunpowder", "Modern", "Future"];
const LAST_AGE: usize = AGES.len() - 1;
// total XP per era, tuned so a typical run evolves around waves 10, 20, 30-35, 50 and 75 (XP ~ bounty earned)
const EVOLVE_XP: [i32; 5] = [1_200, 9_000, 40_000, 175_000, 1_100_000];
const HEALTH_MUL: f32 = 0.7; // both armies and their bases have 30% less health
const BATTLE_PACE: f32 = 2.; // the new 1x matches the old 2x pace
const CASINO_HP: [f32; 6] = [600., 900., 1300., 1900., 2700., 4000.];
const GAP: f32 = 4.;
const FIG: f32 = 1.05; // battlefield figure scale (troops read well next to towers)
/// Troops (not goblins, which share `KINDS`) get this (hp, damage) boost so they compete with towers.
const TROOP_BUFF: (f32, f32) = (2.25, 1.85);
/// Veteran scaling: troops grow with the wave at a fraction of the goblins' health curve, so they stay useful within an era.
fn troop_scale(wave: u32) -> f32 {
    hp_scale(wave).powf(TROOP_GROWTH)
}
const TROOP_GROWTH: f32 = 0.45;
const LEAK_MUL: f32 = 5.; // one-time casino damage = goblin attack damage x this
const GAMBLE_SLOW: f32 = 0.75; // battle speed while a spin or hand is in progress
const WAVE_BREAK: f32 = 10.;
const FIRST_BREAK: f32 = 25.;
const AGE_WAVES: u32 = 12; // goblins evolve every 12 waves
/// 1-6 buy, place or send whatever card is in that spot on the open shop tab.
const NUM_KEYS: [KeyCode; 6] = [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4, KeyCode::Key5, KeyCode::Key6];

/// An era's troop indices in shop order: cheapest first.
fn troop_order(age: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..KINDS[age].len()).collect();
    order.sort_by_key(|&i| KINDS[age][i].cost);
    order
}

/// Tower indices in shop order (user-chosen): Card Dealer, Dice Cannon, Card Shark, Lady Luck, Cold Deck, Pit Boss,
/// Roulette Wheel, High Roller, Slot Machine, Oracle, Croupier, Showgirl, Jester, Whale, Gunslinger, Mobster, Robo-Dealer.
fn tower_order() -> Vec<usize> {
    vec![0, 1, CARD_SHARK, LADY_LUCK, 3, PIT_BOSS, 5, 4, 2, ORACLE, CROUPIER, SHOWGIRL, JESTER, towers::WHALE, GUNSLINGER, MOBSTER, ROBO_DEALER]
}

/// Compact number for tight labels: 9500, 41k, 175k, 1.1M.
fn short_num(n: i32) -> String {
    match n {
        ..10_000 => n.to_string(),
        ..1_000_000 => format!("{}k", n / 1000),
        _ => format!("{:.1}M", n as f32 / 1e6),
    }
}

pub fn goblin_age(wave: u32) -> usize {
    ((wave.max(1) - 1) / AGE_WAVES).min(LAST_AGE as u32) as usize
}

/// Endless difficulty curve: goblin health compounds per wave (tuned with the `sim` balance bot).
pub const HP_GROWTH: f32 = 1.13;
pub fn hp_scale(wave: u32) -> f32 {
    HP_GROWTH.powi(wave.max(1) as i32 - 1)
}

/// Gold for killing goblin `k` on wave `w`. Tied to goblin health, not troop prices,
/// so making troops pricier doesn't also make goblins pay more.
pub fn bounty(base_hp: f32, w: u32, boss: bool) -> i32 {
    let boss = if boss { BOSS_BOUNTY } else { 1. };
    ((base_hp * BOUNTY_PER_HP * (1. + BOUNTY_GROWTH * w as f32) * boss) as i32).max(1)
}
// Bosses: 20% more health and 25% more damage than they had (user request: they were too weak). Their gold
// stays at `BOSS_BOUNTY`.
pub const BOSS_HP: f32 = 4.8; // boss health multiplier
pub const BOSS_BOUNTY: f32 = 4.; // boss gold (and XP) multiplier
const BOSS_DMG: f32 = 2.5;
pub const BOUNTY_PER_HP: f32 = 0.13;
pub const BOUNTY_GROWTH: f32 = 0.01;
pub const CLEAR_BONUS: (i32, i32) = (25, 4); // wave-clear gold = .0 + .1 * wave

pub const THIEF_WAVE: u32 = 8; // first wave with Thieves
pub const SABOTEUR_WAVE: u32 = 14; // first wave with Saboteurs
const CAMP_HP: f32 = 400.; // goblin camp health in the Stone Age at wave 1
const STUN_TIME: f32 = 5.; // seconds a Saboteur knocks a tower out
const SABOTAGE_RANGE: f32 = 130.;
const SHELF: usize = 3; // prize shelf slots
const TOWER_GAP: f32 = 30.; // closest two towers can stand (centre to centre)
const LEGEND_BOOST: (f32, f32) = (1.5, 1.75); // a legend's (health, damage) next to this era's heavy troop
const QUEUE_MAX: usize = 6; // troops waiting to train
const TRAIN_TIME: [f32; 6] = [1.0, 1.6, 3.0, 1.8, 2.2, 4.0]; // seconds to train each role in the Stone Age (ranged, melee, cavalry, fire, flyer, tank)

/// Seconds to train a troop: every era after the Stone Age adds one (user request).
fn train_time(era: usize, slot: usize) -> f32 {
    TRAIN_TIME[slot] + era as f32
}

const DRAG_HINT_WAVES: u32 = 3; // the drag-to-reorder tip shows for the first few breaks, then players know

/// One shop card plus its gap. On a phone the shop has the whole bottom strip (the casino folds into a strip on
/// the right), so cards are twice as wide and their bigger text fits.
fn card_step() -> f32 {
    if phone() { 190. } else { 96. }
}

/// The shop's scrolling card row (Towers, Legends): six cards.
fn card_row() -> Rect {
    Rect::new(10., 520., 6. * card_step() + 2., 190.)
}

/// Card `slot` in the row, scrolled by `scroll` (the Troops tab uses it unscrolled).
fn card_rect(slot: usize, scroll: f32) -> Rect {
    if !phone() && scroll < 0. {
        return Rect::new(14. + slot as f32 * 103., 528., 98., 176.); // desktop troop cards: a little wider, no scrolling
    }
    Rect::new(card_row().x + 4. + slot as f32 * card_step() - scroll.max(0.), 528., card_step() - 4., 176.)
}

/// The shop's tabs (Troops, Towers, Legends) and the XP / Evolve bar beside them.
fn shop_tab(i: usize) -> Rect {
    if phone() { Rect::new(214. + i as f32 * 126., 484., 120., 32.) } else { Rect::new(214. + i as f32 * 87., 486., 83., 28.) }
}

fn evolve_rect() -> Rect {
    if phone() { Rect::new(604., 484., 300., 32.) } else { Rect::new(476., 486., 154., 28.) }
}

/// The arrow at the end of the card row.
fn page_rect() -> Rect {
    let row = card_row();
    Rect::new(row.right() + 4., 528., if phone() { 44. } else { 38. }, 176.)
}
const BURN_TIME: f32 = 3.; // seconds a fire troop's hit keeps burning (its damage per second, again)
/// Wave codes for the goblin-only creatures (0-2 are the goblin age's mirrored troops).
pub const THIEF_K: usize = 6;
pub const SABOTEUR_K: usize = 7;
pub const BAT_K: usize = 8;
pub const TROLL_K: usize = 9;
pub const WARCHIEF_K: usize = 10;
pub const RAM_K: usize = 11;
const RAM_HIT: f32 = 5.; // a Battering Ram hits the casino door this many times as hard
const RALLY_R: f32 = 110.; // a Warchief rallies goblins this close along the road
const RALLY: f32 = 1.3; // ... making them this much faster and harder-hitting

/// Goblin-only creatures (goblins don't mirror the player's fire troops, flyers or tanks):
/// (wave code, kind, first wave, one more every N waves, most per wave, first-appearance warning).
pub static UNIQUES: [(usize, &Kind, u32, u32, usize, &str); 6] = [
    (THIEF_K, &THIEF, THIEF_WAVE, 3, 6, "Immune to towers! Only troops can stop them."),
    (BAT_K, &BAT_RIDER, 15, 4, 4, "Fly over your troops! Only towers, flyers and ranged troops can hit them."),
    (SABOTEUR_K, &SABOTEUR, SABOTEUR_WAVE, 5, 4, "Knock nearby towers out for 5s. Kill them fast!"),
    (TROLL_K, &TROLL, 20, 5, 3, "Huge and slow. Soaks up an enormous beating."),
    (WARCHIEF_K, &WARCHIEF, 26, 8, 2, "Rallies nearby goblins: faster and harder-hitting. Kill it first!"),
    (RAM_K, &BATTERING_RAM, 30, 6, 2, "Smashes the casino door for 5x damage. Stop it before it gets there!"),
];
const CANCEL_BACK: f32 = 0.8; // part of the price refunded when an order is cancelled
const DOGFIGHT: f32 = 46.; // two flyers this close stop and fight
const CHASE: f32 = 1.6; // our flyers speed up to catch an enemy flyer (goblin ones are a little faster than them)
const FLYBY: f32 = 40.; // our flyers go this far past the first and last goblin before turning round
const CAMP_FRONT: f32 = 30.; // troops stop this far before the camp door
const RUSH_R: f32 = 160.; // a short-range troop second in line pushes past the ranged one ahead when it's this close to the front
const CAMP_REACH: f32 = 220.; // camp archers hit troops this close
const SIEGE_TIME: f32 = 30.; // seconds troops get to smash the camp after a wave
const CHARGE: f32 = 3.; // troops run this much faster with nothing in their way during a siege
const METEOR_R: f32 = 95.;
const METEOR_FLIGHT: f32 = 0.65;
const METEOR_IMPACT: f32 = 1.35;

/// How many of goblin-only creature `u` (a row of `UNIQUES`) come in wave `w`.
fn unique_count(u: &(usize, &Kind, u32, u32, usize, &str), w: u32) -> usize {
    if w < u.2 { 0 } else { (1 + ((w - u.2) / u.3) as usize).min(u.4) }
}

/// `BTB_RECORD` gameplay clips for ads: (map name, our age, wave, VIP sent).
pub const CLIPS: [(&str, usize, u32, HeroKind); 5] = [
    ("Coyote Switch", 0, 6, HeroKind::Otzi),
    ("Blossom Arches", 2, 22, HeroKind::Genghis),
    ("Maple Rows", 3, 33, HeroKind::Napoleon),
    ("Amethyst Coils", 4, 46, HeroKind::Roosevelt),
    ("Frostbite Zigzag", 5, 66, HeroKind::Nova),
];
pub const CLIP_FRAMES: u32 = 240; // 8 seconds at 30 fps

/// Special rounds (user request, like BTD's all-camo rounds): two waves in every ten made almost entirely of one
/// goblin type, announced in the break before. (round, warning title, what's coming, earliest wave)
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Special { Heist, Sabotage, AirRaid, Stampede, TrollMarch, Siege }
const SPECIALS: [(Special, &str, &str, u32); 6] = [
    (Special::Heist, "HEIST", "Next wave is all Thieves. Only troops can stop them!", 13),
    (Special::Stampede, "STAMPEDE", "Next wave is twice as many goblins at half health.", 13),
    (Special::Sabotage, "SABOTAGE", "Next wave is mostly Saboteurs. Spread your towers out!", 17),
    (Special::AirRaid, "AIR RAID", "Next wave is all Bat Riders. Towers and ranged troops hit them.", 17),
    (Special::TrollMarch, "TROLL MARCH", "Next wave is all Trolls.", 23),
    (Special::Siege, "SIEGE", "Next wave is Battering Rams and Trolls. Guard the door!", 33),
];

fn special_wave(w: u32) -> bool {
    w >= 13 && (w % 10 == 3 || w % 10 == 7) // never a boss wave
}

/// Wave `w`'s special round, if it is one: the open types take turns, never the same twice in a row.
pub fn special_round(w: u32) -> Option<Special> {
    if !special_wave(w) {
        return None;
    }
    let open: Vec<Special> = SPECIALS.iter().filter(|s| s.3 <= w).map(|s| s.0).collect();
    let n = (13..w).filter(|&p| special_wave(p)).count();
    let prev = (13..w).rev().find(|&p| special_wave(p)).and_then(special_round);
    let pick = open[n % open.len()];
    Some(if Some(pick) == prev { open[(n + 1) % open.len()] } else { pick })
}

/// A special round's goblins: mostly the one type, with a few basic goblins in the Heist and Sabotage.
fn special_plan(s: Special, n: usize, mut r: impl FnMut() -> f32) -> Vec<(usize, bool)> {
    let (main, cover): (Vec<usize>, usize) = match s {
        Special::Heist => (vec![THIEF_K; n / 3], n / 6),
        Special::Sabotage => (vec![SABOTEUR_K; n / 3], n / 3),
        Special::AirRaid => (vec![BAT_K; n / 2], 0),
        Special::Stampede => (vec![], 2 * n), // `spawn_enemy` halves their health
        Special::TrollMarch => (vec![TROLL_K; n / 5], 0),
        Special::Siege => ([vec![RAM_K; n / 10], vec![TROLL_K; n / 6]].concat(), 0),
    };
    let mut q: Vec<(usize, bool)> = vec![(0, false); cover];
    for k in main {
        let at = (r() * q.len() as f32) as usize;
        q.insert(at.min(q.len()), (k, false));
    }
    q
}

/// Wave composition as (kind index, boss?), in spawn order. Kind 0-2 = the goblin age's troops,
/// the `*_K` codes = goblin-only creatures (`UNIQUES`).
pub fn wave_plan(w: u32, mut r: impl FnMut() -> f32) -> Vec<(usize, bool)> {
    let n = 6 + (w as f32 * 1.4) as usize;
    if let Some(s) = special_round(w) {
        return special_plan(s, n, r);
    }
    let heavy = (w as f32 - 3.).max(0.) * 0.014; // no heavies in the opening waves
    let heavy = heavy.min(0.3);
    let mid = (0.2 + w as f32 * 0.015).min(0.45);
    let mut q: Vec<(usize, bool)> = (0..n)
        .map(|_| {
            let x = r();
            (if x < heavy { 2 } else if x < heavy + mid { 1 } else { 0 }, false)
        })
        .collect();
    let extras: Vec<usize> = UNIQUES.iter().flat_map(|u| std::iter::repeat(u.0).take(unique_count(u, w))).collect();
    for k in extras {
        let at = (r() * q.len() as f32) as usize;
        q.insert(at.min(q.len()), (k, false));
    }
    if w % 10 == 0 {
        q.push((if w >= 20 { TROLL_K } else { 2 }, true)); // from wave 20 a Troll Boss leads the boss waves
    }
    q
}

/// How much tougher this goblin age is than the Stone Age (scales the special goblins).
fn era_mul(age: usize) -> f32 {
    KINDS[age][1].hp / KINDS[0][1].hp
}

#[derive(Serialize, Deserialize)]
pub struct Fighter {
    pub id: u32,
    #[serde(with = "checkpoint::unit_kind")]
    pub kind: &'static Kind,
    pub x: f32, // distance along the road from the casino door
    pub hp: f32,
    pub max_hp: f32,
    pub dmg: f32,
    pub speed: f32,
    pub size: f32,
    pub cd: f32,
    pub anim: f32,
    pub flash: f32,
    pub moving: bool,
    pub slow: f32,
    pub slow_t: f32,
    pub boss: bool,
    pub ability: f32, // Saboteur: seconds until it can knock out another tower
    pub legend: Option<HeroKind>,
    #[serde(default)] // runs saved before fire troops existed
    pub burn_t: f32,   // seconds left burning
    #[serde(default)]
    pub burn_dps: f32,
    #[serde(default)]
    pub rallied: bool, // near a Warchief: faster and harder-hitting
    #[serde(default)]
    pub charge_t: f32, // Horde rider's opening gallop effect
    #[serde(default)]
    pub power_t: f32, // time left in a replacement VIP's special pose
    pub foe: Option<u32>, // the enemy flyer this flyer is after, or (for a goblin) held up by (`dogfights`)
    #[serde(default)]
    pub back: bool, // one of our flyers on its way back towards the casino (`patrol`)
}

impl Fighter {
    pub fn new(id: u32, kind: &'static Kind, x: f32) -> Self {
        Fighter {
            id, kind, x, hp: kind.hp, max_hp: kind.hp, dmg: kind.dmg, speed: kind.speed, size: kind.size, cd: 0., anim: 0., flash: 0.,
            moving: true, slow: 0., slow_t: 0., boss: false, ability: 2., legend: None, burn_t: 0., burn_dps: 0., rallied: false, charge_t: 0., foe: None, back: false, power_t: 0.,
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Target { Id(u32) }

pub struct Attack { pub from: f32, pub to: f32, pub dmg: f32, pub kind: &'static Kind, pub target: Target }

/// Moves one army along the lane. `dir` is +1 for troops (marching away from the casino), -1 for goblins.
/// Army order is spawn order, so army[i-1] is always directly ahead of army[i].
/// Flyers break the queue: they pass over everything, bomb what's below them, block nobody, and only
/// ranged attackers can hit them. Two flyers in a dogfight (`Fighter::foe`) hover and hit each other instead.
pub fn step_side(army: &mut [Fighter], foes: &[Fighter], dir: f32, dt: f32, out: &mut Vec<Attack>) {
    step_line(army, foes, dir, dt, None, out);
}

/// `step_side`, with ground troop `i` not marching past `hold[i]` (a distance along the road).
fn step_line(army: &mut [Fighter], foes: &[Fighter], dir: f32, dt: f32, hold: Option<&[f32]>, out: &mut Vec<Attack>) {
    // the front of the enemy's ground line: whoever stands nearest, as troops can push past each other (`rush`)
    let edge = |e: &Fighter| (e.x - dir * e.size) * dir;
    let foe = foes.iter().filter(|e| !e.kind.look.flies()).min_by(|a, b| edge(a).total_cmp(&edge(b)));
    for i in 0..army.len() {
        let flies = army[i].kind.look.flies();
        let back_ahead = (0..i).rev().map(|j| &army[j]).find(|a| !a.kind.look.flies() && a.x * dir >= army[i].x * dir).map(|a| a.x - dir * a.size);
        // a shooter right behind the front unit can always fire past it, however big it is (user request: nobody
        // behind a Field Artillery or Mech Walker could); smaller bodies already leave enough range
        let mut ahead = army[..i].iter().filter(|a| !a.kind.look.flies());
        let past = match (ahead.next(), ahead.next()) {
            (Some(a), None) => 2. * a.size + GAP + 12.,
            _ => 0.,
        };
        let f = &mut army[i];
        let front = f.x + dir * f.size;
        let gap = match back_ahead {
            Some(b) if !flies => (b - front) * dir,
            _ => f32::INFINITY,
        };
        let reach = |e: &Fighter| ((e.x - dir * e.size) - front) * dir;
        let rival = f.foe.and_then(|id| foes.iter().find(|e| e.id == id)).filter(|e| (e.x - f.x).abs() <= DOGFIGHT);
        let locked = rival.is_some();
        let target = if locked {
            rival
        } else if flies {
            foes.iter().filter(|e| (e.x - f.x).abs() <= f.kind.range + e.size).min_by(|a, b| (a.x - f.x).abs().total_cmp(&(b.x - f.x).abs()))
        } else if f.kind.shot == Shot::Melee {
            foe.filter(|e| reach(e) <= f.kind.range)
        } else {
            foe.filter(|e| reach(e) <= f.kind.range.max(past)).or_else(|| foes.iter().find(|e| e.kind.look.flies() && reach(e).abs() <= f.kind.range))
        }
        .map(|e| (Target::Id(e.id), e.x));
        f.cd -= dt;
        f.anim = (f.anim - dt).max(0.);
        f.flash = (f.flash - dt).max(0.);
        f.slow_t -= dt;
        let to_hold = hold.filter(|_| !flies).map_or(f32::INFINITY, |h| (h[i] - f.x) * dir); // flyers ignore it
        let room = (gap - GAP).min(to_hold);
        f.moving = flies || (target.is_none() && room > 0.01);
        let rally = if f.rallied { RALLY } else { 1. };
        if f.moving && !locked {
            let slow = if f.slow_t > 0. { 1. - f.slow } else { 1. };
            // close the gap at most: behind a slower unit, walk at its pace instead of stop-starting every frame
            f.x += dir * (f.speed * slow * rally * dt).min(room);
        }
        if let Some((target, tx)) = target {
            if f.cd <= 0. {
                f.cd = f.kind.cooldown;
                f.anim = 0.3;
                out.push(Attack { from: front, to: tx, dmg: f.dmg * rally, kind: f.kind, target });
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
enum PLook { Rock, Arrow, Javelin, Boulder, Bullet, Shell, Laser, Plasma, Card, Dice, Fire, Bomb, AtomBomb, LegendBomb }

#[derive(Serialize, Deserialize)]
struct Proj { pos: Vec2, vel: Vec2, t: f32, grav: f32, look: PLook, target: Target, dmg: f32, splash: f32, spin: f32, tower: bool } // tower shots can't hurt Thieves
struct Pop { pos: Vec2, t: f32, color: Color }
struct FloatText { pos: Vec2, text: String, t: f32, color: Color, size: f32 }
struct Ring { pos: Vec2, r: f32, t: f32, color: Color }
struct Blast { pos: Vec2, t: f32 }
#[derive(Serialize, Deserialize)]
struct Meteor { at: Vec2, t: f32, dmg: f32, hit: bool }
struct Tracer { a: Vec2, b: Vec2, t: f32 }
struct FlyCoin { from: Vec2, t: f32 }
struct Spark { pos: Vec2, vel: Vec2, t: f32 }
struct Mote { pos: Vec2, vel: Vec2, spin: f32, color: Color }
struct Corpse { kind: &'static Kind, pos: Vec2, enemy: bool, left: bool, boss: bool, t: f32, legend: Option<HeroKind> }

fn ballistic(from: Vec2, to: Vec2, t: f32, grav: f32) -> Vec2 {
    let d = to - from;
    vec2(d.x / t, (d.y - 0.5 * grav * t * t) / t)
}

pub enum Exit { Stay, Menu, Restart }

fn tower_desc(i: usize) -> &'static str {
    match i {
        0 => "Flicks playing cards at the goblin in front. Cheap, quick and dependable.",
        1 => "Lobs heavy dice over long distances, hitting every goblin near the impact.",
        2 => "Never attacks. Pays gold every wave. Casino heat boosts its payouts and jackpots.",
        3 => "A freezing pulse that slows every goblin in range.",
        4 => "A long-range sharpshooter that lands huge single hits.",
        5 => "Spins out a golden shockwave that hits everything around it.",
        LADY_LUCK => "Flicks lucky cards. Towers in her range hit 25% harder.",
        ORACLE => "Foresees their doom: goblins in her range take 20% more damage.",
        JESTER => "Juggles and japes: goblins in his range attack 30% slower.",
        GUNSLINGER => "Fast, hard-hitting revolver shots from long range.",
        MOBSTER => "A tommy gun that sprays bullets at three goblins at once.",
        SHOWGIRL => "Dazzles the crowd: goblins in her range deal 30% less damage.",
        ROBO_DEALER => "Networks the casino: towers in its range fire 20% faster.",
        16 => "A high-rolling whale that lives in lakes and throws splashing showers of coins.",
        PIT_BOSS => "Deals cards and glares. Goblins in his range walk 30% slower.",
        CARD_SHARK => "A real shark: lives only in lakes. Lunges for one huge chomp every few seconds, great on big goblins. Towers in its range can see and hit Thieves.",
        _ => "Rakes in the chips. Goblins killed in his range pay +50% gold.",
    }
}

fn troop_desc(look: Look) -> &'static str {
    match look {
        Look::Slinger => "Cheap ranged caveman who pelts goblins with rocks from behind the line.",
        Look::Caveman => "Sturdy brawler who holds the front line with a big club.",
        Look::DinoRider => "Shock cavalry on a raptor: fast, and hits hard.",
        Look::Spear => "Throws javelins from range. Cheap and effective.",
        Look::Hoplite => "Shield-and-spear wall that soaks up punishment.",
        Look::Chariot => "Charging chariot that hits hard and moves fast.",
        Look::HordeRider => "Khan's fast mounted archer. Light armour, quick arrows and a charging entrance.",
        Look::Archer => "Steady ranged damage from a longbow.",
        Look::Knight => "Armored swordsman who anchors the front line.",
        Look::Catapult => "Slow siege engine. Its boulders splash a whole group.",
        Look::Musketeer => "Big single shots from long range, with a slow reload.",
        Look::Swashbuckler => "Fast, tough cutlass fighter for the front line.",
        Look::Cannon => "Rolling cannon whose shells splash crowds.",
        Look::Gunner => "Rapid-fire rifleman with great sustained damage.",
        Look::Riot => "Huge health pool behind a riot shield.",
        Look::Tank => "A rolling fortress with massive health. Holds the line and batters the camp.",
        Look::Artillery => "Long-range field gun whose shells splash crowds.",
        Look::Firestarter => "Hurls flaming torches. Goblins burn, and the fire catches their neighbours.",
        Look::Naphtha => "Slings pots of naphtha that burst into flames on a crowd.",
        Look::Wizard => "Casts fireballs that set goblins alight, and sometimes chain lightning that slows them.",
        Look::FireLancer => "An early gunpowder fire lance: a short blast of flame that burns a pack.",
        Look::Flamethrower => "Sprays fire into the front of the pack. Burning spreads.",
        Look::PlasmaTrooper => "Plasma bolts that ignite whatever they hit.",
        Look::Pterodactyl => "Drops rocks on goblins and stops enemy flyers. Melee can't reach it.",
        Look::Griffin => "Soars over the line to strike the goblins at the back.",
        Look::Wyvern => "A soldier on a war kite who drops firepots on the back of the wave and the camp.",
        Look::Balloon => "Drifts over the battle dropping bombs. Fragile but untouchable by melee.",
        Look::Biplane => "Strafes the whole wave from above, ending at the camp.",
        Look::Jetpack => "Jets over the front line to bomb the goblins behind it.",
        Look::Mammoth => "A walking wall. Huge health, little damage, and it batters the camp.",
        Look::Elephant => "An armoured war elephant that soaks hits for the troops behind it.",
        Look::Ram => "A knight on a horse in full plate: shrugs off hits and tramples the camp.",
        Look::WarWagon => "An armoured war wagon that holds the road like a fortress.",
        Look::Titan => "A towering walker with colossal armour. Guards the line and breaks the camp.",
        Look::Trooper => "Laser trooper firing a stream of bolts.",
        Look::CyberKnight => "Energy-sword duelist with enormous melee damage.",
        Look::Mech => "Walking mech with a plasma cannon that splashes crowds.",
        Look::Thief => "Sneaky goblin that towers can't hit. Only troops stop it.",
        Look::Saboteur => "Bomb-tossing goblin that knocks towers out for 5 seconds.",
        Look::Troll => "A huge, slow troll that soaks up an enormous beating.",
        Look::TrollBoss => "An armoured troll that leads the boss waves.",
        Look::BatRider => "Flies over your troops straight at the casino. Towers and ranged troops can hit it.",
        Look::Warchief => "Rallies the goblins around it: they move and hit 30% harder.",
        Look::BatteringRam => "A slow, armoured ram that hits the casino door 5 times as hard.",
    }
}

/// A padlock over a locked card's silhouette, and the unlock's name where the price goes (the (i) says how).
fn locked_overlay(r: Rect, y: f32, name: &str) {
    let cx = r.x + r.w / 2.;
    if !sprites::draw_icon(sprites::Key::Lock, vec2(cx, y + 86.), 40., WHITE) {
        draw_circle_lines(cx, y + 80., 8., 3., CREAM);
        panel(cx - 11., y + 80., 22., 18., 3., GOLD_C);
    }
    text_c("Unlock with", cx, y + 146., 13., DARK);
    text_c(name, cx, y + 164., (15. * ((r.w - 8.) / text_w(name, 15.)).min(1.)).floor(), rgb(150, 30, 50));
}

/// Shelf icon for a casino prize.
fn prize_icon(p: Prize, c: Vec2, t: f32) {
    match p {
        Prize::Power(kind) => {
            draw_circle(c.x, c.y, 18. + (t * 4.).sin(), alpha(GOLD_C, 0.35));
            if !sprites::draw_legend(kind, c.x, c.y + 19., 40., false, sprites::Pose::Idle, WHITE) {
                heroes::draw(kind, vec2(c.x, c.y + 17.), 1., 0., 0.55, false);
            }
        }
        Prize::Meteor => {
            for k in 0..3 {
                let o = vec2(-9. - k as f32 * 5., -9. - k as f32 * 5.);
                draw_circle(c.x + o.x * 0.6, c.y + o.y * 0.6, 7. - k as f32 * 1.8, Color::new(1., 0.6 - k as f32 * 0.15, 0.2, 0.7));
            }
            gloss(c.x + 3., c.y + 3., 11. + (t * 8.).sin(), rgb(120, 90, 80));
            draw_circle(c.x + 6., c.y + 1., 2.5, rgb(80, 60, 55));
        }
        _ => {
            gloss(c.x, c.y, 15., GOLD_C);
            draw_triangle(vec2(c.x, c.y - 10.), vec2(c.x - 9., c.y + 1.), vec2(c.x + 9., c.y + 1.), DARK);
            draw_rectangle(c.x - 4., c.y, 8., 9., DARK);
        }
    }
}

/// Countdown ring + spark over a tower a Saboteur knocked out.
fn stun_badge(p: Vec2, left: f32, t: f32) {
    let c = p - vec2(0., 62.);
    draw_circle(c.x, c.y, 11., Color::new(0.1, 0.05, 0.08, 0.8));
    let frac = left / STUN_TIME;
    let n = 24;
    for i in 0..(n as f32 * frac) as i32 {
        let a = -std::f32::consts::FRAC_PI_2 + i as f32 / n as f32 * TAU;
        draw_circle(c.x + a.cos() * 9., c.y + a.sin() * 9., 1.6, rgb(255, 170, 70));
    }
    title_c(&format!("{}", left.ceil() as i32), c.x, c.y + 5., 14., CREAM);
    if (t * 6.) as i32 % 2 == 0 {
        draw_line(p.x - 8., p.y - 40., p.x - 2., p.y - 46., 2., rgb(255, 220, 120));
        draw_line(p.x + 6., p.y - 36., p.x + 11., p.y - 42., 2., rgb(255, 220, 120));
    }
}

/// The little (i) badge on shop cards.
fn info_badge(c: Vec2, active: bool) {
    blob(c.x, c.y, 10., if active { GOLD_C } else { DARK });
    title_c("i", c.x, c.y + 6., 17., if active { DARK } else { CREAM });
}

/// Tooltip above a shop card with wrapped description and unlock requirement
fn info_tooltip(card: Rect, title: &str, desc: &str, stats: &str) {
    let w = (title_w(title, 20.) + 30.).max(title_w(stats, 16.) + 30.).clamp(280., 420.);
    let titles = wrap_title(title, w - 28., 20.);
    let lines = wrap(desc, w - 28., 15.);
    let stats_lines = wrap_title(stats, w - 28., 16.);
    let (title_leading, leading, stats_leading) = if phone() { (28., 22., 24.) } else { (24., 18., 20.) };
    let desc_y = 46. + titles.len().saturating_sub(1) as f32 * title_leading;
    let stats_y = desc_y + lines.len() as f32 * leading + 8.;
    let h = stats_y + stats_lines.len().saturating_sub(1) as f32 * stats_leading + 14.;
    let x = (card.x + card.w / 2. - w / 2.).clamp(8., W - w - 8.);
    let y = (card.y - h - 10.).max(HUD_BOTTOM + 10.);
    rrect(x + 3., y + 5., w, h, 12., Color::new(0., 0., 0., 0.35));
    panel(x, y, w, h, 12., CREAM);
    for (k, line) in titles.iter().enumerate() {
        title_at(line, x + 14., y + 26. + k as f32 * title_leading, 20., DARK);
    }
    for (k, l) in lines.iter().enumerate() {
        text_at(l, x + 14., y + desc_y + k as f32 * leading, 15., rgb(110, 80, 90));
    }
    for (k, line) in stats_lines.iter().enumerate() {
        title_at(line, x + 14., y + stats_y + k as f32 * stats_leading, 16., rgb(190, 120, 20));
    }
    draw_triangle(vec2(card.x + card.w / 2. - 8., y + h), vec2(card.x + card.w / 2. + 8., y + h), vec2(card.x + card.w / 2., y + h + 8.), CREAM);
}

#[derive(PartialEq, Clone, Copy, Serialize, Deserialize)]
enum ShopTab { Troops, Towers, Heroes }

#[derive(Serialize, Deserialize)]
#[serde(default = "Game::checkpoint_defaults")]
pub struct Game {
    pub map: usize,
    #[serde(skip)]
    track: Track,
    b: Boosts,
    gold: i32,
    xp: i32,
    age: usize,
    hp: f32,
    time: f32,
    kills: u32,
    wave: u32,
    wave_live: bool,
    queue: Vec<(usize, bool)>,
    spawn_t: f32,
    spawn_gap: f32,
    break_t: f32,
    units: Vec<Fighter>,
    enemies: Vec<Fighter>,
    towers: Vec<Tower>,
    projs: Vec<Proj>,
    meteors: Vec<Meteor>,
    #[serde(skip)]
    pops: Vec<Pop>,
    #[serde(skip)]
    texts: Vec<FloatText>,
    #[serde(skip)]
    rings: Vec<Ring>,
    #[serde(skip)]
    blasts: Vec<Blast>,
    #[serde(skip)]
    tracers: Vec<Tracer>,
    next_id: u32,
    casino: Casino,
    tab: ShopTab,
    #[serde(skip)]
    placing: Option<usize>,
    #[serde(skip)]
    selected: Option<usize>,
    #[serde(default)]
    health_rebalanced: bool, // saved health already uses HEALTH_MUL
    speed: u8,
    fast_forward: bool, // legacy 10x saves reopen at the new 5x maximum
    #[serde(skip)]
    paused: bool,
    #[serde(skip)]
    over: Option<(i64, bool)>, // (chips earned, cashed out?)
    #[serde(skip)]
    best_before: u32,
    #[serde(skip)]
    info: Option<(ShopTab, usize)>, // pinned shop-card tooltip (tap the (i) badge)
    prizes: Vec<Prize>, // casino prize shelf (upgrades, meteors, royal flushes)
    #[serde(skip)]
    aiming: bool,       // a meteor is waiting for a spot on the road
    training: Vec<(usize, usize, i32)>, // queued troops: (era, slot, gold paid)
    train_t: f32,
    horde_queue: Vec<(usize, f32)>, // summoned rider's era and seconds until its entrance
    camp_hp: f32,
    camp_max: f32,
    camp_cd: f32,          // camp archers' reload
    camp_anim: f32,        // seconds left on the archer's throwing frame
    siege: Option<f32>,    // after a wave: seconds left to smash the camp
    retreat: bool,         // troops pulled back to the casino door
    #[serde(with = "checkpoint::legends")]
    legends: [u8; HEROES.len()], // legends won at the casino and not yet sent (index into `HEROES`)
    spell: Option<(HeroKind, f32)>, // a legend's power that is running, and its seconds left
    auto_start: bool,           // player option: waves start themselves after a short break
    #[serde(skip)]
    ask_deploy: Option<usize>,  // a legend just won: deploy it now, or keep it in the Legends tab?
    #[serde(skip)]
    legend_order: Vec<usize>,   // the Legends tab's cards, owned first (`sort_legends`)
    #[serde(skip)]
    tutorial: Option<usize>, // the first-run tutorial's current step (`tutorial.rs`)
    #[serde(skip)]
    tour_t: f32, // seconds on the current tutorial step (its pointer demo runs on this)
    #[serde(skip)]
    tour_guided: bool, // a first-time player: the tutorial ends by walking them through buying a troop and a tower
    art_for: Option<(usize, usize, u32)>, // (our age, goblin age, legends owned) the loaded art was planned for
    #[serde(skip)]
    drag: Option<u32>,          // id of a troop being dragged to a new spot in the line (between rounds)
    new_hero: bool,             // a legend was unlocked since the Legends tab was last opened
    #[serde(default)]
    feats: unlocks::Run, // this run's progress towards the permanent unlocks
    #[serde(skip)]
    unlocked: std::collections::BTreeSet<String>, // permanent unlocks (a copy of the save's)
    #[serde(skip)]
    life: [u64; unlocks::LIVES], // lifetime counts (a copy of the save's)
    #[serde(default)]
    vip_points: i64, // earned by betting (the gold wagered), spent summoning VIPs
    #[serde(default)]
    summons: u32, // VIPs summoned with points this run (each costs more)
    #[serde(skip)]
    toasts: Vec<(String, String, f32)>, // "NEW TOWER UNLOCKED" banners: (title, line, seconds shown)
    #[serde(skip)]
    scroll: f32, // how far the Towers / Legends card row is scrolled, in pixels (it eases towards `scroll_to`)
    #[serde(skip)]
    scroll_to: f32,
    #[serde(skip)]
    swipe: Option<(Vec2, f32, bool)>, // a press on the card row: (where, scroll then, has it become a sideways swipe)
    #[serde(skip)]
    tap: Option<usize>, // a legend card pressed: it's sent on release, unless the press turned into a swipe
    clock: f32, // real time, keeps ambience moving while paused
    #[serde(skip)]
    coins: Vec<FlyCoin>,
    #[serde(skip)]
    sparks: Vec<Spark>,
    #[serde(skip)]
    motes: Vec<Mote>,
    #[serde(skip)]
    corpses: Vec<Corpse>,
    #[serde(skip)]
    save_timer: f32,
    shake: f32,
    hurt: f32,
    gold_pulse: f32,
    banner: f32,
}

impl Game {
    pub fn new(map: usize, save: &Save) -> Self {
        let b = save.boosts();
        Game {
            map, track: Track::new(&MAPS[map], map as u64 + 1), b, gold: b.start_gold, xp: 0, age: 0, hp: CASINO_HP[0] * b.hp_mul * HEALTH_MUL, time: 0.,
            kills: 0, wave: 0, wave_live: false, queue: vec![], spawn_t: 0., spawn_gap: 1., break_t: FIRST_BREAK, units: vec![], enemies: vec![],
            towers: vec![], projs: vec![], meteors: vec![], pops: vec![], texts: vec![], rings: vec![], blasts: vec![], tracers: vec![], next_id: 0, casino: Casino::new(), horde_queue: vec![],
            tab: ShopTab::Towers, placing: None, selected: None, health_rebalanced: true, speed: 1, fast_forward: false, paused: false, over: None, best_before: save.best[map], info: None, prizes: vec![], aiming: false,
            training: vec![], train_t: 0., camp_hp: CAMP_HP * HEALTH_MUL, camp_max: CAMP_HP * HEALTH_MUL, camp_cd: 0., camp_anim: 0., siege: None, retreat: true, legends: [0; HEROES.len()], spell: None, ask_deploy: None, legend_order: (0..HEROES.len()).collect(), tutorial: None, tour_t: 0., tour_guided: false, art_for: None, drag: None, auto_start: false, new_hero: false, feats: unlocks::Run::default(), unlocked: save.unlocked.clone(), life: save.life, vip_points: 0, summons: 0, toasts: vec![], scroll: 0., scroll_to: 0., swipe: None, tap: None,
            clock: 0., coins: vec![], sparks: vec![], motes: vec![], corpses: vec![], shake: 0., hurt: 0., gold_pulse: 0., banner: 0.,
            save_timer: 0.,
        }
    }

    fn spark(&mut self, pos: Vec2, n: usize) {
        for _ in 0..n {
            let a = rand::gen_range(0., TAU);
            let v = rand::gen_range(60., 160.);
            self.sparks.push(Spark { pos, vel: vec2(a.cos() * v, a.sin() * v - 40.), t: rand::gen_range(0.15, 0.3) });
        }
    }

    /// Ambient particles, fly-to-counter coins and screen effects, on real (unscaled) time.
    fn tick_fx(&mut self, dt: f32) {
        self.clock += dt;
        self.shake = (self.shake - dt).max(0.);
        self.hurt = (self.hurt - dt).max(0.);
        self.gold_pulse = (self.gold_pulse - dt).max(0.);
        self.banner = (self.banner - dt).max(0.);
        let mut arrived = 0;
        self.coins.retain_mut(|c| {
            c.t += dt * 1.5;
            if c.t >= 1. { arrived += 1; false } else { true }
        });
        if arrived > 0 {
            self.gold_pulse = 0.18;
        }
        self.sparks.retain_mut(|s| {
            s.t -= dt;
            s.vel.y += 400. * dt;
            s.pos += s.vel * dt;
            s.t > 0.
        });
        if self.motes.len() < 70 && rand::gen_range(0., 1.) < dt * 9. {
            let m = match self.track.biome {
                Biome::Casino => Mote { pos: vec2(rand::gen_range(0., W), -10.), vel: vec2(0., 45.), spin: rand::gen_range(0., TAU), color: GOLD_C },
                Biome::Forest => {
                    let c = [rgb(205, 150, 70), rgb(150, 180, 80), rgb(220, 110, 60)][rand::gen_range(0, 3)];
                    Mote { pos: vec2(rand::gen_range(-100., W), -10.), vel: vec2(rand::gen_range(15., 35.), rand::gen_range(25., 45.)), spin: rand::gen_range(0., TAU), color: c }
                }
                Biome::Desert => Mote { pos: vec2(-10., rand::gen_range(60., FIELD_H)), vel: vec2(rand::gen_range(50., 90.), rand::gen_range(-6., 6.)), spin: 0., color: rgb(245, 225, 180) },
                Biome::Arctic => Mote { pos: vec2(rand::gen_range(-60., W), -10.), vel: vec2(rand::gen_range(-8., 14.), rand::gen_range(30., 55.)), spin: 0., color: WHITE },
            };
            self.motes.push(m);
        }
        let t = self.clock;
        self.motes.retain_mut(|m| {
            m.pos += (m.vel + vec2((t * 2. + m.spin).sin() * 12., 0.)) * dt;
            m.spin += dt * 3.;
            m.pos.y < FIELD_H + 10. && m.pos.x < W + 20.
        });
    }

    fn max_hp(&self) -> f32 {
        CASINO_HP[self.age] * self.b.hp_mul * HEALTH_MUL * if self.led_by(HeroKind::Nova) { 1.25 } else { 1. }
    }

    fn price(&self, cost: i32) -> i32 {
        (cost as f32 * self.b.discount).round() as i32
    }

    /// Troop prices with Mansa Musa's discount.
    fn troop_price(&self, cost: i32) -> i32 {
        let k = if self.led_by(HeroKind::MansaMusa) { 0.8 } else { 1. };
        (self.price(cost) as f32 * k).round() as i32
    }

    fn say(&mut self, pos: Vec2, text: String, color: Color, size: f32) {
        self.texts.push(FloatText { pos, text, t: 1.2, color, size });
    }

    // ---------- economy ----------

    /// Pays for a troop and queues it; it walks out once trained.
    fn buy_troop(&mut self, i: usize) {
        let cost = self.troop_price(KINDS[self.age][i].cost);
        if self.has(Item::Role(i)) && self.gold >= cost && self.training.len() < QUEUE_MAX {
            self.gold -= cost;
            self.training.push((self.age, i, cost));
            sfx::play(Sfx::Buy);
        } else {
            sfx::play(Sfx::Deny);
        }
    }

    /// Takes order `i` out of the queue for most of its gold back. The next one starts from scratch.
    fn cancel_order(&mut self, i: usize) {
        if i < self.training.len() {
            let (_, _, paid) = self.training.remove(i);
            self.gold += (paid as f32 * CANCEL_BACK) as i32;
            if i == 0 {
                self.train_t = 0.;
            }
        }
    }

    fn train(&mut self, dt: f32) {
        let Some(&(era, slot, _)) = self.training.first() else {
            self.train_t = 0.;
            return;
        };
        self.train_t += dt * if self.led_by(HeroKind::Lincoln) { 1. / 0.7 } else { 1. };
        if self.train_t >= train_time(era, slot) {
            self.train_t = 0.;
            self.training.remove(0);
            self.feats.troops += 1;
            self.spawn_troop(era, slot);
            sfx::play(sfx::troop_voice(KINDS[era][slot].look)); // a troop speaks up when it finishes training
        }
    }

    fn spawn_troop(&mut self, era: usize, i: usize) {
        let k = &KINDS[era][i];
        self.spawn_kind(k, 1., 1.);
    }

    fn spawn_kind(&mut self, k: &'static Kind, hp_ratio: f32, dmg_ratio: f32) {
        {
            self.next_id += 1;
            let mut f = Fighter::new(self.next_id, k, 0.);
            let vet = troop_scale(self.wave);
            let melee = k.shot == Shot::Melee;
            let explosive = matches!(k.shot, Shot::Boulder | Shot::Shell | Shot::Bomb | Shot::Plasma);
            // (legend, applies to this troop, health, damage, speed)
            let boosts = [
                (HeroKind::Gilgamesh, true, 1.2, 1., 1.),
                (HeroKind::Amanirenas, true, 1.1, 1.1, 1.),
                (HeroKind::Dealer9, true, 1.3, 1., 1.),
                (HeroKind::Musashi, melee, 1.25, 1., 1.),
                (HeroKind::Joan, true, 1., 1.2, 1.),
                (HeroKind::Luna, true, 1., 1.25, 1.),
                (HeroKind::Leonidas, melee, 1., 1.3, 1.),
                (HeroKind::Napoleon, !melee, 1., 1.25, 1.),
                (HeroKind::RobinHood, !melee, 1., 1.2, 1.),
                (HeroKind::Oppenheimer, explosive, 1., 1.25, 1.),
                (HeroKind::Genghis, true, 1., 1.1, 1.2),
                (HeroKind::Roosevelt, true, 1., 1., 1.25),
            ];
            let (mut hp_k, mut dmg_k, mut speed_k) = (1., 1., 1.);
            for (hero, applies, hp, dmg, speed) in boosts {
                if applies && self.led_by(hero) {
                    (hp_k, dmg_k, speed_k) = (hp_k * hp, dmg_k * dmg, speed_k * speed);
                }
            }
            f.max_hp *= self.b.troop_mul * TROOP_BUFF.0 * vet * hp_k * hp_ratio * HEALTH_MUL;
            f.hp = f.max_hp;
            f.dmg *= self.b.troop_mul * TROOP_BUFF.1 * vet * dmg_k * dmg_ratio;
            f.speed *= speed_k;
            if k.look == Look::HordeRider {
                f.charge_t = 1.2;
            }
            self.units.push(f);
        }
    }

    /// Riders enter one at a time so the power reads as a charging column
    fn update_horde(&mut self, dt: f32) {
        let mut i = 0;
        while i < self.horde_queue.len() {
            self.horde_queue[i].1 -= dt;
            if self.horde_queue[i].1 <= 0. {
                let (era, _) = self.horde_queue.remove(i);
                let (hp, dmg) = horde_rider_scale(era);
                self.spawn_kind(&HORDE_RIDER, hp, dmg);
                self.rings.push(Ring { pos: self.track.start(), r: 22., t: 0.35, color: rgb(195, 160, 95) });
            } else {
                i += 1;
            }
        }
    }

    /// Health a heavy goblin of the current wave has; prize blasts scale with it.
    fn heavy_hp(&self) -> f32 {
        KINDS[goblin_age(self.wave)][2].hp * hp_scale(self.wave) * MAPS[self.map].hp_mul
    }

    fn award(&mut self, p: Prize) {
        let door = self.track.start() + vec2(60., -60.);
        match p {
            Prize::Squad => (0..3).for_each(|_| self.spawn_troop(self.age, 0)),
            _ if self.prizes.len() >= SHELF => {
                self.gold += 150 + 20 * self.wave as i32; // shelf full: cash it in
            }
            _ => self.prizes.push(p),
        }
        self.say(door, p.name().into(), GOLD_C, 26.);
    }

    /// Uses shelf slot `i`: meteors start aiming, a royal flush blasts every goblin, upgrades wait for a tower popup.
    fn use_prize(&mut self, i: usize) {
        match self.prizes[i] {
            Prize::Power(k) => {
                self.prizes.remove(i);
                self.legend_power(k, self.track.start() + vec2(70., -10.));
            }
            Prize::Meteor => {
                self.aiming = !self.aiming;
                self.placing = None;
            }
            _ => self.say(vec2(W / 2., 150.), "Tap a tower: your next upgrade is free".into(), CREAM, 22.),
        }
    }

    fn meteor(&mut self, at: Vec2) {
        sfx::play(Sfx::Whoosh);
        if let Some(i) = self.prizes.iter().position(|&p| p == Prize::Meteor) {
            self.prizes.remove(i);
        }
        self.aiming = false;
        self.meteors.push(Meteor { at, t: 0., dmg: self.heavy_hp() * 2., hit: false });
    }

    /// Resolve damage once, on contact, with the existing meteor radius and strength
    fn update_meteors(&mut self, dt: f32) {
        let mut impacts = vec![];
        self.meteors.retain_mut(|m| {
            m.t += dt;
            if !m.hit && m.t >= METEOR_FLIGHT {
                m.hit = true;
                impacts.push((m.at, m.dmg));
            }
            m.t < METEOR_FLIGHT + METEOR_IMPACT
        });
        for (at, dmg) in impacts {
            self.meteor_impact(at, dmg);
        }
    }

    fn meteor_impact(&mut self, at: Vec2, dmg: f32) {
        sfx::play(Sfx::Boom);
        let ids: Vec<u32> = self.enemies.iter().filter(|e| self.track.pos(e.x).distance(at) <= METEOR_R + e.size).map(|e| e.id).collect();
        for id in ids {
            self.damage(Target::Id(id), dmg);
        }
        self.rings.push(Ring { pos: at, r: METEOR_R, t: 0.5, color: rgb(255, 140, 60) });
        self.rings.push(Ring { pos: at, r: METEOR_R * 0.5, t: 0.35, color: rgb(255, 220, 120) });
        self.spark(at, 24);
        self.shake = 0.45;
    }

    fn queue_rect(i: usize) -> Rect {
        Rect::new(14. + i as f32 * 46., FIELD_H - 56., 42., 44.)
    }

    /// Troops in training (bottom-left of the field, first on the left) and the Pull back button.
    /// A click on an order cancels it. Returns true while the mouse is over them.
    fn troop_queue(&mut self, m: Vec2, live: bool) -> bool {
        let pressed = live && is_mouse_button_pressed(MouseButton::Left);
        let mut over = false;
        let mut cancel = None;
        for i in 0..self.training.len() {
            let r = Self::queue_rect(i);
            let (era, slot, paid) = self.training[i];
            let hot = r.contains(m);
            over |= hot;
            rrect(r.x, r.y, r.w, r.h, 9., Color::new(0.1, 0.03, 0.06, 0.78));
            draw_rectangle_lines(r.x, r.y, r.w, r.h, 2., if hot { RED_C } else { alpha(CREAM, 0.4) });
            draw_figure(&KINDS[era][slot], r.x + r.w / 2., r.y + r.h - 8., 0.5, false, false, 0., 0., false, false);
            if i == 0 {
                let f = (self.train_t / train_time(era, slot)).min(1.);
                rrect(r.x + 4., r.y + r.h - 7., (r.w - 8.) * f, 4., 2., rgb(90, 200, 140));
            }
            if hot {
                let tip = format!("Cancel: +{} gold back", (paid as f32 * CANCEL_BACK) as i32);
                let w = text_w(&tip, 15.) + 20.;
                rrect(r.x, r.y - 32., w, 26., 8., Color::new(0.1, 0.03, 0.06, 0.85));
                text_at(&tip, r.x + 10., r.y - 14., 15., CREAM);
                if pressed {
                    cancel = Some(i);
                }
            }
        }
        if !self.training.is_empty() {
            text_at(&format!("Training {}/{QUEUE_MAX}", self.training.len()), 16., FIELD_H - 62., 14., CREAM);
        }
        if let Some(i) = cancel {
            self.cancel_order(i);
        }
        // pull back from storming the camp (troops can't march out between rounds: they wait for the next wave)
        if !self.wave_live && !self.retreat && !self.units.is_empty() {
            let x = 14. + self.training.len().max(1) as f32 * 46. + 6.;
            let r = Rect::new(x, FIELD_H - 50., 150., 30.);
            if button(r, "Pull back (Z)", live, m, RED_C, CREAM, 15.) {
                self.toggle_retreat();
            }
            over |= r.contains(m);
        }
        over
    }

    fn shelf_rect(i: usize) -> Rect {
        Rect::new(W - 16. - (SHELF - i) as f32 * 54., FIELD_H - 60., 48., 48.)
    }

    /// Prize shelf in the field's bottom-right corner. Returns true while the mouse is over a filled slot.
    fn prize_shelf(&mut self, m: Vec2, live: bool) -> bool {
        let pressed = live && is_mouse_button_pressed(MouseButton::Left);
        let mut used = None;
        // only won prizes show: a plain black square each (empty slots stay hidden)
        for i in 0..self.prizes.len().min(SHELF) {
            let r = Self::shelf_rect(i);
            let over = r.contains(m);
            draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0., 0., 0., 0.8));
            let p = self.prizes[i];
            let lit = over || (p == Prize::Meteor && self.aiming);
            draw_rectangle_lines(r.x, r.y, r.w, r.h, 2., if lit { GOLD_C } else { alpha(GOLD_C, 0.5) });
            prize_icon(p, r.center(), self.clock);
            if over {
                let tip = match p {
                    Prize::Meteor => "Meteor: tap, then tap the road".to_string(),
                    Prize::Power(k) => format!("Tap to use {}'s ability: {}", k.about().name, k.about().power),
                    _ => "Free upgrade: open any tower".to_string(),
                };
                let w = text_w(&tip, 15.) + 20.;
                rrect(r.right() - w, r.y - 34., w, 26., 8., Color::new(0.1, 0.03, 0.06, 0.85));
                text_at(&tip, r.right() - w + 10., r.y - 16., 15., CREAM);
            }
            if pressed && over {
                used = Some(i);
            }
        }
        if let Some(i) = used {
            self.use_prize(i);
        }
        (0..self.prizes.len()).any(|i| Self::shelf_rect(i).contains(m))
    }

    fn choose_tower(&mut self, i: usize) {
        if self.has(Item::Tower(i)) { // unlocked towers ignore eras (user request)
            self.placing = if self.placing == Some(i) { None } else { Some(i) };
            self.selected = None;
        }
    }

    fn evolve(&mut self) {
        if self.age < LAST_AGE && self.xp >= EVOLVE_XP[self.age] {
            let old = self.max_hp();
            self.age += 1;
            self.hp += self.max_hp() - old;
            let p = self.track.start() - vec2(-60., 120.);
            self.say(p, format!("Evolved to {}!", AGES[self.age]), rgb(130, 215, 235), 30.);
            sfx::play(Sfx::Evolve);
            self.shake = 0.35;
            for k in 0..4 {
                self.pops.push(Pop { pos: self.track.start() + vec2(k as f32 * 22. - 20., -40. - k as f32 * 18.), t: 0.4, color: GOLD_C });
            }
        }
    }

    /// Where tower `def` may go: the Card Shark and the Whale only in a lake, everything else on dry land.
    fn tower_fits(&self, def: usize, p: Vec2) -> bool {
        if towers::in_water(def) {
            self.track.in_water(p) && self.towers.iter().all(|t| t.pos.distance(p) > TOWER_GAP)
        } else {
            self.can_place(p)
        }
    }

    fn can_place(&self, p: Vec2) -> bool {
        let (s, e) = (self.track.start(), self.track.end());
        p.x > 24. && p.x < W - 24. && p.y > 82. && p.y < FIELD_H - 14.
            && !(p.x < 130. && (p.y - s.y).abs() < 150.)
            && !(p.x > W - 130. && (p.y - e.y).abs() < 150.)
            && !self.track.touches_water(p, 12.) && !self.track.in_lava(p, 12.)
            && self.track.dist_to(p) > ROAD_W / 2. + 16.
            && self.towers.iter().all(|t| t.pos.distance(p) > TOWER_GAP)
            && self.track.props.iter().all(|q| !q.overlaps(p, 12.))
    }

    fn start_wave(&mut self) {
        self.wave += 1;
        if self.wave >= 30 && matches!(MAPS[self.map].difficulty, "Hard" | "Expert") {
            self.feats.feat(Feat::PirateQueen);
        }
        sfx::play(Sfx::WaveStart);
        // a fresh (or rebuilt) camp, tougher each wave and era
        self.camp_max = CAMP_HP * era_mul(goblin_age(self.wave)) * troop_scale(self.wave) * HEALTH_MUL;
        self.camp_hp = self.camp_max;
        // troops still out storming the camp come home first (user request): every wave starts at the casino door
        if !self.retreat {
            self.march_home(0.);
        }
        self.siege = None;
        self.retreat = false;
        let mut q = wave_plan(self.wave, || rand::gen_range(0., 1.));
        q.reverse(); // pop() takes from the back
        self.queue = q;
        self.spawn_gap = (1.25 - self.wave as f32 * 0.02).max(0.35);
        self.spawn_t = 0.;
        self.wave_live = true;
        self.banner = 2.2;
    }

    fn send_now(&mut self) {
        if !self.wave_live {
            self.start_wave();
        }
    }

    fn end_wave(&mut self) {
        sfx::play(Sfx::WaveClear);
        self.wave_live = false;
        self.break_t = WAVE_BREAK;
        let w = self.wave as i32;
        let interest = ((self.gold as f32 * self.b.interest) as i32).min((self.b.interest * 10_000.) as i32);
        let pharaoh = if self.led_by(HeroKind::Ramesses) { 1.3 } else { 1. };
        let bonus = ((CLEAR_BONUS.0 + CLEAR_BONUS.1 * w) as f32 * pharaoh) as i32 + interest;
        if self.led_by(HeroKind::Cleopatra) {
            self.hp = (self.hp + self.max_hp() * 0.05).min(self.max_hp());
        }
        if self.led_by(HeroKind::Florence) {
            self.hp = (self.hp + self.max_hp() * 0.08).min(self.max_hp());
            self.rings.push(Ring { pos: self.track.start(), r: 85., t: 0.8, color: rgb(130, 230, 175) });
        }
        self.gold += bonus;
        let msg = if interest > 0 { format!("Wave {w} cleared! +{bonus} (incl. {interest} interest)") } else { format!("Wave {w} cleared! +{bonus}") };
        if !self.units.is_empty() && !self.retreat && self.camp_hp > 0. {
            self.siege = Some(SIEGE_TIME);
            self.say(vec2(W / 2., 180.), "Storm their camp!".into(), rgb(255, 170, 70), 30.);
        } else {
            self.retreat = true; // the round is over: everyone heads home
        }
        self.say(vec2(W / 2., 140.), msg, GOLD_C, 30.);
        if self.wave % 10 == 0 {
            self.feats.feat(Feat::BossBeaten);
        }
        if special_round(self.wave).is_some() {
            self.feats.feat(Feat::SpecialRound);
        }
        if self.wave == 20 && !self.feats.leaked {
            self.feats.feat(Feat::Undefeated);
        }
        let mut payouts = vec![];
        let heat = self.casino.heat; // casino heat: up to 2x Slot Machine payouts and 3x jackpot odds
        let capone = if self.led_by(HeroKind::Capone) { 1.5 } else { 1. };
        for t in &mut self.towers {
            if t.def().fire != Fire::Farm {
                continue;
            }
            let st = t.stats(1.);
            let (mult, jackpot) = farm_roll(rand::gen_range(0., 1.), st.jackpot + 2. * heat);
            let pay = (st.income as f32 * mult * self.b.farm_mul * (1. + heat) * capone) as i32;
            t.anim = 0.8;
            if jackpot {
                t.special = 1.2; // JACKPOT frame
            }
            payouts.push((t.pos, pay, jackpot, (st.xp as f32 * self.b.xp_mul) as i32));
        }
        for (pos, pay, jackpot, xp) in payouts {
            self.gold += pay;
            self.xp += xp;
            let text = if jackpot { format!("JACKPOT! +{pay}") } else { format!("+{pay}") };
            self.say(pos - vec2(0., 50.), text, if jackpot { rgb(255, 120, 90) } else { GOLD_C }, if jackpot { 30. } else { 22. });
            self.pops.push(Pop { pos: pos - vec2(0., 20.), t: 0.4, color: GOLD_C });
        }
    }

    /// A fire troop's hit: the target and anyone right next to it start burning.
    fn ignite(&mut self, t: Target, dmg: f32) {
        let Target::Id(id) = t;
        let enemy = self.enemies.iter().any(|e| e.id == id);
        let side = if enemy { &mut self.enemies } else { &mut self.units };
        let Some(x) = side.iter().find(|f| f.id == id).map(|f| f.x) else { return };
        for f in side.iter_mut().filter(|f| (f.x - x).abs() <= 30.) {
            f.burn_t = BURN_TIME;
            f.burn_dps = f.burn_dps.max(dmg);
        }
    }

    /// A wizard's lightning: hits the target and the two nearest of its side, and slows them.
    fn lightning(&mut self, from: f32, t: Target, dmg: f32) {
        let Target::Id(id) = t;
        let enemy = self.enemies.iter().any(|e| e.id == id);
        let side = if enemy { &self.enemies } else { &self.units };
        let Some(x) = side.iter().find(|f| f.id == id).map(|f| f.x) else { return };
        let mut hit: Vec<(u32, f32)> = side.iter().filter(|f| (f.x - x).abs() <= 100.).map(|f| (f.id, f.x)).collect();
        hit.sort_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs()));
        hit.truncate(3);
        let mut last = self.track.pos(from) - vec2(0., 30.);
        for (id, fx) in hit {
            let p = self.track.pos(fx) - vec2(0., 20.);
            self.tracers.push(Tracer { a: last, b: p, t: 0.2 });
            last = p;
            self.damage(Target::Id(id), dmg);
            let side = if enemy { &mut self.enemies } else { &mut self.units };
            if let Some(f) = side.iter_mut().find(|f| f.id == id) {
                (f.slow, f.slow_t) = (0.4, 2.);
            }
        }
    }

    fn damage(&mut self, t: Target, dmg: f32) {
        let Target::Id(id) = t;
        let oracle = self.enemies.iter().find(|e| e.id == id).is_some_and(|e| self.in_aura(ORACLE, self.track.pos(e.x)));
        if let Some(f) = self.units.iter_mut().chain(self.enemies.iter_mut()).find(|f| f.id == id) {
            f.hp -= dmg * if oracle { 1.2 } else { 1. };
            f.flash = 0.08;
        }
    }

    /// Whether a working staff tower of kind `def` covers `p`.
    fn in_aura(&self, def: usize, p: Vec2) -> bool {
        self.towers.iter().any(|t| t.def == def && t.stun <= 0. && t.pos.distance(p) <= t.stats(1.).range)
    }

    fn spawn_enemy(&mut self, ki: usize, boss: bool) {
        let w = self.wave;
        let ga = goblin_age(w);
        let (k, era) = match ki {
            TROLL_K if boss => (&TROLL_BOSS, era_mul(ga)),
            k if k >= THIEF_K => (UNIQUES.iter().find(|u| u.0 == k).expect("a goblin-only creature").1, era_mul(ga)),
            _ => (&KINDS[ga][ki], 1.),
        };
        let m = &MAPS[self.map];
        self.next_id += 1;
        let mut f = Fighter::new(self.next_id, k, self.track.len());
        let boss_k = if boss { 1. } else { 0. };
        f.max_hp = k.hp * era * hp_scale(w) * m.hp_mul * (1. + (BOSS_HP - 1.) * boss_k) * HEALTH_MUL;
        if ki < 3 && special_round(w) == Some(Special::Stampede) {
            f.max_hp *= 0.5;
        }
        f.hp = f.max_hp;
        f.dmg = k.dmg * era.sqrt() * (1. + 0.03 * w as f32) * (1. + (BOSS_DMG - 1.) * boss_k);
        f.speed = k.speed * m.speed_mul * (1. - 0.3 * boss_k);
        f.size = k.size * (1. + 0.4 * boss_k);
        f.boss = boss;
        self.enemies.push(f);
    }

    // ---------- simulation ----------

    fn update(&mut self, dt: f32) {
        self.time += dt;
        self.update_meteors(dt);
        self.update_horde(dt);
        for u in &mut self.units {
            u.charge_t = (u.charge_t - dt).max(0.);
            u.power_t = (u.power_t - dt).max(0.);
        }
        self.hp = self.hp.min(self.max_hp()); // Nova's extra health goes when she does
        if self.wave_live {
            self.spawn_t -= dt;
            let len = self.track.len();
            if self.spawn_t <= 0. && self.enemies.last().map_or(true, |e| e.x < len - 40.) {
                if let Some((k, boss)) = self.queue.pop() {
                    self.spawn_enemy(k, boss);
                    self.spawn_t = self.spawn_gap;
                }
            }
            if self.queue.is_empty() && self.enemies.is_empty() {
                self.end_wave();
            }
        } else if let Some(left) = &mut self.siege {
            // the break clock waits while troops storm the camp
            *left -= dt;
            if *left <= 0. || self.units.is_empty() {
                self.siege = None;
                self.retreat = true; // the round is over: everyone heads home
            }
        } else {
            // the next wave waits for the player (`send_now`) unless they turned on auto start;
            // the balance bot also uses this clock to pace itself
            self.break_t -= dt;
            if self.auto_start && self.break_t <= 0. {
                self.start_wave();
            }
        }
        self.train(dt);

        let mut ours = vec![];
        let mut theirs = vec![];
        let mut press = false;
        if self.retreat {
            self.march_home(dt);
        } else {
            self.dogfights();
            let before: Vec<f32> = self.units.iter().map(|u| u.x).collect();
            self.rush();
            let limits;
            (limits, press) = self.march_limits();
            let hold = self.wave_live.then_some(&limits[..]); // a siege charges past it
            step_line(&mut self.units, &self.enemies, 1., dt, hold, &mut ours);
            self.patrol(&before);
            let charge = if self.siege.is_some() && self.enemies.is_empty() { CHARGE } else { 1. };
            for (u, x0) in self.units.iter_mut().zip(before) {
                u.x = x0 + (u.x - x0) * charge;
            }
        }
        let chiefs: Vec<f32> = self.enemies.iter().filter(|e| e.kind.look == Look::Warchief).map(|e| e.x).collect();
        for e in &mut self.enemies {
            e.rallied = chiefs.iter().any(|&c| (c - e.x).abs() <= RALLY_R);
        }
        step_side(&mut self.enemies, &self.units, -1., dt, &mut theirs);
        if let Some(e) = self.enemies.iter_mut().find(|e| press && !e.kind.look.flies()) {
            e.x -= e.speed * if e.slow_t > 0. { 1. - e.slow } else { 1. } * if e.rallied { RALLY } else { 1. } * dt;
            e.moving = true;
        }
        let streak = if self.casino.on_fire() { 2. } else { 1. }; // hot streak: double damage for troops and legends too
        let miracle = if self.spell_on(HeroKind::Joan) { 1.5 } else { 1. };
        for a in &mut ours {
            a.dmg *= streak * miracle;
        }
        for a in &mut theirs {
            let p = self.track.pos(a.from);
            if self.spell_on(HeroKind::Cleopatra) {
                a.dmg = 0.; // Charm of the Nile
            } else if self.in_aura(SHOWGIRL, p) {
                a.dmg *= 0.7;
            }
        }
        let jesters: Vec<bool> = self.enemies.iter().map(|e| e.anim >= 0.3 - 1e-4 && self.in_aura(JESTER, self.track.pos(e.x))).collect();
        for (e, j) in self.enemies.iter_mut().zip(jesters) {
            if j {
                e.cd += e.kind.cooldown * 0.3; // distracted by the Jester: the next swing comes later
            }
        }
        // troops hold at the camp's door instead of walking into it
        let stand = self.track.len() - CAMP_FRONT;
        for u in &mut self.units {
            u.x = u.x.min(stand);
        }
        self.storm_camp();
        self.camp_guns(dt);
        self.hero_act(dt);

        self.sabotage(dt);

        // goblins that reach the casino door hit it once and are gone
        let mut leaked = 0.;
        self.enemies.retain(|e| if e.x <= 0. { leaked += e.dmg * LEAK_MUL * if e.kind.look == Look::BatteringRam { RAM_HIT } else { 1. }; false } else { true });
        if self.spell_on(HeroKind::Gilgamesh) {
            leaked = 0.; // Walls of Uruk
        }
        if leaked > 0. {
            self.feats.leaked = true;
            sfx::play(Sfx::CasinoHit);
            self.hp -= leaked;
            self.shake = self.shake.max(0.3);
            self.hurt = 0.5;
            let door = self.track.start();
            self.pops.push(Pop { pos: door - vec2(-20., 30.), t: 0.4, color: RED_C });
            self.say(door - vec2(-60., 70.), format!("-{}", leaked.round()), RED_C, 28.);
        }
        for (a, splashy) in ours.into_iter().map(|a| (a, true)).chain(theirs.into_iter().map(|a| (a, false))) {
            if splashy {
                sfx::play(sfx::troop_attack(a.kind.look, a.kind.shot)); // only our troops, to keep fights quiet
            }
            if a.kind.look == Look::Wizard && rand::gen_range(0, 3) == 0 {
                self.lightning(a.from, a.target, a.dmg); // every few casts a wizard calls lightning instead
                continue;
            }
            if a.kind.shot == Shot::Fire {
                self.ignite(a.target, a.dmg);
            }
            let (t, grav, look, splash) = match a.kind.shot {
                Shot::Melee => {
                    self.damage(a.target, a.dmg);
                    continue;
                }
                Shot::Rock => (0.55, 700., PLook::Rock, 0.),
                Shot::Arrow => (0.4, 250., PLook::Arrow, 0.),
                Shot::Boulder => (1.0, 700., PLook::Boulder, 34.),
                Shot::Bullet => (0.12, 0., PLook::Bullet, 0.),
                Shot::Shell => (0.35, 150., PLook::Shell, 40.),
                Shot::Javelin => (0.5, 300., PLook::Javelin, 0.),
                Shot::Laser => (0.07, 0., PLook::Laser, 0.),
                Shot::Plasma => (0.45, 120., PLook::Plasma, 45.),
                Shot::Fire => (0.3, 0., PLook::Fire, 0.),
                Shot::Bomb => (0.35, 500., if std::ptr::eq(a.kind, &BOMB_LEGEND) { PLook::LegendBomb } else { PLook::Bomb }, 30.),
            };
            let Target::Id(id) = a.target;
            let air = a.kind.look.flies() && self.units.iter().chain(&self.enemies).any(|f| f.id == id && f.kind.look.flies());
            // flyer against flyer: thrown straight across, up where they fly
            let (t, grav, from_up, to_up) = if air { (0.25, 0., 48., 48.) } else { (t, grav, 22., 18.) };
            let from = self.track.pos(a.from) - vec2(0., from_up);
            let to = self.track.pos(a.to) - vec2(0., to_up);
            let splash = if splashy && !air { splash } else { 0. };
            self.projs.push(Proj { pos: from, vel: ballistic(from, to, t, grav), t, grav, look, target: a.target, dmg: a.dmg, splash, spin: 0., tower: false });
        }

        self.fire_towers(dt);

        let mut landed = vec![];
        self.projs.retain_mut(|p| {
            p.t -= dt;
            p.vel.y += p.grav * dt;
            p.pos += p.vel * dt;
            p.spin += dt * 14.;
            if p.t <= 0. {
                landed.push((p.target, p.dmg, p.pos, p.splash, p.tower, p.look));
            }
            p.t > 0.
        });
        for (target, dmg, pos, splash, tower, look) in landed {
            self.spark(pos, 3);
            if splash > 0. {
                let ground = pos + vec2(0., 16.);
                let ids: Vec<u32> = self.enemies.iter()
                    .filter(|e| !(tower && e.kind.look == Look::Thief) && self.track.pos(e.x).distance(ground) <= splash + e.size)
                    .map(|e| e.id).collect();
                for id in ids {
                    self.damage(Target::Id(id), dmg);
                }
                self.rings.push(Ring { pos: ground, r: splash, t: 0.3, color: rgb(240, 225, 190) });
                if look == PLook::AtomBomb {
                    self.blasts.push(Blast { pos: ground, t: 0. });
                    self.rings.push(Ring { pos: ground, r: splash * 1.2, t: 0.4, color: rgb(255, 155, 60) });
                    self.spark(ground, 28);
                    self.shake = self.shake.max(0.65);
                }
                sfx::play(Sfx::Boom);
            } else {
                self.damage(target, dmg);
            }
        }

        for f in self.units.iter_mut().chain(self.enemies.iter_mut()).filter(|f| f.burn_t > 0.) {
            f.burn_t -= dt;
            f.hp -= f.burn_dps * dt;
        }

        let mut gold = 0;
        let mut xp = 0;
        let mut dead = vec![];
        for e in self.enemies.iter().filter(|e| e.hp <= 0.) {
            let special = e.kind.cost == 0; // goblin-only creatures (troop kinds all have a price)
            let base = e.kind.hp * if special { era_mul(goblin_age(self.wave)) } else { 1. };
            let pos = self.track.pos(e.x);
            let croupier = self.towers.iter().any(|t| t.def == CROUPIER && t.stun <= 0. && t.pos.distance(pos) <= t.stats(1.).range);
            let charm = if self.led_by(HeroKind::Kubaba) { 1.2 } else { 1. };
            let bounty = (bounty(base, self.wave, e.boss) as f32 * if croupier { 1.5 } else { 1. } * charm) as i32;
            gold += bounty;
            xp += (bounty as f32 * self.b.xp_mul) as i32;
            dead.push((self.track.pos(e.x), bounty, e.boss));
            sfx::play(Sfx::Pop);
            self.corpses.push(Corpse { kind: e.kind, pos: self.track.pos(e.x), enemy: true, left: self.faces_left(e.x, true), boss: e.boss, t: 0., legend: None });
        }
        self.kills += dead.len() as u32;
        self.feats.add(Life::Kills, dead.len() as u64);
        let (thieves, bats) = self.enemies.iter().filter(|e| e.hp <= 0.).fold((0, 0), |(t, b), e| (t + std::ptr::eq(e.kind, &THIEF) as u64, b + std::ptr::eq(e.kind, &BAT_RIDER) as u64));
        self.feats.add(Life::Thieves, thieves);
        self.feats.add(Life::Bats, bats);
        self.gold += gold;
        self.xp += xp;
        for (p, bounty, boss) in dead {
            self.pops.push(Pop { pos: p - vec2(0., 18.), t: 0.4, color: CREAM });
            self.say(p - vec2(0., 46.), format!("+{bounty}"), GOLD_C, if boss { 32. } else { 22. });
            let n = 1 + (bounty > 30) as usize + (bounty > 150) as usize + 4 * boss as usize;
            for i in 0..n {
                self.coins.push(FlyCoin { from: p - vec2(i as f32 * 6. - 6., 24.), t: -(i as f32) * 0.08 });
            }
            if boss {
                self.shake = 0.45;
            }
        }
        for u in self.units.iter().filter(|u| u.hp <= 0.) {
            self.corpses.push(Corpse { kind: u.kind, pos: self.track.pos(u.x), enemy: false, left: self.faces_left(u.x, false), boss: false, t: 0., legend: u.legend });
            self.pops.push(Pop { pos: self.track.pos(u.x) - vec2(0., 18.), t: 0.4, color: rgb(230, 120, 110) });
        }
        self.enemies.retain(|e| e.hp > 0.);
        if self.spell_on(HeroKind::Leonidas) {
            for u in &mut self.units {
                u.hp = u.hp.max(1.); // Last Stand
            }
        }
        // a legend that falls takes its unused one-time ability with it
        let fallen: Vec<HeroKind> = self.units.iter().filter(|u| u.hp <= 0.).filter_map(|u| u.legend).collect();
        for kind in fallen {
            if let Some(i) = self.prizes.iter().position(|&p| p == Prize::Power(kind)) {
                self.prizes.remove(i);
                self.say(self.track.start() + vec2(60., -60.), format!("{} fell: ability lost", kind.about().name), RED_C, 22.);
            }
        }
        self.units.retain(|u| u.hp > 0.);
        self.pops.retain_mut(|p| { p.t -= dt; p.t > 0. });
        self.texts.retain_mut(|t| { t.t -= dt; t.t > 0. });
        self.rings.retain_mut(|r| { r.t -= dt; r.t > 0. });
        self.blasts.retain_mut(|b| { b.t += dt; b.t < 1.4 });
        self.corpses.retain_mut(|c| { c.t += dt; c.t < sprites::CORPSE_TIME });
        self.tracers.retain_mut(|r| { r.t -= dt; r.t > 0. });
    }

    /// Pairs our flyers with enemy flyers, one each, the goblin nearest the casino first (user request: ours should
    /// stop theirs). A goblin flyer is held up, neither bombing nor flying on, once its opponent reaches it.
    fn dogfights(&mut self) {
        let busy = |u: &Fighter, e: &Fighter| (u.x - e.x).abs() <= DOGFIGHT;
        for i in 0..self.units.len() {
            // a fight under way goes on until one of them falls
            let u = &self.units[i];
            let on = u.foe.is_some_and(|id| self.enemies.iter().any(|e| e.id == id && e.foe == Some(u.id) && busy(u, e)));
            if !on {
                self.units[i].foe = None;
            }
        }
        let mut theirs: Vec<usize> = (0..self.enemies.len()).filter(|&i| self.enemies[i].kind.look.flies()).collect();
        theirs.sort_by(|&a, &b| self.enemies[a].x.total_cmp(&self.enemies[b].x));
        for i in theirs {
            let e = &mut self.enemies[i];
            if self.units.iter().any(|u| u.foe == Some(e.id)) {
                continue;
            }
            e.foe = None;
            let free = self.units.iter_mut().filter(|u| u.kind.look.flies() && u.foe.is_none());
            if let Some(u) = free.min_by(|a, b| (a.x - e.x).abs().total_cmp(&(b.x - e.x).abs())) {
                u.foe = Some(e.id);
                if busy(u, e) {
                    e.foe = Some(u.id);
                }
            }
        }
    }

    /// During a wave our flyers sweep back and forth over the goblins, bombing what's below: out to the last one
    /// on the road, then back to the first (user request: they used to hover at the camp getting shot). With no
    /// goblins out they circle above the Divide, and a flyer with an enemy flyer to stop goes after that first. `before` is where each troop stood before this step.
    fn patrol(&mut self, before: &[f32]) {
        let ground = self.enemies.iter().any(|e| !e.kind.look.flies());
        let (mut first, mut last) = (f32::INFINITY, f32::NEG_INFINITY);
        for e in self.enemies.iter().filter(|e| !ground || !e.kind.look.flies()) {
            (first, last) = (first.min(e.x), last.max(e.x));
        }
        if self.enemies.is_empty() {
            (first, last) = (self.hold_line(), self.hold_line());
        }
        let (near, far) = ((first - FLYBY).max(0.), (last + FLYBY).min(self.track.len() - CAMP_FRONT));
        let live = self.wave_live;
        for (u, x0) in self.units.iter_mut().zip(before).filter(|(u, _)| u.kind.look.flies()) {
            if !live {
                u.back = false; // a siege: straight at the camp
                continue;
            }
            if let Some(e) = u.foe.and_then(|id| self.enemies.iter().find(|e| e.id == id)) {
                u.back = e.x < *x0;
                let step = (u.x - x0).abs() * CHASE;
                u.x = x0 + (e.x - x0).clamp(-step, step);
                continue;
            }
            if *x0 >= far {
                u.back = true;
            } else if *x0 <= near {
                u.back = false;
            }
            let step = (u.x - x0).abs();
            u.x = x0 + if u.back { -step } else { step };
        }
    }

    /// During a siege, troops in reach of the camp hit it. Smashing it pays a bonus.
    fn storm_camp(&mut self) {
        if self.siege.is_none() || !self.enemies.is_empty() || self.camp_hp <= 0. {
            return;
        }
        let door = self.track.len() - CAMP_FRONT;
        let mut hit = 0.;
        let mut shots = vec![];
        for u in &mut self.units {
            if u.cd <= 0. && door - (u.x + u.size) <= u.kind.range + 4. {
                u.cd = u.kind.cooldown;
                u.anim = 0.3;
                hit += u.dmg * if u.kind.look.is_tank() { 3. } else { 1. }; // tanks are battering rams
                if u.kind.shot != Shot::Melee {
                    shots.push(u.x);
                }
            }
        }
        let camp = self.track.end() - vec2(0., 40.);
        for x in shots {
            let from = self.track.pos(x) - vec2(0., 22.);
            self.projs.push(Proj { pos: from, vel: ballistic(from, camp, 0.4, 250.), t: 0.4, grav: 250., look: PLook::Rock, target: Target::Id(0), dmg: 0., splash: 0., spin: 0., tower: false });
        }
        if hit > 0. {
            self.camp_hp -= hit;
            sfx::play(if self.camp_hp <= 0. { Sfx::CampFall } else { Sfx::CampHit });
            self.spark(camp + vec2(rand::gen_range(-20., 20.), rand::gen_range(-10., 20.)), 3);
            if self.camp_hp <= 0. {
                let w = self.wave as i32;
                let bonus = 2 * (CLEAR_BONUS.0 + CLEAR_BONUS.1 * w);
                self.gold += bonus;
                self.siege = None;
                self.retreat = true; // the survivors head home
                self.shake = 0.5;
                self.spark(camp, 30);
                self.rings.push(Ring { pos: camp, r: 70., t: 0.5, color: rgb(255, 170, 70) });
                self.say(camp - vec2(80., 40.), format!("CAMP SMASHED! +{bonus}"), GOLD_C, 30.);
                self.feats.smashes += 1;
            }
        }
    }

    /// The camp's archers pick off the troop closest to it.
    fn camp_guns(&mut self, dt: f32) {
        self.camp_cd -= dt;
        self.camp_anim = (self.camp_anim - dt).max(0.);
        if self.camp_hp <= 0. || self.camp_cd > 0. {
            return;
        }
        let door = self.track.len() - CAMP_FRONT;
        let Some(u) = self.units.iter().filter(|u| door - u.x <= CAMP_REACH).max_by(|a, b| a.x.total_cmp(&b.x)) else { return };
        self.camp_cd = 1.4;
        self.camp_anim = 0.3;
        let dmg = 12. * era_mul(goblin_age(self.wave.max(1))).sqrt() * (1. + 0.03 * self.wave as f32);
        let from = self.track.end() - vec2(10., 60.);
        let to = self.track.pos(u.x) - vec2(0., 18.);
        self.projs.push(Proj { pos: from, vel: ballistic(from, to, 0.45, 250.), t: 0.45, grav: 250., look: PLook::Arrow, target: Target::Id(u.id), dmg, splash: 0., spin: 0., tower: false });
    }

    /// Pulled-back troops appear at the casino door, lined up in their marching order.
    fn march_home(&mut self, dt: f32) {
        let xs = self.home_x();
        for (u, x) in self.units.iter_mut().zip(xs) {
            // teleport: walking back could still be underway when the next wave starts
            u.x = x;
            u.moving = false;
            u.back = false;
            u.anim = (u.anim - dt).max(0.);
            u.flash = (u.flash - dt).max(0.);
        }
    }

    /// Auto start on: the break restarts its countdown so a wave never starts the instant it's switched on.
    fn toggle_auto(&mut self) {
        self.auto_start = !self.auto_start;
        self.break_t = self.break_t.max(WAVE_BREAK);
    }

    fn toggle_retreat(&mut self) {
        if !self.wave_live && !self.retreat && !self.units.is_empty() {
            self.retreat = true;
            self.siege = None;
        }
    }

    /// Whether a legend of this kind is alive on the road (its bonus applies while it is).
    fn led_by(&self, k: HeroKind) -> bool {
        self.units.iter().any(|u| u.legend == Some(k))
    }

    fn spell_on(&self, k: HeroKind) -> bool {
        self.spell.is_some_and(|(s, _)| s == k)
    }

    /// Tower prices with Da Vinci's discount.
    fn tower_price(&self, cost: i32) -> i32 {
        let k = if self.led_by(HeroKind::Leonardo) { 0.85 } else { 1. } * if self.led_by(HeroKind::Bonnie) { 0.9 } else { 1. };
        (self.price(cost) as f32 * k).round() as i32
    }

    /// The running legend power ticks down, and the Pit Boss towers slow goblins.
    fn hero_act(&mut self, dt: f32) {
        if let Some((_, left)) = &mut self.spell {
            *left -= dt;
            if *left <= 0. {
                self.spell = None;
            }
        }
        if self.led_by(HeroKind::Raman) {
            for e in &mut self.enemies {
                e.slow = e.slow.max(0.1);
                e.slow_t = e.slow_t.max(0.2);
            }
        }
        for t in self.towers.iter().filter(|t| t.def == PIT_BOSS && t.stun <= 0.) {
            let r = t.stats(1.).range;
            for e in &mut self.enemies {
                if self.track.pos(e.x).distance(t.pos) <= r {
                    e.slow = e.slow.max(0.3);
                    e.slow_t = e.slow_t.max(0.2);
                }
            }
        }
    }

    /// `n` revolver shots (or cards) at random goblins, drawn as tracers from `pos`.
    fn random_shots(&mut self, pos: Vec2, n: usize, dmg: f32) {
        for _ in 0..n {
            if self.enemies.is_empty() {
                break;
            }
            let i = rand::gen_range(0, self.enemies.len());
            let (id, p) = (self.enemies[i].id, self.track.pos(self.enemies[i].x));
            self.damage(Target::Id(id), dmg);
            self.tracers.push(Tracer { a: pos - vec2(0., 30.), b: p - vec2(0., 14.), t: 0.2 });
        }
    }

    /// Hits the `n` goblins with the most health.
    fn strike_toughest(&mut self, pos: Vec2, n: usize, dmg: f32, color: Color) {
        let mut tough: Vec<(u32, f32, Vec2)> = self.enemies.iter().map(|e| (e.id, e.hp, self.track.pos(e.x))).collect();
        tough.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (id, _, p) in tough.into_iter().take(n) {
            self.damage(Target::Id(id), dmg);
            self.tracers.push(Tracer { a: pos - vec2(0., 30.), b: p - vec2(0., 14.), t: 0.2 });
            self.rings.push(Ring { pos: p, r: 24., t: 0.5, color });
        }
    }

    /// `n` projectiles lobbed from `pos` at random goblins (cannonballs, arrows, bombs).
    fn barrage(&mut self, pos: Vec2, n: usize, look: PLook, dmg: f32, splash: f32, grav: f32) {
        for _ in 0..n {
            if self.enemies.is_empty() {
                break;
            }
            let e = &self.enemies[rand::gen_range(0, self.enemies.len())];
            let from = pos - vec2(0., 40.);
            let to = self.track.pos(e.x) - vec2(0., 10.);
            let t = rand::gen_range(0.5, 1.1);
            self.projs.push(Proj { pos: from, vel: ballistic(from, to, t, grav), t, grav, look, target: Target::Id(e.id), dmg, splash, spin: 0., tower: false });
        }
    }

    /// A legend's power, over the whole map at once; it fires as the legend marches out of `pos`.
    fn legend_power(&mut self, kind: HeroKind, pos: Vec2) {
        sfx::play(Sfx::Legend);
        if matches!(kind, HeroKind::Oppenheimer | HeroKind::Florence) {
            for u in self.units.iter_mut().filter(|u| u.legend == Some(kind) && u.hp > 0.) {
                u.power_t = 1.2;
            }
        }
        let level = self.age as u32 + 1; // powers grow with your era
        let force = heroes::strength(level);
        let heavy = self.heavy_hp();
        if kind.lasts() > 0. {
            self.spell = Some((kind, kind.lasts()));
        }
        let all: Vec<(u32, Vec2)> = self.enemies.iter().map(|e| (e.id, self.track.pos(e.x))).collect();
        let count = all.len() as i32;
        match kind {
            HeroKind::DocHolliday => self.random_shots(pos, 12, heavy * 0.3 * force),
            HeroKind::Lucky => self.random_shots(pos, 20, heavy * 0.2 * force),
            HeroKind::Hammurabi => self.strike_toughest(pos, 8, heavy * 0.5 * force, rgb(230, 200, 120)),
            HeroKind::Nova => self.strike_toughest(pos, 5, heavy * 2. * force, rgb(255, 160, 80)),
            HeroKind::Napoleon => self.barrage(pos, (7 + level as usize).min(14), PLook::Shell, heavy * 0.25 * force, 40., 400.),
            HeroKind::Amanirenas => self.barrage(pos, (8 + 2 * level as usize).min(18), PLook::Arrow, heavy * 0.3 * force, 0., 250.),
            HeroKind::Oppenheimer => {
                let radius = 180.;
                let ground = all.iter().max_by_key(|(_, p)| all.iter().filter(|(_, q)| p.distance(*q) <= radius).count())
                    .map_or_else(|| self.track.pos(self.track.front), |(_, p)| *p);
                let to = ground - vec2(0., 16.);
                let from = to - vec2(0., 340.);
                self.projs.push(Proj { pos: from, vel: ballistic(from, to, 1.05, 280.), t: 1.05, grav: 280., look: PLook::AtomBomb, target: Target::Id(0), dmg: heavy * 3. * force, splash: radius, spin: 0., tower: false });
                self.rings.push(Ring { pos: ground, r: radius, t: 1.05, color: rgb(245, 155, 75) });
            }
            HeroKind::Florence => {
                let color = rgb(130, 230, 175);
                let mut patients = vec![];
                for u in self.units.iter_mut().filter(|u| u.hp > 0.) {
                    u.hp = u.max_hp;
                    u.burn_t = 0.;
                    u.burn_dps = 0.;
                    u.slow = 0.;
                    u.slow_t = 0.;
                    patients.push(self.track.pos(u.x));
                }
                for p in patients {
                    self.rings.push(Ring { pos: p, r: 38., t: 0.9, color });
                    self.say(p - vec2(0., 55.), "+".into(), color, 32.);
                }
            }
            HeroKind::ChingShih => self.barrage(pos, 5, PLook::Shell, heavy * 0.25 * force, 40., 400.), // plus 8s of fast Sharks and Whales
            HeroKind::Capone => {
                let take = count * (10 + self.wave as i32);
                self.gold += take;
                self.say(pos - vec2(0., 130.), format!("+{take} protection money"), GOLD_C, 24.);
            }
            HeroKind::MansaMusa => {
                let take = (100 + 30 * self.wave as i32) * level as i32;
                self.gold += take;
                self.say(pos - vec2(0., 130.), format!("+{take} gold"), GOLD_C, 24.);
            }
            HeroKind::Otzi | HeroKind::Kubaba | HeroKind::Bonnie => {
                let hold = if kind == HeroKind::Bonnie { 2. } else { kind.lasts() + 0.1 * (level - 1) as f32 };
                for e in &mut self.enemies {
                    e.slow = 0.95;
                    e.slow_t = hold;
                }
                self.rings.push(Ring { pos, r: 260., t: 0.6, color: rgb(170, 220, 245) });
                if kind == HeroKind::Bonnie {
                    let take = count * (5 + self.wave as i32 / 2);
                    self.gold += take;
                    self.say(pos - vec2(0., 130.), format!("+{take} from the hold-up"), GOLD_C, 24.);
                }
            }
            HeroKind::Yu => {
                let end = self.track.len();
                for e in &mut self.enemies {
                    e.x = (e.x + 120.).min(end);
                    e.slow = e.slow.max(0.5);
                    e.slow_t = 4.;
                }
                for (_, p) in all {
                    self.rings.push(Ring { pos: p, r: 26., t: 0.6, color: rgb(90, 170, 235) });
                }
            }
            HeroKind::Gilgamesh => self.hp = (self.hp + self.max_hp() * 0.1).min(self.max_hp()),
            HeroKind::Ramesses | HeroKind::Luna => {
                let (hit, color) = if kind == HeroKind::Luna { (0.35, rgb(255, 90, 90)) } else { (0.3, rgb(230, 200, 130)) };
                for (id, p) in all {
                    self.damage(Target::Id(id), heavy * hit * force);
                    self.rings.push(Ring { pos: p, r: 20., t: 0.5, color });
                }
                for e in &mut self.enemies {
                    e.slow = e.slow.max(0.5);
                    e.slow_t = kind.lasts().max(4.);
                }
            }
            HeroKind::SunTzu | HeroKind::RobinHood => {
                let hit = if kind == HeroKind::SunTzu { 0.6 } else { 0.15 };
                for (id, p) in all {
                    self.damage(Target::Id(id), heavy * hit * force);
                    self.rings.push(Ring { pos: p, r: 26., t: 0.5, color: rgb(255, 200, 90) });
                }
                if kind == HeroKind::SunTzu {
                    self.shake = 0.4;
                } else {
                    self.gold += 4 * count;
                    self.say(pos - vec2(0., 130.), format!("+{} from the rich", 4 * count), GOLD_C, 24.);
                }
            }
            HeroKind::Roosevelt => {
                // Carry a Big Stick: the six goblins nearest Teddy take a heavy blow and are knocked back up the road
                let at = self.units.iter().find(|u| u.legend == Some(kind)).map_or(0., |u| u.x);
                let end = self.track.len();
                let mut near: Vec<(f32, u32)> = self.enemies.iter().map(|e| ((e.x - at).abs(), e.id)).collect();
                near.sort_by(|a, b| a.0.total_cmp(&b.0));
                for (_, id) in near.into_iter().take(6) {
                    self.damage(Target::Id(id), heavy * 0.8 * force);
                    if let Some(e) = self.enemies.iter_mut().find(|e| e.id == id) {
                        e.x = (e.x + 60.).min(end - 1.);
                        self.rings.push(Ring { pos: self.track.pos(e.x), r: 26., t: 0.45, color: rgb(205, 150, 90) });
                    }
                }
            }
            HeroKind::Musashi => {
                // around the front of your line (or the casino door if nobody is out)
                let front = self.units.iter().map(|u| u.x).fold(0., f32::max);
                let mut near: Vec<(f32, u32, Vec2)> = self.enemies.iter().map(|e| ((e.x - front).abs(), e.id, self.track.pos(e.x))).collect();
                near.sort_by(|a, b| a.0.total_cmp(&b.0));
                for (_, id, p) in near.into_iter().take(6) {
                    self.damage(Target::Id(id), heavy * 0.6 * force);
                    self.rings.push(Ring { pos: p, r: 22., t: 0.4, color: WHITE });
                }
            }
            HeroKind::Raman => {
                for e in &mut self.enemies {
                    e.hp *= 0.7;
                    e.flash = 0.1;
                }
            }
            HeroKind::Dealer9 => {
                for _ in 0..2 {
                    if self.prizes.len() < SHELF {
                        self.prizes.push(Prize::Upgrade);
                    } else {
                        self.gold += 150 + 20 * self.wave as i32;
                    }
                }
            }
            HeroKind::Joan => {
                for u in &mut self.units {
                    u.hp = u.max_hp;
                }
                self.hp = (self.hp + self.max_hp() * 0.05).min(self.max_hp());
            }
            HeroKind::Lincoln => {
                for _ in 0..(4 + level as usize).min(12) {
                    self.spawn_troop(self.age, 0);
                }
            }
            HeroKind::Genghis => {
                for i in 0..(3 + level as usize / 2).min(6) {
                    self.horde_queue.push((self.age, i as f32 * 0.45));
                }
                sfx::play(Sfx::Hooves);
            }
            _ => {} // the rest are timed effects checked where they apply
        }
        let a = kind.about();
        self.say(pos - vec2(0., 110.), format!("{}!", a.power.split(':').next().unwrap_or(a.name)), GOLD_C, 26.);
    }

    /// The legends on offer: this era's, topped up to three from the eras before it.
    fn legend_options(&self) -> Vec<usize> {
        let mut out = vec![];
        for era in (0..=self.age).rev() {
            if out.len() >= 3 {
                break;
            }
            out.extend((0..HEROES.len()).filter(|&i| HEROES[i].about().age == era && self.has(Item::Vip(HEROES[i]))));
        }
        out
    }

    fn take_legend(&mut self, i: usize) {
        self.legends[i] += 1;
        self.feats.add(Life::Summons, 1);
        self.ask_deploy = Some(i); // now or later? (`deploy_choice`)
        self.sort_legends();
    }

    /// Puts the legends you have first on the Legends tab, each group in roster order. Only runs when the tab
    /// is opened or a legend is won, so sending one never slides another card under your finger.
    fn sort_legends(&mut self) {
        let mut order: Vec<usize> = (0..HEROES.len()).collect();
        order.sort_by_key(|&i| self.legends[i] == 0); // stable
        self.legend_order = order;
        if self.tab == ShopTab::Heroes {
            (self.scroll, self.scroll_to) = (0., 0.);
        }
    }

    /// The player's answer to `deploy_choice`: send the new legend now, or keep it in the Legends tab.
    fn answer_deploy(&mut self, now: bool) {
        let Some(i) = self.ask_deploy.take() else { return };
        if now {
            self.send_legend(i);
        } else {
            self.new_hero = self.tab != ShopTab::Heroes;
            self.say(vec2(W / 2., 150.), format!("{} is waiting in the VIPs tab", HEROES[i].about().name), GOLD_C, 26.);
        }
    }

    /// Asks whether a legend you just won marches out now or waits (the battle waits while it's open).
    fn deploy_choice(&mut self, i: usize, m: Vec2) {
        draw_rectangle(0., 0., W, H, Color::new(0.05, 0.02, 0.04, 0.7));
        let r = Rect::new(W / 2. - 240., 150., 480., 330.);
        panel(r.x, r.y, r.w, r.h, 16., CREAM);
        let cx = W / 2.;
        title_c(&format!("{} joins you!", HEROES[i].about().name), cx, r.y + 42., 30., DARK);
        draw_ellipse(cx, r.y + 176., 34., 9., 0., alpha(INK, 0.25));
        if !sprites::draw_legend(HEROES[i], cx, r.y + 180., 110., false, sprites::Pose::Idle, WHITE) {
            heroes::draw(HEROES[i], vec2(cx, r.y + 174.), 1., 0., 1.5, false);
        }
        let now = if self.retreat { "Deploy now: they line up at the casino door for the next wave" } else { "Deploy now: they march down the road right away" };
        text_c(now, cx, r.y + 212., 15., DARK);
        text_c("Wait: they stay in the VIPs tab until you send them", cx, r.y + 232., 15., DARK);
        if self.prizes.len() >= SHELF {
            text_c("Your ability shelf is full, so deploying now uses their ability at once", cx, r.y + 252., 14., RED_C);
        }
        if button(Rect::new(cx - 215., r.y + 266., 205., 46.), "Deploy now", true, m, rgb(70, 150, 90), CREAM, 20.) {
            self.answer_deploy(true);
        } else if button(Rect::new(cx + 10., r.y + 266., 205., 46.), "Wait", true, m, rgb(120, 28, 48), CREAM, 20.) {
            self.answer_deploy(false);
        }
    }

    /// How far along the road troops march during a wave: to the rift between the green half and the
    /// goblins' wasteland, where the road crosses the middle of the map (`maps/territory.rs`, user request).
    fn hold_line(&self) -> f32 {
        self.track.front
    }

    /// The furthest troops can stand without goblins stopping to shoot in the camp's doorway, which would
    /// block the ones behind.
    fn doorway(&self) -> f32 {
        let reach = KINDS[goblin_age(self.wave)][..3].iter().map(|k| k.range).fold(0., f32::max);
        self.track.len() - reach - 80.
    }

    /// The front of our ground line: how far its leading edge has got, and who it is.
    fn vanguard(&self) -> Option<(f32, &Fighter)> {
        self.units.iter().filter(|u| !u.kind.look.flies()).map(|u| (u.x + u.size, u)).max_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// In a fight, a short-range troop that's second in line, right behind a ranged one, pushes past it to
    /// take the lead. Any further back, it keeps its place (user request).
    fn rush(&mut self) {
        let Some(e) = self.enemies.iter().find(|e| !e.kind.look.flies()) else { return };
        let Some((front, u)) = self.vanguard() else { return };
        if !self.wave_live || e.x - e.size - front > u.kind.range.max(e.kind.range) {
            return;
        }
        let mut line = (0..self.units.len()).filter(|&i| !self.units[i].kind.look.flies());
        if let (Some(lead), Some(second)) = (line.next(), line.next()) {
            let (a, b) = (&self.units[lead], &self.units[second]);
            if a.kind.shot != Shot::Melee && b.kind.shot == Shot::Melee && front - b.x < RUSH_R {
                self.units[lead..=second].rotate_right(1);
            }
        }
    }

    /// How far each troop may march: the Divide, or past it when a goblin is shooting the front troop and
    /// stepping out would get this one close enough to hit it (the others stay put). Troops never walk back,
    /// so they step out at most the goblin's range from the line and never into the camp's doorway: they
    /// can't creep up to the camp. The flag is true when the troop in the lead is short-range and can't get at
    /// the shooter, or nobody can: then it has to walk in closer instead of picking troops off from out of reach.
    fn march_limits(&self) -> (Vec<f32>, bool) {
        let line = self.hold_line();
        let mut limits = vec![line; self.units.len()];
        let Some((front, _)) = self.vanguard() else { return (limits, false) };
        // a short-range troop in the lead stands in front of the ranged ones, even when they're at the flag
        let lead = self.units.iter().position(|u| !u.kind.look.flies()).expect("there's a ground troop");
        if self.units[lead].kind.shot == Shot::Melee {
            let ranged = self.units.iter().filter(|u| !u.kind.look.flies() && u.kind.shot != Shot::Melee);
            let slot = ranged.map(|u| u.x + u.size + GAP + self.units[lead].size).fold(line, f32::max);
            limits[lead] = line.max(slot.min(self.doorway()));
        }
        let Some(e) = self.enemies.iter().find(|e| !e.kind.look.flies()) else { return (limits, false) };
        let edge = e.x - e.size;
        if e.kind.shot == Shot::Melee || !self.wave_live || edge - front > e.kind.range {
            return (limits, false);
        }
        let leash = line.max((line + e.kind.range).min(self.doorway()));
        let mut room = f32::INFINITY; // how far up the troops ahead leave space
        let (mut answered, mut press) = (false, false);
        for (u, limit) in self.units.iter().zip(&mut limits).filter(|(u, _)| !u.kind.look.flies()) {
            let need = edge - u.kind.range - u.size; // where it has to stand to hit the goblin
            let end = if need <= u.x {
                answered = true;
                u.x
            } else if need <= leash.min(room - u.size) {
                answered = true;
                *limit = limit.max(need + 1.);
                need
            } else {
                limit.min(room - u.size).max(u.x)
            };
            room = end - u.size - GAP;
            if u.id == self.units[lead].id && u.kind.shot == Shot::Melee && !answered {
                press = true; // ranged troops trading shots over its head doesn't count
            }
        }
        (limits, press || !answered)
    }

    fn over_hold(&self, m: Vec2) -> bool {
        (self.track.pos(self.hold_line()) - vec2(0., 18.)).distance(m) < 24.
    }

    /// The Divide (`hold_line` in code) across the road and its flag.
    fn draw_hold(&self) {
        let x = self.hold_line();
        let p = self.track.pos(x);
        let along = (self.track.pos(x + 6.) - self.track.pos(x - 6.)).normalize_or_zero();
        let side = vec2(-along.y, along.x) * (ROAD_W / 2. - 3.);
        stick(p.x - side.x, p.y - side.y, p.x + side.x, p.y + side.y, 3., RED_C);
        stick(p.x, p.y, p.x, p.y - 38., 2., CREAM);
        tri(p - vec2(0., 39.), p - vec2(0., 23.), p + vec2(20., -31.), RED_C);
    }

    /// What the flag does: while the pointer is on it, and during the first few breaks.
    fn hold_tip(&self, m: Vec2) {
        let pointed = self.placing.is_none() && !self.aiming && self.drag.is_none() && self.over_hold(m);
        if pointed || (!self.wave_live && self.wave < DRAG_HINT_WAVES) {
            let p = self.track.pos(self.hold_line());
            let tip = "The Divide: troops hold here until the wave is cleared";
            let half = text_w(tip, 15.) / 2. + 8.;
            text_co(tip, p.x.clamp(half, W - half), p.y - 48., 15., GOLD_C);
        }
    }

    /// Between rounds, troops waiting at the casino door can be dragged to a new place in the line
    /// (the line is their marching order). Returns true while it's handling the mouse.
    fn reorder(&mut self, m: Vec2) -> bool {
        if self.wave_live || !self.retreat || self.placing.is_some() || self.aiming {
            self.drag = None;
            return false;
        }
        let at = |g: &Game, u: &Fighter| g.track.pos(u.x) - vec2(0., 22.);
        if let Some(id) = self.drag {
            if is_mouse_button_released(MouseButton::Left) {
                // drop it into the slot nearest the cursor
                let slots: Vec<Vec2> = self.units.iter().map(|u| at(self, u)).collect();
                let to = (0..slots.len()).min_by(|&a, &b| slots[a].distance(m).total_cmp(&slots[b].distance(m)));
                if let (Some(from), Some(to)) = (self.units.iter().position(|u| u.id == id), to) {
                    let u = self.units.remove(from);
                    self.units.insert(to, u);
                }
                self.drag = None;
            }
            return true;
        }
        if is_mouse_button_pressed(MouseButton::Left) && m.y < FIELD_H {
            if let Some(u) = self.units.iter().min_by(|a, b| at(self, a).distance(m).total_cmp(&at(self, b).distance(m))).filter(|u| at(self, u).distance(m) < u.size.max(12.) + 14.) {
                self.drag = Some(u.id);
                self.selected = None;
                return true;
            }
        }
        false
    }

    /// Where troop `i` stands in the line at the casino door (the front of the line is index 0).
    fn home_x(&self) -> Vec<f32> {
        let n = self.units.len();
        let mut xs = vec![0.; n];
        let mut x = 40.;
        for i in (0..n).rev() {
            xs[i] = x;
            x += self.units[i].size + self.units.get(i.wrapping_sub(1)).map_or(0., |u| u.size) + 6.;
        }
        xs
    }

    /// Sends legend `i` marching out of the casino: a super-troop for this era, power firing on the way out.
    fn send_legend(&mut self, i: usize) {
        if self.legends[i] == 0 {
            return;
        }
        self.legends[i] -= 1;
        let kind = HEROES[i];
        let heavy = &KINDS[self.age][2];
        let vet = troop_scale(self.wave) * self.b.troop_mul;
        self.next_id += 1;
        let mut f = Fighter::new(self.next_id, if kind == HeroKind::Oppenheimer { &BOMB_LEGEND } else { &LEGEND }, 0.);
        f.max_hp = heavy.hp * TROOP_BUFF.0 * vet * LEGEND_BOOST.0 * HEALTH_MUL;
        f.hp = f.max_hp;
        f.dmg = heavy.dmg * TROOP_BUFF.1 * vet * LEGEND_BOOST.1;
        f.legend = Some(kind);
        self.units.push(f); // between rounds it waits at the door with the others
        // its one-time ability waits on the shelf for the player to fire (straight away if the shelf is full)
        if self.prizes.len() < SHELF {
            self.prizes.push(Prize::Power(kind));
            self.say(self.track.start() + vec2(60., -60.), format!("{} ability ready: tap it in the corner", HEROES[i].about().name), GOLD_C, 22.);
        } else {
            self.legend_power(kind, self.track.start() + vec2(70., -10.));
        }
    }

    /// (damage multiplier, fire-rate multiplier, can hit Thieves) for a tower at `p`, from staff towers and the hero.
    fn tower_boost(&self, p: Vec2) -> (f32, f32, bool) {
        let mut out = (if self.casino.on_fire() { 2. } else { 1. }, 1., false); // hot streak: double damage
        for t in self.towers.iter().filter(|t| t.stun <= 0. && t.pos.distance(p) <= t.stats(1.).range) {
            match t.def {
                LADY_LUCK => out.0 *= 1.25,
                CARD_SHARK => out.2 = true,
                ROBO_DEALER => out.1 *= 0.8,
                _ => {}
            }
        }
        if self.led_by(HeroKind::Otzi) {
            out.0 *= 1.15;
        }
        if self.led_by(HeroKind::DocHolliday) {
            out.0 *= 1.1;
        }
        if self.led_by(HeroKind::SunTzu) {
            out.1 *= 0.8;
        }
        if self.led_by(HeroKind::Lucky) {
            out.0 *= 1.1;
            out.1 *= 0.9;
        }
        if self.led_by(HeroKind::Hammurabi) {
            out.2 = true;
        }
        if self.spell_on(HeroKind::Leonardo) {
            out.1 *= 0.4;
        }
        out
    }

    /// Saboteurs lob a bomb at the nearest working tower in reach, knocking it out for `STUN_TIME`.
    fn sabotage(&mut self, dt: f32) {
        let mut hits = vec![];
        for e in self.enemies.iter_mut().filter(|e| e.kind.look == Look::Saboteur) {
            e.ability -= dt;
            if e.ability > 0. {
                continue;
            }
            let p = self.track.pos(e.x);
            let near = self.towers.iter().enumerate()
                .filter(|(_, t)| t.stun <= 0. && t.def().fire != Fire::Farm && t.pos.distance(p) <= SABOTAGE_RANGE)
                .min_by(|a, b| a.1.pos.distance(p).total_cmp(&b.1.pos.distance(p)));
            if let Some((i, _)) = near {
                e.ability = 6.;
                e.anim = 0.3;
                hits.push((i, p));
            }
        }
        for (i, from) in hits {
            let t = &mut self.towers[i];
            t.stun = STUN_TIME;
            let pos = t.pos;
            self.tracers.push(Tracer { a: from - vec2(0., 20.), b: pos - vec2(0., 20.), t: 0.25 });
            self.rings.push(Ring { pos, r: 30., t: 0.4, color: rgb(255, 170, 70) });
            self.spark(pos - vec2(0., 16.), 10);
            self.say(pos - vec2(0., 52.), "Sabotaged!".into(), rgb(255, 170, 70), 20.);
        }
    }

    fn fire_towers(&mut self, dt: f32) {
        let mut hits: Vec<(u32, f32)> = vec![];
        let mut sparks = vec![];
        let auras: Vec<(f32, f32, bool)> = self.towers.iter().map(|t| self.tower_boost(t.pos)).collect();
        let (yu, ching, fleet) = (self.led_by(HeroKind::Yu), self.led_by(HeroKind::ChingShih), self.spell_on(HeroKind::ChingShih));
        for (t, aura) in self.towers.iter_mut().zip(auras) {
            let d = &TOWERS[t.def];
            t.anim = (t.anim - dt).max(0.);
            t.pop = (t.pop - dt).max(0.);
            t.special = (t.special - dt).max(0.);
            t.spin += dt * (0.6 + t.anim * 12.);
            if d.fire == Fire::Farm {
                continue;
            }
            if t.stun > 0. {
                t.stun -= dt;
                continue;
            }
            t.cd -= dt;
            if t.cd > 0. {
                continue;
            }
            let mut st = t.stats(self.b.tower_mul);
            let (dmg_mul, rate_mul, sees_thieves) = aura;
            st.dmg *= dmg_mul;
            st.cooldown *= rate_mul;
            if yu {
                st.range *= 1.15;
            }
            if crate::towers::in_water(t.def) {
                st.dmg *= if ching { 1.3 } else { 1. };
                st.cooldown /= if fleet { 3. } else { 1. };
            }
            let mut targets: Vec<(usize, Vec2)> = self.enemies.iter().enumerate()
                .filter(|(_, e)| sees_thieves || e.kind.look != Look::Thief)
                .filter_map(|(i, e)| { let p = self.track.pos(e.x); (p.distance(t.pos) <= st.range).then_some((i, p)) })
                .collect();
            if targets.is_empty() {
                continue;
            }
            t.cd = st.cooldown;
            t.anim = 0.3;
            match d.fire {
                Fire::Pulse | Fire::Frost => {
                    for &(i, _) in &targets {
                        hits.push((self.enemies[i].id, st.dmg));
                        if st.slow > 0. {
                            let e = &mut self.enemies[i];
                            e.slow = if e.slow_t > 0. { e.slow.max(st.slow) } else { st.slow };
                            e.slow_t = 1.6;
                        }
                    }
                    let color = if d.fire == Fire::Frost { rgb(170, 220, 245) } else { GOLD_C };
                    self.rings.push(Ring { pos: t.pos, r: st.range, t: 0.4, color });
                }
                _ => {
                    let en = &self.enemies;
                    match t.mode {
                        0 => targets.sort_by(|a, b| en[a.0].x.total_cmp(&en[b.0].x)),
                        1 => targets.sort_by(|a, b| en[b.0].x.total_cmp(&en[a.0].x)),
                        2 => targets.sort_by(|a, b| en[b.0].hp.total_cmp(&en[a.0].hp)),
                        // flyers before everyone else, then whoever is closest to the casino
                        _ => targets.sort_by(|a, b| {
                            let ground = |i: usize| !en[i].kind.look.flies();
                            ground(a.0).cmp(&ground(b.0)).then(en[a.0].x.total_cmp(&en[b.0].x))
                        }),
                    }
                    let aim = targets[0].1 - t.pos;
                    t.aim = aim.y.atan2(aim.x);
                    let muzzle = t.pos - vec2(0., 18.);
                    sfx::play(Sfx::Shot);
                    for &(i, p) in targets.iter().take(st.multi as usize) {
                        let id = en[i].id;
                        let to = p - vec2(0., 14.);
                        match d.fire {
                            Fire::Shot => {
                                hits.push((id, st.dmg));
                                self.tracers.push(Tracer { a: muzzle, b: to, t: 0.15 });
                                sparks.push(to);
                            }
                            // the Card Shark bites: one instant, heavy hit
                            Fire::Card if t.def == CARD_SHARK => {
                                hits.push((id, st.dmg));
                                self.rings.push(Ring { pos: p, r: 26., t: 0.3, color: rgb(235, 245, 250) });
                                sparks.extend([p, p - vec2(8., 10.), p + vec2(8., -6.)]);
                            }
                            Fire::Card => self.projs.push(Proj { pos: muzzle, vel: ballistic(muzzle, to, 0.22, 0.), t: 0.22, grav: 0., look: PLook::Card, target: Target::Id(id), dmg: st.dmg, splash: 0., spin: 0., tower: !sees_thieves }),
                            _ => self.projs.push(Proj { pos: muzzle, vel: ballistic(muzzle, to, 0.55, 500.), t: 0.55, grav: 500., look: PLook::Dice, target: Target::Id(id), dmg: st.dmg, splash: st.splash, spin: 0., tower: !sees_thieves }),
                        }
                    }
                }
            }
        }
        for (id, dmg) in hits {
            self.damage(Target::Id(id), dmg);
        }
        for p in sparks {
            self.spark(p, 4);
        }
    }

    // ---------- input ----------

    fn cycle_speed(&mut self) {
        self.speed = match self.selected_speed() { 1 => 2, 2 => 3, 3 => 5, _ => 1 };
        self.fast_forward = false;
    }

    fn selected_speed(&self) -> u8 {
        if self.fast_forward || self.speed == 10 { 5 } else { self.speed }
    }

    fn battle_speed(&self) -> f32 {
        let speed = self.selected_speed() as f32 * BATTLE_PACE;
        if self.casino.busy() { speed * GAMBLE_SLOW } else { speed }
    }

    fn keys(&mut self) {
        if is_key_pressed(KeyCode::Escape) {
            if self.aiming {
                self.aiming = false;
            } else if self.placing.is_some() {
                self.placing = None;
            } else if self.selected.is_some() {
                self.selected = None;
            } else {
                self.paused = !self.paused;
            }
        }
        if is_key_pressed(KeyCode::P) {
            self.paused = !self.paused;
        }
        if self.paused {
            return;
        }
        if is_key_pressed(KeyCode::F) {
            self.cycle_speed();
        }
        if is_key_pressed(KeyCode::N) {
            self.send_now();
        }
        if is_key_pressed(KeyCode::A) {
            self.toggle_auto();
        }
        if is_key_pressed(KeyCode::Q) {
            self.set_tab(ShopTab::Troops);
        }
        if is_key_pressed(KeyCode::T) {
            self.set_tab(ShopTab::Towers);
        }
        if is_key_pressed(KeyCode::E) {
            self.evolve();
        }
        if is_key_pressed(KeyCode::Z) {
            self.toggle_retreat();
        }
        if is_key_pressed(KeyCode::Backspace) && !self.training.is_empty() {
            self.cancel_order(self.training.len() - 1);
        }
        for i in 0..6 {
            if is_key_pressed(NUM_KEYS[i]) && !self.casino.big { // the shop's hidden while the casino is enlarged
                match self.tab {
                    ShopTab::Troops => self.buy_troop(troop_order(self.age)[i]),
                    ShopTab::Towers => {
                        if let Some(&t) = tower_order().get(self.first_card() + i) {
                            self.choose_tower(t); // the card in that slot of the page you're on
                        }
                    }
                    ShopTab::Heroes => {
                        if let Some(&h) = self.legend_order.get(self.first_card() + i) {
                            self.send_legend(h); // the card in that slot of the cards showing
                        }
                    }
                }
            }
        }
    }

    fn field_input(&mut self, m: Vec2, over_popup: bool) {
        if m.y < HUD_BOTTOM && self.drag.is_none() {
            return;
        }
        if self.reorder(m) {
            return;
        }
        if m.y >= FIELD_H || over_popup {
            return;
        }
        if is_mouse_button_pressed(MouseButton::Right) {
            self.placing = None;
            self.selected = None;
            self.aiming = false;
        }
        if self.aiming {
            if is_mouse_button_pressed(MouseButton::Left) {
                self.meteor(m);
            }
            return;
        }
        if let Some(k) = self.placing {
            // place on release: works as a click, and lets you drag a card onto the map (with preview) on touch
            if !is_mouse_button_released(MouseButton::Left) {
                return;
            }
            let cost = self.tower_price(TOWERS[k].cost);
            if self.tower_fits(k, m) && self.gold >= cost {
                self.gold -= cost;
                self.towers.push(Tower::new(m, k, cost));
                self.pops.push(Pop { pos: m - vec2(0., 10.), t: 0.4, color: CREAM });
                sfx::play(Sfx::Buy);
                sfx::play(sfx::tower_voice(TOWERS[k].name));
                if !(is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift)) {
                    self.placing = None;
                }
            }
        } else if is_mouse_button_pressed(MouseButton::Left) {
            self.selected = self.towers.iter().position(|t| (t.pos - vec2(0., 12.)).distance(m) < 26.);
        }
    }

    // ---------- frame ----------

    pub fn frame(&mut self, save: &mut Save, m: Vec2, dt: f32) -> Exit {
        // while the tutorial is up, the game behind it sees the pointer nowhere and gets no keys
        // (except on the guided buying steps, which let it through outside the casino and the wave controls)
        let (tour_m, m) = (m, self.tour_mouse(m));
        sfx::music(dt);
        self.plan_art();
        let before = (self.wave, self.wave_live, self.casino.busy());
        let was_paused = self.paused;
        let dropped = (self.placing.is_some() || self.drag.is_some()) && is_mouse_button_released(MouseButton::Left);
        let alive = self.over.is_none();
        if alive && self.tutorial.is_none() && self.ask_deploy.is_none() {
            self.keys();
        }
        let live = alive && !self.paused && self.ask_deploy.is_none();
        if live {
            let total = dt * self.battle_speed();
            let steps = (total / 0.02).ceil().max(1.) as i32;
            prof::zone("simulation", || {
                for _ in 0..steps {
                    self.update(total / steps as f32);
                }
            });
        }
        self.check_unlocks(save);
        if alive && self.hp <= 0. {
            sfx::play(Sfx::CasinoFall);
            self.end_run(save, false);
        }
        let live = live && self.over.is_none();
        self.tick_fx(dt);
        self.track.bake();
        clear_background(PANEL_BG);
        if self.shake > 0. {
            let k = self.shake * 16.;
            set_camera(&ShakeCam(vec2(rand::gen_range(-k, k), rand::gen_range(-k, k))));
        }
        prof::zone("battlefield", || self.draw_world(m));
        use_screen();
        let over_popup = live && self.tower_popup(m);
        let over_shelf = self.prize_shelf(m, live);
        let over_queue = self.troop_queue(m, live);
        if live {
            let over_controls = self.over_wave_controls(m);
            self.field_input(m, over_popup || over_shelf || over_queue || over_controls);
        }
        prof::zone("hud", || self.draw_hud(m, live));
        let shop_info = if !self.casino.covers_shop() {
            let sm = if self.casino.big { vec2(-10000., -10000.) } else { m }; // no clicks on the shop the casino is sliding over
            prof::zone("shop", || self.draw_shop(sm, live))
        } else { None };
        let open = live && self.tutorial.is_none(); // no stray Space-bar spins during the tour
        prof::zone("casino", || self.casino.ui(&mut self.gold, m, if live { dt } else { 0. }, open));
        if let Some(p) = self.casino.take_prize() {
            self.award(p);
        }
        self.draw_fly_coins();
        if !self.casino.big {
            if let Some((r, title, desc, stats)) = shop_info {
                info_tooltip(r, &title, &desc, &stats);
            }
        }
        if self.over.is_none() && !self.paused {
            if let Some(i) = self.ask_deploy {
                self.deploy_choice(i, m);
            }
        }
        if live {
            self.save_timer -= dt;
        }
        let input = !was_paused && (get_last_key_pressed().is_some() || is_mouse_button_pressed(MouseButton::Left) || dropped);
        if self.over.is_none() && (input || self.save_timer <= 0. || before != (self.wave, self.wave_live, self.casino.busy())) {
            self.checkpoint(save);
        }
        self.draw_toasts(dt);
        self.tutorial_ui(save, tour_m);
        self.overlay(save, m)
    }

    /// True if `item` is in the starting kit or has been unlocked.
    fn has(&self, item: Item) -> bool {
        unlocks::unlock_for(item).is_none() || self.unlocked.contains(&item.id())
    }

    fn progress(&self) -> unlocks::Progress<'_> {
        unlocks::Progress { unlocked: &self.unlocked, life: &self.life, run: &self.feats }
    }

    /// The goal still to reach for a locked `item` ("Lose 3 blackjack hands in a row (1/3)").
    fn lock_text(&self, item: Item) -> Option<String> {
        let u = unlocks::unlock_for(item).filter(|_| !self.has(item))?;
        Some(format!("{}: {}", u.name, u.goal_text(&self.progress())))
    }

    /// Counts the bets the casino settled, saves lifetime counts, and unlocks anything whose goal is now met
    /// (it's buyable straight away, with a banner).
    fn check_unlocks(&mut self, save: &mut Save) {
        if !self.has(Item::Tower(CARD_SHARK)) && self.casino.completed_natural_win() {
            self.feats.feat(Feat::Natural);
        }
        for b in std::mem::take(&mut self.casino.settled) {
            self.feats.bet(&b);
            self.vip_points += b.stake as i64; // every bet earns its stake in VIP Points, win or lose
        }
        self.feats.wave = self.feats.wave.max(self.wave as u64);
        self.feats.gold = self.feats.gold.max(self.gold.max(0) as u64);
        for (s, n) in save.life.iter_mut().zip(&mut self.feats.life) {
            *s += std::mem::take(n);
        }
        self.life = save.life;
        let fresh: Vec<&unlocks::Unlock> = UNLOCKS.iter().filter(|u| !self.has(u.item) && u.done(&self.progress())).collect();
        for u in &fresh {
            let (title, what) = match u.item {
                Item::Role(r) => ("NEW TROOPS UNLOCKED!", format!("{} troops", ["Ranged", "Melee", "Cavalry & siege", "Fire", "Flying", "Tank"][r])),
                Item::Tower(t) => ("NEW TOWER UNLOCKED!", TOWERS[t].name.to_string()),
                Item::Vip(k) => ("NEW VIP UNLOCKED!", k.about().name.to_string()),
            };
            self.toasts.push((title.into(), format!("{what}  ·  {}", u.name), 0.));
            save.unlocked.insert(u.item.id());
            self.unlocked.insert(u.item.id());
        }
        if !fresh.is_empty() {
            sfx::play(Sfx::BigWin);
            save.store();
        }
    }

    /// The unlock banners, one at a time near the top of the field.
    fn draw_toasts(&mut self, dt: f32) {
        const SHOW: f32 = 3.5;
        let Some(t) = self.toasts.first_mut() else { return };
        t.2 += dt;
        let (title, line, age) = (t.0.clone(), t.1.clone(), t.2);
        if age > SHOW {
            self.toasts.remove(0);
            return;
        }
        let a = (age * 4.).min(1.).min((SHOW - age) * 3.);
        let (bw, bh) = (460., 64.);
        let (x, y) = (W / 2. - bw / 2., 190. - (1. - a) * 20.);
        rrect(x - 3., y - 3., bw + 6., bh + 6., 14., alpha(GOLD_C, a));
        panel(x, y, bw, bh, 12., Color { a, ..rgb(70, 20, 35) });
        title_c(&title, W / 2., y + 28., 24., alpha(GOLD_C, a));
        text_c(&line, W / 2., y + 52., 16., alpha(CREAM, a));
    }

    /// VIP Points the next summon costs: 500, 1,500, 4,000, then 2.5x each (`unit_unlocks.txt`).
    fn summon_cost(&self) -> i64 {
        match self.summons {
            0 => 500,
            1 => 1500,
            n => (4000. * 2.5f64.powi(n as i32 - 2)) as i64,
        }
    }

    /// Summons VIP `i` with VIP Points (it has to be on offer: unlocked, and this era's or topping it up).
    fn summon(&mut self, i: usize) {
        let cost = self.summon_cost();
        if self.vip_points >= cost && self.legend_options().contains(&i) {
            self.vip_points -= cost;
            self.summons += 1;
            self.take_legend(i);
            sfx::play(Sfx::BigWin);
        } else {
            sfx::play(Sfx::Deny);
        }
    }

    /// Asks for this era's and the next one's art (ours and the goblins'), so it's decoded before it's
    /// needed and older eras' art is freed. Re-planned only when an age or the legends owned change.
    fn plan_art(&mut self) {
        let ga = goblin_age(self.wave);
        let owned = self.legends.iter().enumerate().fold(0u32, |m, (i, &n)| if n > 0 { m | 1 << i } else { m });
        if self.art_for == Some((self.age, ga, owned)) {
            return;
        }
        self.art_for = Some((self.age, ga, owned));
        let mut want = vec![];
        for era in [self.age, self.age + 1, ga, ga + 1] {
            for k in KINDS.get(era).into_iter().flatten() {
                want.extend([sprites::Key::Unit(k.look, false), sprites::Key::Unit(k.look, true)]);
            }
            want.extend([sprites::Key::Base(false, era), sprites::Key::Base(true, era)]);
        }
        // older troops still out on the road keep their art
        for f in self.units.iter().chain(&self.enemies) {
            want.extend([sprites::Key::Unit(f.kind.look, false), sprites::Key::Unit(f.kind.look, true)]);
        }
        for (i, &h) in HEROES.iter().enumerate() {
            let era = h.about().age;
            if owned & 1 << i != 0 || era == self.age || era == self.age + 1 {
                want.push(sprites::Key::Legend(h));
            }
        }
        sprites::plan(&want);
    }

    /// Desktop benchmark (`BTB_BENCH`): a busy Medieval-era game, kept busy by buying troops and starting waves.
    /// The screenshot tour (`BTB_SHOTS`, main.rs): set up in-game state `i`; false when there are no more.
    pub fn shot(&mut self, i: usize) -> bool {
        (self.tutorial, self.info, self.selected, self.paused, self.casino.big) = (None, None, None, false, false);
        if let Some(age) = std::env::var("BTB_AGE").ok().and_then(|v| v.parse().ok()) {
            self.age = age; // BTB_AGE=<0-5>: look at that era's casino
        }
        self.gold = 2000;
        match i {
            _ if std::env::var("BTB_MAP").is_ok() && i > 0 => return false, // just the map
            0 => self.set_tab(ShopTab::Troops),
            1 => self.set_tab(ShopTab::Towers),
            2 => self.info = Some((ShopTab::Towers, 0)),
            3 => {
                let p = self.track.pos(self.hold_line() * 0.5) + vec2(0., -70.);
                self.towers.push(Tower::new(p, 0, 150));
                self.selected = Some(self.towers.len() - 1);
            }
            4..=6 => {
                self.casino.big = true;
                self.casino.shot_tab(i - 4);
            }
            7 => self.tutorial = Some(4),
            8 => self.start_wave(),
            9 => self.paused = true,
            10 => self.over = Some((12, false)),
            11 => {
                (self.over, self.legends[0]) = (None, 1);
                self.set_tab(ShopTab::Heroes);
            }
            _ => return false,
        }
        true
    }

    pub fn shot_name(&self, i: usize) -> String {
        ["shop_troops", "shop_towers", "tooltip", "tower_popup", "casino_slots", "casino_blackjack", "casino_roulette", "tutorial", "wave", "pause", "game_over", "shop_legends"].get(i).map_or("end".into(), |s| format!("game_{s}"))
    }

    pub fn bench_tick(&mut self, frame: u32) {
        if frame == 0 {
            self.age = 2;
            self.wave = std::env::var("BTB_WAVE").ok().and_then(|v| v.parse().ok()).unwrap_or(14);
            self.fast_forward = std::env::var("BTB_FAST").is_ok(); // new 5x, matching the old 10x pace
            let mut placed = 0;
            for x in (40..1240).step_by(60) {
                for y in (100..460).step_by(50) {
                    let (p, def) = (vec2(x as f32, y as f32), [0, 1, 3, 4, 5][placed % 5]);
                    if placed < 24 && self.tower_fits(def, p) {
                        self.towers.push(Tower::new(p, def, 0));
                        placed += 1;
                    }
                }
            }
        }
        // fast-forward 40 game seconds first so the road is full, then keep it busy in real time
        let steps = if frame == 0 { 2000 } else { 1 };
        for k in 0..steps {
            self.gold = self.gold.max(100_000);
            self.hp = self.max_hp();
            if !self.wave_live && self.siege.is_none() {
                self.start_wave();
            }
            if self.units.len() < 30 && rand::gen_range(0, if frame == 0 { 20 } else { 60 }) == 0 {
                self.buy_troop(rand::gen_range(0, KINDS[self.age].len()));
            }
            if frame == 0 && k > 0 {
                self.update(0.02);
            }
        }
        if frame % 1000 == 0 {
            eprintln!("bench: wave {} towers {} troops {} goblins {}", self.wave, self.towers.len(), self.units.len(), self.enemies.len());
        }
    }

    /// `BTB_RECORD` clip `clip` (`CLIPS`): sets up a busy game in that era with everything unlocked, towers placed
    /// and a VIP sent, then keeps it going. Returns false once the clip has all its frames.
    pub fn record_tick(&mut self, clip: usize, frame: u32) -> bool {
        let (_, age, wave, vip) = CLIPS[clip];
        if frame == 0 {
            self.unlocked = UNLOCKS.iter().map(|u| u.item.id()).collect();
            self.age = age;
            self.wave = wave - 1;
            self.hp = self.max_hp();
            let mut placed = 0;
            for (n, x) in (90..1240).step_by(95).enumerate() {
                for y in (110..450).step_by(85) {
                    let (p, def) = (vec2(x as f32 + (y % 2) as f32 * 30., y as f32), tower_order()[(n * 3 + y / 85) % 9]);
                    if placed < 14 && self.tower_fits(def, p) {
                        self.towers.push(Tower::new(p, def, rand::gen_range(0, 3)));
                        placed += 1;
                    }
                }
            }
        }
        // a few game seconds first so the road is busy, then real time
        let steps = if frame == 0 { 400 } else { 1 };
        for k in 0..steps {
            self.hp = self.max_hp();
            if !self.wave_live && self.siege.is_none() {
                self.start_wave();
            }
            if self.units.len() < 14 && rand::gen_range(0, if frame == 0 { 12 } else { 45 }) == 0 {
                self.gold = 1_000_000;
                self.buy_troop(rand::gen_range(0, KINDS[self.age].len()));
            }
            self.gold = 3_450; // a believable bank on screen
            if frame == 0 && k > 0 {
                self.update(0.02);
            }
        }
        if frame == 20 {
            let i = HEROES.iter().position(|&h| h == vip).expect("a VIP");
            self.legends[i] += 1;
            self.send_legend(i);
        }
        frame < CLIP_FRAMES
    }

    fn draw_fly_coins(&self) {
        for c in self.coins.iter().filter(|c| c.t >= 0.) {
            let t = ease_out(c.t);
            let ctrl = vec2((c.from.x + GOLD_ICON.x) / 2., c.from.y.min(GOLD_ICON.y) - 140.);
            let p = c.from.lerp(ctrl, t).lerp(ctrl.lerp(GOLD_ICON, t), t);
            coin(p.x, p.y, 7. - 2. * t);
        }
    }

    fn end_run(&mut self, save: &mut Save, cashed: bool) {
        if self.feats.net > 0 {
            self.feats.feat(Feat::HouseRules); // beat the house over a whole run
        }
        self.check_unlocks(save);
        if self.over.is_some() {
            return;
        }
        let chips = chips_for(self.wave, MAPS[self.map].chip_mul);
        save.chips += chips;
        save.best[self.map] = save.best[self.map].max(self.wave);
        save.runs += 1;
        save.run = None;
        save.store();
        crate::leaderboard::submit(save, self.map, self.wave, self.kills); // the request carries on by itself
        self.over = Some((chips, cashed));
        self.paused = false;
        self.placing = None;
        self.selected = None;
    }

    // ---------- drawing ----------

    fn draw_world(&self, m: Vec2) {
        prof::zone("  ground and road", || self.track.draw_field(self.time));
        if self.track.biome != Biome::Casino {
            for i in 0..3 {
                let x = (self.clock * 14. + i as f32 * 560.) % (W + 520.) - 260.;
                draw_ellipse(x, 130. + i as f32 * 125., 190., 70., 0., Color::new(0.08, 0.1, 0.12, 0.07));
            }
        }
        self.draw_bases();
        for c in &self.corpses {
            let s = FIG * if c.boss { 1.5 } else { 1. };
            if let Some(k) = c.legend {
                if !sprites::draw_legend_corpse(k, c.pos.x, c.pos.y + 6. * s, 56. * s * 1.2, c.left, c.t) {
                    heroes::figure_at(k, c.pos + vec2(0., 4.), if c.left { -1. } else { 1. }, 0., s * 1.1, false);
                }
            } else if !sprites::draw_corpse(c.kind.look, c.pos.x, c.pos.y + 6. * s, 56. * s, c.enemy, c.left, c.t) {
                draw_fallen(c.kind, c.pos.x, c.pos.y + 4., s, c.enemy, c.left, c.t);
            }
        }

        if let Some(t) = self.selected.map(|i| &self.towers[i]) {
            let r = t.stats(self.b.tower_mul).range;
            draw_circle(t.pos.x, t.pos.y, r, Color::new(1., 1., 1., 0.14));
            draw_circle_lines(t.pos.x, t.pos.y, r, 2., Color::new(1., 1., 1., 0.6));
        }

        self.draw_hold();

        enum Item<'a> { Prop(&'a Prop), Tower(&'a Tower), Unit(&'a Fighter, bool) }
        let mut items: Vec<(f32, Item)> = vec![];
        // ponds and lakes are flat ground: always under everything (sharks swim in them)
        items.extend(self.track.props.iter().map(|p| (if matches!(p.kind, PropKind::Pond | PropKind::IcePond) { -1e4 } else { p.pos.y }, Item::Prop(p))));
        items.extend(self.towers.iter().map(|t| (t.pos.y, Item::Tower(t))));
        items.extend(self.enemies.iter().map(|f| (self.track.pos(f.x).y + 4., Item::Unit(f, true))));
        items.extend(self.units.iter().map(|f| (self.track.pos(f.x).y + 4., Item::Unit(f, false))));
        items.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, it) in items {
            match it {
                Item::Prop(p) => draw_prop(p, self.time),
                Item::Tower(t) => {
                    draw_tower(t.def, t.tiers, t.pos, t.aim, t.anim, t.spin, self.time, t.scale(), sprite_frame(TOWERS[t.def].fire, t.anim, t.cd, t.special, self.time), t.stun > 0.);
                    if t.stun > 0. {
                        stun_badge(t.pos, t.stun, self.clock);
                    }
                }
                Item::Unit(f, enemy) if self.drag != Some(f.id) || enemy => self.draw_fighter(f, enemy, None),
                Item::Unit(..) => {}
            }
        }

        for p in &self.projs {
            match p.look {
                PLook::Rock => blob(p.pos.x, p.pos.y, 3.5, rgb(150, 150, 155)),
                PLook::Boulder => gloss(p.pos.x, p.pos.y, 8., rgb(150, 150, 155)),
                PLook::Arrow => {
                    let d = p.vel.normalize_or_zero() * 14.;
                    stick(p.pos.x - d.x, p.pos.y - d.y, p.pos.x, p.pos.y, 1.5, rgb(140, 100, 65));
                }
                PLook::Bullet => draw_line(p.pos.x - p.vel.x * 0.02, p.pos.y - p.vel.y * 0.02, p.pos.x, p.pos.y, 2.5, rgb(250, 220, 120)),
                PLook::Shell => blob(p.pos.x, p.pos.y, 4.5, rgb(80, 80, 85)),
                PLook::Javelin => {
                    let d = p.vel.normalize_or_zero();
                    stick(p.pos.x - d.x * 20., p.pos.y - d.y * 20., p.pos.x, p.pos.y, 1.5, rgb(140, 100, 65));
                    draw_triangle(p.pos + d * 6., p.pos + vec2(-d.y, d.x) * 2.5, p.pos - vec2(-d.y, d.x) * 2.5, rgb(205, 150, 70));
                }
                PLook::Laser => {
                    let tail = p.pos - p.vel.normalize_or_zero() * 26.;
                    draw_line(tail.x, tail.y, p.pos.x, p.pos.y, 6., Color::new(0.3, 0.9, 1., 0.35));
                    draw_line(tail.x, tail.y, p.pos.x, p.pos.y, 2., rgb(200, 250, 255));
                }
                PLook::Plasma => {
                    draw_circle(p.pos.x, p.pos.y, 11., Color::new(0.4, 0.9, 1., 0.3));
                    blob(p.pos.x, p.pos.y, 5., rgb(170, 240, 255));
                }
                PLook::Fire => {
                    draw_circle(p.pos.x, p.pos.y, 9., Color::new(1., 0.45, 0.1, 0.35));
                    blob(p.pos.x, p.pos.y, 5., rgb(255, 150, 50));
                    draw_circle(p.pos.x, p.pos.y, 2.5, rgb(255, 235, 140));
                }
                PLook::Bomb => {
                    blob(p.pos.x, p.pos.y, 4.5, rgb(45, 42, 50));
                    draw_circle(p.pos.x + 2., p.pos.y - 4., 1.6, rgb(255, 200, 80));
                }
                PLook::AtomBomb => {
                    sprites::draw_critical_mass(p.pos.x, p.pos.y + 26., 60., None);
                }
                PLook::LegendBomb => {
                    sprites::draw_critical_mass(p.pos.x, p.pos.y + 11., 26., None);
                }
                PLook::Card => {
                    draw_rectangle_ex(p.pos.x, p.pos.y, 10., 14., DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: p.spin, color: INK });
                    draw_rectangle_ex(p.pos.x, p.pos.y, 7., 11., DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: p.spin, color: CREAM });
                    draw_circle(p.pos.x, p.pos.y, 1.8, RED_C);
                }
                PLook::Dice => {
                    draw_rectangle_ex(p.pos.x, p.pos.y, 14., 14., DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: p.spin, color: INK });
                    draw_rectangle_ex(p.pos.x, p.pos.y, 10., 10., DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: p.spin, color: CREAM });
                    draw_circle(p.pos.x, p.pos.y, 1.8, RED_C);
                }
            }
        }
        for t in &self.tracers {
            draw_line(t.a.x, t.a.y, t.b.x, t.b.y, 3., alpha(rgb(255, 225, 120), t.t / 0.15));
        }
        for r in &self.rings {
            let k = (1. - r.t / 0.4).clamp(0., 1.);
            draw_circle(r.pos.x, r.pos.y, r.r * (0.3 + 0.7 * k), alpha(r.color, 0.12 * (1. - k)));
            draw_circle_lines(r.pos.x, r.pos.y, r.r * (0.3 + 0.7 * k), 3., alpha(r.color, 0.8 * (1. - k)));
        }
        for b in &self.blasts {
            sprites::draw_critical_mass(b.pos.x, b.pos.y + 12., 220., Some(b.t));
        }
        for m in &self.meteors {
            if m.t < METEOR_FLIGHT {
                let k = (m.t / METEOR_FLIGHT).clamp(0., 1.);
                let p = m.at + vec2(-240., -380.) * (1. - k.powf(1.4));
                draw_circle_lines(m.at.x, m.at.y, METEOR_R, 2., alpha(rgb(255, 170, 75), 0.2 + 0.3 * k));
                sprites::draw_meteor(p, 112., (m.t * 20.) as usize % 4, true, 1.);
            } else {
                let elapsed = m.t - METEOR_FLIGHT;
                let frame = 4 + ((elapsed / METEOR_IMPACT * 8.) as usize).min(7);
                let fade = ((METEOR_IMPACT - elapsed) / 0.35).clamp(0., 1.);
                sprites::draw_meteor(m.at, METEOR_R * 2.4, frame, false, fade);
            }
        }
        for p in &self.pops {
            let k = 1. - p.t / 0.4;
            for j in 0..7 {
                let a = j as f32 * TAU / 7. + 0.4;
                let d = 6. + k * 26.;
                draw_circle(p.pos.x + a.cos() * d, p.pos.y + a.sin() * d * 0.7, 4. * (1. - k) + 1., p.color);
            }
        }
        for s in &self.sparks {
            let tail = s.pos - s.vel * 0.03;
            draw_line(tail.x, tail.y, s.pos.x, s.pos.y, 2.5, alpha(rgb(255, 230, 140), (s.t / 0.2).min(1.)));
        }
        for t in &self.texts {
            let rise = (1.2 - t.t) * 30.;
            text_co(&t.text, t.pos.x, t.pos.y - rise, t.size, alpha(t.color, t.t.min(1.)));
        }
        for mo in &self.motes {
            match self.track.biome {
                Biome::Casino => draw_poly(mo.pos.x, mo.pos.y, 4, 2.4, mo.spin.to_degrees(), alpha(mo.color, 0.4)),
                Biome::Forest => draw_ellipse(mo.pos.x, mo.pos.y, 4.5, 2.2 * mo.spin.sin().abs() + 0.6, mo.spin.to_degrees(), mo.color),
                Biome::Desert => draw_circle(mo.pos.x, mo.pos.y, 1.6, alpha(mo.color, 0.7)),
                Biome::Arctic => draw_circle(mo.pos.x, mo.pos.y, 2.2, alpha(mo.color, 0.9)),
            }
        }
        prof::zone("  vignette", || vignette(0., 0., W, FIELD_H, 70., 0.3));
        if self.hurt > 0. {
            let a = self.hurt * 0.6;
            let (r, z) = (Color::new(0.9, 0.1, 0.1, a), Color::new(0.9, 0.1, 0.1, 0.));
            quad_grad(0., 0., 160., FIELD_H, [r, z, z, r]);
        }
        if self.banner > 0. {
            let k = self.banner;
            let slide = if k > 1.9 { (k - 1.9) / 0.3 } else if k < 0.3 { -(0.3 - k) / 0.3 } else { 0. };
            let (cx, cy) = (W / 2. + slide * W, 190.);
            let boss = self.wave % 10 == 0;
            let fill = if boss { RED_C } else { rgb(120, 28, 48) };
            rrect(cx - 220. + 4., cy - 38. + 6., 440., 76., 18., Color::new(0., 0., 0., 0.3));
            panel(cx - 220., cy - 38., 440., 76., 18., fill);
            for i in 0..16 {
                let on = ((self.clock * 8.) as i32 + i) % 2 == 0;
                draw_circle(cx - 200. + i as f32 * 26.7, cy - 31., 2.5, if on { rgb(255, 240, 190) } else { rgb(140, 50, 55) });
                draw_circle(cx - 200. + i as f32 * 26.7, cy + 31., 2.5, if on { rgb(140, 50, 55) } else { rgb(255, 240, 190) });
            }
            text_co(&format!("WAVE {}", self.wave), cx, cy + 8., 46., GOLD_C);
            if boss {
                text_c("A goblin boss approaches!", cx, cy + 27., 15., CREAM);
            }
        }

        // between rounds: reorder the line by dragging
        if !self.wave_live && self.retreat && self.units.len() > 1 {
            if let Some(f) = self.drag.and_then(|id| self.units.iter().find(|u| u.id == id)) {
                let slots: Vec<Vec2> = self.units.iter().map(|u| self.track.pos(u.x)).collect();
                if let Some(s) = slots.iter().min_by(|a, b| a.distance(m + vec2(0., 22.)).total_cmp(&b.distance(m + vec2(0., 22.)))) {
                    draw_circle_lines(s.x, s.y, 16., 3., GOLD_C);
                }
                self.draw_fighter(f, false, Some(m + vec2(0., 22.)));
            } else if self.placing.is_none() && self.wave < DRAG_HINT_WAVES {
                // a help tip under the casino for the first few breaks, kept on screen
                let tip = "Drag troops to change their order";
                let half = text_w(tip, 15.) / 2. + 8.;
                let x = (self.track.start().x + 14.).clamp(half, W - half);
                text_co(tip, x, self.track.start().y + 58., 15., GOLD_C);
            }
        }
        self.hold_tip(m);
        self.draw_base_status();
        if self.aiming && (HUD_BOTTOM..FIELD_H).contains(&m.y) {
            let pulse = 1. + (self.clock * 6.).sin() * 0.04;
            draw_circle(m.x, m.y, METEOR_R * pulse, Color::new(1., 0.45, 0.2, 0.16));
            draw_circle_lines(m.x, m.y, METEOR_R * pulse, 2.5, rgb(255, 140, 60));
            draw_line(m.x - 12., m.y, m.x + 12., m.y, 2., rgb(255, 140, 60));
            draw_line(m.x, m.y - 12., m.x, m.y + 12., 2., rgb(255, 140, 60));
        }
        if let Some(k) = self.placing {
            if (HUD_BOTTOM..FIELD_H).contains(&m.y) {
                let ok = self.tower_fits(k, m) && self.gold >= self.tower_price(TOWERS[k].cost);
                let c = if ok { rgb(120, 220, 140) } else { rgb(235, 90, 90) };
                let r = TOWERS[k].range.max(26.);
                draw_circle(m.x, m.y, r, alpha(c, 0.18));
                draw_circle_lines(m.x, m.y, r, 2., alpha(c, 0.8));
                draw_tower(k, [0, 0], m, 0., 0., 0., 0., 1., 0, false);
            }
        }
    }

    /// Which way a fighter at road distance `x` faces: troops head along the road, goblins against it.
    /// On near-vertical stretches it keeps the side's usual facing (troops right, goblins left).
    fn faces_left(&self, x: f32, enemy: bool) -> bool {
        let dx = self.track.pos(x + 12.).x - self.track.pos(x - 12.).x;
        let dx = if enemy { -dx } else { dx };
        if dx.abs() < 6. { enemy } else { dx < 0. }
    }

    /// `at` draws it somewhere else (a troop being dragged follows the cursor).
    fn draw_fighter(&self, f: &Fighter, enemy: bool, at: Option<Vec2>) {
        let p = at.unwrap_or_else(|| self.track.pos(f.x));
        let s = FIG * if f.boss { 1.5 } else { 1. };
        let left = if !enemy && f.back { self.faces_left(f.x, true) } else if !enemy && self.retreat && f.moving { !self.faces_left(f.x, false) } else { self.faces_left(f.x, enemy) };
        if f.kind.look == Look::HordeRider && f.moving {
            let dir = if left { -1. } else { 1. };
            let charge = (f.charge_t / 1.2).clamp(0., 1.);
            for k in 0..3 {
                let t = (self.time * 8. + f.id as f32 * 0.19 + k as f32 * 0.31).fract();
                draw_ellipse(p.x - dir * (14. + t * 25.), p.y + 4. + t * 3., 2. + t * 3., 1. + t * 1.4, 0., alpha(rgb(190, 155, 100), (1. - t) * (0.18 + charge * 0.22)));
            }
            if charge > 0. {
                for y in [13., 20.] {
                    draw_line(p.x - dir * 32., p.y - y, p.x - dir * 16., p.y - y, 1.5, alpha(GOLD_C, charge * 0.55));
                }
            }
        }
        shadow(p.x, p.y + 4., f.size * 0.9, 5.);
        if f.slow_t > 0. {
            draw_ellipse(p.x, p.y + 4., f.size + 4., 8., 0., alpha(rgb(160, 215, 245), 0.7));
        }
        if f.rallied {
            draw_ellipse_lines(p.x, p.y + 4., f.size + 3., 7., 0., 2., alpha(rgb(230, 70, 50), 0.8));
        }
        let flies = f.kind.look.flies();
        let p = if flies { p - vec2(0., 34. + (self.time * 3. + f.id as f32).sin() * 3.) } else { p };
        if f.burn_t > 0. {
            for k in 0..3 {
                let flick = (self.time * 12. + k as f32 * 2.1 + f.id as f32).sin();
                draw_circle(p.x - 8. + k as f32 * 8., p.y - 28. - flick * 3., 4. + flick, Color::new(1., 0.5 + 0.2 * flick, 0.1, 0.8));
            }
        }
        // the walk cycle keeps pace with the unit, so a slow mammoth doesn't shuffle its legs like a sprinter
        let walk = if f.moving { (self.time + f.id as f32 * 0.37) * (f.speed / 45.).clamp(0.6, 1.3) } else { 0. };
        let windup = !f.moving && f.cd > 0. && f.cd < 0.35;
        if let Some(k) = f.legend {
            // a golden glow marks a legend; it uses its own animated strip (or its sticker figure)
            let glow = 0.5 + 0.5 * (self.clock * 4.).sin();
            draw_ellipse(p.x, p.y + 4., 20., 7., 0., alpha(GOLD_C, 0.35 + 0.2 * glow));
            let pose = if f.power_t > 0. {
                sprites::Pose::Power
            } else if f.anim > 0.15 {
                sprites::Pose::Release
            } else if f.anim > 0. && matches!(k, HeroKind::Oppenheimer | HeroKind::Florence) {
                sprites::Pose::FollowThrough
            } else if windup {
                sprites::Pose::Windup
            } else if f.flash > 0. {
                sprites::Pose::Hurt
            } else if walk != 0. {
                sprites::Pose::Walk(walk * 7.)
            } else {
                sprites::Pose::Idle
            };
            let tint = if f.flash > 0. { rgb(255, 200, 200) } else { WHITE };
            if !sprites::draw_legend(k, p.x, p.y + 6., 56. * s * 1.2, left, pose, tint) {
                heroes::figure_at(k, p + vec2(0., 4.), if left { -1. } else { 1. }, f.anim / 0.3, s * 1.1, false);
            }
        } else {
            draw_figure(f.kind, p.x, p.y + 4., s, enemy, left, walk, f.anim, f.flash > 0., windup);
        }
        if f.hp < f.max_hp {
            let (w, y) = (if f.boss { 50. } else { 30. }, p.y - 62. * s);
            rrect(p.x - w / 2. - 2., y - 2., w + 4., 8., 4., INK);
            rrect(p.x - w / 2., y, (w * f.hp / f.max_hp).max(4.), 4., 2., if enemy { rgb(225, 85, 80) } else { rgb(110, 200, 120) });
        }
    }

    /// Both bases and the camp archer, using the map's own art
    fn draw_bases(&self) {
        let stand = self.track.len() - CAMP_FRONT;
        let target = self.units.iter().any(|u| stand - u.x <= CAMP_REACH);
        let frame = if self.camp_hp <= 0. { 3 } else if self.camp_anim > 0. { 2 } else if target && self.camp_cd < 0.4 { 1 } else { 0 };
        self.track.draw_bases(self.age, goblin_age(self.wave.max(1)), self.clock, frame);
    }

    fn base_badges(&self) -> (Rect, Rect) {
        // The modern casino has a tall neon star above its sign
        let height = if self.age == 4 && self.track.biome != Biome::Casino { 174. } else { 142. };
        let casino = Rect::new(8., (self.track.start().y - height - BASE_STATUS_H).max(8.), 168., 24.);
        let roof = self.track.end().y - if self.track.biome == Biome::Casino { 138. } else { 150. };
        // clear of the corner controls at their biggest (touch) size, so the badge never moves mid-run
        let camp = Rect::new(W - 176., (roof - BASE_STATUS_H).max(Self::play_controls(1.5).1.bottom() + 8.), 168., 24.);
        (casino, camp)
    }

    /// (Start wave, Auto): the top right corner.
    /// `k` scales them (1.5 on touch screens, `hud_k`).
    fn wave_controls(k: f32) -> (Rect, Rect) {
        let (sw, aw, h) = (120. * k, 64. * k, 32. * k);
        (Rect::new(W - 14. - aw - 8. - sw, 10., sw, h), Rect::new(W - 14. - aw, 10., aw, h))
    }

    /// (Pause / play, fast forward): just below the wave controls, reaching into the field.
    fn play_controls(k: f32) -> (Rect, Rect) {
        let (pw, fw, h, y) = (44. * k, 76. * k, 32. * k, 10. + 32. * k + 14.);
        (Rect::new(W - 14. - pw, y, pw, h), Rect::new(W - 14. - pw - 8. - fw, y, fw, h)) // fast forward left of pause
    }

    fn over_wave_controls(&self, m: Vec2) -> bool {
        let ((start, auto), (pause, speed)) = (Self::wave_controls(hud_k()), Self::play_controls(hud_k()));
        [start, auto, pause, speed].iter().any(|r| r.contains(m))
    }

    fn age_progress(&self) -> f32 {
        match EVOLVE_XP.get(self.age) {
            Some(&need) => (self.xp as f32 / need as f32).clamp(0., 1.),
            None => 1.,
        }
    }

    fn casino_status(&self) -> (String, Color) {
        if self.age == LAST_AGE {
            ("Max age".into(), rgb(55, 110, 150))
        } else if self.xp >= EVOLVE_XP[self.age] {
            ("Ready!".into(), rgb(40, 140, 90))
        } else {
            (format!("XP {}%", self.xp * 100 / EVOLVE_XP[self.age]), rgb(60, 130, 190))
        }
    }

    fn goblin_status(&self) -> (&'static str, String, f32) {
        let ga = goblin_age(self.wave);
        let progress = if ga == LAST_AGE { 1. } else { (self.wave - ga as u32 * AGE_WAVES) as f32 / AGE_WAVES as f32 };
        let wave = if self.wave == 0 { "Ready".into() } else { format!("Wave {}", self.wave) };
        (AGES[ga], wave, progress)
    }

    fn draw_base_status(&self) {
        let (casino, camp) = self.base_badges();
        let (xp, fill) = self.casino_status();
        bar_pill(casino, self.age_progress(), fill, AGES[self.age], &xp);
        gloss(casino.x + 14., casino.y + 12., 9., GOLD_C);
        suit(0, casino.x + 14., casino.y + 12., 5., DARK);
        let y = casino.y + casino.h + 9.;
        rrect(casino.x, y - 9., 55., 18., 9., INK);
        suit(1, casino.x + 10., y, 5., rgb(255, 100, 110));
        text_r(&format!("{}", self.hp.max(0.).ceil() as i32), casino.x + 50., y + 4.5, 13., CREAM);
        health_bar(casino.x + 58., y - 4., self.hp / self.max_hp(), TEAL);

        let (age, wave, progress) = self.goblin_status();
        bar_pill(camp, progress, RED_C, age, &wave);
        gloss(camp.x + 14., camp.y + 12., 9., rgb(150, 190, 95));
        skull(camp.x + 14., camp.y + 12., 0.52);
        if self.camp_hp > 0. && (self.camp_hp < self.camp_max || self.siege.is_some()) {
            health_bar(camp.x + (camp.w - 110.) / 2., camp.y + camp.h + 5., self.camp_hp / self.camp_max, RED_C);
        }
    }

    fn draw_hud(&mut self, m: Vec2, live: bool) {
        let left = self.queue.len() + self.enemies.len();
        let title = if self.wave_live {
            if self.wave % 10 == 0 { format!("Wave {}: Boss wave! {left} left", self.wave) } else { format!("Wave {}: {left} goblins left", self.wave) }
        } else if let Some(left) = self.siege {
            format!("Storm the camp! {}s", left.ceil() as i32)
        } else if self.auto_start {
            format!("Next wave starts in {}s", self.break_t.max(0.).ceil() as i32)
        } else if self.wave == 0 {
            "Get ready! Start the first wave when you are".to_string()
        } else {
            format!("Wave {} cleared! Start the next when ready", self.wave)
        };
        // pause / play and fast forward, as icons
        let on = self.over.is_none();
        let k = hud_k();
        let (pause, speed) = Self::play_controls(k);
        // the wave message is centred, clear of the controls in the top right
        let room = 2. * (Self::wave_controls(k).0.x - W / 2.) - 24.;
        let size = if title_w(&title, 26.) > room { 22. } else { 26. };
        text_co(&title, W / 2., 34., size, CREAM);
        if button(pause, "", on, m, PILL, CREAM, 16.) {
            self.paused = !self.paused;
        }
        let c = pause.center();
        if self.paused {
            draw_triangle(c + vec2(-6., -9.) * k, c + vec2(-6., 9.) * k, c + vec2(9., 0.) * k, CREAM); // play
        } else {
            draw_rectangle(c.x - 7. * k, c.y - 8. * k, 5. * k, 16. * k, CREAM);
            draw_rectangle(c.x + 2. * k, c.y - 8. * k, 5. * k, 16. * k, CREAM);
        }
        let (fill, ink) = if self.selected_speed() == 5 { (GOLD_C, DARK) } else { (PILL, CREAM) };
        if button(speed, "", on, m, fill, ink, 16.) {
            self.cycle_speed();
        }
        let c = vec2(speed.x + 22. * k, speed.center().y);
        for dx in [-8., 2.] {
            draw_triangle(c + vec2(dx, -8.) * k, c + vec2(dx, 8.) * k, c + vec2(dx + 10., 0.) * k, ink);
        }
        text_c(&format!("{}x", self.selected_speed()), speed.x + 54. * k, speed.center().y + 6. * k, 17. * k, ink);

        // top right: start the next wave (glowing red while one is waiting) and auto start
        let (start, auto) = Self::wave_controls(k);
        let label = format!("Start wave {}", self.wave + 1);
        if self.wave_live {
            button(start, &label, false, m, PILL, CREAM, 15. * k); // greyed out while a wave runs
        } else {
            let pulse = 0.5 + 0.5 * (self.clock * 3.).sin();
            rrect(start.x - 3., start.y - 3., start.w + 6., start.h + 6., 16., alpha(rgb(255, 90, 80), 0.18 + 0.2 * pulse));
            let fill = mix(rgb(205, 40, 50), rgb(240, 70, 70), pulse);
            if button(start, &label, on, m, fill, CREAM, 15. * k) {
                self.send_now();
            }
        }
        let (fill, ink) = if self.auto_start { (GREEN_C, CREAM) } else { (PILL, CREAM) };
        if button(auto, "Auto", on, m, fill, ink, 15. * k) {
            self.toggle_auto();
        }
        let mut y = HUD_BOTTOM + 4.;
        if live && self.placing.is_some() {
            text_co("Tap or drag onto the map to place", W / 2. - 60., y + 19., 16., CREAM);
            if button(Rect::new(W / 2. + 100., y, 100., 28.), "Cancel", true, m, RED_C, CREAM, 15.) {
                self.placing = None;
            }
            y += 36.;
        }
        if live && self.casino.busy() {
            panel(W / 2. - 150., y, 300., 22., 11., rgb(240, 175, 70));
            text_c(&format!("Gambling: battle slowed to {}x", self.battle_speed() / BATTLE_PACE), W / 2., y + 16., 15., DARK);
            y += 30.;
        }
        if self.aiming {
            panel(W / 2. - 150., y, 300., 22., 11., rgb(255, 140, 60));
            text_c("Tap the road to drop the meteor", W / 2., y + 16., 15., DARK);
            y += 30.;
        }
        self.special_warning(y);
    }

    /// Warns about Thieves/Saboteurs in the coming wave: during the break before it and its first seconds.
    /// The first wave a type ever appears gets a bigger "NEW ENEMY" callout.
    fn special_warning(&self, y: f32) {
        let w = if self.wave_live { self.wave } else { self.wave + 1 };
        if self.wave_live && self.banner <= 0. {
            return; // shown through the break and the wave's opening banner, then out of the way
        }
        // a special round, then the first wave a goblin-only creature ever shows up
        let mut rows: Vec<(&Kind, String, &str)> = vec![];
        if let Some(&(s, name, tip, _)) = special_round(w).and_then(|s| SPECIALS.iter().find(|x| x.0 == s)) {
            let k = match s {
                Special::Heist => &THIEF,
                Special::Sabotage => &SABOTEUR,
                Special::AirRaid => &BAT_RIDER,
                Special::Stampede => &KINDS[goblin_age(w)][0],
                Special::TrollMarch => &TROLL,
                Special::Siege => &BATTERING_RAM,
            };
            rows.push((k, format!("{name} ROUND INCOMING!"), tip));
        }
        rows.extend(UNIQUES.iter().filter(|u| u.2 == w).map(|u| (u.1, format!("NEW ENEMY: {}!", u.1.name), u.5)));
        let pulse = 0.5 + 0.5 * (self.clock * 5.).sin();
        for (i, (k, title, tip)) in rows.into_iter().enumerate() {
            let (bw, bh) = (430., 46.);
            let (x, y) = (W / 2. - bw / 2., y + i as f32 * (bh + 6.));
            rrect(x - 2., y - 2., bw + 4., bh + 4., 12., mix(rgb(255, 210, 80), rgb(255, 120, 60), pulse));
            panel(x, y, bw, bh, 11., rgb(70, 20, 35));
            draw_figure(k, x + 26., y + bh - 4., 0.62, true, true, 0., 0., false, false);
            title_at(&title, x + 52., y + 20., 18., GOLD_C);
            text_at(tip, x + 52., y + 38., 14., rgb(240, 200, 190));
        }
    }

    fn draw_shop(&mut self, m: Vec2, live: bool) -> Option<(Rect, String, String, String)> {
        draw_rectangle(0., FIELD_H, W, H - FIELD_H, PANEL_BG);
        draw_rectangle(0., FIELD_H, W, 4., rgb(205, 170, 95));
        let pulse = 1. + self.gold_pulse * 1.2;
        coin(GOLD_ICON.x, GOLD_ICON.y, 15. * pulse);
        // the number hops and flashes instead of growing: every new font size re-uploads the whole glyph
        // texture, and gold changes many times a second in a fight (that caused visible stutters)
        // VIP Points sit right of the gold (user request); a big bank steps the gold down a size so both fit before the tabs
        let (gold, vip) = (self.gold.to_string(), short_num(self.vip_points.min(i32::MAX as i64) as i32));
        let vip_w = text_w("VIP pts", 12.).max(text_w(&vip, 18.));
        let room = shop_tab(0).x - 62. - vip_w;
        let size = [38., 32., 26.].into_iter().find(|&s| text_w(&gold, s) <= room).unwrap_or(22.);
        text_at(&gold, 52., 514. - self.gold_pulse * 30., size, if self.gold_pulse > 0. { rgb(255, 230, 140) } else { CREAM });
        let vx = 52. + text_w(&gold, size) + 10.;
        text_at("VIP pts", vx, 498., 12., rgb(230, 190, 210));
        text_at(&vip, vx, 516., 18., GOLD_C);
        for (i, (tab, name)) in [(ShopTab::Troops, "Troops"), (ShopTab::Towers, "Towers"), (ShopTab::Heroes, "VIPs")].into_iter().enumerate() {
            let sel = self.tab == tab;
            let r = shop_tab(i);
            if button(r, name, true, m, if sel { GOLD_C } else { rgb(120, 28, 48) }, if sel { DARK } else { CREAM }, 16.) {
                self.set_tab(tab);
            }
            if tab == ShopTab::Heroes && self.new_hero {
                gloss(r.right() - 4., r.y + 2., 6. + (self.clock * 6.).sin(), RED_C);
            }
        }
        self.evolve_bar(evolve_rect(), m, live);

        let pressed = is_mouse_button_pressed(MouseButton::Left);
        let mut hover_info = None;
        let mut info_rect = None;
        match self.tab {
            ShopTab::Troops => {
                // this era's six troops (one per role), cheapest first
                for (pos, &i) in troop_order(self.age).iter().enumerate() {
                    let (k, slot) = (&KINDS[self.age][i], i);
                    let cost = self.troop_price(k.cost);
                    let r = card_rect(pos, -1.);
                    let unlocked = self.has(Item::Role(i));
                    let on = live && unlocked && self.gold >= cost;
                    let badge = vec2(r.x + 14., r.y + 38.);
                    let over_badge = badge.distance(m) < 14.;
                    let (clicked, lift) = card(r, live && unlocked, m, if on { CREAM } else { rgb(165, 150, 142) });
                    if clicked && !over_badge {
                        self.buy_troop(slot);
                    }
                    let (cx, y) = (r.x + r.w / 2., r.y + lift);
                    let tc = if on { DARK } else { rgb(95, 75, 80) };
                    text_c(k.name, cx, y + 20., 14. * ((r.w - 10.) / text_w(k.name, 14.)).min(1.), tc);
                    // big units (chariots, elephants...) are drawn larger on the field: cap their card height to clear the name
                    // (a phone's wider cards have room for bigger figures)
                    let (big, room): (f32, f32) = if phone() { (1.9, 112.) } else { (1.55, 100.) }; // as big as the towers (user request)
                    let fig = big.min(room / (56. * sprites::unit_scale(k.look)));
                    sprites::silhouette(!unlocked);
                    draw_figure(k, cx, y + 124., fig, false, false, 0., 0., false, false);
                    sprites::silhouette(false);
                    if let Some(u) = unlocks::unlock_for(Item::Role(i)).filter(|_| !unlocked) {
                        locked_overlay(r, y, u.name);
                    } else {
                        coin(r.x + 20., y + 155., 9.);
                        text_at(&cost.to_string(), r.x + 34., y + 163., 21., tc);
                    }
                    info_badge(badge + vec2(0., lift), over_badge || self.info == Some((ShopTab::Troops, i)));
                    if over_badge {
                        hover_info = Some((ShopTab::Troops, i));
                    }
                    if self.info == Some((ShopTab::Troops, i)) || over_badge {
                        info_rect = Some(r);
                    }
                }
            }
            ShopTab::Towers => {
                // the cards see the row's pointer; the page arrow sits outside the row, so it gets the real one
                let page_m = m;
                let m = self.scroll_row(m, TOWERS.len());
                clip(Some(card_row()));
                for (slot, &i) in tower_order().iter().enumerate() {
                    let d = &TOWERS[i];
                    let cost = self.tower_price(d.cost);
                    let r = card_rect(slot, self.scroll);
                    if r.right() < card_row().x || r.x > card_row().right() {
                        continue;
                    }
                    let unlocked = self.has(Item::Tower(i));
                    let on = live && unlocked && self.gold >= cost;
                    let fill = if self.placing == Some(i) { rgb(250, 215, 110) } else if on { CREAM } else { rgb(165, 150, 142) };
                    let badge = vec2(r.x + 14., r.y + 38.);
                    let over_badge = badge.distance(m) < 14.;
                    let (clicked, lift) = card(r, live && unlocked, m, fill);
                    if clicked && !over_badge {
                        self.choose_tower(i);
                    }
                    let (cx, y) = (r.x + r.w / 2., r.y + lift);
                    let tc = if on { DARK } else { rgb(95, 75, 80) };
                    text_c(d.name, cx, y + 20., (14. * ((r.w - 10.) / text_w(d.name, 14.)).min(1.)).floor(), tc);
                    // static icon: idle frame, no animation clock
                    let (foot, scale) = if phone() { (102., 1.3) } else { (106., 1.25) }; // big in their cards (user request)
                    sprites::silhouette(!unlocked);
                    draw_tower(i, [0, 0], vec2(cx, y + foot), 0., 0., 0., 0., scale, 0, false);
                    sprites::silhouette(false);
                    if let Some(u) = unlocks::unlock_for(Item::Tower(i)).filter(|_| !unlocked) {
                        locked_overlay(r, y, u.name);
                    } else {
                        text_c(d.blurb, cx, y + 140., 13., tc);
                        coin(r.x + 20., y + 155., 9.);
                        text_at(&cost.to_string(), r.x + 34., y + 163., 21., tc);
                    }
                    info_badge(badge + vec2(0., lift), over_badge || self.info == Some((ShopTab::Towers, i)));
                    if over_badge {
                        hover_info = Some((ShopTab::Towers, i));
                    }
                    if self.info == Some((ShopTab::Towers, i)) || over_badge {
                        info_rect = Some(r);
                    }
                }
                clip(None);
                self.page_button(page_m, TOWERS.len());
            }
            ShopTab::Heroes => {
                let page_m = m;
                let m = self.scroll_row(m, HEROES.len());
                clip(Some(card_row()));
                let (offers, cost) = (self.legend_options(), self.summon_cost());
                for (slot, i) in self.legend_order.clone().into_iter().enumerate() {
                    let kind = HEROES[i];
                    let a = kind.about();
                    let have = self.legends[i];
                    let open = have > 0;
                    let here = self.led_by(kind);
                    let r = card_rect(slot, self.scroll);
                    if r.right() < card_row().x || r.x > card_row().right() {
                        continue;
                    }
                    let badge = vec2(r.x + 14., r.y + 38.);
                    let over_badge = badge.distance(m) < 14.;
                    let offered = !open && !here && offers.contains(&i);
                    let afford = self.vip_points >= cost;
                    let fill = if open || offered && afford { CREAM } else if offered { rgb(200, 185, 170) } else { rgb(120, 105, 110) };
                    let (clicked, lift) = card(r, live && (open || offered && afford), m, fill);
                    if clicked && !over_badge {
                        self.tap = Some(i); // sent on release, so swiping the row never sends one by accident
                    }
                    let (cx, y) = (r.x + r.w / 2., r.y + lift);
                    let name = kind.card_name();
                    let size = (14. * ((r.w - 10.) / text_w(name, 14.)).min(1.)).floor(); // long names shrink to fit the card
                    text_c(name, cx, y + 20., size, if open || offered { DARK } else { CREAM });
                    // the legend's own sprite (black silhouette until you have one), or its figure if it has no strip
                    draw_ellipse(cx, y + 121., 24., 7., 0., alpha(INK, 0.25));
                    let lit = open || offered;
                    if !sprites::draw_legend(kind, cx, y + 124., if phone() { 96. } else { 82. }, false, sprites::Pose::Idle, if lit { WHITE } else { Color::new(0.1, 0.05, 0.08, 1.) }) {
                        heroes::draw(kind, vec2(cx, y + 118.), 1., 0., 0.95, !lit);
                    }
                    let lock = unlocks::unlock_for(Item::Vip(kind)).filter(|_| !self.has(Item::Vip(kind)));
                    if lock.is_some() {
                        sprites::draw_icon(sprites::Key::Lock, vec2(cx, y + 86.), 40., WHITE);
                    }
                    let era = if AGES[a.age].ends_with("Age") { AGES[a.age].to_string() } else { format!("{} Age", AGES[a.age]) }; // "Medieval Age"
                    let (line, last) = if open {
                        ("Tap to send".to_string(), format!("x{have}"))
                    } else if here {
                        ("Fighting!".to_string(), String::new())
                    } else if offered {
                        ("Summon for".to_string(), format!("{} pts", short_num(cost.min(i32::MAX as i64) as i32)))
                    } else if let Some(u) = lock {
                        ("Unlock with".to_string(), u.name.to_string())
                    } else {
                        ("From the".to_string(), era)
                    };
                    let c = if open || offered { DARK } else if here { rgb(255, 220, 120) } else { CREAM };
                    text_c(&line, cx, y + 146., 13., c);
                    let size = (15. * ((r.w - 8.) / text_w(&last, 15.)).min(1.)).floor();
                    text_c(&last, cx, y + 164., if open { 17. } else { size }, if open { rgb(40, 130, 80) } else if offered && !afford { RED_C } else if offered { DARK } else { GOLD_C });
                    info_badge(badge + vec2(0., lift), over_badge || self.info == Some((ShopTab::Heroes, i)));
                    if over_badge {
                        hover_info = Some((ShopTab::Heroes, i));
                    }
                    if self.info == Some((ShopTab::Heroes, i)) || over_badge {
                        info_rect = Some(r);
                    }
                }
                clip(None);
                self.page_button(page_m, HEROES.len());
            }
        }
        // (i) badges: hover to peek, tap to pin (phones); any other tap closes a pinned tooltip
        if pressed && m.y >= FIELD_H {
            self.info = match hover_info {
                Some(h) if self.info != Some(h) => Some(h),
                _ => None,
            };
        }
        let shown = hover_info.or(self.info.filter(|i| i.0 == self.tab));
        if let (Some((tab, i)), Some(r)) = (shown, info_rect) {
            let (title, desc, stats) = self.card_info(tab, i);
            Some((r, title, desc, stats))
        } else { None }
    }

    fn set_tab(&mut self, tab: ShopTab) {
        if self.tab != tab {
            (self.scroll, self.scroll_to, self.swipe, self.tap) = (0., 0., None, None);
        }
        if tab == ShopTab::Heroes {
            self.new_hero = false;
        }
        self.tab = tab;
        if tab == ShopTab::Heroes {
            self.sort_legends();
        }
    }

    /// The first card showing in the Towers / Legends row (number keys 1-6 act on the six from there).
    fn first_card(&self) -> usize {
        (self.scroll_to / card_step()).round() as usize
    }

    /// Scrolls the Towers / Legends row (they hold more than six cards): the mouse wheel over it, a finger (or the
    /// mouse) swiped sideways, or the arrow. It settles on whole cards. Returns the pointer the cards should see:
    /// far away outside the row or during a swipe, so a swipe never buys, places or sends anything.
    fn scroll_row(&mut self, m: Vec2, cards: usize) -> Vec2 {
        let max = cards.saturating_sub(6) as f32 * card_step();
        let over = card_row().contains(m);
        let (wx, wy) = mouse_wheel();
        let notch = if wy != 0. { -wy } else { wx };
        if over && notch != 0. {
            self.scroll_to += notch.signum() * card_step();
        }
        if over && is_mouse_button_pressed(MouseButton::Left) {
            self.swipe = Some((m, self.scroll, false));
        }
        let mut swiping = false;
        if let Some((from, start, moved)) = self.swipe {
            let d = m - from;
            // sideways and still on the row: a swipe (dragging a tower up onto the map is not)
            let moved = moved || (d.x.abs() > 10. && d.x.abs() > 2. * d.y.abs());
            if is_mouse_button_down(MouseButton::Left) {
                if moved {
                    self.scroll = (start - d.x).clamp(0., max);
                    self.scroll_to = self.scroll;
                    self.placing = None;
                    self.tap = None;
                    swiping = true;
                }
                self.swipe = Some((from, start, moved));
            } else {
                if moved {
                    self.scroll_to = (self.scroll / card_step()).round() * card_step();
                } else if let Some(i) = self.tap.take() {
                    if self.legends[i] > 0 { self.send_legend(i) } else { self.summon(i) }
                }
                self.swipe = None;
            }
        }
        self.scroll_to = self.scroll_to.clamp(0., max);
        if !swiping {
            self.scroll += (self.scroll_to - self.scroll) * (1. - (-14. * get_frame_time()).exp());
        }
        if over && !swiping { m } else { vec2(-10000., -10000.) }
    }

    /// The arrow at the end of the scrolling card row: a page of six further on, back to the start at the end.
    fn page_button(&mut self, m: Vec2, cards: usize) {
        let pages = cards.div_ceil(6);
        let max = cards.saturating_sub(6) as f32 * card_step();
        let r = page_rect();
        if button(r, ">", true, m, rgb(120, 28, 48), CREAM, 26.) {
            self.scroll_to = if self.scroll_to >= max - 1. { 0. } else { (self.scroll_to + 6. * card_step()).min(max) };
        }
        let page = if self.scroll_to >= max - 1. && max > 0. { pages } else { self.first_card() / 6 + 1 };
        text_c(&format!("{page}/{pages}"), r.center().x, r.bottom() - 10., 13., CREAM);
    }

    /// Blue XP bar in the shop's top-right corner; it lights up and becomes the Evolve button once full.
    fn evolve_bar(&mut self, r: Rect, m: Vec2, live: bool) {
        if self.age >= LAST_AGE {
            rrect(r.x, r.y, r.w, r.h, r.h / 2., rgb(55, 110, 150));
            text_co("Max age", r.x + r.w / 2., r.y + 19., 15., CREAM);
            return;
        }
        let need = EVOLVE_XP[self.age];
        if live && self.xp >= need {
            let c = mix(rgb(90, 170, 220), rgb(150, 215, 245), 0.5 + 0.5 * (self.time * 5.).sin());
            if button(r, &format!("EVOLVE to {} (E)", AGES[self.age + 1]), true, m, c, DARK, 14.) {
                self.evolve();
            }
            return;
        }
        let frac = self.age_progress();
        rrect(r.x, r.y, r.w, r.h, r.h / 2., rgb(40, 50, 75));
        if frac > 0. {
            rrect_grad(r.x + 2., r.y + 2., ((r.w - 4.) * frac).max(r.h - 4.), r.h - 4., (r.h - 4.) / 2., rgb(120, 195, 235), rgb(60, 130, 190));
        }
        text_co(&format!("{} / {} XP", short_num(self.xp.min(need)), short_num(need)), r.x + r.w / 2., r.y + 19., 14., CREAM);
    }

    /// (name, description, stats line) for a shop card's info tooltip.
    fn card_info(&self, tab: ShopTab, i: usize) -> (String, String, String) {
        match tab {
            ShopTab::Troops => {
                let k = &KINDS[self.age][i];
                let vet = troop_scale(self.wave);
                let (dmg, hp) = (k.dmg * self.b.troop_mul * TROOP_BUFF.1 * vet, k.hp * self.b.troop_mul * TROOP_BUFF.0 * vet * HEALTH_MUL);
                let kind = if k.look.flies() {
                    "Flying"
                } else if k.look.is_tank() {
                    "Tank"
                } else if k.shot == Shot::Fire {
                    "Burns"
                } else if k.shot == Shot::Melee {
                    "Melee"
                } else {
                    "Ranged"
                };
                let stats = self.lock_text(Item::Role(i)).unwrap_or_else(|| format!("{} dmg/s  ·  {} hp  ·  {kind}", (dmg / k.cooldown).round(), hp.round()));
                (k.name.to_string(), troop_desc(k.look).to_string(), stats)
            }
            ShopTab::Towers => {
                let d = &TOWERS[i];
                let st = Tower::new(Vec2::ZERO, i, 0).stats(self.b.tower_mul);
                let stats = match d.fire {
                    Fire::Farm => format!("~{} gold per wave  ·  no attack", (st.income as f32 * 1.5 * self.b.farm_mul * (1. + self.casino.heat)).round()),
                    Fire::Pulse | Fire::Frost => format!("{} dmg/s to all in range  ·  range {}", (st.dmg / st.cooldown).round(), st.range.round()),
                    _ => format!("{} dmg/s  ·  range {}", (st.dmg * st.multi as f32 / st.cooldown).round(), st.range.round()),
                };
                (d.name.to_string(), tower_desc(i).to_string(), self.lock_text(Item::Tower(i)).unwrap_or(stats))
            }
            ShopTab::Heroes => {
                let a = HEROES[i].about();
                let stats = self.lock_text(Item::Vip(HEROES[i])).unwrap_or_else(|| format!("Passive: {}", a.bonus));
                (format!("{}, {}", a.name, a.who), format!("{}  One-time ability: {}", HEROES[i].blurb(), a.power), stats)
            }
        }
    }

    /// Upgrade panel for the selected tower. Returns true while the mouse is over it.
    /// The upgrade / sell popup for a tower at `pos`: beside it, on the side with more room. A phone's is 1.3x
    /// bigger all round (`popup_k`), to fit its bigger text.
    fn popup_rect(pos: Vec2) -> Rect {
        let k = Self::popup_k();
        let (w, h) = (340. * k, 228. * k);
        let x = if pos.x < W / 2. { pos.x + 34. } else { pos.x - 34. - w };
        Rect::new(x, (pos.y - h / 2.).clamp(84., FIELD_H - h - 6.), w, h)
    }

    fn popup_k() -> f32 {
        if phone() { 1.3 } else { 1. }
    }

    /// The popup's Sell button.
    fn sell_rect(p: Rect) -> Rect {
        let k = Self::popup_k();
        Rect::new(p.right() - 164. * k, p.bottom() - 34. * k, 150. * k, 26. * k)
    }

    fn tower_popup(&mut self, m: Vec2) -> bool {
        let Some(si) = self.selected else { return false };
        enum Act { Up(usize, i32), Mode, Sell }
        let mut act = None;
        let k = Self::popup_k();
        let rect;
        {
            let t = &self.towers[si];
            let d = t.def();
            rect = Self::popup_rect(t.pos);
            let (x, y, w, h) = (rect.x, rect.y, rect.w, rect.h);
            rrect(x + 3., y + 5., w, h, 12., Color::new(0., 0., 0., 0.3));
            panel(x, y, w, h, 12., CREAM);
            text_at(d.name, x + 14. * k, y + 26. * k, 22., DARK);
            let st = t.stats(self.b.tower_mul);
            let line = if d.fire == Fire::Farm {
                format!("Pays ~{} gold per wave  ·  +{} XP", (st.income as f32 * 1.5 * self.b.farm_mul * (1. + self.casino.heat)) as i32, st.xp)
            } else {
                format!("{} dmg  ·  {} range  ·  every {:.2}s", st.dmg.round(), st.range.round(), st.cooldown)
            };
            text_at(&line, x + 14. * k, y + 46. * k, 14., rgb(120, 90, 95));
            for p in 0..2 {
                let ry = y + (56. + p as f32 * 66.) * k;
                let pc = if p == 0 { rgb(240, 190, 70) } else { rgb(90, 175, 175) };
                text_at(d.path_names[p], x + 14. * k, ry + 16. * k, 15., DARK);
                for i in 0..3 {
                    draw_circle(x + (21. + i as f32 * 15.) * k, ry + 31. * k, 5.5 * k, INK);
                    draw_circle(x + (21. + i as f32 * 15.) * k, ry + 31. * k, 4. * k, if i < t.tiers[p] { pc } else { rgb(215, 205, 192) });
                }
                let r = Rect::new(x + 136. * k, ry, w - 150. * k, 42. * k);
                if t.tiers[p] >= 3 || !t.can_upgrade(p) {
                    panel(r.x, r.y, r.w, r.h, 10., rgb(225, 215, 200));
                    text_c(if t.tiers[p] >= 3 { "Maxed" } else { "Path closed" }, r.x + r.w / 2., r.y + 27. * k, 16., rgb(130, 110, 110));
                } else {
                    let u = &d.paths[p][t.tiers[p]];
                    let free = self.prizes.contains(&Prize::Upgrade);
                    let cost = if free { 0 } else { self.tower_price(u.cost) };
                    let on = self.gold >= cost;
                    if button(r, "", on, m, if free { rgb(250, 215, 110) } else { pc }, DARK, 0.) {
                        act = Some(Act::Up(p, cost));
                    }
                    let tc = if on { DARK } else { rgb(110, 95, 95) };
                    text_c(u.name, r.x + r.w / 2., r.y + 18. * k, 16., tc);
                    // what this upgrade actually does, under the row
                    let what = u.describe();
                    let size = 13. * ((w - 28.) / text_w(&what, 13.)).min(1.);
                    text_at(&what, x + 14. * k, ry + 58. * k, size, rgb(40, 120, 80));
                    if free {
                        text_c("FREE (prize)", r.x + r.w / 2., r.y + 36. * k, 15., RED_C);
                    } else {
                        let cw = text_w(&cost.to_string(), 15.);
                        coin(r.x + r.w / 2. - cw / 2. - 8., r.y + 31. * k, 6. * k);
                        text_at(&cost.to_string(), r.x + r.w / 2. - cw / 2. + 2., r.y + 36. * k, 15., tc);
                    }
                }
            }
            if d.fire != Fire::Farm && button(Rect::new(x + 14. * k, y + h - 34. * k, 150. * k, 26. * k), &format!("Target: {}", MODES[t.mode]), true, m, PILL, CREAM, 15.) {
                act = Some(Act::Mode);
            }
            let refund = (t.spent as f32 * 0.7) as i32;
            if button(Self::sell_rect(rect), &format!("Sell for {refund}"), true, m, RED_C, CREAM, 15.) {
                act = Some(Act::Sell);
            }
        }
        match act {
            Some(Act::Up(p, cost)) => {
                if cost == 0 {
                    if let Some(i) = self.prizes.iter().position(|&q| q == Prize::Upgrade) {
                        self.prizes.remove(i);
                    }
                }
                let t = &mut self.towers[si];
                self.gold -= cost;
                t.tiers[p] += 1;
                t.spent += cost;
                t.pop = POP;
                t.special = 0.6; // "powered up" frame
                sfx::play(Sfx::Upgrade);
                let pos = t.pos;
                self.pops.push(Pop { pos: pos - vec2(0., 20.), t: 0.4, color: GOLD_C });
            }
            Some(Act::Mode) => {
                let t = &mut self.towers[si];
                t.mode = (t.mode + 1) % MODES.len();
            }
            Some(Act::Sell) => {
                let t = self.towers.remove(si);
                self.gold += (t.spent as f32 * 0.7) as i32;
                sfx::play(Sfx::Sell);
                self.selected = None;
            }
            None => {}
        }
        rect.contains(m)
    }

    fn overlay(&mut self, save: &mut Save, m: Vec2) -> Exit {
        if let Some((chips, cashed)) = self.over {
            draw_rectangle(0., 0., W, FIELD_H, Color::new(0.12, 0.04, 0.08, 0.72));
            let (x, y, w) = (W / 2. - 270., 70., 540.);
            rrect(x + 4., y + 6., w, 330., 18., Color::new(0., 0., 0., 0.35));
            panel(x, y, w, 330., 18., CREAM);
            text_c(if cashed { "You cashed out!" } else { "The casino was raided!" }, W / 2., y + 52., 40., DARK);
            text_c(&format!("{}  ·  reached wave {}  ·  {} goblins popped", MAPS[self.map].name, self.wave, self.kills), W / 2., y + 84., 17., rgb(120, 90, 95));
            chip(W / 2. - 90., y + 135., 20., RED_C);
            text_at(&format!("+{chips} chips"), W / 2. - 58., y + 148., 38., DARK);
            if self.wave > self.best_before {
                text_c("New best on this map!", W / 2., y + 186., 22., rgb(220, 120, 40));
            } else {
                text_c(&format!("Best on this map: wave {}", save.best[self.map]), W / 2., y + 186., 18., rgb(120, 90, 95));
            }
            text_c(&format!("Bank: {} chips  ·  spend them on Casino Perks in the menu", save.chips), W / 2., y + 216., 16., rgb(120, 90, 95));
            if button(Rect::new(W / 2. - 236., y + 250., 220., 48.), "Play again (R)", true, m, RED_C, CREAM, 20.) || is_key_pressed(KeyCode::R) {
                return Exit::Restart;
            }
            if button(Rect::new(W / 2. + 16., y + 250., 220., 48.), "Main menu (M)", true, m, TEAL, CREAM, 20.) || is_key_pressed(KeyCode::M) {
                return Exit::Menu;
            }
        } else if self.paused {
            draw_rectangle(0., 0., W, FIELD_H, Color::new(0.12, 0.04, 0.08, 0.6));
            let (x, y, w) = (W / 2. - 220., 50., 440.);
            panel(x, y, w, 420., 18., CREAM);
            text_c("Paused", W / 2., y + 46., 40., DARK);
            text_c(&format!("Cashing out now banks {} chips.", chips_for(self.wave, MAPS[self.map].chip_mul)), W / 2., y + 76., 17., rgb(120, 90, 95));
            let status = if save.failed { "Save failed. Check available storage and retry." } else { "Progress saved. Continue from the main menu." };
            text_c(status, W / 2., y + 98., 15., rgb(120, 90, 95));
            if button(Rect::new(x + 30., y + 118., w - 60., 40.), "Resume (P)", true, m, GREEN_C, CREAM, 20.) {
                self.paused = false;
            }
            if button(Rect::new(x + 30., y + 166., w - 60., 40.), "Save & Main Menu", true, m, TEAL, CREAM, 20.) && self.checkpoint(save) {
                return Exit::Menu;
            }
            if button(Rect::new(x + 30., y + 214., w - 60., 40.), "Cash out & end run", true, m, RED_C, CREAM, 20.) {
                self.end_run(save, true);
            }
            // volume: music, casino and shop sounds, and the (quieter) battle sounds
            title_c("Volume", W / 2., y + 276., 22., DARK);
            crate::menu::volume_sliders(save, x, y + 288., w, m);
        }
        Exit::Stay
    }
}

#[cfg(test)]
#[path = "sim.rs"]
mod sim;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn florence_restores_living_troops_and_heals_the_casino_each_wave() {
        let mut g = Game::new(0, &Save::everything());
        g.age = 4;
        g.wave = 35;
        let i = HEROES.iter().position(|&h| h == HeroKind::Florence).unwrap();
        g.legends[i] = 1;
        g.send_legend(i);
        g.spawn_troop(4, 0);
        g.spawn_troop(4, 1);
        for u in &mut g.units {
            u.hp = u.max_hp * 0.25;
            u.burn_t = 4.;
            u.burn_dps = 12.;
            u.slow = 0.5;
            u.slow_t = 3.;
        }
        g.units[2].hp = 0.;
        g.legend_power(HeroKind::Florence, g.track.start());
        for u in &g.units[..2] {
            assert_eq!(u.hp, u.max_hp);
            assert_eq!((u.burn_t, u.burn_dps, u.slow, u.slow_t), (0., 0., 0., 0.));
        }
        assert_eq!(g.units[2].hp, 0., "fallen troops are not revived");
        assert!(g.units[0].power_t > 0.);
        g.hp = g.max_hp() * 0.5;
        let before = g.hp;
        for _ in 0..3 { g.end_wave(); }
        assert!((g.hp - before - g.max_hp() * 0.24).abs() < 0.01);
        g.hp = g.max_hp() - 1.;
        g.end_wave();
        assert_eq!(g.hp, g.max_hp());
        g.units.retain(|u| u.legend != Some(HeroKind::Florence));
        g.hp -= 100.;
        let before = g.hp;
        g.end_wave();
        assert_eq!(g.hp, before, "the passive ends when Florence leaves the road");
    }

    #[test]
    fn oppenheimer_drops_one_bomb_on_a_cluster_without_hitting_our_troops() {
        let mut g = Game::new(0, &Save::everything());
        g.age = 4;
        g.wave = 35;
        g.retreat = true;
        for x in [300., 315., 330., g.track.len() - 100.] {
            g.spawn_enemy(0, false);
            let e = g.enemies.last_mut().unwrap();
            e.x = x;
            e.hp = 1000.;
            e.max_hp = e.hp;
            e.speed = 0.;
        }
        g.spawn_troop(4, 1);
        let hp = g.units[0].hp;
        g.legend_power(HeroKind::Oppenheimer, g.track.start());
        assert_eq!(g.projs.len(), 1);
        assert!(g.projs[0].look == PLook::AtomBomb);
        assert!(g.enemies.iter().all(|e| e.hp == 1000.));
        for _ in 0..20 { g.update(0.02); }
        let mut save = Save::everything();
        save.run = Some(serde_json::to_string(&g).unwrap());
        let mut g = Game::resume(&save).unwrap();
        assert!(g.projs[0].look == PLook::AtomBomb);
        for _ in 0..45 { g.update(0.02); }
        assert_eq!(g.kills, 3);
        assert_eq!(g.enemies.len(), 1);
        assert_eq!(g.enemies[0].hp, 1000.);
        assert_eq!(g.units[0].hp, hp);
        assert_eq!(g.blasts.len(), 1);
        let i = HEROES.iter().position(|&h| h == HeroKind::Oppenheimer).unwrap();
        g.legends[i] = 1;
        g.send_legend(i);
        assert!(std::ptr::eq(g.units.last().unwrap().kind, &BOMB_LEGEND));
        let mut control = Game::new(0, &Save::everything());
        control.age = g.age;
        control.wave = g.wave;
        for role in [0, 2, 3] {
            control.spawn_troop(4, role);
            g.spawn_troop(4, role);
            let ratio = g.units.last().unwrap().dmg / control.units.last().unwrap().dmg;
            assert!((ratio - if role == 2 { 1.25 } else { 1. }).abs() < 0.001);
        }
    }

    #[test]
    fn melee_stops_at_enemy_and_attacks() {
        let k = &KINDS[0][1];
        let mut units = vec![Fighter::new(1, k, 100.)];
        let enemies = vec![Fighter::new(2, k, 100. + 2. * k.size + 3.)];
        let mut out = vec![];
        step_side(&mut units, &enemies, 1., 0.1, &mut out);
        assert_eq!(units[0].x, 100.);
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn units_queue_behind_each_other() {
        let k = &KINDS[0][1];
        let mut units = vec![Fighter::new(1, k, 100.), Fighter::new(2, k, 100.)];
        let mut out = vec![];
        step_side(&mut units, &[], 1., 0.1, &mut out);
        assert!(units[0].x > 100.);
        assert_eq!(units[1].x, 100.); // blocked by the one ahead
    }

    #[test]
    fn troops_behind_a_slow_tank_walk_at_its_pace() {
        let (tank, club) = (&KINDS[1][5], &KINDS[1][1]);
        let mut units = vec![Fighter::new(1, tank, 300.), Fighter::new(2, club, 300. - tank.size - club.size - GAP - 20.)];
        let mut out = vec![];
        for step in 0..120 {
            step_side(&mut units, &[], 1., 0.02, &mut out);
            if step > 30 {
                assert!(units[1].moving, "step {step}: no stop-start flicker once it has caught up");
            }
        }
        let gap = (units[0].x - tank.size) - (units[1].x + club.size);
        assert!((gap - GAP).abs() < 0.1, "it follows right behind ({gap})");
    }

    #[test]
    fn base_badges_clear_the_controls_on_every_map() {
        for (i, map) in MAPS.iter().enumerate() {
            let mut g = Game::new(i, &Save::default());
            for age in 0..=LAST_AGE {
                g.age = age;
                let (casino, camp) = g.base_badges();
                for k in [1., 1.5] {
                let ((start, auto), (pause, speed)) = (Game::wave_controls(k), Game::play_controls(k));
                for r in [start, auto, pause, speed] {
                    assert!(r.x >= 0. && r.right() <= W && r.y >= 0. && !r.overlaps(&casino) && !r.overlaps(&camp), "{}: controls", map.name);
                }
                }
                assert!(camp.y >= HUD_BOTTOM, "{}", map.name);

                for (badge, door) in [(casino, g.track.start()), (camp, g.track.end())] {
                    assert!(badge.y >= 0. && badge.y + BASE_STATUS_H < door.y, "{}", map.name);
                    assert!(badge.x <= door.x && door.x <= badge.x + badge.w, "{}", map.name);
                    assert!(badge.x >= 0. && badge.x + badge.w <= W, "{}", map.name);
                }
            }
        }
    }

    #[test]
    fn casino_badge_tracks_xp_independently_of_health() {
        let mut g = Game::new(0, &Save::default());
        assert_eq!(g.age_progress(), 0.);
        g.hp *= 0.25;
        g.xp = EVOLVE_XP[0] / 2;
        assert_eq!(g.age_progress(), 0.5);
        assert_eq!(g.casino_status().0, "XP 50%");
        for need in EVOLVE_XP {
            g.xp = need - 1;
            assert_eq!(g.casino_status().0, "XP 99%");
            g.xp += 1;
            assert_eq!(g.casino_status().0, "Ready!");
            assert_eq!(g.age_progress(), 1.);
            g.evolve();
        }
        assert_eq!(g.casino_status().0, "Max age");
        assert_eq!(g.age_progress(), 1.);
    }

    #[test]
    fn goblin_badge_tracks_the_current_wave_across_eras() {
        let mut g = Game::new(0, &Save::default());
        assert_eq!(g.goblin_status().1, "Ready");
        for wave in [1, 10, 12, 13, 24, 25, 61, 100] {
            g.wave = wave;
            let (age, label, progress) = g.goblin_status();
            assert_eq!(age, AGES[goblin_age(wave)]);
            assert_eq!(label, format!("Wave {wave}"));
            assert!((0.0..=1.0).contains(&progress));
        }
    }

    #[test]
    fn velvet_royale_blocks_furniture_but_leaves_gaps_between_tables() {
        let map = MAPS.iter().position(|m| m.name == "Velvet Royale").unwrap();
        let g = Game::new(map, &Save::default());
        assert_eq!(MAPS[map].difficulty, "Medium");
        assert!(g.towers.is_empty());
        for item in &g.track.props {
            assert!(!g.can_place(item.pos));
            assert!(g.track.pts.iter().all(|&p| !item.overlaps(p, ROAD_W / 2. + 5.)), "fixture on aisle at {:?}", item.pos);
        }
        // The roulette table is wider than it is tall
        assert!(!g.can_place(vec2(698., 194.)));
        for p in [vec2(508., 194.), vec2(772., 346.)] {
            assert!(g.can_place(p), "gap blocked at {p:?}");
        }
    }

    #[test]
    fn water_blocks_towers_beyond_the_road() {
        let save = Save::default();
        for (i, map) in MAPS.iter().enumerate().filter(|(_, m)| !m.water.is_empty()) {
            let g = Game::new(i, &save);
            let mut checked = 0;
            for path in map.water {
                for &(x, y, _) in *path {
                    let p = vec2(x, y);
                    if y > 82. && y < FIELD_H - 14. && g.track.dist_to(p) > ROAD_W / 2. + 16. {
                        assert!(g.track.touches_water(p, 0.) && !g.can_place(p), "{}", map.name);
                        assert!(g.tower_fits(CARD_SHARK, p) && g.tower_fits(towers::WHALE, p), "sharks and whales swim in {}'s water at {p:?}", map.name);
                        checked += 1;
                    }
                }
            }
            assert!(checked > 0, "no open water checked on {}", map.name);
        }
    }

    #[test]
    fn every_map_has_room_for_roadside_towers() {
        let save = Save::default();
        for (i, map) in MAPS.iter().enumerate() {
            let g = Game::new(i, &save);
            let mut spots = 0;
            for x in (140..=1140).step_by(40) {
                for y in (90..=450).step_by(40) {
                    let p = vec2(x as f32, y as f32);
                    if g.can_place(p) && g.track.dist_to(p) < 120. {
                        spots += 1;
                    }
                }
            }
            assert!(spots >= 20, "{} has only {spots} roadside spots", map.name);
        }
    }

    #[test]
    fn goblin_reaching_casino_hits_once_then_leaves() {
        let mut g = Game::new(0, &Save::default());
        let start = g.hp;
        let mut gob = Fighter::new(99, &KINDS[0][0], 1.);
        gob.dmg = 10.;
        g.enemies.push(gob);
        g.update(0.1);
        assert!(g.enemies.is_empty());
        assert_eq!(g.hp, start - 10. * LEAK_MUL);
        g.update(0.1);
        assert_eq!(g.hp, start - 10. * LEAK_MUL); // no continuous damage
    }

    #[test]
    fn troops_hold_the_line_until_the_wave_is_cleared() {
        let mut g = Game::new(0, &Save::default());
        g.start_wave();
        g.queue.clear();
        g.spawn_enemy(1, false);
        g.enemies[0].speed = 0.; // keeps the wave going from the camp door
        let line = g.hold_line();
        for _ in 0..2 {
            g.spawn_troop(0, 1);
            g.units.last_mut().unwrap().x = line - 60. - 60. * (g.units.len() - 1) as f32;
        }
        for _ in 0..500 {
            g.update(0.02);
        }
        assert!((g.units[0].x - line).abs() < 1. && !g.units[0].moving, "it stands at the line ({})", g.units[0].x);
        assert!(g.units[1].x < line - g.units[1].size, "the next one queues behind it");

        let at = line + 50.; // already past it: it stays where it is
        g.units[0].x = at;
        for _ in 0..200 {
            g.update(0.02);
        }
        assert_eq!(g.units[0].x, at);

        g.enemies.clear();
        for _ in 0..100 {
            g.update(0.02);
        }
        assert!(g.siege.is_some() && g.units[0].x > line, "they charge the camp once the wave is cleared");
    }

    #[test]
    fn our_flyers_sweep_between_the_last_goblin_and_the_first() {
        let mut g = Game::new(0, &Save::default());
        g.start_wave();
        g.queue.clear();
        let line = g.hold_line();
        g.spawn_troop(0, 4);
        g.units[0].x = line - 100.;
        for x in [line + 60., line + 260.] {
            g.spawn_enemy(1, false);
            let e = g.enemies.last_mut().unwrap();
            (e.x, e.speed, e.hp, e.max_hp) = (x, 0., 1e6, 1e6);
        }
        let (mut turns, mut lo, mut hi) = (0, f32::INFINITY, 0f32);
        for _ in 0..1500 {
            let was = g.units[0].back;
            g.update(0.02);
            turns += (g.units[0].back != was) as u32;
            if turns > 0 {
                (lo, hi) = (lo.min(g.units[0].x), hi.max(g.units[0].x));
            }
        }
        assert!(turns >= 3, "it keeps turning round ({turns})");
        assert!((hi - (line + 260. + FLYBY)).abs() < 3. && (lo - (line + 60. - FLYBY)).abs() < 3., "it flies just past both ends ({lo} to {hi})");
        assert!(g.enemies.iter().all(|e| e.hp < 1e6), "both goblins get bombed");

        // wave cleared: it heads for the camp like everyone else
        g.enemies.clear();
        g.update(0.02);
        assert!(g.siege.is_some());
        let x = g.units[0].x;
        g.update(0.02);
        assert!(!g.units[0].back && g.units[0].x > x);
    }

    #[test]
    fn our_flyers_catch_and_hold_enemy_flyers() {
        let mut g = Game::new(0, &Save::default());
        g.start_wave();
        g.queue.clear();
        let line = g.hold_line();
        g.spawn_troop(0, 4);
        g.units[0].x = line + 200.;
        for x in [line + 100., line + 400.] {
            g.spawn_enemy(BAT_K, false); // the first is already past our flyer
            g.enemies.last_mut().unwrap().x = x;
        }
        for f in g.enemies.iter_mut().chain(&mut g.units) {
            (f.hp, f.max_hp) = (1e6, 1e6);
        }
        for _ in 0..300 {
            g.update(0.02);
        }
        let (hp, x) = (g.enemies[0].hp, g.enemies[0].x);
        assert!((g.units[0].x - x).abs() <= DOGFIGHT && hp < 1e6, "our flyer caught the one nearest the casino");
        assert!(g.units[0].hp < 1e6, "which fights back");
        for _ in 0..100 {
            g.update(0.02);
        }
        assert_eq!(g.enemies[0].x, x, "it can't fly on");
        assert!(g.enemies[1].x < x, "the other one gets past: one flyer stops one");
        g.enemies.remove(0);
        for _ in 0..300 {
            g.update(0.02);
        }
        assert!(g.enemies.is_empty() || g.enemies[0].foe == Some(g.units[0].id), "then it goes after the other");
    }

    #[test]
    fn flyers_ignore_the_hold_line() {
        let mut units = vec![Fighter::new(1, &KINDS[0][4], 400.), Fighter::new(2, &KINDS[0][1], 400.)];
        step_line(&mut units, &[], 1., 0.1, Some(&[400., 400.]), &mut vec![]);
        assert!(units[0].x > 400. && units[1].x == 400.);
    }

    #[test]
    fn held_troops_step_out_to_a_goblin_shooting_them_and_stay() {
        let mut g = Game::new(0, &Save::default());
        g.start_wave();
        g.queue.clear();
        let line = g.hold_line();
        g.spawn_troop(0, 1);
        (g.units[0].x, g.units[0].hp, g.units[0].max_hp) = (line, 1e6, 1e6);
        g.spawn_enemy(1, false);
        (g.enemies[0].x, g.enemies[0].hp) = (line + 160., 1e6);
        g.enemies[0].kind = &KINDS[0][0]; // a slinger
        g.enemies[0].size = KINDS[0][0].size;
        for _ in 0..400 {
            g.update(0.02);
        }
        assert!(g.units[0].x > line + 50., "it goes out to the slinger ({})", g.units[0].x);
        assert!(g.enemies[0].hp < 1e6 - 1., "and hits it");

        // the slinger dies; another goblin far up the road keeps the wave going
        g.enemies.clear();
        g.spawn_enemy(0, false);
        g.enemies[0].speed = 0.;
        g.enemies[0].x = line + 400.;
        let at = g.units[0].x;
        for _ in 0..400 {
            g.update(0.02);
        }
        assert_eq!(g.units[0].x, at, "it neither walks back nor marches on");
    }

    #[test]
    fn long_range_is_three_times_melee_distance() {
        // how far apart (middle to middle) a first-era pair ends up when both walk at each other
        let apart = |ours: &'static Kind, theirs: &'static Kind| {
            let (mut a, mut b) = (vec![Fighter::new(1, ours, 100.)], vec![Fighter::new(2, theirs, 600.)]);
            for _ in 0..2000 {
                step_side(&mut a, &b, 1., 0.01, &mut vec![]);
                step_side(&mut b, &a, -1., 0.01, &mut vec![]);
            }
            b[0].x - a[0].x
        };
        let (slinger, club) = (&KINDS[0][0], &KINDS[0][1]);
        let melee = apart(club, club);
        let mut a = vec![Fighter::new(1, slinger, 100.)];
        let still = vec![Fighter::new(2, club, 600.)];
        for _ in 0..2000 {
            step_side(&mut a, &still, 1., 0.01, &mut vec![]);
        }
        let long = still[0].x - a[0].x;
        assert!((long / melee - 3.).abs() < 0.1, "{long} vs {melee}");
        for k in KINDS.iter().flatten().filter(|k| !matches!(k.shot, Shot::Melee | Shot::Bomb)) {
            assert_eq!(k.range, slinger.range, "{}", k.name);
        }
    }

    #[test]
    fn only_troops_that_can_hit_the_shooter_step_out() {
        let mut g = Game::new(0, &Save::default());
        g.start_wave();
        g.queue.clear();
        let line = g.hold_line();
        for (i, kind) in [1, 0, 1].into_iter().enumerate() { // club, slinger, club
            g.spawn_troop(0, kind);
            let u = g.units.last_mut().unwrap();
            (u.x, u.hp, u.max_hp) = (line - 32. * i as f32, 1e6, 1e6);
        }
        g.spawn_enemy(0, false);
        (g.enemies[0].x, g.enemies[0].hp) = (line + 160., 1e6);
        for _ in 0..400 {
            g.update(0.02);
        }
        let x: Vec<f32> = g.units.iter().map(|u| u.x).collect();
        let edge = g.enemies[0].x - g.enemies[0].size;
        assert!(x[0] > line + 50. && edge - (x[0] + 14.) <= 6., "the front club goes out and reaches it ({x:?})");
        assert!((x[1] - (edge - KINDS[0][0].range - 12.)).abs() < 2., "the slinger moves up just into range ({x:?})");
        assert!(x[2] < x[1] && x[2] <= line, "the second club can't get at it, so it stays behind the flag ({x:?})");
    }

    #[test]
    fn short_range_troops_push_past_ranged_ones_only_from_second_in_line() {
        for goblin in [0, 1] { // a slinger that keeps its distance, a club that walks up
            for order in [[0, 1, 0], [0, 0, 1]] { // the club (1) second in line, then third
                let mut g = Game::new(0, &Save::default());
                g.start_wave();
                g.queue.clear();
                let line = g.hold_line();
                for (i, kind) in order.into_iter().enumerate() {
                    g.spawn_troop(0, kind);
                    let u = g.units.last_mut().unwrap();
                    (u.x, u.hp, u.max_hp) = (line - 30. * i as f32, 1e6, 1e6);
                }
                g.spawn_enemy(goblin, false);
                (g.enemies[0].x, g.enemies[0].hp) = (line + 160., 1e6);
                for _ in 0..400 {
                    g.update(0.02);
                }
                let e = &g.enemies[0];
                if order[1] == 1 {
                    let club = &g.units[0];
                    assert!(club.kind.shot == Shot::Melee, "the club takes the lead");
                    assert!((e.x - e.size) - (club.x + club.size) <= club.kind.range, "and gets to goblin {goblin}: {} vs {}", club.x, e.x);
                } else {
                    assert!(g.units[2].kind.shot == Shot::Melee && g.units[2].x <= g.units[1].x, "third in line keeps its place");
                }
            }
        }
    }

    #[test]
    fn stepping_out_never_creeps_up_to_the_camp() {
        for map in 0..MAPS.len() {
            let mut g = Game::new(map, &Save::default());
            let line = g.hold_line();
            g.start_wave();
            g.spawn_troop(0, 1);
            (g.units[0].x, g.units[0].hp, g.units[0].max_hp, g.units[0].dmg) = (line, 1e9, 1e9, 1e6);
            let mut furthest = line;
            for _ in 0..20_000 {
                g.queue = vec![(0, false); 5]; // slingers without end
                g.update(0.02);
                furthest = furthest.max(g.units[0].x);
            }
            assert!(g.kills > 5, "{}: slingers come to it ({} killed)", MAPS[map].name, g.kills);
            assert!(furthest <= line + KINDS[0][0].range + 1., "{}: crept from {line} to {furthest}", MAPS[map].name);
        }
    }

    #[test]
    fn hold_line_is_the_border_whatever_the_towers() {
        for map in 0..MAPS.len() {
            let mut g = Game::new(map, &Save::default());
            let front = g.track.front;
            g.towers.push(Tower::new(g.track.pos(front * 0.5), 0, 0));
            assert_eq!(g.hold_line(), front, "{}", MAPS[map].name);
            assert!(front < g.doorway(), "{}: clear of the camp", MAPS[map].name);
        }
    }

    #[test]
    fn the_shooter_behind_any_front_unit_can_fire() {
        // troops packed at the Divide, a goblin walks up to them: the second in line hits it, whoever stands in front
        for era in 0..KINDS.len() {
            for lead in KINDS[era].iter().filter(|k| !k.look.flies()) {
                for shooter in KINDS[era].iter().filter(|k| !k.look.flies() && k.shot != Shot::Melee) {
                    let mut army = vec![Fighter::new(1, lead, 600.)];
                    army.push(Fighter::new(2, shooter, 600. - lead.size - GAP - shooter.size));
                    let hold: Vec<f32> = army.iter().map(|a| a.x).collect();
                    let mut foes = vec![Fighter::new(3, &KINDS[era][1], 800.)];
                    let mut fired = false;
                    for _ in 0..900 {
                        let mut out = vec![];
                        step_line(&mut army, &foes, 1., 1. / 30., Some(&hold), &mut out);
                        fired |= out.iter().any(|a| a.from < 600. - lead.size);
                        step_side(&mut foes, &army, -1., 1. / 30., &mut vec![]);
                    }
                    assert!(fired, "{} behind {}", shooter.name, lead.name);
                }
            }
        }
    }

    #[test]
    fn later_eras_train_a_second_slower_each() {
        for slot in 0..TRAIN_TIME.len() {
            for era in 1..KINDS.len() {
                assert!((train_time(era, slot) - train_time(era - 1, slot) - 1.).abs() < 1e-4);
            }
        }
        assert_eq!((train_time(0, 0), train_time(5, 5)), (1., 9.));
    }

    #[test]
    fn slowed_goblins_move_slower() {
        let k = &KINDS[0][0];
        let mut a = vec![Fighter::new(1, k, 500.)];
        let mut b = vec![Fighter::new(2, k, 500.)];
        b[0].slow = 0.5;
        b[0].slow_t = 1.;
        let mut out = vec![];
        step_side(&mut a, &[], -1., 0.1, &mut out);
        step_side(&mut b, &[], -1., 0.1, &mut out);
        assert!((500. - b[0].x) < (500. - a[0].x));
    }

    #[test]
    fn dice_cannon_reaches_beyond_the_card_dealer() {
        let mut g = Game::new(0, &Save::default());
        g.spawn_enemy(0, false);
        let p = g.track.pos(g.enemies[0].x);
        let distance = TOWERS[0].range * 1.4;
        g.towers.push(Tower::new(p - vec2(distance, 0.), 0, 0));
        g.towers.push(Tower::new(p - vec2(distance, 0.), 1, 0));
        g.towers.push(Tower::new(p - vec2(TOWERS[1].range + 1., 0.), 1, 0));
        g.fire_towers(0.02);
        assert_eq!(g.projs.len(), 1);
        assert!(g.projs[0].look == PLook::Dice);
        assert!(g.towers[1].cd > 0.);
    }

    #[test]
    fn flying_first_towers_shoot_flyers_before_the_front_goblin() {
        let mut g = Game::new(0, &Save::default());
        let x = g.track.len() * 0.5;
        // (code, how far behind the front goblin): two on the ground, two bats further back
        for (code, behind) in [(0, 0.), (0, 10.), (BAT_K, 40.), (BAT_K, 30.)] {
            g.spawn_enemy(code, false);
            g.enemies.last_mut().unwrap().x = x + behind;
        }
        g.towers.push(Tower::new(g.track.pos(x) + vec2(0., 40.), 0, 0));
        let shot = |g: &mut Game, mode: &str| {
            g.towers[0].mode = MODES.iter().position(|&m| m == mode).unwrap();
            g.towers[0].cd = 0.;
            g.projs.clear();
            g.fire_towers(0.02);
            let Target::Id(id) = g.projs[0].target;
            g.enemies.iter().position(|e| e.id == id).unwrap()
        };
        assert_eq!(shot(&mut g, "First"), 0, "First ignores who can fly");
        assert_eq!(shot(&mut g, "Flying"), 3, "the front flyer, though the ground goblins are ahead");
        g.enemies.truncate(2);
        assert_eq!(shot(&mut g, "Flying"), 0, "with no flyers it works like First");
    }

    #[test]
    fn flyers_pass_over_the_line_and_melee_cant_reach_them() {
        let mut ours = vec![Fighter::new(1, &KINDS[0][4], 100.)];
        let theirs = vec![Fighter::new(2, &KINDS[0][1], 115.)]; // a club goblin right in its way
        let mut out = vec![];
        step_side(&mut ours, &theirs, 1., 0.1, &mut out);
        assert!(ours[0].x > 100., "flyers aren't blocked");
        assert_eq!(out.len(), 1, "it bombs the goblin below");
        let mut goblins = theirs;
        let mut back = vec![];
        step_side(&mut goblins, &ours, -1., 0.1, &mut back);
        assert!(back.is_empty(), "melee goblins can't hit a flyer");
    }

    #[test]
    fn warchiefs_rally_goblins_near_them() {
        let mut g = Game::new(0, &Save::default());
        g.wave_live = true;
        g.wave = 30;
        for (k, x) in [(WARCHIEF_K, 600.), (0, 650.), (0, 1000.)] {
            g.spawn_enemy(k, false);
            g.enemies.last_mut().unwrap().x = x;
        }
        g.update(1. / 30.);
        let rallied: Vec<bool> = g.enemies.iter().map(|e| e.rallied).collect();
        assert_eq!(rallied, vec![true, true, false]);
    }

    #[test]
    fn fire_burns_the_target_and_its_neighbours() {
        let mut g = Game::new(0, &Save::default());
        g.wave_live = true;
        for x in [300., 320., 500.] {
            g.spawn_enemy(0, false);
            g.enemies.last_mut().unwrap().x = x;
        }
        let id = g.enemies[0].id;
        g.ignite(Target::Id(id), 5.);
        let burning: Vec<bool> = g.enemies.iter().map(|e| e.burn_t > 0.).collect();
        assert_eq!(burning, vec![true, true, false], "the flames catch the goblin next to it, not one far away");
        let hp = g.enemies[0].hp;
        g.update(0.5);
        assert!(g.enemies[0].hp < hp, "burning hurts over time");
    }

    #[test]
    fn towers_ignore_thieves_and_saboteurs_stun_towers() {
        let mut g = Game::new(0, &Save::default());
        g.wave = SABOTEUR_WAVE;
        let x = g.track.len() * 0.5;
        let p = g.track.pos(x);
        g.towers.push(Tower::new(p + vec2(0., 60.), 0, 0));
        g.spawn_enemy(THIEF_K, false);
        g.enemies[0].x = x;
        let hp = g.enemies[0].hp;
        for _ in 0..60 {
            g.fire_towers(1. / 30.);
        }
        assert_eq!(g.enemies[0].hp, hp, "towers must not target thieves");
        g.spawn_enemy(SABOTEUR_K, false);
        g.enemies[1].x = x;
        g.enemies[1].ability = 0.;
        g.sabotage(1. / 30.);
        assert!(g.towers[0].stun > 0., "saboteur knocks the tower out");
    }

    #[test]
    fn both_armies_vips_horde_and_bases_have_thirty_percent_less_health() {
        let mut g = Game::new(0, &Save::default());
        assert_eq!(g.hp, 420.);
        assert_eq!(g.max_hp(), 420.);
        assert_eq!((g.camp_hp, g.camp_max), (280., 280.));
        for era in 0..=LAST_AGE {
            for slot in 0..KINDS[era].len() {
                g.spawn_troop(era, slot);
                let unit = g.units.last().unwrap();
                let old = KINDS[era][slot].hp * TROOP_BUFF.0;
                assert!((unit.max_hp / old - 0.7).abs() < 0.0001);
                assert_eq!(unit.hp, unit.max_hp);
                assert_eq!(unit.dmg, KINDS[era][slot].dmg * TROOP_BUFF.1);
            }
        }
        g.spawn_kind(&HORDE_RIDER, 1., 1.);
        assert!((g.units.last().unwrap().max_hp - 346.5).abs() < 0.001);
        g.spawn_enemy(0, false);
        assert!((g.enemies[0].max_hp - 38.5 * MAPS[0].hp_mul).abs() < 0.001);
        g.spawn_enemy(0, true);
        assert!((g.enemies[1].max_hp / g.enemies[0].max_hp - BOSS_HP).abs() < 0.0001);
        g.legends[0] = 1;
        g.send_legend(0);
        assert!((g.units.last().unwrap().max_hp - 708.75).abs() < 0.001);
        g.start_wave();
        assert!((g.camp_max - 280.).abs() < 0.001);
    }

    #[test]
    fn troops_train_before_marching_and_cancel_refunds() {
        let mut g = Game::new(0, &Save::default());
        let gold = g.gold;
        g.buy_troop(0);
        assert!(g.units.is_empty(), "troops train first");
        g.buy_troop(0);
        g.cancel_order(1);
        assert_eq!(g.feats.troops, 0, "queued or cancelled orders do not count as trained troops");
        assert_eq!(g.gold, gold - 15 - 15 + 12, "80% back on cancel");
        for _ in 0..40 {
            g.update(1. / 30.);
        }
        assert_eq!(g.units.len(), 1, "the first order trained and walked out");
        assert_eq!(g.feats.troops, 1, "only the completed purchase counts toward Warrior Queen");
    }

    #[test]
    fn surviving_troops_storm_and_smash_the_camp() {
        let mut g = Game::new(0, &Save::default());
        g.wave = 1;
        g.wave_live = true;
        g.retreat = false; // as `start_wave` does
        g.spawn_troop(0, 2); // a dino rider
        g.units[0].x = g.track.len() - CAMP_FRONT - 5.;
        g.camp_hp = 30.;
        let gold = g.gold;
        for _ in 0..120 {
            g.update(1. / 30.);
        }
        assert!(g.camp_hp <= 0., "camp should fall");
        assert!(g.gold > gold + CLEAR_BONUS.0, "clear bonus plus smash bonus");
        assert!(g.siege.is_none());
        assert!(g.retreat, "survivors head home after smashing the camp");
    }

    #[test]
    fn starting_a_wave_mid_siege_brings_the_troops_home() {
        let mut g = Game::new(0, &Save::default());
        g.wave = 1;
        g.spawn_troop(0, 1);
        (g.retreat, g.siege) = (false, Some(SIEGE_TIME)); // storming the camp
        g.units[0].x = g.track.len() - CAMP_FRONT - 5.;
        g.start_wave();
        assert_eq!(g.units[0].x, g.home_x()[0], "back at the casino door");
        assert!(g.siege.is_none());
    }

    #[test]
    fn waves_wait_for_the_player_unless_auto_start_is_on() {
        let mut g = Game::new(0, &Save::default());
        for _ in 0..(FIRST_BREAK as i32 + 5) * 30 {
            g.update(1. / 30.);
        }
        assert!(!g.wave_live, "no wave starts by itself");
        g.toggle_auto();
        for _ in 0..(WAVE_BREAK as i32 + 1) * 30 {
            g.update(1. / 30.);
        }
        assert!(g.wave_live, "auto start runs the countdown");
    }

    #[test]
    fn troop_shop_is_sorted_by_price() {
        for age in 0..KINDS.len() {
            let costs: Vec<i32> = troop_order(age).iter().map(|&i| KINDS[age][i].cost).collect();
            assert!(costs.windows(2).all(|w| w[0] <= w[1]), "{costs:?}");
        }
    }

    #[test]
    fn tower_shop_has_every_tower_once() {
        let mut order = tower_order();
        order.sort();
        assert_eq!(order, (0..TOWERS.len()).collect::<Vec<_>>());
    }

    #[test]
    fn short_numbers_fit_the_xp_bar() {
        assert_eq!((short_num(9_500), short_num(41_250), short_num(1_100_000)), ("9500".into(), "41k".into(), "1.1M".into()));
    }

    #[test]
    fn card_shark_lands_one_big_chomp() {
        let mut g = Game::new(0, &Save::default());
        g.wave_live = true;
        g.spawn_enemy(2, true); // a tough target: Stone Age heavy boss
        g.enemies[0].x = g.track.len() * 0.5;
        let p = g.track.pos(g.enemies[0].x);
        g.towers.push(Tower::new(p + vec2(0., 70.), CARD_SHARK, 0));
        let hp = g.enemies[0].hp;
        for _ in 0..6 {
            g.update(1. / 30.);
        }
        let bitten = hp - g.enemies[0].hp;
        assert!((bitten - TOWERS[CARD_SHARK].dmg).abs() < 1., "one chomp for its full damage, got {bitten}");
    }

    #[test]
    fn troops_wait_at_home_until_the_wave_starts() {
        let mut g = Game::new(0, &Save::default());
        g.spawn_troop(0, 0);
        for _ in 0..60 {
            g.update(1. / 30.);
        }
        assert!(g.units[0].x < 100., "troops bought before wave 1 wait at the door");
        g.toggle_retreat();
        assert!(g.retreat, "and can't be marched out early");
        g.start_wave();
        assert!(!g.retreat, "they march when the wave starts");
    }

    #[test]
    fn every_legend_ability_fires_cleanly() {
        for &h in HEROES.iter() {
            let mut g = Game::new(0, &Save::default());
            g.wave = 5;
            g.start_wave();
            for _ in 0..400 {
                g.update(0.02);
            }
            g.spawn_troop(0, 1);
            if h == HeroKind::Florence { g.units[0].hp *= 0.5; }
            let (patient, wounded_hp) = (g.units[0].id, g.units[0].hp);
            let (goblins, health, gold) = (g.enemies.len(), g.enemies.iter().map(|e| e.hp).sum::<f32>(), g.gold);
            assert!(goblins > 0, "goblins are out");
            g.legend_power(h, g.track.start());
            let instant = g.enemies.iter().map(|e| e.hp).sum::<f32>() < health
                || g.units.iter().any(|u| u.id == patient && u.hp > wounded_hp);
            for _ in 0..60 {
                g.update(0.02);
            }
            let after = g.enemies.iter().map(|e| e.hp).sum::<f32>();
            let did = instant || after < health || g.gold > gold || g.spell.is_some() || g.prizes.contains(&Prize::Upgrade) || g.units.len() > 1 || g.enemies.iter().any(|e| e.slow_t > 0.)
                || g.units.iter().any(|u| u.id == patient && u.hp > wounded_hp);
            assert!(did, "{h:?}'s ability did something");
        }
    }

    #[test]
    fn ad_clips_use_real_maps() {
        for &(map, ..) in &CLIPS {
            assert!(MAPS.iter().any(|m| m.name == map), "{map}");
        }
    }

    #[test]
    fn special_rounds_take_turns_and_skip_boss_waves() {
        let waves: Vec<(u32, Special)> = (1..120).filter_map(|w| special_round(w).map(|s| (w, s))).collect();
        assert_eq!(waves[..4].iter().map(|x| x.0).collect::<Vec<_>>(), vec![13, 17, 23, 27]);
        assert!(waves.iter().all(|(w, _)| w % 10 != 0), "never a boss wave");
        assert!(waves.windows(2).all(|p| p[0].1 != p[1].1), "never the same round twice in a row");
        assert!(waves.iter().all(|&(w, s)| SPECIALS.iter().any(|x| x.0 == s && x.3 <= w)), "only rounds already open");
        let heist = wave_plan(13, || 0.5);
        assert!(heist.iter().filter(|k| k.0 == THIEF_K).count() * 2 > heist.len(), "a Heist is mostly Thieves");
    }

    #[test]
    fn a_casino_feat_unlocks_its_tower_for_good() {
        let mut save = Save { player: "x".into(), ..Save::default() };
        let mut g = Game::new(0, &save);
        g.choose_tower(4);
        assert_eq!(g.placing, None, "the High Roller starts locked");
        g.casino.settled.push(unlocks::Bet { game: 2, stake: 1200, ret: 2400, bank: 2000, ..Default::default() });
        std::env::set_var("BTB_SAVE", std::env::temp_dir().join("btb_unlock_test.txt"));
        g.check_unlocks(&mut save);
        assert!(save.unlocked.contains(&Item::Tower(4).id()) && !g.toasts.is_empty(), "Big Spender unlocks the High Roller");
        assert_eq!(g.vip_points, 1200, "the stake becomes VIP Points");
        g.choose_tower(4);
        assert_eq!(g.placing, Some(4), "and it can be placed straight away");
        assert!(Game::new(0, &save).has(Item::Tower(4)), "in every later run too");
    }

    #[test]
    fn legends_are_won_sent_down_the_road_and_give_bonuses_while_alive() {
        let mut g = Game::new(0, &Save::default());
        let names: Vec<&str> = g.legend_options().iter().map(|&i| HEROES[i].about().name).collect();
        assert_eq!(names, vec!["Otzi", "Gilgamesh"], "a new player has two Stone Age VIPs");
        g.unlocked.insert(Item::Vip(HeroKind::Kubaba).id());
        assert_eq!(g.legend_options().len(), 3, "unlocking one adds her to the picker");
        for era in 0..=LAST_AGE {
            assert_eq!(HEROES.iter().filter(|h| h.about().age == era).count(), 5, "five legends in era {era}");
        }
        assert!(HEROES.windows(2).all(|w| w[0].about().age <= w[1].about().age), "HEROES is in era order");
        assert!(HEROES.iter().all(|h| h.blurb().len() <= 85), "every blurb fits in three lines on the picker card");
        let i = g.legend_options()[1];
        g.take_legend(i);
        assert_eq!(g.legends[i], 1);
        g.age = 1;
        assert_eq!(g.legend_options().len(), 5, "each era offers its own five");
        g.age = 0;
        g.send_legend(i);
        assert_eq!(g.legends[i], 0, "sending uses the legend up");
        assert_eq!(g.prizes, vec![Prize::Power(HEROES[i])], "its one-time ability waits on the shelf");
        assert!(g.spell.is_none(), "and hasn't fired yet");
        let mut lost = Game::new(0, &Save::default());
        lost.legends[i] = 1;
        lost.send_legend(i);
        lost.units[0].hp = 0.;
        lost.update(1. / 30.);
        assert!(lost.prizes.is_empty(), "a legend that falls loses its unused ability");
        g.use_prize(0);
        assert!(g.prizes.is_empty() && g.spell_on(HEROES[i]), "tapping it fires the ability");
        let l = g.units.iter().find(|u| u.legend.is_some()).expect("the legend marches out");
        assert!(l.max_hp > KINDS[0][2].hp * TROOP_BUFF.0, "legends are tougher than heavy troops");
        let d = l.dmg;
        assert!(d > KINDS[0][2].dmg * TROOP_BUFF.1, "and hit harder");
        g.units[0].legend = Some(HeroKind::Leonardo);
        assert!(g.tower_price(1000) < g.price(1000), "Da Vinci discounts towers while he's alive");
        g.units.clear();
        assert_eq!(g.tower_price(1000), g.price(1000), "and not after he falls");
    }

    #[test]
    fn owned_legends_come_first_when_the_tab_opens() {
        let mut g = Game::new(0, &Save::default());
        let roster: Vec<usize> = (0..HEROES.len()).collect();
        g.set_tab(ShopTab::Heroes);
        assert_eq!(g.legend_order, roster, "roster order when you have none");
        g.set_tab(ShopTab::Towers);
        g.legends[20] = 1;
        g.legends[7] = 2;
        g.set_tab(ShopTab::Heroes);
        assert_eq!(g.legend_order[..4], [7, 20, 0, 1], "owned first, then the usual order");
        assert_eq!(g.legend_order.len(), HEROES.len());
        g.send_legend(20);
        assert_eq!(g.legend_order[..2], [7, 20], "cards stay put while the tab is open");
        g.scroll_to = 2. * 6. * card_step();
        g.set_tab(ShopTab::Heroes);
        assert_eq!((g.scroll_to, &g.legend_order[..3]), (0., &[7, 0, 1][..]), "clicking the tab again sorts and goes to the front");
    }

    #[test]
    fn a_new_legend_asks_to_deploy_now_or_wait() {
        for now in [true, false] {
            let mut g = Game::new(0, &Save::default());
            g.take_legend(3);
            assert_eq!(g.ask_deploy, Some(3));
            g.answer_deploy(now);
            assert_eq!(g.ask_deploy, None);
            assert_eq!(g.legends[3], !now as u8, "waiting keeps the legend, deploying uses it");
            assert_eq!(g.units.iter().filter(|u| u.legend == Some(HEROES[3])).count(), now as usize);
            assert_eq!(g.new_hero, !now, "the tab's red dot only shows for a legend kept there");
        }
    }

    #[test]
    fn card_shark_only_goes_in_lakes() {
        let g = Game::new(1, &Save::default());
        let lake = g.track.props.iter().find(|p| p.kind == PropKind::Pond).expect("every map has lakes").pos;
        assert!(g.tower_fits(CARD_SHARK, lake), "sharks swim in lakes");
        assert!(!g.tower_fits(0, lake), "land towers can't stand in a lake");
        let land = (0..40).map(|i| vec2(300. + i as f32 * 20., 200.)).find(|&p| g.can_place(p)).expect("some dry land");
        assert!(!g.tower_fits(CARD_SHARK, land), "no sharks on dry land");
        // the named tower indices must point at the right towers
        for (i, name) in [(LADY_LUCK, "Lady Luck"), (PIT_BOSS, "Pit Boss"), (CARD_SHARK, "Card Shark"), (CROUPIER, "Croupier"), (ORACLE, "Oracle"),
            (JESTER, "Jester"), (GUNSLINGER, "Gunslinger"), (MOBSTER, "Mobster"), (SHOWGIRL, "Showgirl"), (ROBO_DEALER, "Robo-Dealer"), (towers::WHALE, "The Whale")] {
            assert_eq!(TOWERS[i].name, name);
        }
        assert!(g.tower_fits(towers::WHALE, lake), "whales swim in lakes too");
    }

    #[test]
    fn oracle_makes_goblins_take_more_damage() {
        let mut g = Game::new(0, &Save::default());
        g.wave = 1;
        g.spawn_enemy(0, false);
        g.spawn_enemy(0, false);
        let x = g.track.len() * 0.5;
        g.enemies[0].x = x;
        g.enemies[1].x = 0.; // far from the oracle
        g.towers.push(Tower::new(g.track.pos(x) + vec2(0., 50.), ORACLE, 0));
        let (a, b) = (g.enemies[0].hp, g.enemies[1].hp);
        let (ia, ib) = (g.enemies[0].id, g.enemies[1].id);
        g.damage(Target::Id(ia), 10.);
        g.damage(Target::Id(ib), 10.);
        assert!((a - g.enemies[0].hp - 12.).abs() < 1e-3 && (b - g.enemies[1].hp - 10.).abs() < 1e-3);
    }

    #[test]
    fn pulled_back_troops_go_home_and_skip_the_siege() {
        let mut g = Game::new(0, &Save::default());
        g.wave = 1;
        g.spawn_troop(0, 0);
        g.units[0].x = 600.;
        g.toggle_retreat();
        for _ in 0..300 {
            g.update(1. / 30.);
        }
        assert!(g.units[0].x < 60., "troop walked home: {}", g.units[0].x);
        assert!(g.siege.is_none());
    }

    #[test]
    fn waves_grow_and_bosses_every_ten() {
        let mut r = || 0.5;
        assert!(wave_plan(20, &mut r).len() > wave_plan(1, &mut r).len());
        assert!(wave_plan(10, &mut r).iter().any(|w| w.1));
        assert!(!wave_plan(9, &mut r).iter().any(|w| w.1));
        assert_eq!(goblin_age(12), 0);
        assert_eq!(goblin_age(13), 1);
        assert_eq!(goblin_age(200), LAST_AGE);
        assert!(wave_plan(3, || 0.).iter().all(|w| w.0 != 2), "no heavies in the opening waves");
        assert!(wave_plan(THIEF_WAVE - 1, || 0.5).iter().all(|w| w.0 < THIEF_K), "no specials before their first wave");
        for u in &UNIQUES {
            assert!(wave_plan(u.2, || 0.5).iter().any(|w| w.0 == u.0), "{} arrives in wave {}", u.1.name, u.2);
            assert!(wave_plan(u.2 - 1, || 0.5).iter().all(|w| w.0 != u.0), "and not before");
        }
        for w in 1..80 {
            assert!(wave_plan(w, || 0.5).iter().all(|k| k.0 <= 2 || k.0 >= THIEF_K), "goblins never field fire troops, flyers or tanks");
        }
        assert!(hp_scale(50) > 8.);
    }
}
