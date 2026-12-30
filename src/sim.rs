//! Headless balance playtest: a bot plays the real `Game::update` loop with no window,
//! thousands of times faster than real time. Run with
//! `cargo test --release balance -- --ignored --nocapture`.
use super::*;
use crate::casino::{roulette_payout, Pick};

const DT: f32 = 1. / 30.;
const MAX_WAVE: u32 = 80;

#[derive(Clone, Copy, PartialEq)]
enum Style { Saver, Gambler, Army }

/// Rough worth of a tower: damage per second it can put on goblins, times how much road it covers.
fn tower_value(g: &Game, t: &Tower, road: &[Vec2]) -> f32 {
    let st = t.stats(g.b.tower_mul);
    let cover = road.iter().filter(|p| p.distance(t.pos) <= st.range).count() as f32;
    let dps = st.dmg / st.cooldown.max(0.01);
    let v = match t.def().fire {
        Fire::Farm => 0.,
        Fire::Pulse => dps * 2.,
        Fire::Frost => dps * 2. + st.slow * 120. * hp_scale(g.wave).sqrt(),
        Fire::Dice => dps * (1. + st.splash / 40.) * (0.4 + 0.6 * st.multi as f32),
        _ => dps * (0.4 + 0.6 * st.multi as f32),
    };
    v * cover
}

struct Bot {
    style: Style,
    road: Vec<Vec2>,
    spots: Vec<(Vec2, Vec<f32>)>, // candidate spot + sorted distances to every road sample
    free: Vec<usize>,              // spots still placeable, refreshed when the tower count changes
    free_for: usize,
    think: f32,
    last_wave: u32,
}

impl Bot {
    fn new(g: &Game, style: Style) -> Self {
        let len = g.track.len();
        let road: Vec<Vec2> = (0..(len / 10.) as usize).map(|i| g.track.pos(i as f32 * 10.)).collect();
        let mut spots = vec![];
        for x in (30..1250).step_by(18) {
            for y in (90..460).step_by(18) {
                let p = vec2(x as f32, y as f32);
                let mut d: Vec<f32> = road.iter().map(|q: &Vec2| q.distance(p)).collect();
                d.sort_by(f32::total_cmp);
                spots.push((p, d));
            }
        }
        Bot { style, road, spots, free: vec![], free_for: usize::MAX, think: 0., last_wave: 0 }
    }

    /// Best free spot for tower `def`: the most road in range (value only scales with coverage).
    fn best_spot(&mut self, g: &Game, def: usize) -> Option<(Vec2, f32)> {
        if self.free_for != g.towers.len() {
            self.free_for = g.towers.len();
            self.free = (0..self.spots.len()).filter(|&i| g.can_place(self.spots[i].0)).collect();
        }
        let range = TOWERS[def].range;
        let &i = self.free.iter().max_by_key(|&&i| self.spots[i].1.partition_point(|&d| d <= range))?;
        let p = self.spots[i].0;
        Some((p, tower_value(g, &Tower::new(p, def, 0), &self.road)))
    }

