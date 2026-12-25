//! The casino floor: slots, blackjack and roulette, with all the juice.
use crate::gfx::*;
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

const X0: f32 = 646.;
const Y0: f32 = 482.;
const PW: f32 = 622.;
const PH: f32 = 228.;
const CX: f32 = X0 + 16.; // content column
const CW: f32 = 404.;
const RX: f32 = X0 + 432.; // bet + action column
const RW: f32 = 174.;
const RED_PANEL: Color = rgb(185, 35, 55);
const MAROON: Color = rgb(120, 28, 48);
const SPIN_RED: Color = rgb(215, 50, 60);
const FELT: Color = rgb(28, 118, 72);
/// Casino prizes: big wins can also drop these (see `prize_for` / `Casino::pay`).
#[derive(Clone, Copy, PartialEq, Debug)]
/// `Hero(i)` indexes `heroes::HEROES`; the casino emits `Hero(0)` and the game picks which hero it becomes.
pub enum Prize { Squad, Heavy, Upgrade, Meteor, RoyalFlush, Hero(u8) }

impl Prize {
    pub fn name(self) -> &'static str {
        match self {
            Prize::Squad => "FREE SQUAD!",
            Prize::Heavy => "FREE HEAVY TROOP!",
            Prize::Upgrade => "FREE UPGRADE!",
            Prize::Meteor => "METEOR!",
            Prize::RoyalFlush => "ROYAL FLUSH!",
            Prize::Hero(_) => "NEW HERO!",
        }
    }
}

/// The prize a slot result can drop: 777 = meteor, bells = upgrade, goblins = hero, any other triple = squad.
pub fn slot_prize(r: [usize; 3]) -> Option<Prize> {
    (r[0] == r[1] && r[1] == r[2]).then_some(match r[0] { 0 => Prize::Meteor, 3 => Prize::Upgrade, 4 => Prize::Hero(0), _ => Prize::Squad })
}

/// Chance a winning bet's prize actually drops: bigger bets (relative to the bank) and more heat win more often,
/// so minimum bets can't farm prizes.
/// The smallest bet allowed: a share of your gold, at least 5.
pub fn min_bet(gold: i32) -> i32 {
    ((gold as f32 * MIN_BET).round() as i32).max(5)
}

pub fn prize_chance(bet: i32, bank: i32, heat: f32) -> f32 {
    let weight = (bet as f32 / (bank as f32 * 0.15).max(20.)).clamp(0.25, 1.);
    (weight * (1. + heat)).min(1.)
}

const MIN_BET: f32 = 0.05; // smallest bet allowed, as a share of your gold
const HEAT_AFTER_HERO: f32 = 0.25; // heat left after a full bar turns into a hero
pub const HEAT_IDLE: f32 = 10.; // seconds without a bet before heat starts cooling
const HEAT_DECAY: f32 = 0.02; // heat lost per second while cooling (a full bar lasts ~50s)

/// Heat after a settled bet: a bit for playing, a big chunk for a win, and a loss cools 15% of
/// what you have (so a hot bar dips but never empties). Gains scale with the bet's size relative
/// to the bank, so minimum bets can't farm a full bar.
pub fn heat_after(heat: f32, bet: i32, bank: i32, win: i32) -> f32 {
    let weight = (bet as f32 / (bank as f32 * 0.15).max(20.)).clamp(0.25, 1.);
    let kept = if win < bet { heat * 0.85 } else { heat };
    let gain = if win > bet { 0.05 + 0.15 } else { 0.05 };
    (kept + gain * weight).clamp(0., 1.)
}

// Slot symbols, drawn as icons: 0 = seven, 1 = coin, 2 = cherries, 3 = bell, 4 = goblin.
const STRIPS: [[usize; 5]; 3] = [[0, 1, 2, 3, 4], [2, 4, 1, 0, 3], [3, 0, 4, 2, 1]];
const SYM_H: f32 = 64.;
const REEL_STOP: [f32; 3] = [0.9, 1.25, 1.6];
const WHEEL_SPIN: f32 = 2.6;
const REDS: [u32; 18] = [1, 3, 5, 7, 9, 12, 14, 16, 18, 19, 21, 23, 25, 27, 30, 32, 34, 36];
const WHEEL: [u32; 37] = [
    0, 32, 15, 19, 4, 21, 2, 25, 17, 34, 6, 27, 13, 36, 11, 30, 8, 23, 10, 5, 24, 16, 33, 1, 20, 14, 31, 9, 22, 18, 29,
    7, 28, 12, 35, 3, 26,
];
const RANKS: [&str; 13] = ["A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K"];
const CARD_W: f32 = 46.;
const CARD_H: f32 = 64.;

#[derive(Clone, Copy, PartialEq)]
enum Tab { Slots, Blackjack, Roulette }

#[derive(Clone, Copy, PartialEq)]
pub enum Pick { Red, Black, Zero }

/// Total return multiplier. Uniform reels -> ~93.6% RTP.
pub fn slot_payout(r: [usize; 3]) -> i32 {
    if r[0] == r[1] && r[1] == r[2] {
        if r[0] == 0 { 25 } else { 8 }
    } else if r[0] == r[1] || r[1] == r[2] || r[0] == r[2] {
        1
    } else {
        0
    }
}

pub fn roulette_payout(pick: Pick, n: u32) -> i32 {
    let red = REDS.contains(&n);
    match pick {
        Pick::Red if red => 2,
        Pick::Black if n != 0 && !red => 2,
        Pick::Zero if n == 0 => 36,
        _ => 0,
    }
}

fn pocket_color(n: u32) -> Color {
    if n == 0 { rgb(60, 150, 90) } else if REDS.contains(&n) { rgb(200, 50, 60) } else { rgb(45, 38, 50) }
}

