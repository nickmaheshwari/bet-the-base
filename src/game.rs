//! One run on one map: endless waves, marching troops, placed towers, shop, HUD.
use crate::casino::Casino;
use crate::gfx::*;
use crate::maps::{draw_prop, Biome, Prop, Track, MAPS, ROAD_W};
use crate::save::{chips_for, Boosts, Save};
use crate::sprites;
use crate::towers::{draw_tower, farm_roll, sprite_frame, Fire, Tower, MODES, POP, TOWERS};
use crate::units::{crown, draw_figure, Kind, Look, Shot, KINDS};
use macroquad::camera::Camera;
use macroquad::prelude::*;
use std::f32::consts::TAU;

const GOLD_ICON: Vec2 = Vec2::new(30., 500.);

/// Same projection as macroquad's default screen camera, nudged by an offset for screen shake.
struct ShakeCam(Vec2);
impl Camera for ShakeCam {
    fn matrix(&self) -> Mat4 {
        Mat4::orthographic_rh_gl(self.0.x, W + self.0.x, H + self.0.y, self.0.y, -1., 1.)
    }
    fn depth_enabled(&self) -> bool {
        false
    }
    fn render_pass(&self) -> Option<RenderPass> {
        None
    }
    fn viewport(&self) -> Option<(i32, i32, i32, i32)> {
        None
    }
}

pub const AGES: [&str; 6] = ["Stone Age", "Bronze Age", "Medieval", "Gunpowder", "Modern", "Future"];
const LAST_AGE: usize = AGES.len() - 1;
const EVOLVE_XP: [i32; 5] = [3000, 8000, 18000, 40000, 90000];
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
const TROOP_KEYS: [KeyCode; 3] = [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3];
const TOWER_KEYS: [KeyCode; 6] = [KeyCode::Key4, KeyCode::Key5, KeyCode::Key6, KeyCode::Key7, KeyCode::Key8, KeyCode::Key9];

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
pub fn bounty(k: &Kind, w: u32, boss: bool) -> i32 {
    let boss = if boss { BOSS_HP } else { 1. };
    ((k.hp * BOUNTY_PER_HP * (1. + BOUNTY_GROWTH * w as f32) * boss) as i32).max(1)
}
pub const BOSS_HP: f32 = 4.; // boss health (and bounty) multiplier
pub const BOUNTY_PER_HP: f32 = 0.13;
pub const BOUNTY_GROWTH: f32 = 0.01;
pub const CLEAR_BONUS: (i32, i32) = (25, 4); // wave-clear gold = .0 + .1 * wave

/// Wave composition as (kind index within the goblin age, boss?), in spawn order.
pub fn wave_plan(w: u32, mut r: impl FnMut() -> f32) -> Vec<(usize, bool)> {
    let n = 6 + (w as f32 * 1.4) as usize;
    let heavy = (w as f32 - 3.).max(0.) * 0.014; // no heavies in the opening waves
    let heavy = heavy.min(0.3);
    let mid = (0.2 + w as f32 * 0.015).min(0.45);
    let mut q: Vec<(usize, bool)> = (0..n)
        .map(|_| {
            let x = r();
            (if x < heavy { 2 } else if x < heavy + mid { 1 } else { 0 }, false)
        })
        .collect();
    if w % 10 == 0 {
        q.push((2, true));
    }
    q
}

pub struct Fighter {
    pub id: u32,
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
}

impl Fighter {
    pub fn new(id: u32, kind: &'static Kind, x: f32) -> Self {
        Fighter {
            id, kind, x, hp: kind.hp, max_hp: kind.hp, dmg: kind.dmg, speed: kind.speed, size: kind.size, cd: 0., anim: 0., flash: 0.,
            moving: true, slow: 0., slow_t: 0., boss: false,
        }
    }
}

#[derive(Clone, Copy)]
pub enum Target { Id(u32) }