    fn act(&mut self, g: &mut Game) {
        g.evolve();
        if !g.wave_live && g.siege.is_none() && g.break_t <= 0. {
            g.start_wave(); // players start waves themselves; the bot keeps the old break length
        }
        if self.style == Style::Gambler && g.wave > self.last_wave && !g.wave_live {
            // between waves, put a quarter of the bank on red
            self.last_wave = g.wave;
            let bet = g.gold / 4;
            if bet >= 20 {
                g.gold -= bet;
                g.gold += bet * roulette_payout(Pick::Red, rand::gen_range(0, 37));
            }
        }
        // troops when goblins get within the back half of the road
        // the Army style leans on troops: it fields them whenever goblins are out
        let threat = g.enemies.first().is_some_and(|e| e.x < g.track.len() * if self.style == Style::Army { 1.01 } else { 0.5 });
        if threat && g.units.len() < if self.style == Style::Army { 14 } else { 8 } {
            let best = (0..KINDS[g.age].len()).filter(|&i| g.price(KINDS[g.age][i].cost) <= g.gold).max_by(|&a, &b| {
                let v = |i: usize| { let k = &KINDS[g.age][i]; (k.dmg / k.cooldown * k.hp).sqrt() / k.cost as f32 };
                v(a).total_cmp(&v(b))
            });
            if let Some(i) = best {
                g.buy_troop(i);
            }
        }
        // slot machines: about one per five waves, early on
        let farms = g.towers.iter().filter(|t| t.def == 2).count() as u32;
        if g.wave >= 3 && g.wave <= 30 && farms < (g.wave / 5).min(4) && g.gold >= g.price(TOWERS[2].cost) {
            self.best_spot(g, 0); // refresh free spots
            // farms go where they waste the least road coverage
            if let Some(p) = self.free.iter().map(|&i| &self.spots[i]).min_by_key(|s| s.1.partition_point(|&d| d <= 125.)).map(|s| s.0) {
                g.gold -= g.price(TOWERS[2].cost);
                g.towers.push(Tower::new(p, 2, TOWERS[2].cost));
            }
        }
        // greedy: the tower purchase or upgrade with the most value per gold
        loop {
            // best overall, and best we can afford right now
            type Pick = Option<(f32, i32, Option<(usize, usize)>, Option<(usize, Vec2)>)>;
            let (mut best, mut afford): (Pick, Pick) = (None, None);
            let reserve = if self.style == Style::Army { g.gold / 2 } else { 30 + 6 * g.wave as i32 };
            let gold = g.gold - reserve; // keep a reserve for troops
            let mut places = vec![];
            for def in [0, 1, 3, 4, 5] {
                if TOWERS[def].unlock <= g.age {
                    if let Some((p, v)) = self.best_spot(g, def) {
                        places.push((v, g.price(TOWERS[def].cost), def, p));
                    }
                }
            }
            let mut consider = |gain: f32, cost: i32, up, place| {
                let r = gain / cost as f32;
                if gain > 0. && best.as_ref().map_or(true, |b| r > b.0) {
                    best = Some((r, cost, up, place));
                }
                if gain > 0. && cost <= gold && afford.as_ref().map_or(true, |b| r > b.0) {
                    afford = Some((r, cost, up, place));
                }
            };
            for (ti, t) in g.towers.iter().enumerate() {
                if t.def == 2 {
                    continue;
                }
                let before = tower_value(g, t, &self.road);
                for p in 0..2 {
                    if t.can_upgrade(p) {
                        let mut t2 = Tower::new(t.pos, t.def, 0);
                        t2.tiers = t.tiers;
                        t2.tiers[p] += 1;
                        consider(tower_value(g, &t2, &self.road) - before, g.price(t.def().paths[p][t.tiers[p]].cost), Some((ti, p)), None);
                    }
                }
            }
            for (v, cost, def, p) in places {
                consider(v, cost, None, Some((def, p)));
            }
            let defended = g.towers.iter().any(|t| t.def != 2);
            // take a nearly-as-good affordable option instead of saving (always, until something can shoot)
            let pick = match (best, afford) {
                (Some(b), Some(a)) if b.1 > gold && (!defended || a.0 >= b.0 * 0.6) => Some(a),
                (b, _) => b,
            };
            let Some((_, cost, up, place)) = pick else { break };
            if cost > gold {
                break; // save up for it
            }
            g.gold -= cost;
            if let Some((ti, p)) = up {
                g.towers[ti].tiers[p] += 1;
                g.towers[ti].spent += cost;
            }
            if let Some((def, p)) = place {
                g.towers.push(Tower::new(p, def, cost));
            }
        }
    }
}

struct Run { wave: u32, age: usize, gold_at: [i32; 4], towers_at: [usize; 4] }

fn play(map: usize, style: Style, seed: u64) -> Run {
    play_with(map, style, seed, None)
}

/// `legend`: a legend (index into `HEROES`) joins at waves 10 and 20, its ability fired straight away.
fn play_with(map: usize, style: Style, seed: u64, legend: Option<usize>) -> Run {
    rand::srand(seed);
    let mut g = Game::new(map, &Save::everything());
    let mut bot = Bot::new(&g, style);
    let mut run = Run { wave: 0, age: 0, gold_at: [0; 4], towers_at: [0; 4] };
    let checkpoints = [5, 10, 15, 20];
    let mut earned_seen = 0;
    while g.hp > 0. && g.wave < MAX_WAVE {
        bot.think -= DT;
        if bot.think <= 0. {
            bot.think = 0.25;
            bot.act(&mut g);
        }
        let before = g.wave;
        g.update(DT);
        if let Some(i) = legend.filter(|_| g.wave != before && (g.wave == 10 || g.wave == 20)) {
            g.legends[i] += 1;
            g.send_legend(i);
            if let Some(slot) = g.prizes.iter().position(|p| matches!(p, Prize::Power(_))) {
                g.use_prize(slot);
            }
        }
        if let Some(c) = checkpoints.iter().position(|&c| c == g.wave) {
            if c >= earned_seen {
                earned_seen = c + 1;
                run.gold_at[c] = g.gold + g.towers.iter().map(|t| t.spent).sum::<i32>();
                run.towers_at[c] = g.towers.len();
            }
        }
    }
    run.wave = g.wave;
    run.age = g.age;
    run
}