/// Cards are ranks 1..=13 (ace = 1, faces = 10).
pub fn hand_value(cards: &[u8]) -> i32 {
    let mut v: i32 = cards.iter().map(|&c| match c { 1 => 11, 11..=13 => 10, n => n as i32 }).sum();
    let mut aces = cards.iter().filter(|&&c| c == 1).count();
    while v > 21 && aces > 0 {
        v -= 10;
        aces -= 1;
    }
    v
}

/// Total return for a finished hand (dealer already drew). Natural pays 3:2.
pub fn blackjack_payout(player: &[u8], dealer: &[u8], bet: i32) -> i32 {
    let (p, d) = (hand_value(player), hand_value(dealer));
    let p_nat = p == 21 && player.len() == 2;
    let d_nat = d == 21 && dealer.len() == 2;
    if p > 21 { 0 }
    else if p_nat && !d_nat { bet * 5 / 2 }
    else if d_nat && !p_nat { 0 }
    else if d > 21 || p > d { bet * 2 }
    else if p == d { bet }
    else { 0 }
}

#[derive(Clone, Copy)]
struct Card { rank: u8, suit: u8, born: f32 }

// shortcut: infinite deck (each card independent), use a real shoe if card counting should matter.
fn deal(born: f32) -> Card {
    Card { rank: rand::gen_range(1, 14), suit: rand::gen_range(0, 4), born }
}

fn ranks(h: &[Card]) -> Vec<u8> {
    h.iter().map(|c| c.rank).collect()
}

fn result_msg(win: i32, bet: i32) -> String {
    if win > bet { format!("Winner! +{} gold", win - bet) } else if win == bet { "Push - bet returned".into() } else { "No luck this time".into() }
}

/// Pip layout (x in -1..1, y in -1..1) for number cards 2..=10.
fn pips(rank: u8) -> &'static [(f32, f32)] {
    const T: f32 = 1. / 3.;
    match rank {
        2 => &[(0., -1.), (0., 1.)],
        3 => &[(0., -1.), (0., 0.), (0., 1.)],
        4 => &[(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)],
        5 => &[(-1., -1.), (1., -1.), (0., 0.), (-1., 1.), (1., 1.)],
        6 => &[(-1., -1.), (1., -1.), (-1., 0.), (1., 0.), (-1., 1.), (1., 1.)],
        7 => &[(-1., -1.), (1., -1.), (0., -0.5), (-1., 0.), (1., 0.), (-1., 1.), (1., 1.)],
        8 => &[(-1., -1.), (1., -1.), (0., -0.5), (-1., 0.), (1., 0.), (0., 0.5), (-1., 1.), (1., 1.)],
        9 => &[(-1., -1.), (1., -1.), (-1., -T), (1., -T), (0., 0.), (-1., T), (1., T), (-1., 1.), (1., 1.)],
        _ => &[(-1., -1.), (1., -1.), (0., -2. * T), (-1., -T), (1., -T), (-1., T), (1., T), (0., 2. * T), (-1., 1.), (1., 1.)],
    }
}

/// Draws a playing card centered at (cx, cy). `sx` squashes it horizontally for the flip animation.
fn draw_card(cx: f32, cy: f32, c: Card, face_up: bool, sx: f32) {
    let (w, h) = (CARD_W * sx.max(0.02), CARD_H);
    let (x, y) = (cx - w / 2., cy - h / 2.);
    rrect(x + 2., y + 4., w, h, 6., Color::new(0., 0., 0., 0.3));
    if !face_up {
        panel(x, y, w, h, 6., rgb(190, 40, 58));
        if sx > 0.3 {
            rrect(x + 4., y + 4., w - 8., h - 8., 4., rgb(160, 30, 48));
            for i in 0..4 {
                for j in 0..6 {
                    let (px, py) = (x + 9. * sx + i as f32 * 9.5 * sx, y + 10. + j as f32 * 9.);
                    draw_poly(px, py, 4, 3. * sx.max(0.4), 0., rgb(220, 90, 100));
                }
            }
        }
        return;
    }
    panel(x, y, w, h, 6., rgb(252, 249, 240));
    if sx < 0.3 {
        return;
    }
    let col = suit_color(c.suit);
    let label = RANKS[c.rank as usize - 1];
    draw_text(label, x + 4., y + 15., 16., col);
    suit(c.suit, x + 4. + text_w(label, 16.) / 2., y + 22., 3., col);
    match c.rank {
        1 => suit(c.suit, cx, cy + 2., 11. * sx, col),
        11..=13 => {
            panel(cx - 13. * sx, cy - 18., 26. * sx, 38., 3., rgb(250, 225, 150));
            text_c(label, cx, cy + 8., 26., col);
            suit(c.suit, cx, cy - 10., 3.5, col);
        }
        r => {
            for &(px, py) in pips(r) {
                suit(c.suit, cx + px * 10. * sx, cy + 3. + py * 18., 3.6, col);
            }
        }
    }
}