pub struct Attack { pub from: f32, pub to: f32, pub dmg: f32, pub kind: &'static Kind, pub target: Target }

/// Moves one army along the lane. `dir` is +1 for troops (marching away from the casino), -1 for goblins.
/// Army order is spawn order, so army[i-1] is always directly ahead of army[i].
pub fn step_side(army: &mut [Fighter], foes: &[Fighter], dir: f32, dt: f32, out: &mut Vec<Attack>) {
    let foe = foes.first();
    for i in 0..army.len() {
        let back_ahead = if i > 0 { army[i - 1].x - dir * army[i - 1].size } else { 0. };
        let f = &mut army[i];
        let front = f.x + dir * f.size;
        let gap = if i > 0 { (back_ahead - front) * dir } else { f32::INFINITY };
        let target = match foe {
            Some(e) if ((e.x - dir * e.size) - front) * dir <= f.kind.range => Some((Target::Id(e.id), e.x)),
            _ => None,
        };
        f.cd -= dt;
        f.anim = (f.anim - dt).max(0.);
        f.flash = (f.flash - dt).max(0.);
        f.slow_t -= dt;
        f.moving = target.is_none() && gap > GAP;
        if f.moving {
            let slow = if f.slow_t > 0. { 1. - f.slow } else { 1. };
            f.x += dir * f.speed * slow * dt;
        }
        if let Some((target, tx)) = target {
            if f.cd <= 0. {
                f.cd = f.kind.cooldown;
                f.anim = 0.3;
                out.push(Attack { from: front, to: tx, dmg: f.dmg, kind: f.kind, target });
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum PLook { Rock, Arrow, Javelin, Boulder, Bullet, Shell, Laser, Plasma, Card, Dice }

struct Proj { pos: Vec2, vel: Vec2, t: f32, grav: f32, look: PLook, target: Target, dmg: f32, splash: f32, spin: f32 }
struct Pop { pos: Vec2, t: f32, color: Color }
struct FloatText { pos: Vec2, text: String, t: f32, color: Color, size: f32 }
struct Ring { pos: Vec2, r: f32, t: f32, color: Color }
struct Tracer { a: Vec2, b: Vec2, t: f32 }
struct FlyCoin { from: Vec2, t: f32 }
struct Spark { pos: Vec2, vel: Vec2, t: f32 }
struct Mote { pos: Vec2, vel: Vec2, spin: f32, color: Color }
struct Corpse { kind: &'static Kind, pos: Vec2, enemy: bool, left: bool, boss: bool, t: f32 }

fn ballistic(from: Vec2, to: Vec2, t: f32, grav: f32) -> Vec2 {
    let d = to - from;
    vec2(d.x / t, (d.y - 0.5 * grav * t * t) / t)
}

pub enum Exit { Stay, Menu, Restart }

fn tower_desc(i: usize) -> &'static str {
    match i {
        0 => "Flicks playing cards at the goblin in front. Cheap, quick and dependable.",
        1 => "Lobs heavy dice that splash every goblin near the impact.",
        2 => "Never attacks. Pays gold every wave. Casino heat boosts its payouts and jackpots.",
        3 => "A freezing pulse that slows every goblin in range.",
        4 => "A long-range sharpshooter that lands huge single hits.",
        _ => "Spins out a golden shockwave that hits everything around it.",
    }
}

fn troop_desc(look: Look) -> &'static str {
    match look {
        Look::Slinger => "Cheap ranged caveman who pelts goblins with rocks from behind the line.",
        Look::Caveman => "Sturdy brawler who holds the front line with a big club.",
        Look::DinoRider => "Heavy hitter on a raptor. Tough, fast and smashes hard.",
        Look::Spear => "Throws javelins from range. Cheap and effective.",
        Look::Hoplite => "Shield-and-spear wall that soaks up punishment.",
        Look::Chariot => "Charging chariot that hits hard and moves fast.",
        Look::Archer => "Steady ranged damage from a longbow.",
        Look::Knight => "Armored swordsman who anchors the front line.",
        Look::Catapult => "Slow siege engine. Its boulders splash a whole group.",
        Look::Musketeer => "Big single shots from long range, with a slow reload.",
        Look::Swashbuckler => "Fast, tough cutlass fighter for the front line.",
        Look::Cannon => "Rolling cannon whose shells splash crowds.",
        Look::Gunner => "Rapid-fire rifleman with great sustained damage.",
        Look::Riot => "Huge health pool behind a riot shield.",
        Look::Tank => "A rolling fortress. Massive health and splash shells.",
        Look::Trooper => "Laser trooper firing a stream of bolts.",
        Look::CyberKnight => "Energy-sword duelist with enormous melee damage.",
        Look::Mech => "Walking mech with a plasma cannon that splashes crowds.",
    }
}

/// Dark veil + padlock + "Unlocks in <age>" over a shop card that isn't available yet.
fn locked_overlay(r: Rect, y: f32, age: usize) {
    let cx = r.x + r.w / 2.;
    rrect(r.x, y, r.w, r.h, 10., Color::new(0.12, 0.06, 0.1, 0.68));
    draw_circle_lines(cx, y + 80., 8., 3., CREAM);
    panel(cx - 11., y + 80., 22., 18., 3., GOLD_C);
    text_c("Unlocks in", cx, y + 122., 13., CREAM);
    text_c(AGES[age], cx, y + 138., 15., GOLD_C);
}

/// The little (i) badge on shop cards.
fn info_badge(c: Vec2, active: bool) {
    blob(c.x, c.y, 10., if active { GOLD_C } else { DARK });
    title_c("i", c.x, c.y + 6., 17., if active { DARK } else { CREAM });
}

/// Tooltip above a shop card: name, wrapped description, gold stats line.
fn info_tooltip(card: Rect, title: &str, desc: &str, stats: &str) {
    let w = 280.;
    let lines = wrap(desc, w - 28., 15.);
    let h = 66. + lines.len() as f32 * 18.;
    let x = (card.x + card.w / 2. - w / 2.).clamp(8., W - w - 8.);
    let y = card.y - h - 10.;
    rrect(x + 3., y + 5., w, h, 12., Color::new(0., 0., 0., 0.35));
    panel(x, y, w, h, 12., CREAM);
    title_at(title, x + 14., y + 26., 20., DARK);
    for (k, l) in lines.iter().enumerate() {
        draw_text(l, x + 14., y + 46. + k as f32 * 18., 15., rgb(110, 80, 90));
    }
    title_at(stats, x + 14., y + h - 12., 16., rgb(190, 120, 20));
    draw_triangle(vec2(card.x + card.w / 2. - 8., y + h), vec2(card.x + card.w / 2. + 8., y + h), vec2(card.x + card.w / 2., y + h + 8.), CREAM);
}

#[derive(PartialEq, Clone, Copy)]
enum ShopTab { Troops, Towers }

pub struct Game {
    pub map: usize,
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
    pops: Vec<Pop>,
    texts: Vec<FloatText>,
    rings: Vec<Ring>,
    tracers: Vec<Tracer>,
    next_id: u32,
    casino: Casino,
    tab: ShopTab,
    placing: Option<usize>,
    selected: Option<usize>,
    speed: u8,
    paused: bool,
    over: Option<(i64, bool)>, // (chips earned, cashed out?)
    best_before: u32,
    info: Option<(ShopTab, usize)>, // pinned shop-card tooltip (tap the (i) badge)
    clock: f32, // real time, keeps ambience moving while paused
    coins: Vec<FlyCoin>,
    sparks: Vec<Spark>,
    motes: Vec<Mote>,
    corpses: Vec<Corpse>,
    shake: f32,
    hurt: f32,
    gold_pulse: f32,
    banner: f32,
}

impl Game {
    pub fn new(map: usize, save: &Save) -> Self {
        let b = save.boosts();
        Game {
            map, track: Track::new(&MAPS[map], map as u64 + 1), b, gold: b.start_gold, xp: 0, age: 0, hp: CASINO_HP[0] * b.hp_mul, time: 0.,
            kills: 0, wave: 0, wave_live: false, queue: vec![], spawn_t: 0., spawn_gap: 1., break_t: FIRST_BREAK, units: vec![], enemies: vec![],
            towers: vec![], projs: vec![], pops: vec![], texts: vec![], rings: vec![], tracers: vec![], next_id: 0, casino: Casino::new(),
            tab: ShopTab::Towers, placing: None, selected: None, speed: 1, paused: false, over: None, best_before: save.best[map], info: None,
            clock: 0., coins: vec![], sparks: vec![], motes: vec![], corpses: vec![], shake: 0., hurt: 0., gold_pulse: 0., banner: 0.,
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
        CASINO_HP[self.age] * self.b.hp_mul
    }

    fn price(&self, cost: i32) -> i32 {
        (cost as f32 * self.b.discount).round() as i32
    }

    fn say(&mut self, pos: Vec2, text: String, color: Color, size: f32) {
        self.texts.push(FloatText { pos, text, t: 1.2, color, size });
    }

    // ---------- economy ----------

    fn buy_troop(&mut self, i: usize) {
        let k = &KINDS[self.age][i];
        let cost = self.price(k.cost);
        if self.gold >= cost {
            self.gold -= cost;
            self.next_id += 1;
            let mut f = Fighter::new(self.next_id, k, 0.);
            let vet = troop_scale(self.wave);
            f.max_hp *= self.b.troop_mul * TROOP_BUFF.0 * vet;
            f.hp = f.max_hp;
            f.dmg *= self.b.troop_mul * TROOP_BUFF.1 * vet;
            self.units.push(f);
        }
    }

    fn choose_tower(&mut self, i: usize) {
        if TOWERS[i].unlock <= self.age {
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
            self.shake = 0.35;
            for k in 0..4 {
                self.pops.push(Pop { pos: self.track.start() + vec2(k as f32 * 22. - 20., -40. - k as f32 * 18.), t: 0.4, color: GOLD_C });
            }
        }
    }

    fn can_place(&self, p: Vec2) -> bool {
        let (s, e) = (self.track.start(), self.track.end());
        p.x > 24. && p.x < W - 24. && p.y > 82. && p.y < FIELD_H - 14.
            && !(p.x < 130. && (p.y - s.y).abs() < 150.)
            && !(p.x > W - 130. && (p.y - e.y).abs() < 150.)
            && !self.track.touches_water(p, 12.)
            && self.track.dist_to(p) > ROAD_W / 2. + 16.
            && self.towers.iter().all(|t| t.pos.distance(p) > 36.)
            && self.track.props.iter().all(|q| !q.overlaps(p, 12.))
    }

    fn start_wave(&mut self) {
        self.wave += 1;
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
            let bonus = self.break_t.ceil() as i32 * (3 + self.wave as i32 / 4);
            self.gold += bonus;
            if bonus > 0 {
                self.say(vec2(W / 2., 130.), format!("Early bonus +{bonus}"), GOLD_C, 24.);
            }
            self.start_wave();
        }
    }

    fn end_wave(&mut self) {
        self.wave_live = false;
        self.break_t = WAVE_BREAK;
        let w = self.wave as i32;
        let interest = ((self.gold as f32 * self.b.interest) as i32).min((self.b.interest * 10_000.) as i32);
        let bonus = CLEAR_BONUS.0 + CLEAR_BONUS.1 * w + interest;
        self.gold += bonus;
        let msg = if interest > 0 { format!("Wave {w} cleared! +{bonus} (incl. {interest} interest)") } else { format!("Wave {w} cleared! +{bonus}") };
        self.say(vec2(W / 2., 140.), msg, GOLD_C, 30.);
        let mut payouts = vec![];
        let heat = self.casino.heat; // casino heat: up to 2x Slot Machine payouts and 3x jackpot odds
        for t in &mut self.towers {
            if t.def().fire != Fire::Farm {
                continue;
            }
            let st = t.stats(1.);
            let (mult, jackpot) = farm_roll(rand::gen_range(0., 1.), st.jackpot + 2. * heat);
            let pay = (st.income as f32 * mult * self.b.farm_mul * (1. + heat)) as i32;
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

    fn damage(&mut self, t: Target, dmg: f32) {
        let Target::Id(id) = t;
        if let Some(f) = self.units.iter_mut().chain(self.enemies.iter_mut()).find(|f| f.id == id) {
            f.hp -= dmg;
            f.flash = 0.08;
        }
    }

    fn spawn_enemy(&mut self, ki: usize, boss: bool) {
        let w = self.wave;
        let k = &KINDS[goblin_age(w)][ki];
        let m = &MAPS[self.map];
        self.next_id += 1;
        let mut f = Fighter::new(self.next_id, k, self.track.len());
        let boss_k = if boss { 1. } else { 0. };
        f.max_hp = k.hp * hp_scale(w) * m.hp_mul * (1. + (BOSS_HP - 1.) * boss_k);
        f.hp = f.max_hp;
        f.dmg = k.dmg * (1. + 0.03 * w as f32) * (1. + boss_k);
        f.speed = k.speed * m.speed_mul * (1. - 0.3 * boss_k);
        f.size = k.size * (1. + 0.4 * boss_k);
        f.boss = boss;
        self.enemies.push(f);
    }

    // ---------- simulation ----------

    fn update(&mut self, dt: f32) {
        self.time += dt;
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
        } else {
            self.break_t -= dt;
            if self.break_t <= 0. {
                self.start_wave();
            }
        }

        let mut ours = vec![];
        let mut theirs = vec![];
        step_side(&mut self.units, &self.enemies, 1., dt, &mut ours);
        step_side(&mut self.enemies, &self.units, -1., dt, &mut theirs);

        // goblins that reach the casino door hit it once and are gone
        let mut leaked = 0.;
        self.enemies.retain(|e| if e.x <= 0. { leaked += e.dmg * LEAK_MUL; false } else { true });
        if leaked > 0. {
            self.hp -= leaked;
            self.shake = self.shake.max(0.3);
            self.hurt = 0.5;
            let door = self.track.start();
            self.pops.push(Pop { pos: door - vec2(-20., 30.), t: 0.4, color: RED_C });
            self.say(door - vec2(-60., 70.), format!("-{}", leaked.round()), RED_C, 28.);
        }
        for (a, splashy) in ours.into_iter().map(|a| (a, true)).chain(theirs.into_iter().map(|a| (a, false))) {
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
            };
            let from = self.track.pos(a.from) - vec2(0., 22.);
            let to = self.track.pos(a.to) - vec2(0., 18.);
            let splash = if splashy { splash } else { 0. };
            self.projs.push(Proj { pos: from, vel: ballistic(from, to, t, grav), t, grav, look, target: a.target, dmg: a.dmg, splash, spin: 0. });
        }

        // troops that reach the goblin camp loot it and head home
        let len = self.track.len();
        let mut loot = 0;
        self.units.retain(|u| if u.x >= len - 2. { loot += u.kind.cost / 2; false } else { true });
        if loot > 0 {
            self.gold += loot;
            self.say(self.track.end() - vec2(60., 60.), format!("Loot +{loot}"), GOLD_C, 22.);
        }

        self.fire_towers(dt);

        let mut landed = vec![];
        self.projs.retain_mut(|p| {
            p.t -= dt;
            p.vel.y += p.grav * dt;
            p.pos += p.vel * dt;
            p.spin += dt * 14.;
            if p.t <= 0. {
                landed.push((p.target, p.dmg, p.pos, p.splash));
            }
            p.t > 0.
        });
        for (target, dmg, pos, splash) in landed {
            self.spark(pos, 3);
            if splash > 0. {
                let ground = pos + vec2(0., 16.);
                let ids: Vec<u32> = self.enemies.iter().filter(|e| self.track.pos(e.x).distance(ground) <= splash + e.size).map(|e| e.id).collect();
                for id in ids {
                    self.damage(Target::Id(id), dmg);
                }
                self.rings.push(Ring { pos: ground, r: splash, t: 0.3, color: rgb(240, 225, 190) });
            } else {
                self.damage(target, dmg);
            }
        }

        let mut gold = 0;
        let mut xp = 0;
        let mut dead = vec![];
        for e in self.enemies.iter().filter(|e| e.hp <= 0.) {
            let bounty = bounty(e.kind, self.wave, e.boss);
            gold += bounty;
            xp += (bounty as f32 * self.b.xp_mul) as i32;
            dead.push((self.track.pos(e.x), bounty, e.boss));
            self.corpses.push(Corpse { kind: e.kind, pos: self.track.pos(e.x), enemy: true, left: self.faces_left(e.x, true), boss: e.boss, t: 0. });
        }
        self.kills += dead.len() as u32;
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
            self.corpses.push(Corpse { kind: u.kind, pos: self.track.pos(u.x), enemy: false, left: self.faces_left(u.x, false), boss: false, t: 0. });
            self.pops.push(Pop { pos: self.track.pos(u.x) - vec2(0., 18.), t: 0.4, color: rgb(230, 120, 110) });
        }
        self.enemies.retain(|e| e.hp > 0.);
        self.units.retain(|u| u.hp > 0.);
        self.pops.retain_mut(|p| { p.t -= dt; p.t > 0. });
        self.texts.retain_mut(|t| { t.t -= dt; t.t > 0. });
        self.rings.retain_mut(|r| { r.t -= dt; r.t > 0. });
        self.corpses.retain_mut(|c| { c.t += dt; c.t < sprites::CORPSE_TIME });
        self.tracers.retain_mut(|r| { r.t -= dt; r.t > 0. });
    }

    fn fire_towers(&mut self, dt: f32) {
        let mut hits: Vec<(u32, f32)> = vec![];
        let mut sparks = vec![];
        for t in self.towers.iter_mut() {
            let d = &TOWERS[t.def];
            t.anim = (t.anim - dt).max(0.);
            t.pop = (t.pop - dt).max(0.);
            t.special = (t.special - dt).max(0.);
            t.spin += dt * (0.6 + t.anim * 12.);
            if d.fire == Fire::Farm {
                continue;
            }
            t.cd -= dt;
            if t.cd > 0. {
                continue;
            }
            let st = t.stats(self.b.tower_mul);
            let mut targets: Vec<(usize, Vec2)> = self.enemies.iter().enumerate()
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
                        _ => targets.sort_by(|a, b| en[b.0].hp.total_cmp(&en[a.0].hp)),
                    }
                    let aim = targets[0].1 - t.pos;
                    t.aim = aim.y.atan2(aim.x);
                    let muzzle = t.pos - vec2(0., 18.);
                    for &(i, p) in targets.iter().take(st.multi as usize) {
                        let id = en[i].id;
                        let to = p - vec2(0., 14.);
                        match d.fire {
                            Fire::Shot => {
                                hits.push((id, st.dmg));
                                self.tracers.push(Tracer { a: muzzle, b: to, t: 0.15 });
                                sparks.push(to);
                            }
                            Fire::Card => self.projs.push(Proj { pos: muzzle, vel: ballistic(muzzle, to, 0.22, 0.), t: 0.22, grav: 0., look: PLook::Card, target: Target::Id(id), dmg: st.dmg, splash: 0., spin: 0. }),
                            _ => self.projs.push(Proj { pos: muzzle, vel: ballistic(muzzle, to, 0.55, 500.), t: 0.55, grav: 500., look: PLook::Dice, target: Target::Id(id), dmg: st.dmg, splash: st.splash, spin: 0. }),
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

    fn keys(&mut self) {
        if is_key_pressed(KeyCode::Escape) {
            if self.placing.is_some() {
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
            self.speed = self.speed % 3 + 1;
        }
        if is_key_pressed(KeyCode::N) {
            self.send_now();
        }
        if is_key_pressed(KeyCode::Q) {
            self.tab = ShopTab::Troops;
        }
        if is_key_pressed(KeyCode::T) {
            self.tab = ShopTab::Towers;
        }
        if is_key_pressed(KeyCode::E) {
            self.evolve();
        }
        for i in 0..3 {
            if is_key_pressed(TROOP_KEYS[i]) {
                self.buy_troop(i);
            }
        }
        for i in 0..6 {
            if is_key_pressed(TOWER_KEYS[i]) {
                self.tab = ShopTab::Towers;
                self.choose_tower(i);
            }
        }
    }

    fn field_input(&mut self, m: Vec2, over_popup: bool) {
        if m.y >= FIELD_H || over_popup {
            return;
        }
        if is_mouse_button_pressed(MouseButton::Right) {
            self.placing = None;
            self.selected = None;
        }
        if let Some(k) = self.placing {
            // place on release: works as a click, and lets you drag a card onto the map (with preview) on touch
            if !is_mouse_button_released(MouseButton::Left) {
                return;
            }
            let cost = self.price(TOWERS[k].cost);
            if self.can_place(m) && self.gold >= cost {
                self.gold -= cost;
                self.towers.push(Tower::new(m, k, cost));
                self.pops.push(Pop { pos: m - vec2(0., 10.), t: 0.4, color: CREAM });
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
        if self.over.is_none() && self.hp <= 0. {
            self.end_run(save, false);
        }
        let alive = self.over.is_none();
        if alive {
            self.keys();
        }
        let live = alive && !self.paused;
        if live {
            let scale = self.speed as f32 * if self.casino.busy() { GAMBLE_SLOW } else { 1. };
            let total = dt * scale;
            let steps = (total / 0.02).ceil().max(1.) as i32;
            for _ in 0..steps {
                self.update(total / steps as f32);
            }
        }
        self.tick_fx(dt);
        clear_background(PANEL_BG);
        if self.shake > 0. {
            let k = self.shake * 16.;
            set_camera(&ShakeCam(vec2(rand::gen_range(-k, k), rand::gen_range(-k, k))));
        }
        self.draw_world(m);
        set_default_camera();
        let over_popup = live && self.tower_popup(m);
        if live {
            self.field_input(m, over_popup);
        }
        self.draw_hud(m, live);
        self.draw_shop(m, live);
        self.casino.ui(&mut self.gold, m, dt, live);
        self.draw_fly_coins();
        self.overlay(save, m)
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
        let chips = chips_for(self.wave, MAPS[self.map].chip_mul);
        save.chips += chips;
        save.best[self.map] = save.best[self.map].max(self.wave);
        save.runs += 1;
        save.store();
        self.over = Some((chips, cashed));
        self.paused = false;
        self.placing = None;
        self.selected = None;
    }

    // ---------- drawing ----------

    fn draw_world(&self, m: Vec2) {
        self.track.draw_ground(self.time);
        self.track.draw_road();
        if self.track.biome != Biome::Casino {
            for i in 0..3 {
                let x = (self.clock * 14. + i as f32 * 560.) % (W + 520.) - 260.;
                draw_ellipse(x, 130. + i as f32 * 125., 190., 70., 0., Color::new(0.08, 0.1, 0.12, 0.07));
            }
        }
        self.track.draw_bases(self.age, goblin_age(self.wave.max(1)), self.clock);
        for c in &self.corpses {
            let s = FIG * if c.boss { 1.5 } else { 1. };
            sprites::draw_corpse(c.kind.look, c.pos.x, c.pos.y + 6. * s, 56. * s, c.enemy, c.left, c.t);
        }

        if let Some(t) = self.selected.map(|i| &self.towers[i]) {
            let r = t.stats(self.b.tower_mul).range;
            draw_circle(t.pos.x, t.pos.y, r, Color::new(1., 1., 1., 0.14));
            draw_circle_lines(t.pos.x, t.pos.y, r, 2., Color::new(1., 1., 1., 0.6));
        }

        enum Item<'a> { Prop(&'a Prop), Tower(&'a Tower), Unit(&'a Fighter, bool) }
        let mut items: Vec<(f32, Item)> = vec![];
        items.extend(self.track.props.iter().map(|p| (p.pos.y, Item::Prop(p))));
        items.extend(self.towers.iter().map(|t| (t.pos.y, Item::Tower(t))));
        items.extend(self.enemies.iter().map(|f| (self.track.pos(f.x).y + 4., Item::Unit(f, true))));
        items.extend(self.units.iter().map(|f| (self.track.pos(f.x).y + 4., Item::Unit(f, false))));
        items.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, it) in items {
            match it {
                Item::Prop(p) => draw_prop(p, self.time),
                Item::Tower(t) => draw_tower(t.def, t.tiers, t.pos, t.aim, t.anim, t.spin, self.time, t.scale(), sprite_frame(TOWERS[t.def].fire, t.anim, t.cd, t.special, self.time)),
                Item::Unit(f, enemy) => self.draw_fighter(f, enemy),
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
            let k = 1. - r.t / 0.4;
            draw_circle(r.pos.x, r.pos.y, r.r * (0.3 + 0.7 * k), alpha(r.color, 0.12 * (1. - k)));
            draw_circle_lines(r.pos.x, r.pos.y, r.r * (0.3 + 0.7 * k), 3., alpha(r.color, 0.8 * (1. - k)));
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
        vignette(0., 0., W, FIELD_H, 70., 0.3);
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

        if let Some(k) = self.placing {
            if m.y < FIELD_H {
                let ok = self.can_place(m) && self.gold >= self.price(TOWERS[k].cost);
                let c = if ok { rgb(120, 220, 140) } else { rgb(235, 90, 90) };
                let r = TOWERS[k].range.max(26.);
                draw_circle(m.x, m.y, r, alpha(c, 0.18));
                draw_circle_lines(m.x, m.y, r, 2., alpha(c, 0.8));
                draw_tower(k, [0, 0], m, 0., 0., 0., 0., 1., 0);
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

    fn draw_fighter(&self, f: &Fighter, enemy: bool) {
        let p = self.track.pos(f.x);
        let s = FIG * if f.boss { 1.5 } else { 1. };
        shadow(p.x, p.y + 4., f.size * 0.9, 5.);
        if f.slow_t > 0. {
            draw_ellipse(p.x, p.y + 4., f.size + 4., 8., 0., alpha(rgb(160, 215, 245), 0.7));
        }
        let walk = if f.moving { self.time + f.id as f32 * 0.37 } else { 0. };
        let windup = !f.moving && f.cd > 0. && f.cd < 0.35;
        draw_figure(f.kind, p.x, p.y + 4., s, enemy, self.faces_left(f.x, enemy), walk, f.anim, f.flash > 0., windup);
        if f.boss {
            crown(p.x - 2. * s, p.y + 4. - 52. * s, s);
        }
        if f.hp < f.max_hp {
            let (w, y) = (if f.boss { 50. } else { 30. }, p.y - 62. * s);
            rrect(p.x - w / 2. - 2., y - 2., w + 4., 8., 4., INK);
            rrect(p.x - w / 2., y, (w * f.hp / f.max_hp).max(4.), 4., 2., if enemy { rgb(225, 85, 80) } else { rgb(110, 200, 120) });
        }
    }

    fn draw_hud(&mut self, m: Vec2, live: bool) {
        let frac = (self.hp / self.max_hp()).clamp(0., 1.);
        bar_pill(14., 12., 330., 30., frac, TEAL, "Your casino", &format!("{} health", self.hp.max(0.).ceil() as i32));
        gloss(31., 27., 11., rgb(240, 90, 95));
        suit(1, 31., 27., 5.5, CREAM);
        let ga = goblin_age(self.wave.max(1));
        let (txt, fr) = if ga < LAST_AGE {
            let done = self.wave.saturating_sub(ga as u32 * AGE_WAVES) as f32;
            (format!("wave {}", (ga as u32 + 1) * AGE_WAVES + 1), done / AGE_WAVES as f32)
        } else {
            ("maxed".into(), 1.)
        };
        bar_pill(W - 344., 12., 330., 30., fr, RED_C, &format!("Goblins: {}", AGES[ga]), &txt);
        gloss(W - 327., 27., 11., rgb(150, 190, 95));
        skull(W - 327., 27., 0.62);

        let left = self.queue.len() + self.enemies.len();
        let title = if self.wave_live {
            if self.wave % 10 == 0 { format!("Wave {}: Boss wave! {left} left", self.wave) } else { format!("Wave {}: {left} goblins left", self.wave) }
        } else if self.wave == 0 {
            format!("Get ready! First wave in {}", self.break_t.ceil() as i32)
        } else {
            format!("Wave {} cleared! Next in {}", self.wave, self.break_t.ceil() as i32)
        };
        text_co(&title, W / 2., 34., 26., CREAM);

        let bonus = self.break_t.ceil() as i32 * (3 + self.wave as i32 / 4);
        let send = if self.wave_live { "Send wave (N)".to_string() } else { format!("Send now +{bonus} (N)") };
        let pills = [(if self.paused { "Resume (P)".to_string() } else { "Pause (P)".to_string() }, 110.), (format!("Speed {}x (F)", self.speed), 120.), (send, 170.)];
        let total: f32 = pills.iter().map(|p| p.1).sum::<f32>() + 16.;
        let mut x = W / 2. - total / 2.;
        for (i, (label, w)) in pills.iter().enumerate() {
            let on = self.over.is_none() && (i != 2 || !self.wave_live);
            if button(Rect::new(x, 45., *w, 28.), label, on, m, PILL, CREAM, 15.) {
                match i {
                    0 => self.paused = !self.paused,
                    1 => self.speed = self.speed % 3 + 1,
                    _ => self.send_now(),
                }
            }
            x += w + 8.;
        }
        let mut y = 84.;
        if live && self.placing.is_some() {
            text_co("Tap or drag onto the map to place", W / 2. - 60., y + 19., 16., CREAM);
            if button(Rect::new(W / 2. + 100., y, 100., 28.), "Cancel", true, m, RED_C, CREAM, 15.) {
                self.placing = None;
            }
            y += 36.;
        }
        if live && self.casino.busy() {
            panel(W / 2. - 150., y, 300., 22., 11., rgb(240, 175, 70));
            text_c("Gambling: battle slowed to 0.75x", W / 2., y + 16., 15., DARK);
        }
    }

    fn draw_shop(&mut self, m: Vec2, live: bool) {
        draw_rectangle(0., FIELD_H, W, H - FIELD_H, PANEL_BG);
        draw_rectangle(0., FIELD_H, W, 4., rgb(205, 170, 95));
        let pulse = 1. + self.gold_pulse * 1.2;
        coin(GOLD_ICON.x, GOLD_ICON.y, 15. * pulse);
        draw_text(&self.gold.to_string(), 52., 514., 38. * pulse, if self.gold_pulse > 0. { rgb(255, 230, 140) } else { CREAM });
        for (i, (tab, name)) in [(ShopTab::Troops, "Troops (Q)"), (ShopTab::Towers, "Towers (T)")].into_iter().enumerate() {
            let sel = self.tab == tab;
            if button(Rect::new(214. + i as f32 * 128., 486., 120., 28.), name, true, m, if sel { GOLD_C } else { rgb(120, 28, 48) }, if sel { DARK } else { CREAM }, 16.) {
                self.tab = tab;
            }
        }
        self.evolve_bar(Rect::new(476., 486., 154., 28.), m, live);

        let pressed = is_mouse_button_pressed(MouseButton::Left);
        let mut hover_info = None;
        let mut info_rect = None;
        match self.tab {
            ShopTab::Troops => {
                // this era's troops, then the next era's greyed out until you evolve
                let eras = if self.age < LAST_AGE { 2 } else { 1 };
                for i in 0..3 * eras {
                    let (era, slot) = (self.age + i / 3, i % 3);
                    let k = &KINDS[era][slot];
                    let cost = self.price(k.cost);
                    let r = Rect::new(14. + i as f32 * 103., 528., 98., 176.);
                    let unlocked = era == self.age;
                    let on = live && unlocked && self.gold >= cost;
                    let badge = vec2(r.x + 14., r.y + 38.);
                    let over_badge = badge.distance(m) < 14.;
                    let (clicked, lift) = card(r, live && unlocked, m, if on { CREAM } else { rgb(165, 150, 142) });
                    if clicked && !over_badge {
                        self.buy_troop(slot);
                    }
                    let (cx, y) = (r.x + r.w / 2., r.y + lift);
                    let tc = if on { DARK } else { rgb(95, 75, 80) };
                    text_c(k.name, cx, y + 20., 14., tc);
                    draw_figure(k, cx, y + 124., 1.25, false, false, 0., 0., false, false);
                    coin(r.x + 20., y + 155., 9.);
                    draw_text(&cost.to_string(), r.x + 34., y + 163., 21., tc);
                    if !unlocked {
                        locked_overlay(r, y, era);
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
                for (i, d) in TOWERS.iter().enumerate() {
                    let cost = self.price(d.cost);
                    let r = Rect::new(14. + i as f32 * 103., 528., 98., 176.);
                    let unlocked = d.unlock <= self.age;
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
                    text_c(d.name, cx, y + 20., 14., tc);
                    // static icon: idle frame, no animation clock
                    draw_tower(i, [0, 0], vec2(cx, y + 104.), 0., 0., 0., 0., 1., 0);
                    text_c(d.blurb, cx, y + 134., 13., tc);
                    coin(r.x + 20., y + 155., 9.);
                    draw_text(&cost.to_string(), r.x + 34., y + 163., 21., tc);
                    if !unlocked {
                        locked_overlay(r, y, d.unlock);
                    }
                    info_badge(badge + vec2(0., lift), over_badge || self.info == Some((ShopTab::Towers, i)));
                    if over_badge {
                        hover_info = Some((ShopTab::Towers, i));
                    }
                    if self.info == Some((ShopTab::Towers, i)) || over_badge {
                        info_rect = Some(r);
                    }
                }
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
            info_tooltip(r, &title, &desc, &stats);
        }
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
        let frac = (self.xp as f32 / need as f32).min(1.);
        rrect(r.x, r.y, r.w, r.h, r.h / 2., rgb(40, 50, 75));
        if frac > 0. {
            rrect_grad(r.x + 2., r.y + 2., ((r.w - 4.) * frac).max(r.h - 4.), r.h - 4., (r.h - 4.) / 2., rgb(120, 195, 235), rgb(60, 130, 190));
        }
        text_co(&format!("{} / {} XP", self.xp.min(need), need), r.x + r.w / 2., r.y + 19., 14., CREAM);
    }

    /// (name, description, stats line) for a shop card's info tooltip.
    fn card_info(&self, tab: ShopTab, i: usize) -> (String, String, String) {
        match tab {
            ShopTab::Troops => {
                let k = &KINDS[(self.age + i / 3).min(LAST_AGE)][i % 3];
                let vet = troop_scale(self.wave);
                let (dmg, hp) = (k.dmg * self.b.troop_mul * TROOP_BUFF.1 * vet, k.hp * self.b.troop_mul * TROOP_BUFF.0 * vet);
                let kind = if k.shot == Shot::Melee { "Melee" } else { "Ranged" };
                (k.name.to_string(), troop_desc(k.look).to_string(), format!("{} dmg/s  ·  {} hp  ·  {kind}", (dmg / k.cooldown).round(), hp.round()))
            }
            ShopTab::Towers => {
                let d = &TOWERS[i];
                let st = Tower::new(Vec2::ZERO, i, 0).stats(self.b.tower_mul);
                let stats = match d.fire {
                    Fire::Farm => format!("~{} gold per wave  ·  no attack", (st.income as f32 * 1.5 * self.b.farm_mul * (1. + self.casino.heat)).round()),
                    Fire::Pulse | Fire::Frost => format!("{} dmg/s to all in range  ·  range {}", (st.dmg / st.cooldown).round(), st.range.round()),
                    _ => format!("{} dmg/s  ·  range {}", (st.dmg * st.multi as f32 / st.cooldown).round(), st.range.round()),
                };
                (d.name.to_string(), tower_desc(i).to_string(), stats)
            }
        }
    }

    /// Upgrade panel for the selected tower. Returns true while the mouse is over it.
    fn tower_popup(&mut self, m: Vec2) -> bool {
        let Some(si) = self.selected else { return false };
        enum Act { Up(usize, i32), Mode, Sell }
        let mut act = None;
        let (w, h) = (340., 196.);
        let rect;
        {
            let t = &self.towers[si];
            let d = t.def();
            let x = if t.pos.x < W / 2. { t.pos.x + 34. } else { t.pos.x - 34. - w };
            let y = (t.pos.y - h / 2.).clamp(84., FIELD_H - h - 6.);
            rect = Rect::new(x, y, w, h);
            rrect(x + 3., y + 5., w, h, 12., Color::new(0., 0., 0., 0.3));
            panel(x, y, w, h, 12., CREAM);
            draw_text(d.name, x + 14., y + 26., 22., DARK);
            let st = t.stats(self.b.tower_mul);
            let line = if d.fire == Fire::Farm {
                format!("Pays ~{} gold per wave  ·  +{} XP", (st.income as f32 * 1.5 * self.b.farm_mul * (1. + self.casino.heat)) as i32, st.xp)
            } else {
                format!("{} dmg  ·  {} range  ·  every {:.2}s", st.dmg.round(), st.range.round(), st.cooldown)
            };
            draw_text(&line, x + 14., y + 46., 14., rgb(120, 90, 95));
            for p in 0..2 {
                let ry = y + 56. + p as f32 * 50.;
                let pc = if p == 0 { rgb(240, 190, 70) } else { rgb(90, 175, 175) };
                draw_text(d.path_names[p], x + 14., ry + 16., 15., DARK);
                for i in 0..3 {
                    draw_circle(x + 21. + i as f32 * 15., ry + 31., 5.5, INK);
                    draw_circle(x + 21. + i as f32 * 15., ry + 31., 4., if i < t.tiers[p] { pc } else { rgb(215, 205, 192) });
                }
                let r = Rect::new(x + 136., ry, w - 150., 42.);
                if t.tiers[p] >= 3 || !t.can_upgrade(p) {
                    panel(r.x, r.y, r.w, r.h, 10., rgb(225, 215, 200));
                    text_c(if t.tiers[p] >= 3 { "Maxed" } else { "Path closed" }, r.x + r.w / 2., r.y + 27., 16., rgb(130, 110, 110));
                } else {
                    let u = &d.paths[p][t.tiers[p]];
                    let cost = self.price(u.cost);
                    let on = self.gold >= cost;
                    if button(r, "", on, m, pc, DARK, 0.) {
                        act = Some(Act::Up(p, cost));
                    }
                    let tc = if on { DARK } else { rgb(110, 95, 95) };
                    text_c(u.name, r.x + r.w / 2., r.y + 18., 16., tc);
                    let cw = text_w(&cost.to_string(), 15.);
                    coin(r.x + r.w / 2. - cw / 2. - 8., r.y + 31., 6.);
                    draw_text(&cost.to_string(), r.x + r.w / 2. - cw / 2. + 2., r.y + 36., 15., tc);
                }
            }
            if d.fire != Fire::Farm && button(Rect::new(x + 14., y + h - 34., 150., 26.), &format!("Target: {}", MODES[t.mode]), true, m, PILL, CREAM, 15.) {
                act = Some(Act::Mode);
            }
            let refund = (t.spent as f32 * 0.7) as i32;
            if button(Rect::new(x + w - 164., y + h - 34., 150., 26.), &format!("Sell for {refund}"), true, m, RED_C, CREAM, 15.) {
                act = Some(Act::Sell);
            }
        }
        match act {
            Some(Act::Up(p, cost)) => {
                let t = &mut self.towers[si];
                self.gold -= cost;
                t.tiers[p] += 1;
                t.spent += cost;
                t.pop = POP;
                t.special = 0.6; // "powered up" frame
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
            draw_text(&format!("+{chips} chips"), W / 2. - 58., y + 148., 38., DARK);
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
            let (x, y, w) = (W / 2. - 220., 110., 440.);
            panel(x, y, w, 250., 18., CREAM);
            text_c("Paused", W / 2., y + 52., 40., DARK);
            text_c(&format!("Cashing out now banks {} chips.", chips_for(self.wave, MAPS[self.map].chip_mul)), W / 2., y + 86., 17., rgb(120, 90, 95));
            text_c("The casino is closed while paused.", W / 2., y + 110., 15., rgb(120, 90, 95));
            if button(Rect::new(x + 30., y + 140., w - 60., 40.), "Resume (P)", true, m, GREEN_C, CREAM, 20.) {
                self.paused = false;
            }
            if button(Rect::new(x + 30., y + 192., w - 60., 40.), "Cash out & end run", true, m, RED_C, CREAM, 20.) {
                self.end_run(save, true);
            }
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
    fn waves_grow_and_bosses_every_ten() {
        let mut r = || 0.5;
        assert!(wave_plan(20, &mut r).len() > wave_plan(1, &mut r).len());
        assert!(wave_plan(10, &mut r).iter().any(|w| w.1));
        assert!(!wave_plan(9, &mut r).iter().any(|w| w.1));
        assert_eq!(goblin_age(12), 0);
        assert_eq!(goblin_age(13), 1);
        assert_eq!(goblin_age(200), LAST_AGE);
        assert!(wave_plan(3, || 0.).iter().all(|w| w.0 != 2), "no heavies in the opening waves");
        assert!(hp_scale(50) > 8.);
    }
}