#[test]
#[ignore]
fn balance() {
    for style in [Style::Saver, Style::Gambler, Style::Army] {
        for map in [8, 18, 2] { // Cactus Crown (Easy), Split Rail Bluff (Medium), Cold Deck Glacier (Hard): the reference numbers in CLAUDE.md
            let m = &MAPS[map];
            let mut runs: Vec<Run> = std::thread::scope(|sc| {
                let hs: Vec<_> = (0..12).map(|s| sc.spawn(move || play(map, style, 1000 + s))).collect();
                hs.into_iter().map(|h| h.join().unwrap()).collect()
            });
            runs.sort_by_key(|r| r.wave);
            let waves: Vec<u32> = runs.iter().map(|r| r.wave).collect();
            let avg = |c: usize| runs.iter().map(|r| r.gold_at[c]).sum::<i32>() / runs.len() as i32;
            println!(
                "{:9} {:18} died at wave: min {:2} median {:2} max {:2}  (median age {})  worth at w5/10/15/20: {} / {} / {} / {}   all: {waves:?}",
                match style { Style::Saver => "no-gamble", Style::Gambler => "gambler", Style::Army => "troops" }, m.name, waves[0], waves[waves.len() / 2], waves[waves.len() - 1], runs[runs.len() / 2].age, avg(0), avg(1), avg(2), avg(3)
            );
        }
    }
}

#[test]
#[ignore]
fn trace() {
    let map: usize = std::env::var("MAP").ok().and_then(|s| s.parse().ok()).unwrap_or(2);
    rand::srand(1000);
    let mut g = Game::new(map, &Save::everything());
    let mut bot = Bot::new(&g, Style::Saver);
    let mut seen = 0;
    while g.hp > 0. && g.wave < 20 {
        bot.think -= DT;
        if bot.think <= 0. {
            bot.think = 0.25;
            bot.act(&mut g);
        }
        g.update(DT);
        if g.wave != seen {
            seen = g.wave;
            let t: Vec<String> = g.towers.iter().map(|t| format!("{}{:?}@{:.0},{:.0}", t.def, t.tiers, t.pos.x, t.pos.y)).collect();
            println!("wave {:2} hp {:4.0} gold {:4} units {} towers {}", g.wave, g.hp, g.gold, g.units.len(), t.join(" "));
        }
    }
    println!("end wave {} hp {:.0}", g.wave, g.hp);
}

// ---------- balance lab: each unit on its own, at equal budgets ----------

/// Starts wave `wave` with eight times the usual goblins, arriving fast, and a casino that can't fall, so a defense
/// is measured on its own.
fn goblin_stream(g: &mut Game, wave: u32) {
    g.hp = 1e12;
    g.wave = wave - 1;
    g.start_wave();
    let once = g.queue.clone();
    for _ in 0..7 {
        g.queue.extend(once.iter().copied());
    }
    g.spawn_gap = 0.3; // a flood, so the score measures the defense, not how many goblins turned up
}

/// Goblin health destroyed over `secs` (damage dealt, capped at each goblin's health; leaks don't count),
/// and the seconds until the player's troops were all gone (or `secs`).
fn damage_done(g: &mut Game, secs: f32) -> (f32, f32) {
    let (mut done, mut lasted) = (0., secs);
    for step in 0..(secs / DT) as usize {
        let before: Vec<(u32, f32, f32)> = g.enemies.iter().map(|e| (e.id, e.x, e.hp)).collect();
        let had_units = !g.units.is_empty();
        g.update(DT);
        for (id, x, hp) in before {
            match g.enemies.iter().find(|e| e.id == id) {
                Some(e) => done += (hp - e.hp).max(0.),
                None if x > 40. => done += hp.max(0.), // killed (not leaked into the casino)
                None => {}
            }
        }
        if had_units && g.units.is_empty() && lasted == secs {
            lasted = step as f32 * DT;
        }
    }
    (done, lasted)
}

/// Wave each era is measured at (mid-era goblins, no boss).
fn lab_wave(era: usize) -> u32 {
    [6, 18, 28][era]
}

fn troop_trial(era: usize, role: usize, seed: u64) -> (f32, f32) {
    rand::srand(seed);
    let mut g = Game::new(0, &Save::everything());
    g.age = era;
    goblin_stream(&mut g, lab_wave(era));
    let k = &KINDS[era][role];
    let budget = 20. * KINDS[era][1].cost as f32;
    let n = (budget / k.cost as f32).floor().max(1.) as usize;
    for _ in 0..n {
        g.spawn_troop(era, role);
    }
    // start them where the goblins arrive (clear of the camp's archers) so every troop fights at once,
    // instead of slow and fast troops spending different times walking there
    let front = g.track.len() - 500.;
    for (i, u) in g.units.iter_mut().enumerate() {
        u.x = front - i as f32 * 2. * u.size;
    }
    let (done, lasted) = damage_done(&mut g, 90.);
    (done / (n as f32 * k.cost as f32), lasted)
}