fn draw_symbol(i: usize, cx: f32, cy: f32) {
    match i {
        0 => {
            text_co("7", cx, cy + 22., 62., rgb(220, 55, 65));
            draw_text("7", cx - text_w("7", 62.) / 2. + 3., cy + 18., 62., Color::new(1., 1., 1., 0.18));
        }
        1 => coin(cx, cy, 25.),
        2 => {
            let stem = rgb(95, 145, 80);
            for (a, b) in [((cx - 10., cy + 2.), (cx + 2., cy - 22.)), ((cx + 12., cy + 4.), (cx + 2., cy - 22.))] {
                draw_line(a.0, a.1, b.0, b.1, 5., INK);
                draw_line(a.0, a.1, b.0, b.1, 2.5, stem);
            }
            tri(vec2(cx + 2., cy - 22.), vec2(cx + 14., cy - 26.), vec2(cx + 8., cy - 18.), stem);
            gloss(cx - 10., cy + 8., 11., rgb(210, 50, 60));
            gloss(cx + 12., cy + 10., 11., rgb(210, 50, 60));
        }
        3 => {
            blob(cx, cy - 22., 4., GOLD_C);
            blob(cx, cy + 18., 5., rgb(200, 145, 30));
            gloss(cx, cy - 4., 18., GOLD_C);
            panel(cx - 24., cy + 4., 48., 10., 5., GOLD_C);
            draw_line(cx - 10., cy - 6., cx + 10., cy - 6., 2., rgb(215, 160, 40));
        }
        _ => {
            // gold star: three of them unlock a hero
            let pts: Vec<Vec2> = (0..10).map(|k| {
                let a = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::PI / 5.;
                let r = if k % 2 == 0 { 26. } else { 11. };
                vec2(cx + a.cos() * r, cy + 2. + a.sin() * r)
            }).collect();
            for (k, c) in [(3.5, INK), (0., GOLD_C)] {
                for i in 0..10 {
                    let (p0, p1) = (pts[i], pts[(i + 1) % 10]);
                    let o = |p: Vec2| p + (p - vec2(cx, cy + 2.)).normalize_or_zero() * k;
                    draw_triangle(vec2(cx, cy + 2.), o(p0), o(p1), c);
                }
            }
            draw_circle(cx - 6., cy - 4., 3.5, Color::new(1., 1., 1., 0.5));
        }
    }
}

/// The big red action button.
fn big_button(r: Rect, title: &str, sub: &str, on: bool, m: Vec2, pulse: f32) -> bool {
    if on {
        let g = 0.5 + 0.5 * (pulse * 4.).sin();
        rrect(r.x - 4., r.y - 4., r.w + 8., r.h + 12., 14., alpha(GOLD_C, 0.25 + 0.25 * g));
    }
    let clicked = button(r, "", on, m, SPIN_RED, CREAM, 0.);
    let c = if on { CREAM } else { rgb(215, 200, 195) };
    text_c(title, r.x + r.w / 2., r.y + r.h / 2. + 8., 40., c);
    text_c(sub, r.x + r.w / 2., r.y + r.h / 2. + 28., 14., c);
    clicked
}

struct Coin { pos: Vec2, vel: Vec2, t: f32, spin: f32 }

pub struct Casino {
    tab: Tab,
    bet: i32,
    pick: Pick,
    clock: f32,
    spin_t: f32,
    spin_start: f32,
    spin_win: i32,
    spin_bet: i32,
    reel_pos: [f32; 3],
    reel_from: [f32; 3],
    reel_to: [f32; 3],
    reels: [usize; 3],
    rot: f32,
    ball_rel: f32,
    ball_from: f32,
    ball_target: f32,
    wheel: u32,
    history: Vec<u32>,
    player: Vec<Card>,
    dealer: Vec<Card>,
    hand_bet: i32, // > 0 while it's the player's turn
    reveal_at: f32,
    settle: Option<(f32, i32, i32, String)>, // (when, total return, stake, message prefix)
    msg: String,
    flash: f32,
    banner: Option<(String, f32)>,
    coins: Vec<Coin>,
    won: bool,
    pub heat: f32, // 0..1, boosts Slot Machine towers and prize odds
    pending: Option<Prize>, // what the bet in play can drop if it wins
    prizes: Vec<Prize>,     // dropped, waiting for the game to take them
    cold_t: f32,   // seconds since the last bet settled
}

impl Casino {
    pub fn new() -> Self {
        Casino {
            tab: Tab::Slots, bet: 20, pick: Pick::Red, clock: 0., spin_t: 0., spin_start: 0., spin_win: 0, spin_bet: 0,
            reel_pos: [0.; 3], reel_from: [0.; 3], reel_to: [0.; 3], reels: [0, 2, 3], rot: 0., ball_rel: 0.5 * TAU / 37.,
            ball_from: 0., ball_target: 0.5 * TAU / 37., wheel: 0, history: vec![], player: vec![], dealer: vec![], hand_bet: 0,
            reveal_at: f32::INFINITY, settle: None, msg: "Big wins drop free prizes!".into(), flash: 0., banner: None, coins: vec![], won: false, heat: 0., cold_t: 0., pending: None, prizes: vec![],
        }
    }

    /// True while a spin or hand is in progress; the battle slows down meanwhile.
    pub fn busy(&self) -> bool {
        self.spin_t > 0. || self.hand_bet > 0 || self.settle.is_some()
    }

    fn start_spin(&mut self, gold: &mut i32, win: i32, t: f32) {
        *gold -= self.bet;
        self.spin_t = t;
        self.spin_start = self.clock;
        self.spin_win = win;
        self.spin_bet = self.bet;
        self.won = false;
        self.msg = "Spinning...".into();
    }

    /// Takes a prize the casino just dropped (the game turns it into troops, upgrades or blasts).
    pub fn take_prize(&mut self) -> Option<Prize> {
        self.prizes.pop()
    }

    fn pay(&mut self, gold: &mut i32, win: i32, bet: i32, prefix: &str) {
        let bank = *gold + bet; // bank as it was before the stake
        let candidate = self.pending.take();
        let dropped = candidate.filter(|_| win > bet && rand::gen_range(0., 1.) < prize_chance(bet, bank, self.heat));
        self.heat = heat_after(self.heat, bet, bank, win);
        self.cold_t = 0.;
        *gold += win;
        self.msg = format!("{prefix}{}", result_msg(win, bet));
        self.won = win > bet;
        if win > bet {
            self.flash = 1.;
            let mult = win as f32 / bet.max(1) as f32;
            let n = (mult * 8.).clamp(10., 90.) as usize;
            let o = vec2(CX + CW / 2., Y0 + 110.);
            for _ in 0..n {
                let a = rand::gen_range(-PI * 0.95, -PI * 0.05);
                let v = rand::gen_range(180., 420.);
                self.coins.push(Coin { pos: o, vel: vec2(a.cos() * v, a.sin() * v), t: rand::gen_range(1.2, 2.), spin: rand::gen_range(0., TAU) });
            }
            if mult >= 8. {
                self.banner = Some((if mult >= 20. { "JACKPOT!".into() } else { "BIG WIN!".into() }, 2.2));
            }
        }
        if let Some(p) = dropped {
            self.prizes.push(p);
            self.banner = Some((p.name().into(), 2.2));
            self.msg = format!("Prize: {}", p.name().trim_end_matches('!').to_lowercase());
        }
        if self.heat >= 1. {
            // a full heat bar summons a hero, then cools back down
            self.heat = HEAT_AFTER_HERO;
            self.prizes.push(Prize::Hero(0));
            self.banner = Some(("HOT STREAK: NEW HERO!".into(), 2.4));
            self.msg = "Heat maxed! A hero joins you".into();
        }
    }

    pub fn ui(&mut self, gold: &mut i32, m: Vec2, dt: f32, open: bool) {
        self.clock += dt;
        self.flash = (self.flash - dt).max(0.);
        if open && !self.busy() {
            self.cold_t += dt;
            if self.cold_t > HEAT_IDLE {
                self.heat = (self.heat - HEAT_DECAY * dt).max(0.);
            }
        }
        if self.spin_t > 0. {
            self.spin_t -= dt;
            if self.spin_t <= 0. {
                if self.tab == Tab::Roulette {
                    self.history.insert(0, self.wheel);
                    self.history.truncate(14);
                }
                self.pay(gold, self.spin_win, self.spin_bet, "");
            }
        }
        if let Some((when, win, stake, prefix)) = self.settle.clone() {
            if self.clock >= when {
                self.settle = None;
                self.pay(gold, win, stake, &prefix);
            }
        }
        for i in 0..3 {
            let p = ((self.clock - self.spin_start) / REEL_STOP[i]).clamp(0., 1.);
            if self.tab == Tab::Slots && self.spin_t > -0.1 {
                self.reel_pos[i] = self.reel_from[i] + (self.reel_to[i] - self.reel_from[i]) * ease_out(p);
            }
        }
        let wp = ((self.clock - self.spin_start) / WHEEL_SPIN).clamp(0., 1.);
        let wheel_spinning = self.tab == Tab::Roulette && self.spin_t > 0.;
        self.rot += dt * if wheel_spinning { 0.35 + 4.5 * (1. - wp) } else { 0.35 };
        if wheel_spinning {
            self.ball_rel = self.ball_target + (self.ball_from - self.ball_target) * (1. - ease_out(wp));
        }

        // panel + marquee bulbs
        rrect(X0 + 4., Y0 + 6., PW, PH, 18., Color::new(0., 0., 0., 0.3));
        panel(X0, Y0, PW, PH, 18., if self.flash > 0. { mix(RED_PANEL, rgb(235, 90, 80), self.flash * 0.6) } else { RED_PANEL });
        let speed = if self.busy() { 12. } else { 4. };
        let bulb = |x: f32, y: f32, i: usize| {
            let on = self.flash > 0. && (self.clock * 10.) as usize % 2 == 0 || ((self.clock * speed) as usize + i) % 3 != 0;
            if on {
                draw_circle(x, y, 5., Color::new(1., 0.9, 0.6, 0.25));
            }
            draw_circle(x, y, 3.2, if on { rgb(255, 240, 190) } else { rgb(140, 50, 55) });
        };
        for i in 0..28 {
            let x = X0 + 18. + i as f32 * (PW - 36.) / 27.;
            bulb(x, Y0 + 7., i);
            bulb(x, Y0 + PH - 7., 27 - i);
        }
        for j in 0..10 {
            let y = Y0 + 18. + j as f32 * (PH - 36.) / 9.;
            bulb(X0 + 7., y, j);
            bulb(X0 + PW - 7., y, j + 1);
        }

        let idle = open && !self.busy();
        let tw = (CW - 12.) / 3.;
        for (i, (tab, name)) in [(Tab::Slots, "Slots"), (Tab::Blackjack, "Blackjack"), (Tab::Roulette, "Roulette")].into_iter().enumerate() {
            let sel = self.tab == tab;
            let r = Rect::new(CX + i as f32 * (tw + 6.), Y0 + 16., tw, 28.);
            if button(r, name, idle || sel, m, if sel { GOLD_C } else { MAROON }, if sel { DARK } else { CREAM }, 18.) && idle {
                self.tab = tab;
            }
        }

        self.heat_bar(Rect::new(RX, Y0 + 16., RW, 28.));

        let stack_c = match self.bet { 0..=49 => rgb(70, 120, 210), 50..=249 => RED_C, 250..=999 => GREEN_C, _ => rgb(40, 35, 45) };
        let stacks = ((self.bet as f32 / 5.).log2() as usize + 1).clamp(1, 7);
        chip_stack(RX + 14., Y0 + 80., stacks, stack_c);
        text_c(&format!("Bet {}", self.bet), RX + RW / 2. + 12., Y0 + 80., 28., GOLD_C);
        if button(Rect::new(RX, Y0 + 90., 36., 28.), "-", idle, m, MAROON, CREAM, 22.) {
            self.bet = (self.bet / 2).max(min_bet(*gold));
        }
        if button(Rect::new(RX + 42., Y0 + 90., RW - 84., 28.), "All in (B)", idle, m, CREAM, DARK, 15.) || (idle && is_key_pressed(KeyCode::B)) {
            self.bet = (*gold).max(5);
        }
        if button(Rect::new(RX + RW - 36., Y0 + 90., 36., 28.), "+", idle, m, MAROON, CREAM, 22.) {
            self.bet = (self.bet * 2).min(100_000);
        }

        if idle {
            // no tiny bets (they'd farm heat and prizes), and never more than you have
            self.bet = self.bet.max(min_bet(*gold));
            if self.bet > *gold {
                self.bet = (*gold).max(5); // after a loss (or spending), bet what's left
            }
        }
        text_r(&format!("min {}", min_bet(*gold)), RX + RW - 2., Y0 + 57., 12., alpha(CREAM, 0.6));
        let can_bet = idle && *gold >= self.bet;
        let action = Rect::new(RX, Y0 + 128., RW, 84.);
        match self.tab {
            Tab::Slots => self.slots(gold, m, can_bet, action),
            Tab::Roulette => self.roulette(gold, m, idle, can_bet, action),
            Tab::Blackjack => self.blackjack(gold, m, open, can_bet, action),
        }
        panel(CX, Y0 + 188., CW, 24., 12., rgb(70, 15, 32));
        text_c(&self.msg, CX + CW / 2., Y0 + 206., 17., if self.won { GOLD_C } else { CREAM });

        // coin shower + banner float above everything
        self.coins.retain_mut(|c| {
            c.t -= dt;
            c.vel.y += 900. * dt;
            c.pos += c.vel * dt;
            c.spin += dt * 12.;
            c.t > 0. && c.pos.y < H + 20.
        });
        for c in &self.coins {
            let sx = c.spin.cos().abs().max(0.15);
            draw_ellipse(c.pos.x, c.pos.y, 7. * sx + 1.5, 8.5, 0., INK);
            draw_ellipse(c.pos.x, c.pos.y, 7. * sx, 7., 0., rgb(245, 195, 50));
            draw_ellipse(c.pos.x - sx, c.pos.y - 1., 3. * sx, 3., 0., rgb(255, 230, 140));
        }
        if let Some((text, t)) = &mut self.banner {
            *t -= dt;
            let k = ease_out((2.2 - *t) / 0.3);
            let size = 54. * (0.6 + 0.4 * k) + (self.clock * 8.).sin() * 2.;
            text_co(text, CX + CW / 2., Y0 + 120., size, mix(GOLD_C, WHITE, 0.5 + 0.5 * (self.clock * 10.).sin()));
            if *t <= 0. {
                self.banner = None;
            }
        }
    }