/// Each tower placed greedily where it covers the most road; `path` upgrades every copy to tier 2 there.
fn tower_trial(def: usize, path: Option<usize>, era: usize, seed: u64) -> f32 {
    rand::srand(seed);
    let mut g = Game::new(0, &Save::everything());
    g.age = era;
    goblin_stream(&mut g, lab_wave(era));
    let ups: i32 = path.map_or(0, |p| TOWERS[def].paths[p][..2].iter().map(|u| u.cost).sum());
    let unit = TOWERS[def].cost + ups;
    let budget = [900., 2500., 6000.][era];
    let n = (budget / unit as f32).floor().max(1.) as usize;
    let road: Vec<Vec2> = (0..(g.track.len() / 10.) as usize).map(|i| g.track.pos(i as f32 * 10.)).collect();
    let mut probe = Tower::new(Vec2::ZERO, def, 0);
    if let Some(p) = path {
        probe.tiers[p] = 2;
    }
    let range = probe.stats(1.).range;
    for _ in 0..n {
        let best = (20..1260).step_by(12).flat_map(|x| (60..460).step_by(12).map(move |y| vec2(x as f32, y as f32)))
            .filter(|&p| g.tower_fits(def, p))
            .max_by_key(|&p| road.iter().filter(|q| q.distance(p) <= range).count());
        let Some(p) = best else { break };
        let mut t = Tower::new(p, def, unit);
        t.tiers = probe.tiers;
        g.towers.push(t);
    }
    let placed = g.towers.len().max(1);
    damage_done(&mut g, 90.).0 / (placed as f32 * unit as f32)
}

fn median(mut v: Vec<f32>) -> f32 {
    v.sort_by(f32::total_cmp);
    v[v.len() / 2]
}

#[test]
#[ignore]
fn lab_troops() {
    for era in 0..3 {
        println!("--- {} troops vs wave {} goblins (budget {} gold each) ---", AGES[era], lab_wave(era), 20 * KINDS[era][1].cost);
        for (role, k) in KINDS[era].iter().enumerate() {
            let runs: Vec<(f32, f32)> = std::thread::scope(|sc| {
                let hs: Vec<_> = (0..8).map(|s| sc.spawn(move || troop_trial(era, role, 500 + s))).collect();
                hs.into_iter().map(|h| h.join().unwrap()).collect()
            });
            println!("{:18} cost {:5}  goblin hp per gold {:6.1}  lasted {:4.0}s",
                k.name, k.cost, median(runs.iter().map(|r| r.0).collect()), median(runs.iter().map(|r| r.1).collect()));
        }
    }
}

#[test]
#[ignore]
fn lab_towers() {
    for era in 0..3 {
        println!("--- {} towers vs wave {} goblins ---", AGES[era], lab_wave(era));
        for def in (0..TOWERS.len()).filter(|&d| TOWERS[d].unlock <= era && TOWERS[d].fire != Fire::Farm) {
            let row: Vec<f32> = [None, Some(0), Some(1)].into_iter().map(|path| {
                let runs: Vec<f32> = std::thread::scope(|sc| {
                    let hs: Vec<_> = (0..6).map(|s| sc.spawn(move || tower_trial(def, path, era, 700 + s))).collect();
                    hs.into_iter().map(|h| h.join().unwrap()).collect()
                });
                median(runs)
            }).collect();
            println!("{:14} cost {:4}  hp/gold  base {:6.1}  {} x2 {:6.1}  {} x2 {:6.1}",
                TOWERS[def].name, TOWERS[def].cost, row[0], TOWERS[def].path_names[0], row[1], TOWERS[def].path_names[1], row[2]);
        }
    }
}

#[test]
#[ignore]
fn lab_legends() {
    let waves = |legend: Option<usize>| -> Vec<f32> {
        std::thread::scope(|sc| {
            let hs: Vec<_> = (0..12).map(|s| sc.spawn(move || play_with(0, Style::Saver, 900 + s, legend).wave as f32)).collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        })
    };
    let base = waves(None);
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
    println!("no legend: median wave {:.0}, mean {:.1}", median(base.clone()), mean(&base));
    for (i, h) in HEROES.iter().enumerate() {
        let w = waves(Some(i));
        println!("{:16} (era {})  median wave {:3.0}  mean {:5.1}  ({:+.1})", h.about().name, h.about().age, median(w.clone()), mean(&w), mean(&w) - mean(&base));
    }
}