    /// Heat meter: fills orange to red, flickers when hot, and says so when it's cooling off.
    /// Heat meter: icy blue with frost when cold, warming through orange to red, with flames when nearly full.
    fn heat_bar(&self, r: Rect) {
        let (h, t) = (self.heat, self.clock);
        let cooling = self.cold_t > HEAT_IDLE && h > 0.;
        let icy = rgb(150, 210, 245);
        let hot = if h < 0.5 { mix(icy, rgb(250, 160, 50), h * 2.) } else { mix(rgb(250, 160, 50), rgb(235, 45, 35), (h - 0.5) * 2.) };
        // flames lick up off the bar once it's past 60%
        if h > 0.6 && !cooling {
            let k = (h - 0.6) / 0.4;
            let fill_w = (r.w - 4.) * h;
            let n = (fill_w / 14.) as i32;
            for i in 0..n {
                let x = r.x + 8. + i as f32 * 14.;
                let f = 0.6 + 0.4 * (t * 11. + i as f32 * 1.7).sin().abs();
                let fh = (8. + 14. * k) * f;
                for (w, c) in [(7., rgb(235, 70, 30)), (4.5, rgb(255, 160, 40)), (2.2, rgb(255, 235, 140))] {
                    let top = r.y + 4. - fh * w / 7.;
                    draw_triangle(vec2(x - w, r.y + 6.), vec2(x + w, r.y + 6.), vec2(x + (t * 9. + i as f32).sin() * 2., top), c);
                }
            }
        }
        rrect(r.x, r.y, r.w, r.h, r.h / 2., mix(rgb(30, 50, 80), rgb(70, 15, 32), h));
        if h > 0. {
            let w = ((r.w - 4.) * h).max(r.h - 4.);
            let glow = if cooling { 0.8 } else { 1. + 0.1 * (t * 9.).sin() * h };
            rrect_grad(r.x + 2., r.y + 2., w, r.h - 4., (r.h - 4.) / 2., shade(hot, 1.2 * glow), shade(hot, 0.8 * glow));
            if h > 0.8 && !cooling {
                draw_rectangle(r.x + 6., r.y + 4., w - 8., 2., Color::new(1., 0.95, 0.7, 0.5)); // white-hot core
            }
        }
        // frost sparkles over the cold part of the bar
        let frost = (1. - h * 1.6).max(0.) + if cooling { 0.5 } else { 0. };
        if frost > 0. {
            for i in 0..9 {
                let x = r.x + 10. + i as f32 * (r.w - 20.) / 8.;
                if x < r.x + (r.w - 4.) * h {
                    continue;
                }
                let y = r.y + 7. + ((i * 7) % 3) as f32 * 6.;
                let a = frost.min(1.) * (0.35 + 0.35 * (t * 2. + i as f32).sin().abs());
                let c = Color::new(0.85, 0.95, 1., a);
                draw_line(x - 3., y, x + 3., y, 1.2, c);
                draw_line(x, y - 3., x, y + 3., 1.2, c);
            }
        }
        let (text, c) = if cooling {
            ("Cooling... bet to heat up".to_string(), alpha(rgb(190, 230, 255), 0.75 + 0.25 * (t * 3.).sin()))
        } else if h > 0.01 {
            (format!("{}  ·  Slot towers x{:.1}", if h > 0.85 { "ON FIRE" } else { "HEAT" }, 1. + h), CREAM)
        } else {
            ("ICE COLD  ·  bet to warm up".to_string(), alpha(rgb(210, 235, 255), 0.85))
        };
        text_co(&text, r.x + r.w / 2., r.y + 19., 14., c);
    }

    fn slots(&mut self, gold: &mut i32, m: Vec2, can_bet: bool, action: Rect) {
        let rw = (CW - 16.) / 3.;
        let glow = self.won && self.spin_t <= 0. && self.flash > 0.;
        for i in 0..3 {
            let x = CX + i as f32 * (rw + 8.);
            let r = Rect::new(x, Y0 + 54., rw, 100.);
            if glow {
                rrect(r.x - 5., r.y - 5., r.w + 10., r.h + 10., 14., alpha(GOLD_C, 0.5 + 0.5 * (self.clock * 12.).sin()));
            }
            panel(r.x, r.y, r.w, r.h, 10., rgb(250, 244, 228));
            clip(Some(r));
            let pos = self.reel_pos[i];
            let base = pos.floor() as i64;
            let moving = self.spin_t > 0. && ((self.clock - self.spin_start) / REEL_STOP[i]) < 1.;
            for k in -2..=2 {
                let idx = base + k;
                let sy = r.y + r.h / 2. + (pos - idx as f32) * SYM_H;
                let s = STRIPS[i][idx.rem_euclid(5) as usize];
                draw_symbol(s, x + rw / 2., sy);
                if moving {
                    draw_rectangle(r.x, sy - 30., r.w, 60., Color::new(1., 0.98, 0.93, 0.35));
                }
            }
            for b in 0..10 {
                let a = 0.3 * (1. - b as f32 / 10.);
                draw_rectangle(r.x, r.y + b as f32 * 3., r.w, 3., Color::new(0.35, 0.1, 0.15, a));
                draw_rectangle(r.x, r.y + r.h - (b + 1) as f32 * 3., r.w, 3., Color::new(0.35, 0.1, 0.15, a));
            }
            clip(None);
        }
        let ly = Y0 + 104.;
        draw_line(CX - 2., ly, CX + CW + 2., ly, 2., alpha(RED_C, 0.45));
        for (x, d) in [(CX - 4., 1.), (CX + CW + 4., -1.)] {
            tri(vec2(x - d * 6., ly - 7.), vec2(x - d * 6., ly + 7.), vec2(x + d * 4., ly), GOLD_C);
        }
        panel(CX, Y0 + 160., CW, 20., 10., GOLD_C);
        text_c("Pair 1x  ·  Triple 8x  ·  777 pays 25x  ·  3 stars: HERO", CX + CW / 2., Y0 + 175.5, 14., DARK);
        if big_button(action, "SPIN", "Space bar", can_bet, m, self.clock) || (can_bet && is_key_pressed(KeyCode::Space)) {
            self.reels = [rand::gen_range(0, 5), rand::gen_range(0, 5), rand::gen_range(0, 5)];
            self.pending = slot_prize(self.reels);
            for i in 0..3 {
                let from = self.reel_pos[i];
                let mut to = from.round() + 14. + i as f32 * 5.;
                while STRIPS[i][(to as i64).rem_euclid(5) as usize] != self.reels[i] {
                    to += 1.;
                }
                self.reel_from[i] = from;
                self.reel_to[i] = to;
            }
            let win = self.bet * slot_payout(self.reels);
            self.start_spin(gold, win, REEL_STOP[2]);
        }
    }

    fn roulette(&mut self, gold: &mut i32, m: Vec2, idle: bool, can_bet: bool, action: Rect) {
        let (cx, cy, r) = (CX + 62., Y0 + 116., 50.);
        draw_circle(cx + 3., cy + 5., r + 13., Color::new(0., 0., 0., 0.3));
        draw_circle(cx, cy, r + 13., INK);
        draw_circle(cx, cy, r + 10.5, rgb(140, 90, 55));
        draw_circle(cx, cy, r + 6., rgb(110, 70, 42));
        draw_circle_lines(cx, cy, r + 8.5, 1.5, rgb(240, 200, 110));
        let step = TAU / 37.;
        let slot = WHEEL.iter().position(|&n| n == self.wheel).unwrap_or(0);
        for (i, &n) in WHEEL.iter().enumerate() {
            let a = self.rot + i as f32 * step;
            let p1 = vec2(cx + a.cos() * r, cy + a.sin() * r);
            let p2 = vec2(cx + (a + step).cos() * r, cy + (a + step).sin() * r);
            let mut c = pocket_color(n);
            if i == slot && self.spin_t <= 0. && !self.history.is_empty() {
                c = mix(c, WHITE, 0.35 + 0.25 * (self.clock * 8.).sin());
            }
            draw_triangle(vec2(cx, cy), p1, p2, c);
            draw_line(cx + a.cos() * r * 0.55, cy + a.sin() * r * 0.55, p1.x, p1.y, 1., rgb(220, 180, 90));
        }
        draw_circle_lines(cx, cy, r * 0.55, 1.5, rgb(220, 180, 90));
        gloss(cx, cy, r * 0.42, rgb(150, 100, 60));
        for k in 0..4 {
            let a = self.rot + k as f32 * PI / 2.;
            stick(cx, cy, cx + a.cos() * r * 0.34, cy + a.sin() * r * 0.34, 2., GOLD_C);
        }
        gloss(cx, cy, 6., GOLD_C);
        let wp = ((self.clock - self.spin_start) / WHEEL_SPIN).clamp(0., 1.);
        let spinning = self.spin_t > 0.;
        let br = if !spinning || wp > 0.97 { r - 7. } else if wp < 0.6 { r + 7. } else {
            let k = (wp - 0.6) / 0.37;
            r + 7. - 14. * ease_out(k) + (k * 40.).sin().abs() * 4. * (1. - k)
        };
        let ba = self.rot + self.ball_rel;
        gloss(cx + ba.cos() * br, cy + ba.sin() * br, 4., WHITE);

        let picks = [(Pick::Red, "Red pays 2x", rgb(200, 50, 60)), (Pick::Black, "Black pays 2x", rgb(70, 58, 72)), (Pick::Zero, "Zero pays 36x", rgb(60, 150, 90))];
        for (i, (pick, name, c)) in picks.into_iter().enumerate() {
            let rr = Rect::new(CX + 136., Y0 + 56. + i as f32 * 36., CW - 136., 28.);
            if self.pick == pick {
                rrect(rr.x - 5., rr.y - 4., rr.w + 10., rr.h + 12., 13., GOLD_C);
            }
            if button(rr, name, idle, m, c, CREAM, 16.) {
                self.pick = pick;
            }
        }
        for (i, &n) in self.history.iter().enumerate() {
            let hx = CX + 146. + i as f32 * 19.;
            blob(hx, Y0 + 170., 7.5, pocket_color(n));
            text_c(&n.to_string(), hx, Y0 + 174., 11., CREAM);
        }
        if self.history.is_empty() {
            draw_text("Recent numbers show here", CX + 140., Y0 + 175., 14., alpha(CREAM, 0.6));
        }
        if big_button(action, "SPIN", "Space bar", can_bet, m, self.clock) || (can_bet && is_key_pressed(KeyCode::Space)) {
            self.wheel = rand::gen_range(0, 37);
            self.pending = (self.pick == Pick::Zero).then_some(Prize::RoyalFlush); // only a winning zero pays out
            let slot = WHEEL.iter().position(|&n| n == self.wheel).unwrap_or(0);
            self.ball_target = (slot as f32 + 0.5) * step;
            self.ball_from = self.ball_target + 5. * TAU;
            let win = self.bet * roulette_payout(self.pick, self.wheel);
            self.start_spin(gold, win, WHEEL_SPIN);
        }
    }

    fn draw_hand(&self, dealer: bool, x0: f32, label: &str, hide_hole: bool) {
        let hand: &[Card] = if dealer { &self.dealer } else { &self.player };
        let shown = if hide_hole && hand.len() > 1 { &hand[..1] } else { hand };
        let visible: Vec<u8> = ranks(shown).into_iter().zip(shown).filter(|(_, c)| self.clock >= c.born + 0.15).map(|(r, _)| r).collect();
        draw_text(label, x0, Y0 + 66., 18., CREAM);
        if !visible.is_empty() {
            draw_text(&hand_value(&visible).to_string(), x0 + text_w(label, 18.) + 8., Y0 + 66., 20., GOLD_C);
        }
        let sp = if hand.len() > 1 { (150. / (hand.len() - 1) as f32).min(50.) } else { 0. };
        let shoe = vec2(RX - 10., Y0 + 40.);
        for (i, c) in hand.iter().enumerate() {
            if self.clock < c.born {
                continue;
            }
            let dest = vec2(x0 + CARD_W / 2. + i as f32 * sp, Y0 + 112.);
            let p = shoe.lerp(dest, ease_out((self.clock - c.born) / 0.3));
            if i == 1 && hide_hole {
                draw_card(p.x, p.y, *c, false, 1.);
            } else if dealer && i == 1 && self.clock < self.reveal_at + 0.3 && self.reveal_at.is_finite() {
                let k = ((self.clock - self.reveal_at) / 0.3).clamp(0., 1.);
                draw_card(p.x, p.y, *c, k > 0.5, (k * PI).cos().abs());
            } else {
                draw_card(p.x, p.y, *c, true, 1.);
            }
        }
    }

    fn blackjack(&mut self, gold: &mut i32, m: Vec2, open: bool, can_bet: bool, action: Rect) {
        let playing = self.hand_bet > 0;
        rrect(CX - 2., Y0 + 48., CW + 4., 106., 12., rgb(110, 70, 40)); // wooden rail
        rrect_grad(CX, Y0 + 50., CW, 102., 10., shade(FELT, 1.12), shade(FELT, 0.85));
        rrect(CX + 6., Y0 + 56., CW - 12., 90., 8., alpha(GOLD_C, 0.35));
        rrect_grad(CX + 7.5, Y0 + 57.5, CW - 15., 87., 7., shade(FELT, 1.1), shade(FELT, 0.88));
        text_c("BLACKJACK PAYS 3 TO 2", CX + 138., Y0 + 66., 11., alpha(GOLD_C, 0.5));
        let hide = playing || (self.settle.is_some() && self.clock < self.reveal_at);
        self.draw_hand(false, CX + 8., "You", false);
        self.draw_hand(true, CX + 212., "Dealer", hide);
        if self.player.is_empty() {
            text_c("Deal to start a hand", CX + CW / 2., Y0 + 110., 18., alpha(CREAM, 0.7));
        }

        let can_double = playing && self.player.len() == 2 && *gold >= self.hand_bet && open;
        let dr = Rect::new(CX, Y0 + 158., CW, 24.);
        let label = format!("Double: bet {} more (D)", if playing { self.hand_bet } else { self.bet });
        if button(dr, &label, can_double, m, GOLD_C, DARK, 15.) || (can_double && is_key_pressed(KeyCode::D)) {
            *gold -= self.hand_bet;
            self.pending = Some(Prize::Upgrade); // a winning double
            self.hand_bet *= 2;
            self.player.push(deal(self.clock));
            self.finish_hand(0.35);
            return;
        }

        if !playing && self.settle.is_none() {
            if big_button(action, "DEAL", "Space bar  ·  3:2", can_bet, m, self.clock) || (can_bet && is_key_pressed(KeyCode::Space)) {
                *gold -= self.bet;
                self.pending = None;
                self.hand_bet = self.bet;
                let c = self.clock;
                self.player = vec![deal(c), deal(c + 0.3)];
                self.dealer = vec![deal(c + 0.15), deal(c + 0.45)];
                self.reveal_at = f32::INFINITY;
                self.msg = "Your move".into();
                self.won = false;
                if hand_value(&ranks(&self.player)) == 21 {
                    self.finish_hand(0.8);
                }
            }
            return;
        }
        let act = open && playing;
        let hit = Rect::new(action.x, action.y, action.w, 38.);
        let stand = Rect::new(action.x, action.y + 44., action.w, 38.);
        if button(hit, "Hit (H)", act, m, rgb(60, 160, 170), CREAM, 20.) || (act && is_key_pressed(KeyCode::H)) {
            self.player.push(deal(self.clock));
            if hand_value(&ranks(&self.player)) > 21 {
                self.finish_hand(0.4);
            }
        }
        if button(stand, "Stand (S)", act && self.hand_bet > 0, m, GREEN_C, CREAM, 20.) || (act && self.hand_bet > 0 && is_key_pressed(KeyCode::S)) {
            self.finish_hand(0.1);
        }
    }

    /// Reveal the hole card, let the dealer draw with a little drama, then queue the payout.
    fn finish_hand(&mut self, delay: f32) {
        let p = hand_value(&ranks(&self.player));
        let natural = p == 21 && self.player.len() == 2;
        self.reveal_at = self.clock + delay;
        let mut t = self.reveal_at + 0.5;
        if p <= 21 && !natural {
            while hand_value(&ranks(&self.dealer)) < 17 {
                self.dealer.push(deal(t));
                t += 0.5;
            }
        }
        let stake = self.hand_bet;
        let win = blackjack_payout(&ranks(&self.player), &ranks(&self.dealer), stake);
        if natural {
            self.pending = Some(Prize::Heavy);
        }
        let prefix = if p > 21 { "Bust! " } else if natural && win > stake { "Blackjack! " } else { "" };
        self.settle = Some((t, win, stake, prefix.into()));
        self.hand_bet = 0;
        self.msg = "Dealer's turn...".into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prizes_need_triples_and_real_bets() {
        assert_eq!(slot_prize([0, 0, 0]), Some(Prize::Meteor));
        assert_eq!(slot_prize([3, 3, 3]), Some(Prize::Upgrade));
        assert_eq!(slot_prize([2, 2, 2]), Some(Prize::Squad));
        assert_eq!(slot_prize([4, 4, 4]), Some(Prize::Hero(0)));
        assert_eq!(slot_prize([2, 2, 1]), None);
        assert!(prize_chance(5, 5000, 0.) < 0.3, "minimum bets rarely drop prizes");
        assert_eq!(min_bet(50), 5);
        assert_eq!(min_bet(2000), 100, "5% of your gold");
        assert_eq!(prize_chance(500, 1000, 0.), 1.);
        assert!(prize_chance(60, 1000, 1.) > prize_chance(60, 1000, 0.), "heat helps");
    }

    #[test]
    fn heat_rises_with_play_and_wins() {
        assert!(heat_after(0., 100, 500, 0) > 0., "playing warms you up even on a loss");
        let played = heat_after(0.5, 100, 500, 100); // push: a bit for playing
        let won = heat_after(0.5, 100, 500, 200);
        assert!(won > played && played > 0.5, "{won} {played}");
        let lost = heat_after(0.9, 100, 500, 0);
        assert!(lost < 0.9 && lost > 0.7, "a loss when hot dips but doesn't empty: {lost}");
        assert!(heat_after(0.5, 5, 5000, 10) - 0.5 < won - 0.5, "tiny bets heat less");
        assert_eq!(heat_after(0.99, 100, 500, 200), 1.);
    }

    #[test]
    fn house_has_edge() {
        let mut total = 0;
        for a in 0..5 { for b in 0..5 { for c in 0..5 { total += slot_payout([a, b, c]); } } }
        assert!(total < 125, "slots RTP {total}/125");
        assert_eq!((0..37).map(|n| roulette_payout(Pick::Red, n)).sum::<i32>(), 36);
        assert_eq!((0..37).map(|n| roulette_payout(Pick::Black, n)).sum::<i32>(), 36);
        assert_eq!((0..37).map(|n| roulette_payout(Pick::Zero, n)).sum::<i32>(), 36);
        let mut sorted = WHEEL;
        sorted.sort();
        assert!(sorted.iter().enumerate().all(|(i, &n)| i as u32 == n));
        for s in STRIPS {
            let mut v = s;
            v.sort();
            assert_eq!(v, [0, 1, 2, 3, 4]); // every symbol equally likely per reel
        }
    }

    #[test]
    fn blackjack_rules() {
        assert_eq!(hand_value(&[1, 1, 9]), 21);
        assert_eq!(hand_value(&[1, 13]), 21);
        assert_eq!(hand_value(&[10, 12, 5]), 25);
        assert_eq!(blackjack_payout(&[1, 13], &[10, 9], 10), 25); // natural 3:2
        assert_eq!(blackjack_payout(&[1, 13], &[1, 12], 10), 10); // both natural: push
        assert_eq!(blackjack_payout(&[10, 9, 5], &[10, 7], 10), 0); // bust
        assert_eq!(blackjack_payout(&[10, 9], &[10, 6, 8], 10), 20); // dealer bust
        assert_eq!(blackjack_payout(&[10, 7], &[10, 7], 10), 10); // push
        assert_eq!(blackjack_payout(&[10, 7], &[10, 8], 10), 0);
    }

    #[test]
    fn pip_counts_match_rank() {
        for r in 2..=10u8 {
            assert_eq!(pips(r).len(), r as usize);
        }
    }
}
