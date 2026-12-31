//! The casino floor: slots, blackjack and roulette, with all the juice.
use crate::gfx::*;
use crate::sfx::{self, Sfx};
use crate::sprites::{self, Key};
use macroquad::prelude::*;
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

mod big;
use big::Spot;
use crate::unlocks::Bet;

const X0: f32 = 646.;
const Y0: f32 = 482.;
const PW: f32 = 622.;
const PH: f32 = 228.;
const TOGGLE_W: f32 = 26.; // the expand / shrink strip down the panel's left side
const RW: f32 = 174.; // bet + action column
const GROW_TIME: f32 = 0.35; // seconds the casino takes to slide open or shut
const POP_TIME: f32 = 1.6; // seconds a "+X" win floats up and fades
const RED_PANEL: Color = rgb(185, 35, 55);
const MAROON: Color = rgb(120, 28, 48);
const SPIN_RED: Color = rgb(215, 50, 60);
const FELT: Color = rgb(28, 118, 72);
/// Casino prizes: big wins can also drop these (see `prize_for` / `Casino::pay`).
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
/// `Hero(i)` indexes `heroes::HEROES`; the casino emits `Hero(0)` and the game picks which hero it becomes.
/// `Power(i)` is a sent legend's one-time ability waiting on the shelf (the game adds it, never the casino).
pub enum Prize { Squad, Upgrade, Meteor, Power(crate::heroes::HeroKind) }

impl Prize {
    pub fn name(self) -> &'static str {
        match self {
            Prize::Squad => "FREE SQUAD!",
            Prize::Upgrade => "FREE UPGRADE!",
            Prize::Meteor => "METEOR!",
            Prize::Power(_) => "VIP ABILITY READY!",
        }
    }
}

/// The prize a slot result can drop: 777 = meteor, bells = upgrade, goblins = hero, any other triple = squad.
pub fn slot_prize(r: [usize; 3]) -> Option<Prize> {
    (r[0] == r[1] && r[1] == r[2]).then_some(match r[0] { 0 => Prize::Meteor, 3 => Prize::Upgrade, STAR => return None, _ => Prize::Squad })
}

/// Chance a winning bet's prize actually drops: bigger bets (relative to the bank) and more heat win more often,
/// so minimum bets can't farm prizes.
/// The smallest bet allowed: a share of your gold, at least 1.
pub fn min_bet(gold: i32) -> i32 {
    ((gold as f32 * MIN_BET).round() as i32).max(1)
}

pub fn prize_chance(bet: i32, bank: i32, heat: f32) -> f32 {
    let weight = (bet as f32 / (bank as f32 * 0.15).max(20.)).clamp(0.25, 1.);
    (weight * (1. + heat)).min(1.)
}

const MIN_BET: f32 = 0.1; // smallest bet allowed, as a share of your gold
pub const FIRE_TIME: f32 = 10.; // seconds of double damage when the heat bar fills
pub const HEAT_IDLE: f32 = 10.; // seconds without a bet before heat starts cooling
const HEAT_DECAY: f32 = 0.02; // heat lost per second while cooling (a full bar lasts ~50s)

/// Every settled round gives full heat regardless of wager size; winning rounds give more
pub fn heat_after(heat: f32, bet: i32, win: i32) -> f32 {
    let gain = if win > bet { 0.12 } else { 0.035 };
    (heat + gain).min(1.)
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
const MAX_SPLIT: usize = 4; // hands one dealt hand can become by splitting and splitting again (the usual casino limit)
const HAND_GAP: f32 = 32.; // between two hands dealt; the halves of a split stand much closer
const CARD_W: f32 = 42.; // the painted cards are ~0.66 as wide as tall
const CARD_H: f32 = 64.;

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
enum Tab { Slots, Blackjack, Roulette }

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Pick { Red, Black, Zero }

/// Total return multiplier. Uniform reels -> ~93.6% RTP.
const STAR: usize = 4; // three stars return the bet (and count for the Showgirl's unlock)

/// Poker chip denominations, largest first: (value, colour).
pub const CHIPS: [(i32, Color); 7] = [
    (1000, rgb(60, 160, 80)),
    (500, rgb(140, 70, 190)),
    (100, rgb(240, 190, 50)),
    (50, rgb(60, 110, 210)),
    (10, rgb(210, 50, 55)),
    (5, rgb(40, 35, 45)),
    (1, rgb(240, 236, 228)),
];

/// The four chip denominations offered for betting: the largest you can afford and the three below it.
pub fn chip_row(gold: i32) -> Vec<(i32, Color)> {
    let mut up: Vec<(i32, Color)> = CHIPS.iter().rev().copied().collect(); // smallest first
    let top = up.iter().rposition(|c| c.0 <= gold.max(1)).unwrap_or(0).max(3);
    up.drain(top + 1..);
    up.split_off(top - 3)
}

/// The painted chip for a denomination (1 to 100; 500 and 1000 are drawn in code).
fn chip_art(value: i32) -> Option<Key> {
    [1, 5, 10, 50, 100].iter().position(|&v| v == value).map(|i| Key::Chip(i as u8))
}

/// A round betting chip with its value; returns true when tapped.
fn chip_button(r: Rect, value: i32, c: Color, on: bool, m: Vec2) -> bool {
    let hot = on && r.contains(m);
    let ctr = r.center() - vec2(0., if hot { 2. } else { 0. });
    let tint = if on { WHITE } else { Color::new(0.55, 0.55, 0.55, 1.) };
    if chip_art(value).is_some_and(|k| sprites::draw_icon(k, ctr, r.w + 5., tint)) {
        return on && is_mouse_button_pressed(MouseButton::Left) && r.contains(m);
    }
    let rad = r.w / 2. + 1.;
    draw_circle(ctr.x, ctr.y, rad + 1.5, INK);
    draw_circle(ctr.x, ctr.y, rad, if on { c } else { shade(c, 0.55) });
    for k in 0..6 {
        let a = k as f32 * std::f32::consts::TAU / 6.;
        draw_circle(ctr.x + a.cos() * (rad - 2.5), ctr.y + a.sin() * (rad - 2.5), 2., if c.r + c.g + c.b > 2.5 { rgb(200, 60, 60) } else { CREAM });
    }
    draw_circle(ctr.x, ctr.y, rad - 5., if on { shade(c, 1.12) } else { shade(c, 0.6) });
    let label = if value >= 1000 { format!("{}k", value / 1000) } else { value.to_string() };
    let dark_chip = c.r + c.g + c.b < 1.2;
    text_c(&label, ctr.x, ctr.y + 4.5, 12., if dark_chip { CREAM } else { DARK });
    on && is_mouse_button_pressed(MouseButton::Left) && r.contains(m)
}

pub fn slot_payout(r: [usize; 3]) -> i32 {
    if r[0] == r[1] && r[1] == r[2] {
        // three stars just return the bet (VIPs only come from VIP Points, user request)
        if r[0] == 0 { 25 } else if r[0] == STAR { 1 } else { 8 }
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

/// Two cards that can be split: the same rank, or any two face cards (jack, queen, king).
fn splittable(a: u8, b: u8) -> bool {
    a == b || (a > 10 && b > 10)
}

/// Total return for a finished hand (dealer already drew). Natural pays 3:2.
fn blackjack_payout(player: &[u8], dealer: &[u8], bet: i32, split: bool) -> i32 {
    let (p, d) = (hand_value(player), hand_value(dealer));
    let p_nat = !split && p == 21 && player.len() == 2;
    let d_nat = d == 21 && dealer.len() == 2;
    if p > 21 { 0 }
    else if p_nat && !d_nat { bet * 5 / 2 }
    else if d_nat && !p_nat { 0 }
    else if d > 21 || p > d { bet * 2 }
    else if p == d { bet }
    else { 0 }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Card { rank: u8, suit: u8, born: f32 }

#[derive(Serialize, Deserialize)]
struct Hand {
    cards: Vec<Card>,
    stake: i32,
    #[serde(default)]
    split: bool, // came from a split, so 21 on two cards pays even money
    #[serde(default)]
    seat: usize, // which dealt hand it is: both halves of a split share it, and stand together
    #[serde(default)]
    stood: bool, // explicitly chose Stand rather than finishing by doubling or hitting 21
}

/// Whose move it is, for a hand on the table: this one's, another's, or nobody's in particular.
#[derive(Clone, Copy, PartialEq)]
enum Turn { Now, Waiting, Plain }

/// How to draw a hand: where, how big, and `natural` = when its blackjack landed.
struct HandLook { x: f32, dy: f32, k: f32, label: String, state: Turn, natural: Option<f32>, dealer: bool, hide: bool }

impl Hand {
    /// When a dealt blackjack finishes landing on the table (21s made after a split aren't blackjacks).
    fn natural_at(&self) -> Option<f32> {
        (!self.split && self.cards.len() == 2 && self.value() == 21).then(|| self.cards[1].born + 0.3)
    }

    fn value(&self) -> i32 {
        hand_value(&ranks(&self.cards))
    }
}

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

/// A soft light around a rounded box, fading to nothing `reach` pixels out.
fn halo(b: Rect, r: f32, reach: f32, c: Color) {
    let mut vertices = vec![];
    for (ox, oy, a0) in [(b.right() - r, b.y + r, -PI / 2.), (b.right() - r, b.bottom() - r, 0.), (b.x + r, b.bottom() - r, PI / 2.), (b.x + r, b.y + r, PI)] {
        for k in 0..=8 {
            let a = a0 + k as f32 / 8. * PI / 2.;
            for (r, c) in [(r, c), (r + reach, alpha(c, 0.))] {
                vertices.push(Vertex::new(ox + a.cos() * r, oy + a.sin() * r, 0., 0., 0., c));
            }
        }
    }
    let n = vertices.len() as u16;
    let indices = (0..n).step_by(2).flat_map(|i| [i, i + 1, (i + 2) % n, i + 1, (i + 3) % n, (i + 2) % n]).collect();
    draw_mesh(&Mesh { vertices, indices, texture: None });
}

/// The shadow under a card, or under a whole hand lying down: one shape, so overlaps and corners don't show.
fn card_shadow(x: f32, y: f32, w: f32, h: f32) {
    let c = Color::new(0., 0., 0., 0.4);
    rrect_grad(x + 2., y + 4., w, h, 6., c, c);
}

/// Draws a playing card centered at (cx, cy). `sx` squashes it horizontally for the flip animation.
/// A card centred on (cx, cy), `k` times the usual size; `sx` squashes it sideways while it flips.
fn draw_card(cx: f32, cy: f32, c: Card, face_up: bool, sx: f32, k: f32) {
    let (w, h) = (CARD_W * k * sx.max(0.02), CARD_H * k);
    let (x, y) = (cx - w / 2., cy - h / 2.);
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
    if sprites::draw_card(c.suit, c.rank, Rect::new(x, y, w, h)) {
        return; // painted card
    }
    panel(x, y, w, h, 6., rgb(252, 249, 240));
    if sx < 0.3 {
        return;
    }
    let col = suit_color(c.suit);
    let label = RANKS[c.rank as usize - 1];
    text_at(label, x + 4., y + 15., 16., col);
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
    draw_symbol_at(i, cx, cy, 54.);
}

/// A reel symbol `size` px tall (the code-drawn fallbacks stay at their own size).
fn draw_symbol_at(i: usize, cx: f32, cy: f32, size: f32) {
    // painted icons: reel symbols 7, coin, cherry, bell, star are cells 0, 5, 4, 2, 1 of slot_icons
    if sprites::draw_icon(Key::SlotIcon([0, 5, 4, 2, 1][i.min(4)]), vec2(cx, cy), size, WHITE) {
        return;
    }
    match i {
        0 => {
            text_co("7", cx, cy + 22., 62., rgb(220, 55, 65));
            text_at("7", cx - text_w("7", 62.) / 2. + 3., cy + 18., 62., Color::new(1., 1., 1., 0.18));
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
    text_c(title, r.x + r.w / 2., r.y + r.h / 2. + 5., 40., c);
    text_c(&no_keys(sub), r.x + r.w / 2., r.y + r.h - 9., 14., c);
    clicked
}

struct Coin { pos: Vec2, vel: Vec2, t: f32, spin: f32 }

#[derive(Serialize, Deserialize)]
#[serde(default = "Casino::new")]
pub struct Casino {
    tab: Tab,
    bet: i32,
    pick: Pick,
    clock: f32,
    spin_t: f32,
    spin_start: f32,
    spin_win: i32,
    spin_bet: i32,
    round_bank: Option<i32>, // bankroll when the wager started, preserved through income, spending and reloads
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
    hands: Vec<Hand>,
    dealer: Vec<Card>,
    turn: usize, // past the last hand while the dealer plays
    reveal_at: f32,
    settle: Option<(f32, i32, i32, String)>, // (when, total return, stake, message prefix)
    msg: String,
    flash: f32,
    banner: Option<(String, f32)>,
    #[serde(skip)]
    coins: Vec<Coin>,
    won: bool,
    pub heat: f32, // 0..1, boosts Slot Machine towers and prize odds
    fire_t: f32,   // seconds of double damage left (a full heat bar sets it, then the bar empties)
    pending: Option<Prize>, // what the bet in play can drop if it wins
    prizes: Vec<Prize>,     // dropped, waiting for the game to take them
    cold_t: f32,   // seconds since the last bet settled
    #[serde(skip)]
    pub big: bool, // enlarged: the casino fills the bottom strip and the shop is hidden
    lines: [bool; 5], // the big slot machine's paylines being played (`big::LINES`)
    #[serde(skip)]
    lever_t: f32, // the big slot machine's lever animation
    #[serde(skip)]
    board: Vec<(Spot, i32)>, // chips on the big roulette board
    #[serde(skip)]
    grow: f32, // 0 compact .. 1 enlarged: the panel slides between them after `big` flips
    seats: usize, // blackjack hands dealt at once when enlarged (1-3)
    #[serde(skip)]
    splash: Vec<(Vec2, i32, i32)>, // where the next payout's gold bursts from: (spot, net win, stake), one per blackjack hand
    #[serde(skip)]
    pops: Vec<(Vec2, String, f32)>, // "+X" winnings floating up from a splash: (spot, text, seconds left)
    #[serde(skip)]
    flash_warn: f32, // 1 -> 0: the message bar flashes red behind a warning (e.g. SPIN below the minimum)
    #[serde(default)]
    note: Bet, // what the bet in play did, filled in when its result is decided
    #[serde(default)]
    pub settled: Vec<Bet>, // bets finished since the game last looked (it counts them towards unlocks)
}

/// Where the casino panel's parts go: the compact panel beside the shop, or (enlarged) the whole bottom strip.
#[derive(Clone, Copy)]
struct Lay { x0: f32, pw: f32, cx: f32, cw: f32, rx: f32, rw: f32 }

impl Casino {
    fn lay(&self) -> Lay {
        let e = self.grow * self.grow * (3. - 2. * self.grow); // smoothstep: eases out of and into place
        // a phone's compact casino is only its strip, at the right edge (the shop gets the rest of the width)
        let (cx0, cright) = if phone() { (W - 8. - TOGGLE_W - 28., W - 8.) } else { (X0, X0 + PW) };
        let x0 = cx0 + (8. - cx0) * e;
        let right = cright + (W - 8. - cright) * e;
        let (rx, cx) = (right - 16. - RW, x0 + 22. + TOGGLE_W);
        Lay { x0, pw: right - x0, cx, cw: rx - 12. - cx, rx, rw: RW }
    }

    /// The screenshot tour: show game `i` (slots, blackjack, roulette).
    pub fn shot_tab(&mut self, i: usize) {
        self.tab = [Tab::Slots, Tab::Blackjack, Tab::Roulette][i];
        self.grow = 1.; // already open, not sliding
    }

    /// The expand / shrink strip down the panel's left side.
    pub fn strip(&self) -> Rect {
        Rect::new(self.lay().x0 + 14., Y0 + 16., TOGGLE_W, PH - 32.)
    }

    /// True once the enlarged casino fully covers the shop (it's still drawn while the panel slides).
    pub fn covers_shop(&self) -> bool {
        self.grow >= 1.
    }

    pub fn new() -> Self {
        Casino {
            tab: Tab::Slots, bet: 0, pick: Pick::Red, clock: 0., spin_t: 0., spin_start: 0., spin_win: 0, spin_bet: 0, round_bank: None,
            reel_pos: [0.; 3], reel_from: [0.; 3], reel_to: [0.; 3], reels: [0, 2, 3], rot: 0., ball_rel: 0.5 * TAU / 37.,
            ball_from: 0., ball_target: 0.5 * TAU / 37., wheel: 0, history: vec![], hands: vec![], dealer: vec![], turn: 0,
            reveal_at: 0., settle: None, msg: "Big wins drop free prizes!".into(), flash: 0., banner: None, coins: vec![], won: false, heat: 0., fire_t: 0., cold_t: 0., pending: None, prizes: vec![], big: false, lines: [false, true, false, false, false], lever_t: 0., board: vec![], grow: 0., seats: 1, splash: vec![], pops: vec![], flash_warn: 0., note: Bet::default(), settled: vec![],
        }
    }

    /// True while a spin or hand is in progress; the battle slows down meanwhile.
    pub fn busy(&self) -> bool {
        self.spin_t > 0. || self.turn < self.hands.len() || self.settle.is_some()
    }

    /// A run saved in the middle of a hand with more hands than the compact table fits reopens enlarged.
    pub fn reopen(&mut self) {
        if self.busy() && self.hands.len() > 2 {
            (self.big, self.grow) = (true, 1.);
        } else if self.hands.len() > 2 {
            (self.hands, self.dealer, self.turn) = (vec![], vec![], 0);
        }
    }

    /// Recover a winning natural still on a completed saved table without paying it again
    pub fn completed_natural_win(&self) -> bool {
        !self.busy() && self.hands.iter().any(|h| {
            h.natural_at().is_some() && blackjack_payout(&ranks(&h.cards), &ranks(&self.dealer), h.stake, h.split) > h.stake
        })
    }

    pub fn valid_checkpoint(&self) -> bool {
        self.turn <= self.hands.len() && self.hands.len() <= 3 * MAX_SPLIT && (1..=3).contains(&self.seats)
            && (self.hands.is_empty() || self.dealer.len() >= 2)
            && self.hands.iter().all(|h| h.cards.len() >= 2 && h.stake > 0)
            && self.hands.get(self.turn).is_none_or(|h| h.value() < 21 && self.settle.is_none())
            && self.dealer.iter().chain(self.hands.iter().flat_map(|h| &h.cards))
                .all(|c| (1..=13).contains(&c.rank) && c.suit < 4)
    }

    /// Takes `stake` (the bet, times the lines played or the chips on the roulette table) and starts the animation.
    fn start_spin(&mut self, gold: &mut i32, stake: i32, win: i32, t: f32) {
        self.round_bank = Some(*gold);
        *gold -= stake;
        self.spin_t = t;
        self.spin_start = self.clock;
        self.spin_win = win;
        self.spin_bet = stake;
        self.won = false;
        self.msg = "Spinning...".into();
        sfx::play(if self.tab == Tab::Roulette { Sfx::Roulette } else { Sfx::Spin });
    }

    /// True while a hot streak gives every tower, troop and legend double damage.
    pub fn on_fire(&self) -> bool {
        self.fire_t > 0.
    }

    /// Takes a prize the casino just dropped (the game turns it into troops, upgrades or blasts).
    pub fn take_prize(&mut self) -> Option<Prize> {
        self.prizes.pop()
    }

    fn pay(&mut self, gold: &mut i32, win: i32, bet: i32, prefix: &str) {
        let l = self.lay();
        // coins for a win, bells for a big one or a legend, a soft "aww" for a loss (a push stays quiet)
        sfx::play(if win >= bet * 5 { Sfx::BigWin } else if win > bet { Sfx::Win } else if win < bet { Sfx::Lose } else { Sfx::Chip });
        // Old saves lack a snapshot for their already-running round
        let bank = self.round_bank.take().unwrap_or(*gold + bet);
        let candidate = self.pending.take();
        // prizes need a win and some luck
        let dropped = candidate.filter(|_| win > bet && rand::gen_range(0., 1.) < prize_chance(bet, bank, self.heat));
        self.heat = heat_after(self.heat, bet, win);
        self.cold_t = 0.;
        let note = std::mem::take(&mut self.note);
        self.settled.push(Bet { stake: bet, ret: win, bank, fire: self.heat >= 1., ..note });
        *gold += win; // the bet stays as it was for the next round (MIN drops it back)
        self.msg = format!("{prefix}{}", result_msg(win, bet));
        self.won = win > bet;
        // a shower of gold and a "+X" from everything that won: each blackjack hand on its own, else the game
        let origin = match self.tab {
            Tab::Slots if self.big => vec2(l.cx + 403., Y0 + 115.),
            Tab::Roulette => self.wheel_at(),
            _ => vec2(l.cx + l.cw / 2., Y0 + 110.),
        };
        let splash = if self.splash.is_empty() { vec![(origin, win - bet, bet)] } else { std::mem::take(&mut self.splash) };
        for (o, net, stake) in splash.into_iter().filter(|s| s.1 > 0) {
            let n = ((net + stake) as f32 / stake.max(1) as f32 * 8.).clamp(10., 90.) as usize;
            for _ in 0..n {
                let a = rand::gen_range(-PI * 0.95, -PI * 0.05);
                let v = rand::gen_range(180., 420.);
                self.coins.push(Coin { pos: o, vel: vec2(a.cos() * v, a.sin() * v), t: rand::gen_range(1.2, 2.), spin: rand::gen_range(0., TAU) });
            }
            self.pops.push((o, format!("+{net}"), POP_TIME));
        }
        if win > bet {
            self.flash = 1.;
            let mult = win as f32 / bet.max(1) as f32;
            if mult >= 8. {
                self.banner = Some((if mult >= 20. { "JACKPOT!".into() } else { "BIG WIN!".into() }, 2.2));
            }
        }
        if let Some(p) = dropped {
            self.prizes.push(p);
            self.banner = Some((p.name().into(), 2.2));
            self.msg = format!("Prize: {}", p.name().trim_end_matches('!').to_lowercase().replace("vip", "VIP"));
        }
        if self.heat >= 1. {
            // a full heat bar sets everything on fire: double damage for a while, then it starts over
            self.heat = 0.;
            self.fire_t = FIRE_TIME;
            self.banner = Some(("ON FIRE: DOUBLE DAMAGE!".into(), 2.4));
            self.msg = "Hot streak! Double damage for 10s".into();
        }
    }

    fn tick_round(&mut self, gold: &mut i32, dt: f32, open: bool) {
        self.clock += dt;
        // every card makes its sound as it leaves the shoe (deals, hits, doubles, splits and the dealer's draws)
        let prev = self.clock - dt;
        if self.hands.iter().flat_map(|h| &h.cards).chain(&self.dealer).any(|c| c.born >= prev && c.born < self.clock) {
            sfx::play(Sfx::Card);
        }
        // a blackjack goes off the moment its second card lands: bells and a fountain of coins
        for i in 0..self.hands.len() {
            if self.hands[i].natural_at().is_some_and(|t| t >= prev && t < self.clock) {
                sfx::play(Sfx::BigWin);
                self.flash = 1.;
                let (x, w) = self.hand_slots().1[i];
                for _ in 0..36 {
                    let a = rand::gen_range(-PI * 0.9, -PI * 0.1);
                    let v = rand::gen_range(160., 400.);
                    self.coins.push(Coin { pos: vec2(x + w.min(100.) / 2., Y0 + 120.), vel: vec2(a.cos() * v, a.sin() * v), t: rand::gen_range(1., 1.8), spin: rand::gen_range(0., TAU) });
                }
            }
        }
        self.flash = (self.flash - dt).max(0.);
        self.flash_warn = (self.flash_warn - dt).max(0.);
        if open {
            self.fire_t = (self.fire_t - dt).max(0.);
        }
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
    }

    pub fn ui(&mut self, gold: &mut i32, m: Vec2, dt: f32, open: bool) {
        // the panel slides open or shut after the toggle (real time, so it finishes even while paused)
        let target = if self.big { 1. } else { 0. };
        let step = get_frame_time() / GROW_TIME;
        self.grow = if self.grow < target { (self.grow + step).min(1.) } else { (self.grow - step).max(target) };
        let sliding = self.grow != target;
        let l = self.lay();
        self.tick_round(gold, dt, open);
        for i in 0..3 {
            let since = self.clock - self.spin_start;
            // spin_bet stays 0 until the first spin, so a fresh casino (clock and spin_start both 0) stays quiet
            if self.tab == Tab::Slots && self.spin_bet > 0 && self.spin_t > 0. - dt && since >= REEL_STOP[i] && since - dt < REEL_STOP[i] {
                sfx::play(Sfx::ReelStop);
            }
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
        rrect(l.x0 + 4., Y0 + 6., l.pw, PH, 18., Color::new(0., 0., 0., 0.3));
        panel(l.x0, Y0, l.pw, PH, 18., if self.flash > 0. { mix(RED_PANEL, rgb(235, 90, 80), self.flash * 0.6) } else { RED_PANEL });
        let speed = if self.busy() { 12. } else { 4. };
        let bulb = |x: f32, y: f32, i: usize| {
            let on = self.flash > 0. && (self.clock * 10.) as usize % 2 == 0 || ((self.clock * speed) as usize + i) % 3 != 0;
            if on {
                draw_circle(x, y, 5., Color::new(1., 0.9, 0.6, 0.25));
            }
            draw_circle(x, y, 3.2, if on { rgb(255, 240, 190) } else { rgb(140, 50, 55) });
        };
        for i in 0..28 {
            let x = l.x0 + 18. + i as f32 * (l.pw - 36.) / 27.;
            bulb(x, Y0 + 7., i);
            bulb(x, Y0 + PH - 7., 27 - i);
        }
        for j in 0..10 {
            let y = Y0 + 18. + j as f32 * (PH - 36.) / 9.;
            bulb(l.x0 + 7., y, j);
            bulb(l.x0 + l.pw - 7., y, j + 1);
        }

        let idle = open && !self.busy() && !sliding;
        // expand / shrink (C): a tall strip down the left side, only between rounds so a spin never changes shape
        let toggle = self.strip();
        if button(toggle, "", idle, m, MAROON, CREAM, 0.) || (idle && is_key_pressed(KeyCode::C)) {
            self.big = !self.big;
            if !self.big && self.hands.len() > 2 {
                (self.hands, self.dealer, self.turn) = (vec![], vec![], 0); // last round's hands don't fit the compact table
            }
        }
        // a phone's folded casino still shows its heat: the strip fills up from the bottom
        let folded = phone() && self.grow < 1.;
        if folded && !self.big {
            let k = if self.fire_t > 0. { 1. } else { self.heat };
            let h = (toggle.h - 8.) * k;
            rrect(toggle.x + 3., toggle.bottom() - 4. - h, toggle.w - 6., h, 6., alpha(mix(rgb(90, 170, 230), rgb(240, 80, 40), k), 0.75));
        }
        let ink = if idle { CREAM } else { alpha(CREAM, 0.6) };
        let label = match (self.big, phone()) {
            (true, false) => "TROOPS & TOWERS",
            (true, true) => "SHOP",
            (false, true) => "CASINO",
            (false, false) => "EXPAND CASINO",
        };
        title_up(label, toggle.center().x, toggle.center().y, 15., ink);
        let d = if self.big { 1. } else { -1. }; // arrows point the way the casino will slide
        for y in [toggle.y + 14., toggle.bottom() - 14.] {
            let c = vec2(toggle.center().x, y);
            tri(c + vec2(-4. * d, -6.), c + vec2(-4. * d, 6.), c + vec2(5. * d, 0.), ink);
        }
        if folded {
            return self.float_wins(dt); // the strip is all there is of it
        }
        let tw = 120.; // the same tabs in both sizes, right-aligned beside the heat bar (compact, they fill the column)
        let tabs_x = l.cx + l.cw - (3. * tw + 12.);
        for (i, (tab, name)) in [(Tab::Slots, "Slots"), (Tab::Blackjack, "Blackjack"), (Tab::Roulette, "Roulette")].into_iter().enumerate() {
            let sel = self.tab == tab;
            let r = Rect::new(tabs_x + i as f32 * (tw + 6.), Y0 + 16., tw, 28.);
            if button(r, name, idle || sel, m, if sel { GOLD_C } else { MAROON }, if sel { DARK } else { CREAM }, 18.) && idle {
                self.tab = tab;
            }
        }

        self.heat_bar(Rect::new(l.rx, Y0 + 16., l.rw, 28.));

        // the big roulette board takes chips of any size (only the table's total has to reach the minimum),
        // so there the chip buttons pick the chip you place instead of adding to a bet
        let board = self.big && self.tab == Tab::Roulette;
        text_r(&format!("{} {}", if board { "Chip" } else { "Bet" }, self.bet), l.rx + l.rw - 2., Y0 + 82., 24., GOLD_C);
        // betting chips: tap a chip to add it to the bet, ALL goes all in, MIN drops back to the minimum bet
        let (bw, gap) = (27., (l.rw - 27. * 6.) / 5.);
        let room = (*gold - self.bet).max(0);
        for (i, (v, c)) in chip_row(*gold).into_iter().enumerate() {
            let r = Rect::new(l.rx + i as f32 * (bw + gap), Y0 + 90., bw, 28.);
            if chip_button(r, v, c, idle && if board { v <= *gold } else { room > 0 }, m) {
                sfx::play(Sfx::Chip);
                self.bet = if board { v } else { self.bet + v.min(room) };
            }
        }
        let all = Rect::new(l.rx + 4. * (bw + gap), Y0 + 90., bw, 28.);
        if button(all, "ALL", idle && room > 0, m, CREAM, DARK, 12.) || (idle && room > 0 && is_key_pressed(KeyCode::B)) {
            sfx::play(Sfx::Chip);
            self.bet = *gold;
        }
        let min = Rect::new(l.rx + 5. * (bw + gap), Y0 + 90., bw, 28.);
        if button(min, "MIN", idle && self.bet > min_bet(*gold), m, MAROON, CREAM, 12.) {
            self.bet = min_bet(*gold);
        }

        if idle {
            // never below the minimum (tiny bets would farm heat and prizes), never more than you have
            let (lo, hi) = (if board { 1 } else { min_bet(*gold) }, (*gold).max(1));
            if self.bet < lo || self.bet > hi {
                self.bet = self.bet.clamp(lo, hi.max(lo));
            }
        }
        text_r(&format!("min {}", min_bet(*gold)), l.rx + l.rw - 2., Y0 + 57., 12., alpha(CREAM, 0.6));
        let can_bet = idle && *gold >= self.bet;
        let action = Rect::new(l.rx, Y0 + 128., l.rw, 67.); // SPIN / DEAL (user request: 20% shorter than it was)
        // while the panel slides, the table waits (the frame, tabs and bet column slide with it)
        if !sliding {
            match self.tab {
                Tab::Slots if self.big => self.slots_big(gold, m, idle),
                Tab::Slots => self.slots(gold, m, can_bet, action),
                Tab::Roulette if self.big => self.roulette_big(gold, m, idle, action),
                Tab::Roulette => self.roulette(gold, m, idle, can_bet, action),
                Tab::Blackjack => self.blackjack(gold, m, open, can_bet, action),
            }
            // enlarged: your gold in the top left, the message between it and the tabs (on the slots, in the
            // bottom right where the lever left the spin button's space free); compact: along the bottom
            let bar = if self.big {
                let g = gold.to_string();
                // on roulette the gold sits right above the board, leaving the left column to a bigger wheel
                let roulette = self.tab == Tab::Roulette;
                let gx = l.cx + if roulette { big::BOARD_X + 16. } else { 28. };
                coin(gx - 16., Y0 + 30., 11.);
                title_at(&g, gx, Y0 + 39., 26., CREAM);
                let gold_end = gx + title_w(&g, 26.) + 14.;
                match self.tab {
                    Tab::Slots => action,
                    Tab::Roulette => Rect::new(gold_end, Y0 + 18., tabs_x - 10. - gold_end, 24.), // a slimmer bar
                    Tab::Blackjack => Rect::new(gold_end, Y0 + 16., tabs_x - 10. - gold_end, 28.),
                }
            } else {
                Rect::new(l.cx, Y0 + 188., l.cw, 24.)
            };
            let warn = self.flash_warn * (0.6 + 0.4 * (self.clock * 18.).sin());
            panel(bar.x, bar.y, bar.w, bar.h, 12., mix(rgb(70, 15, 32), rgb(230, 60, 60), warn));
            let size = if bar.h < 26. { 15. } else { 17. };
            let lines = if bar.h > 40. { wrap(&self.msg, bar.w - 16., size) } else { vec![self.msg.clone()] };
            let top = bar.center().y - (lines.len() as f32 - 1.) * 10.;
            for (i, line) in lines.iter().enumerate() {
                text_c(line, bar.center().x, top + i as f32 * 20. + size * 0.35, size, if self.won { GOLD_C } else { CREAM });
            }
        }

        self.float_wins(dt);
    }

    /// The coin shower, the "+X" pops and the BIG WIN banner, above everything (even the folded strip).
    fn float_wins(&mut self, dt: f32) {
        // the BIG WIN banner centres on the tables (on a folded phone casino, on the screen)
        let l = self.lay();
        let banner_x = if phone() && self.grow < 1. { W / 2. } else { l.cx + l.cw / 2. };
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
        // "+X" rises and fades (a fixed size: each new text size costs a glyph re-upload)
        self.pops.retain_mut(|p| {
            p.2 -= get_frame_time();
            p.2 > 0.
        });
        for (o, text, t) in &self.pops {
            let k = 1. - t / POP_TIME;
            text_co(text, o.x, o.y - 10. - 46. * ease_out(k), 32., alpha(GOLD_C, (t / 0.4).min(1.)));
        }
        if let Some((text, t)) = &mut self.banner {
            *t -= dt;
            let k = ease_out((2.2 - *t) / 0.3);
            let size = (54. * (0.6 + 0.4 * k) / 6.).round() * 6.; // whole steps: each new text size costs a glyph re-upload
            text_co(text, banner_x, Y0 + 120., size, mix(GOLD_C, WHITE, 0.5 + 0.5 * (self.clock * 10.).sin()));
            if *t <= 0. {
                self.banner = None;
            }
        }
    }

    /// Heat meter: fills orange to red, flickers when hot, and says so when it's cooling off.
    /// Heat meter: icy blue with frost when cold, warming through orange to red, with flames when nearly full.
    fn heat_bar(&self, r: Rect) {
        // during a hot streak the bar burns down as the double-damage time runs out
        let (h, t) = (if self.on_fire() { self.fire_t / FIRE_TIME } else { self.heat }, self.clock);
        let cooling = !self.on_fire() && self.cold_t > HEAT_IDLE && h > 0.;
        let icy = rgb(150, 210, 245);
        let fire = if self.on_fire() { 1. } else { h }; // colour and flames stay at full blast during a streak
        let hot = if fire < 0.5 { mix(icy, rgb(250, 160, 50), fire * 2.) } else { mix(rgb(250, 160, 50), rgb(235, 45, 35), (fire - 0.5) * 2.) };
        // flames lick up off the bar once it's past 60%
        if fire > 0.6 && !cooling {
            let k = (fire - 0.6) / 0.4;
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
        let (text, c) = if self.on_fire() {
            (format!("DOUBLE DAMAGE  ·  {}s", self.fire_t.ceil() as i32), WHITE)
        } else if cooling {
            ("Cooling... bet to heat up".to_string(), alpha(rgb(190, 230, 255), 0.75 + 0.25 * (t * 3.).sin()))
        } else if h > 0.01 {
            (format!("HEAT  ·  Slot towers x{:.1}", 1. + h), CREAM)
        } else {
            ("ICE COLD  ·  bet to warm up".to_string(), alpha(rgb(210, 235, 255), 0.85))
        };
        // too long for the bar (phone text is bigger): the short form
        let text = if title_w(&text, 14.) <= r.w - 10. {
            text
        } else if self.on_fire() {
            format!("2x DAMAGE  {}s", self.fire_t.ceil() as i32)
        } else {
            text.split("  ·  ").next().unwrap_or("").replace(" bet to heat up", "")
        };
        text_co(&text, r.x + r.w / 2., r.y + 19., 14., c);
    }

    fn slots(&mut self, gold: &mut i32, m: Vec2, can_bet: bool, action: Rect) {
        let l = self.lay();
        let rw = (l.cw - 16.) / 3.;
        let glow = self.won && self.spin_t <= 0. && self.flash > 0.;
        for i in 0..3 {
            let x = l.cx + i as f32 * (rw + 8.);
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
        draw_line(l.cx - 2., ly, l.cx + l.cw + 2., ly, 2., alpha(RED_C, 0.45));
        for (x, d) in [(l.cx - 4., 1.), (l.cx + l.cw + 4., -1.)] {
            tri(vec2(x - d * 6., ly - 7.), vec2(x - d * 6., ly + 7.), vec2(x + d * 4., ly), GOLD_C);
        }
        panel(l.cx, Y0 + 160., l.cw, 20., 10., GOLD_C);
        text_c("Pair 1x  ·  Triple 8x  ·  777 pays 25x  ·  3 stars: bet back", l.cx + l.cw / 2., Y0 + 175.5, 14., DARK);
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
            self.note = Bet { game: 0, lines: if win > 0 { 0b10 } else { 0 }, stars: self.reels == [STAR; 3], ..Bet::default() }; // the middle line
            self.start_spin(gold, self.bet, win, REEL_STOP[2]);
        }
    }

    fn roulette(&mut self, gold: &mut i32, m: Vec2, idle: bool, can_bet: bool, action: Rect) {
        let l = self.lay();
        let (c, r) = (self.wheel_at(), self.wheel_r());
        self.draw_wheel(c.x, c.y, r);
        let step = TAU / 37.;

        let picks = [(Pick::Red, "Red pays 2x", rgb(200, 50, 60)), (Pick::Black, "Black pays 2x", rgb(70, 58, 72)), (Pick::Zero, "Green pays 36x", rgb(60, 150, 90))];
        for (i, (pick, name, c)) in picks.into_iter().enumerate() {
            let rr = Rect::new(l.cx + 136., Y0 + 56. + i as f32 * 36., l.cw - 136., 28.);
            if self.pick == pick {
                rrect(rr.x - 5., rr.y - 4., rr.w + 10., rr.h + 12., 13., GOLD_C);
            }
            if button(rr, name, idle, m, c, CREAM, 16.) {
                self.pick = pick;
            }
        }
        for (i, &n) in self.history.iter().take(((l.cw - 150.) / 19.) as usize).enumerate() { // as many as fit
            let hx = l.cx + 146. + i as f32 * 19.;
            blob(hx, Y0 + 170., 7.5, pocket_color(n));
            text_c(&n.to_string(), hx, Y0 + 174., 11., CREAM);
        }
        if self.history.is_empty() {
            text_at("Recent numbers show here", l.cx + 140., Y0 + 175., 14., alpha(CREAM, 0.6));
        }
        if big_button(action, "SPIN", "Space bar", can_bet, m, self.clock) || (can_bet && is_key_pressed(KeyCode::Space)) {
            self.wheel = rand::gen_range(0, 37);
            let slot = WHEEL.iter().position(|&n| n == self.wheel).unwrap_or(0);
            self.ball_target = (slot as f32 + 0.5) * step;
            self.ball_from = self.ball_target + 5. * TAU;
            let win = self.bet * roulette_payout(self.pick, self.wheel);
            self.note = Bet { game: 2, straight: self.pick == Pick::Zero && self.wheel == 0, ..Bet::default() };
            self.start_spin(gold, self.bet, win, WHEEL_SPIN);
        }
    }

    /// The roulette wheel's centre, and its pocket radius: enlarged, it's bigger and shows every number.
    fn wheel_at(&self) -> Vec2 {
        let l = self.lay();
        if self.big { vec2(l.cx + 96., Y0 + 116.) } else { vec2(l.cx + 62., Y0 + 116.) } // enlarged: the full height
    }

    fn wheel_r(&self) -> f32 {
        if self.big { 84. } else { 50. }
    }

    /// The roulette wheel and ball at (cx, cy) with pocket radius `r` (50 compact, bigger enlarged).
    fn draw_wheel(&self, cx: f32, cy: f32, r: f32) {
        let z = r / 50.;
        let w = z.min(1.1); // the wooden rim stays slim on the big wheel, leaving room for the numbers
        draw_circle(cx + 3., cy + 5., r + 13. * w, Color::new(0., 0., 0., 0.3));
        draw_circle(cx, cy, r + 13. * w, INK);
        draw_circle(cx, cy, r + 10.5 * w, rgb(140, 90, 55));
        draw_circle(cx, cy, r + 6. * w, rgb(110, 70, 42));
        draw_circle_lines(cx, cy, r + 8.5 * w, 1.5, rgb(240, 200, 110));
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
            if r >= 60. {
                // the pocket's number around the rim, feet towards the middle (the compact wheel is too small for them)
                // a pocket is only one digit wide, so two-digit numbers stack (first digit at the rim)
                let (mid, size) = (a + step / 2., 11.);
                let (out, along) = (vec2(mid.cos(), mid.sin()), vec2(-mid.sin(), mid.cos()));
                let t = n.to_string();
                for (k, ch) in t.chars().enumerate() {
                    let rad = r * 0.8 + (t.len() as f32 - 1.) * 4. - k as f32 * 8.;
                    let d = ch.to_string();
                    let p = vec2(cx, cy) + out * (rad - size * 0.35) - along * text_w(&d, size) / 2.;
                    draw_text_ex(&d, p.x, p.y, TextParams { font_size: size as u16, color: CREAM, rotation: mid + PI / 2., ..Default::default() });
                }
            }
        }
        draw_circle_lines(cx, cy, r * 0.55, 1.5, rgb(220, 180, 90));
        gloss(cx, cy, r * 0.42, rgb(150, 100, 60));
        for k in 0..4 {
            let a = self.rot + k as f32 * PI / 2.;
            stick(cx, cy, cx + a.cos() * r * 0.34, cy + a.sin() * r * 0.34, 2., GOLD_C);
        }
        gloss(cx, cy, 6. * z, GOLD_C);
        let wp = ((self.clock - self.spin_start) / WHEEL_SPIN).clamp(0., 1.);
        let spinning = self.spin_t > 0.;
        let br = if !spinning || wp > 0.97 { r - 7. * z } else if wp < 0.6 { r + 7. * z } else {
            let k = (wp - 0.6) / 0.37;
            r + 7. * z - 14. * z * ease_out(k) + (k * 40.).sin().abs() * 4. * z * (1. - k)
        };
        let ba = self.rot + self.ball_rel;
        gloss(cx + ba.cos() * br, cy + ba.sin() * br, 4. * z, WHITE);
    }

    /// Draws a hand: its label, then its cards, each `sp` card sizes past the one before (see `fan_step`).
    fn draw_hand(&self, hand: &[Card], look: HandLook, sp: f32) {
        let l = self.lay();
        let HandLook { x, dy, k, dealer, hide, state, .. } = look;
        let shown = if hide && hand.len() > 1 { &hand[..1] } else { hand };
        let visible: Vec<u8> = shown.iter().filter(|c| self.clock >= c.born + 0.15).map(|c| c.rank).collect();
        let value = if visible.is_empty() { String::new() } else { hand_value(&visible).to_string() };
        let y = Y0 + 66. + dy;
        let lw = if look.label.is_empty() { 0. } else { text_w(&look.label, 18.) + 8. }; // where the total starts
        let pulse = 0.5 + 0.5 * (self.clock * 5.).sin();
        let (w, h) = (CARD_W * k, CARD_H * k);
        let top = Y0 + dy + if self.big { 77.5 } else { 80. };
        let fan = w + sp * k * hand.len().saturating_sub(1) as f32;
        let (ink, number) = match state {
            Turn::Now => (DARK, DARK),
            Turn::Waiting => (alpha(CREAM, 0.7), alpha(GOLD_C, 0.75)),
            Turn::Plain => (CREAM, GOLD_C),
        };
        if state == Turn::Now {
            // the hand being played: a gold name tag, and a glow that comes up once its cards are down (user request)
            rrect(x - 5., y - 15., lw + text_w(&value, 20.) + 10., 20., 8., mix(GOLD_C, WHITE, 0.35 * pulse));
            let last = hand.iter().map(|c| c.born).fold(0., f32::max);
            let lit = ((self.clock - last - 0.3) / 0.2).clamp(0., 1.);
            let (edge, gold) = (Rect::new(x - 3., top - 3., fan + 6., h + 6.), mix(GOLD_C, WHITE, 0.25 * pulse));
            halo(edge, 9., 10., alpha(gold, lit * (0.45 + 0.35 * pulse)));
            rrect_grad(edge.x, edge.y, edge.w, edge.h, 9., alpha(gold, lit), alpha(gold, lit));
        }
        let party = look.natural.map(|at| self.clock - at).filter(|&t| t >= 0.);
        let mid = vec2(x + fan / 2., top + h / 2.);
        if party.is_some() {
            // a blackjack: gold rays turn behind the cards
            for i in 0..10 {
                let (a, r) = (self.clock * 0.9 + i as f32 * PI / 5., h * 0.72);
                draw_triangle(mid, mid + vec2(a.cos(), a.sin()) * r, mid + vec2((a + 0.3).cos(), (a + 0.3).sin()) * r, alpha(GOLD_C, 0.45 + 0.2 * pulse));
            }
        }
        text_at(&look.label, x, y, 18., ink);
        text_at(&value, x + lw, y, 20., number);
        let shoe = vec2(l.rx - 10., Y0 + 40.);
        let down = hand.iter().filter(|c| self.clock >= c.born + 0.3).count();
        if down > 0 && state != Turn::Now {
            card_shadow(x, top, w + sp * k * (down - 1) as f32, h);
        }
        for (i, c) in hand.iter().enumerate() {
            if self.clock < c.born {
                continue;
            }
            let mut dest = vec2(x + w / 2. + i as f32 * sp * k, top + h / 2.);
            if let Some(t) = party {
                dest.y -= (t * 9. - i as f32 * 1.2).sin().max(0.) * (2. + 12. * (-t * 0.9).exp()); // the cards hop, then settle
            }
            let p = shoe.lerp(dest, ease_out((self.clock - c.born) / 0.3));
            if self.clock < c.born + 0.3 {
                card_shadow(p.x - w / 2., p.y - h / 2., w, h);
            }
            if i == 1 && hide {
                draw_card(p.x, p.y, *c, false, 1., k);
            } else if dealer && i == 1 && self.clock < self.reveal_at + 0.3 {
                let f = ((self.clock - self.reveal_at) / 0.3).clamp(0., 1.);
                draw_card(p.x, p.y, *c, f > 0.5, (f * PI).cos().abs(), k);
            } else {
                draw_card(p.x, p.y, *c, true, 1., k);
            }
            if state == Turn::Waiting && party.is_none() {
                let shade = Color::new(0.02, 0.12, 0.08, 0.38);
                rrect_grad(p.x - w / 2., p.y - h / 2., w, h, 6., shade, shade);
            }
        }
        if let Some(t) = party {
            // a ribbon snaps open across the cards, with sparkles around it
            let open = ease_out(t / 0.25);
            let (rw, ry) = (112. * open, top + h * 0.62);
            rrect(mid.x - rw / 2. - 2., ry - 2., rw + 4., 26., 7., DARK);
            rrect_grad(mid.x - rw / 2., ry, rw, 22., 6., mix(GOLD_C, WHITE, 0.2 + 0.6 * pulse), GOLD_C);
            if open > 0.9 {
                title_c("BLACKJACK!", mid.x, ry + 17., 18., rgb(150, 20, 40));
            }
            for i in 0..7 {
                let a = i as f32 * TAU / 7. + self.clock * 0.4;
                let at = mid + vec2(a.cos() * 58., a.sin() * h * 0.52);
                let s = 5. * (self.clock * 4. + i as f32 * 2.1).sin().max(0.);
                draw_line(at.x - s, at.y, at.x + s, at.y, 2., WHITE);
                draw_line(at.x, at.y - s, at.x, at.y + s, 2., WHITE);
            }
        }
    }

    fn blackjack(&mut self, gold: &mut i32, m: Vec2, open: bool, can_bet: bool, action: Rect) {
        let l = self.lay();
        let playing = self.turn < self.hands.len();
        let th = if self.big { 136. } else { 106. }; // enlarged: a taller table for the bigger cards
        rrect(l.cx - 2., Y0 + 48., l.cw + 4., th, 12., rgb(110, 70, 40)); // wooden rail
        rrect_grad(l.cx, Y0 + 50., l.cw, th - 4., 10., shade(FELT, 1.12), shade(FELT, 0.85));
        rrect(l.cx + 6., Y0 + 56., l.cw - 12., th - 16., 8., alpha(GOLD_C, 0.35));
        rrect_grad(l.cx + 7.5, Y0 + 57.5, l.cw - 15., th - 19., 7., shade(FELT, 1.1), shade(FELT, 0.88));
        let n = self.hands.len();
        let hide = playing || (self.settle.is_some() && self.clock < self.reveal_at);
        if n <= 1 {
            text_c("BLACKJACK PAYS 3 TO 2", if self.big { l.cx + l.cw / 2. } else { l.cx + 138. }, Y0 + 66., if self.big { 14. } else { 11. }, alpha(GOLD_C, 0.5));
        }
        // the player's hands share the table left of the dealer; the halves of a split stand close together
        let (dealer_x, slots) = self.hand_slots();
        let sp = self.fan_step();
        for (i, hand) in self.hands.iter().enumerate() {
            // several hands show just their totals (user request: "Hand 2  12" read as two numbers)
            let label = if n == 1 { "You".to_string() } else { String::new() };
            let state = if n == 1 || !playing { Turn::Plain } else if i == self.turn { Turn::Now } else if hand.natural_at().is_some() { Turn::Plain } else { Turn::Waiting };
            let look = HandLook { x: slots[i].0, dy: self.drop(i), k: self.hand_k(i), label, state, natural: hand.natural_at(), dealer: false, hide: false };
            self.draw_hand(&hand.cards, look, sp);
        }
        self.draw_hand(&self.dealer, HandLook { x: dealer_x, dy: 0., k: self.card_k(), label: "Dealer".into(), state: Turn::Plain, natural: None, dealer: true, hide }, sp);
        if self.hands.is_empty() {
            text_c("Deal to start a hand", l.cx + l.cw / 2., Y0 + if self.big { 124. } else { 110. }, 18., alpha(CREAM, 0.7));
        }

        let can_double = open && self.can_double(*gold);
        // Split only shows up when it can be used, once the cards that allow it have landed
        let landed = self.hands.get(self.turn).is_some_and(|h| h.cards.iter().all(|c| self.clock >= c.born + 0.3));
        let can_split = open && landed && self.can_split(*gold);
        let dr = if self.big { Rect::new(l.cx, Y0 + 190., 260., 24.) } else { Rect::new(l.cx, Y0 + 158., (l.cw - 8.) / 2., 24.) };
        let sr = Rect::new(dr.right() + 8., dr.y, dr.w, dr.h);
        let double = button(dr, &format!("Double +{} (D)", self.bet), can_double, m, GOLD_C, DARK, 15.);
        let pair = can_split && button(sr, &format!("Split +{} (X)", self.bet), true, m, GOLD_C, DARK, 15.);
        // enlarged: play up to three hands at once, each with the bet
        let seats = if self.big { self.seats.clamp(1, 3) } else { 1 };
        if self.big {
            let x = l.cx + l.cw - 3. * 40.;
            text_r("Hands", x - 10., Y0 + 208., 17., CREAM);
            for s in 1..=3 {
                let r = Rect::new(x + (s - 1) as f32 * 40., Y0 + 190., 34., 24.);
                let sel = s == seats;
                if button(r, &s.to_string(), !playing && self.settle.is_none() && open, m, if sel { GOLD_C } else { MAROON }, if sel { DARK } else { CREAM }, 15.) {
                    self.seats = s;
                }
            }
        }
        if !playing {
            let can_deal = can_bet && *gold >= self.bet * seats as i32;
            if self.settle.is_some() {
                text_c("Dealer's turn", l.rx + l.rw / 2., action.y + 41., 22., CREAM);
            } else if big_button(action, "DEAL", if seats > 1 { "Space bar  ·  bet per hand" } else { "Space bar  ·  3:2" }, can_deal, m, self.clock)
                || (can_deal && is_key_pressed(KeyCode::Space))
            {
                self.deal_hands(gold, seats);
            }
            return;
        }

        let hit = Rect::new(action.x, action.y, action.w, 38.);
        let stand = Rect::new(action.x, action.y + 44., action.w, 38.);
        let hit = button(hit, "Hit (H)", open, m, rgb(60, 160, 170), CREAM, 20.);
        let stand = button(stand, "Stand (S)", open, m, GREEN_C, CREAM, 20.);
        if can_split && (pair || is_key_pressed(KeyCode::X)) {
            self.split(gold, deal(self.clock), deal(self.clock + 0.25));
        } else if can_double && (double || is_key_pressed(KeyCode::D)) {
            self.draw_one(gold, deal(self.clock), true);
        } else if open && (hit || is_key_pressed(KeyCode::H)) {
            self.draw_one(gold, deal(self.clock), false);
        } else if open && (stand || is_key_pressed(KeyCode::S)) {
            self.stand(0.1);
        }
    }

    fn can_double(&self, gold: i32) -> bool {
        self.hands.get(self.turn).is_some_and(|h| h.cards.len() == 2 && gold >= h.stake)
    }

    /// Whether neighbouring hands `a` and `b` are halves of the same split.
    fn paired(&self, a: usize, b: usize) -> bool {
        let (a, b) = (&self.hands[a], &self.hands[b]);
        a.split && b.split && a.seat == b.seat
    }

    /// How many hands of the same split stand before hand `i`.
    fn nth(&self, i: usize) -> usize {
        (0..i).rev().take_while(|&j| self.paired(j, j + 1)).count()
    }

    /// How many hands the split that hand `i` belongs to has become (1 = never split).
    fn group(&self, i: usize) -> usize {
        self.nth(i) + 1 + (i + 1..self.hands.len()).take_while(|&j| self.paired(j - 1, j)).count()
    }

    /// Where the dealer's hand starts, and where each of the player's hands starts and how wide it is.
    /// Halves of a split make one tight cascade, with a clear gap to the next hand (user request: no box around them).
    fn hand_slots(&self) -> (f32, Vec<(f32, f32)>) {
        let n = self.hands.len();
        let (dealer_x, gaps, room) = self.room();
        // every hand gets the width its cards need at the shared step; hands that weren't split take some of what's
        // left too, up to a comfortable width
        let step = self.fan_step();
        let mut slots: Vec<(f32, f32)> = (0..n).map(|i| (0., self.hand_k(i) * (CARD_W + step * (self.landed(&self.hands[i].cards) - 1.)))).collect();
        let whole = self.hands.iter().filter(|h| !h.split).count().max(1);
        let spare = (room - slots.iter().map(|s| s.1).sum::<f32>()).max(0.) / whole as f32;
        let mut x = self.lay().cx;
        for i in 0..n {
            if !self.hands[i].split {
                slots[i].1 += (130. * self.hand_k(i) - slots[i].1).clamp(0., spare);
            }
            x += gaps[i];
            slots[i].0 = x;
            x += slots[i].1;
        }
        (dealer_x, slots)
    }

    /// How many cards a hand has, counting one on its way in by how far it has come, so the hands beside it slide
    /// over instead of jumping (a hand always has room for two).
    fn landed(&self, cards: &[Card]) -> f32 {
        cards.iter().map(|c| ((self.clock - c.born) / 0.3).clamp(0., 1.)).sum::<f32>().max(2.)
    }

    /// Where the dealer's hand starts, the gap before each of the player's hands, and the width left for them.
    fn room(&self) -> (f32, Vec<f32>, f32) {
        let l = self.lay();
        let n = self.hands.len();
        let dealer_x = if self.big { l.cx + l.cw * if n > 3 { 0.83 } else { 0.7 } } else { l.cx + if n >= 2 { 256. } else { 200. } };
        let gaps: Vec<f32> = (0..n).map(|i| if i == 0 { 10. } else if self.paired(i - 1, i) { 8. } else { HAND_GAP }).collect();
        let room = dealer_x - l.cx - 14. - gaps.iter().sum::<f32>();
        (dealer_x, gaps, room)
    }

    /// Card size for hand `i`: the more hands a split becomes, the smaller their cards (user request).
    fn hand_k(&self, i: usize) -> f32 {
        let base = |i: usize| self.card_k() * [1., 0.9, 0.84, 0.78][self.group(i).min(MAX_SPLIT) - 1];
        // only a really crowded table squeezes them further
        let need: f32 = (0..self.hands.len()).map(|j| base(j) * (CARD_W + 12. * (self.landed(&self.hands[j].cards) - 1.))).sum();
        base(i) * (self.room().2 / need).clamp(0.7, 1.)
    }

    /// How far hand `i` sits below the first of its split: each one steps down to the right (user request), as far
    /// as the table has room.
    fn drop(&self, i: usize) -> f32 {
        let (room, step) = if self.big { (100., 18.) } else { (68., 12.) };
        let steps = self.group(i).max(2) - 1;
        self.nth(i) as f32 * ((room - CARD_H * self.hand_k(i)) / steps as f32).min(step)
    }

    /// How far each card sits past the one under it, in card sizes: the same for every hand on the table and any
    /// number of cards (user request). It only tightens, everywhere at once, when the hands would outgrow the table.
    fn fan_step(&self) -> f32 {
        let l = self.lay();
        let (dealer_x, _, room) = self.room();
        let (mut first, mut rest) = (0., 0.); // widths of the bottom cards, and of the ones fanned over them per step
        for (i, h) in self.hands.iter().enumerate() {
            first += CARD_W * self.hand_k(i);
            rest += self.hand_k(i) * (self.landed(&h.cards) - 1.);
        }
        let mine = if rest > 0. { (room - first) / rest } else { 18. };
        let dealer = ((l.cx + l.cw - dealer_x - 12.) / self.card_k() - CARD_W) / (self.landed(&self.dealer) - 1.);
        mine.min(dealer).min(18.)
    }

    /// Card size: enlarged, the cards are bigger.
    fn card_k(&self) -> f32 {
        if self.big { 1.45 } else { 1. }
    }

    /// Takes the bet for each of `seats` hands and deals them, round by round like a real dealer.
    fn deal_hands(&mut self, gold: &mut i32, seats: usize) {
        self.round_bank = Some(*gold);
        *gold -= self.bet * seats as i32;
        self.pending = None;
        self.turn = 0;
        let (c, gap) = (self.clock, 0.15);
        let born = |round: usize, seat: usize| c + (round * (seats + 1) + seat) as f32 * gap; // the dealer is the last seat
        self.hands = (0..seats).map(|s| Hand { cards: vec![deal(born(0, s)), deal(born(1, s))], stake: self.bet, split: false, seat: s, stood: false }).collect();
        self.dealer = vec![deal(born(0, seats)), deal(born(1, seats))];
        self.msg = "Your move".into();
        self.won = false;
        self.advance(false, born(2, 0) - c + 0.2);
    }

    /// Every hand dealt can split, and its halves can split again (user request), into up to `MAX_SPLIT` hands
    /// (three on the small compact table).
    fn can_split(&self, gold: i32) -> bool {
        if !self.can_double(gold) {
            return false;
        }
        let hand = &self.hands[self.turn];
        let most = if self.big { MAX_SPLIT } else { 3 };
        self.group(self.turn) < most && splittable(hand.cards[0].rank, hand.cards[1].rank)
    }

    fn split(&mut self, gold: &mut i32, left: Card, right: Card) {
        if !self.can_split(*gold) {
            return;
        }
        let t = self.turn;
        *gold -= self.hands[t].stake;
        let pair = self.hands[t].cards.pop().unwrap();
        self.hands[t].cards.push(left);
        self.hands[t].split = true;
        let (stake, seat) = (self.hands[t].stake, self.hands[t].seat);
        self.hands.insert(t + 1, Hand { cards: vec![pair, right], stake, split: true, seat, stood: false });
        if pair.rank == 1 {
            self.turn += 2; // one card each on split aces
        }
        self.advance(false, 0.6);
    }

    fn draw_one(&mut self, gold: &mut i32, card: Card, double: bool) {
        if self.turn >= self.hands.len() || (double && !self.can_double(*gold)) {
            return;
        }
        if double {
            sfx::play(Sfx::Chip);
        }
        let hand = &mut self.hands[self.turn];
        if double {
            *gold -= hand.stake;
            hand.stake *= 2;
        }
        hand.cards.push(card);
        self.advance(double, 0.4);
    }

    fn stand(&mut self, delay: f32) {
        if let Some(hand) = self.hands.get_mut(self.turn) {
            hand.stood = true;
            self.advance(true, delay);
        }
    }

    // Skip finished hands, including a 21 on either side of a split
    fn advance(&mut self, stand: bool, delay: f32) {
        if stand {
            self.turn += 1;
        }
        while let Some(hand) = self.hands.get(self.turn) {
            if hand.value() < 21 {
                if self.hands.len() > 1 {
                    self.msg = format!("Your move  ·  Bet {}", hand.stake);
                }
                return;
            }
            self.turn += 1;
        }

        let natural = |h: &Hand| !h.split && h.cards.len() == 2 && h.value() == 21;
        let split = self.hands.iter().any(|h| h.split);
        self.reveal_at = self.clock + delay + if self.hands.len() == 1 && natural(&self.hands[0]) { 1. } else { 0. }; // time to enjoy it
        let mut t = self.reveal_at + 0.5;
        // the dealer only draws while some hand still stands against it (not bust, not a natural)
        if self.hands.iter().any(|h| h.value() <= 21 && !natural(h)) {
            while hand_value(&ranks(&self.dealer)) < 17 {
                self.dealer.push(deal(t));
                t += 0.5;
            }
        }
        let dealer = ranks(&self.dealer);
        let (mut stake, mut win) = (0, 0);
        let (_, slots) = self.hand_slots();
        self.splash.clear();
        self.note = Bet { game: 1, ..Bet::default() };
        for (i, h) in self.hands.iter().enumerate() {
            let payout = blackjack_payout(&ranks(&h.cards), &dealer, h.stake, h.split);
            self.note.hands.push((payout > h.stake, payout < h.stake, natural(h) && payout > h.stake, h.value()));
            self.note.stood_twelve_win |= payout > h.stake && h.stood && h.value() == 12;
            if h.stake > self.bet && payout > h.stake {
                self.pending = Some(Prize::Upgrade);
            }
            // each winning hand bursts with its own gold
            let at = vec2(slots[i].0 + slots[i].1 / 2., Y0 + if self.big { 124. } else { 112. });
            self.splash.push((at, payout - h.stake, h.stake));
            stake += h.stake;
            win += payout;
        }
        let (single, first) = (self.hands.len() == 1, &self.hands[0]);
        let prefix = if split { "Split: " } else if !single { "" } else if first.value() > 21 { "Bust! " } else if natural(first) && win > stake { "Blackjack! " } else { "" };
        self.settle = Some((t, win, stake, prefix.into()));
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
        assert_eq!(slot_prize([4, 4, 4]), None, "VIPs only come from VIP Points");
        assert_eq!(slot_payout([4, 4, 4]), 1, "stars return the bet");
        let mut c = Casino::new();
        let mut gold = 40; // 50 before a 10 bet
        c.bet = 10;
        c.pay(&mut gold, 0, 10, "");
        assert_eq!(c.bet, 10, "the next round repeats the last bet");
        assert_eq!(chip_row(250).iter().map(|c| c.0).collect::<Vec<_>>(), vec![5, 10, 50, 100]);
        assert_eq!(chip_row(3).iter().map(|c| c.0).collect::<Vec<_>>(), vec![1, 5, 10, 50]);
        assert_eq!(chip_row(99_999).iter().map(|c| c.0).collect::<Vec<_>>(), vec![50, 100, 500, 1000]);
        assert_eq!(slot_prize([2, 2, 1]), None);
        assert!(prize_chance(5, 5000, 0.) < 0.3, "minimum bets rarely drop prizes");
        assert_eq!(min_bet(100), 10);
        assert_eq!(min_bet(30), 3, "small banks get small minimums");
        assert_eq!(min_bet(3), 1, "never below 1");
        assert_eq!(min_bet(2000), 200, "10% of your gold");
        assert_eq!(prize_chance(500, 1000, 0.), 1.);
        assert!(prize_chance(60, 1000, 1.) > prize_chance(60, 1000, 0.), "heat helps");
    }

    #[test]
    fn heat_rises_with_play_and_wins() {
        let played = heat_after(0.5, 100, 100);
        let won = heat_after(0.5, 100, 200);
        assert!(won > played && played > 0.5, "{won} {played}");
        assert!(heat_after(0.5, 100, 0) > 0.5, "losing never cools the bar");
        let mut h = 0.;
        for _ in 0..12 {
            h = heat_after(h, 200, 0); // minimum bets, all lost
        }
        assert!(h < 0.5, "a dozen losing bets don't come close: {h}");
        for _ in 0..20 {
            h = heat_after(h, 200, 0);
        }
        assert_eq!(h, 1., "steady betting fills it eventually");
        assert_eq!(heat_after(0.5, 5, 10), won, "all wager sizes give full heat");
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
    fn twenty_one_hands_control_to_the_dealer() {
        let mut c = table([8, 6], [9, 7]);
        let mut gold = 0;
        c.draw_one(&mut gold, card(7), false);
        assert_eq!(c.turn, 1);
        assert!(c.settle.is_some());
        assert!(hand_value(&ranks(&c.dealer)) >= 17);
        c.draw_one(&mut gold, card(9), false);
        assert_eq!(c.hands[0].value(), 21);

        let mut natural = table([1, 11], [10, 5]);
        natural.advance(false, 0.8);
        assert_eq!(natural.turn, 1);
        assert_eq!(natural.settle.unwrap().1, 25);
    }

    #[test]
    fn completed_natural_win_recovers_only_settled_unsplit_winners() {
        let mut c = table([1, 11], [10, 9]);
        assert!(!c.completed_natural_win());
        c.turn = c.hands.len();
        assert!(c.completed_natural_win());
        c.settle = Some((1., 25, 10, "Blackjack! ".into()));
        assert!(!c.completed_natural_win(), "wait for the payout");
        c.settle = None;
        c.hands[0].split = true;
        assert!(!c.completed_natural_win());
        c.hands[0].split = false;
        c.dealer = vec![card(1), card(13)];
        assert!(!c.completed_natural_win(), "a push is not a win");
        c.dealer = vec![card(10), card(9)];
        c.hands[0].cards = vec![card(1), card(5), card(5)];
        assert!(!c.completed_natural_win(), "a three-card 21 is not a natural");
    }

    fn card(rank: u8) -> Card {
        Card { rank, suit: 0, born: 0. }
    }

    fn table(player: [u8; 2], dealer: [u8; 2]) -> Casino {
        let mut c = Casino::new();
        c.tab = Tab::Blackjack;
        c.bet = 10;
        c.hands.push(Hand { cards: player.map(card).to_vec(), stake: 10, split: false, seat: 0, stood: false });
        c.dealer = dealer.map(card).to_vec();
        c
    }

    #[test]
    fn bankroll_snapshot_survives_battle_income_spending_and_reload() {
        for (bank, stake, change) in [(10_000, 2000, 1000), (5000, 5000, 100), (10_000, 8000, -2000)] {
            let mut c = Casino::new();
            let mut gold = bank;
            c.start_spin(&mut gold, stake, 2 * stake, 1.);
            gold += change;
            let mut c: Casino = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
            c.pay(&mut gold, 2 * stake, stake, "");
            let result = c.settled.last().unwrap();
            assert_eq!(result.bank, bank, "changes to battle gold must not alter the wager's bankroll");
            assert_eq!(result.stake >= result.bank, stake == bank);
            assert_eq!(gold, bank + stake + change);
            assert!(c.round_bank.is_none());
        }
    }

    #[test]
    fn blackjack_keeps_its_original_bank_through_multiple_seats_splits_and_doubles() {
        let mut c = Casino::new();
        c.big = true;
        c.bet = 100;
        let mut gold = 1000;
        c.deal_hands(&mut gold, 3);
        for h in &mut c.hands {
            h.cards = vec![card(8), card(8)];
        }
        c.dealer = vec![card(10), card(6), card(10)];
        c.turn = 0;
        c.settle = None;
        c.split(&mut gold, card(3), card(10));
        c.draw_one(&mut gold, card(10), true);
        gold += 1000;
        let mut c: Casino = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        while c.turn < c.hands.len() {
            c.stand(0.);
        }
        let (_, win, stake, _) = c.settle.clone().unwrap();
        assert_eq!(stake, 500);
        c.pay(&mut gold, win, stake, "");
        assert_eq!(c.settled[0].bank, 1000);
        assert_eq!(c.settled[0].stake, 500);
    }

    #[test]
    fn high_noon_requires_an_explicit_stand_and_survives_reload() {
        let mut stood = table([10, 2], [10, 6]);
        stood.dealer.push(card(10));
        stood.stand(0.);
        let stood: Casino = serde_json::from_str(&serde_json::to_string(&stood).unwrap()).unwrap();
        assert!(stood.note.stood_twelve_win);
        let mut doubled = table([2, 3], [10, 6]);
        doubled.dealer.push(card(10));
        doubled.draw_one(&mut 100, card(7), true);
        assert_eq!(doubled.hands[0].value(), 12);
        assert!(!doubled.note.stood_twelve_win);
        let mut old = serde_json::to_value(&stood).unwrap();
        old.as_object_mut().unwrap().remove("round_bank");
        old["hands"][0].as_object_mut().unwrap().remove("stood");
        old["note"].as_object_mut().unwrap().remove("stood_twelve_win");
        let old: Casino = serde_json::from_value(old).unwrap();
        assert!(!old.hands[0].stood && !old.note.stood_twelve_win);
        assert!(old.round_bank.is_none(), "older saves remain readable");
    }

    #[test]
    fn split_hands_stand_together_and_every_hand_fans_alike() {
        let mut c = table([11, 12], [10, 8]);
        (c.big, c.grow, c.clock) = (true, 1., 9.);
        for seat in 1..3 {
            c.hands.push(Hand { cards: vec![card(12), card(13)], stake: 10, split: false, seat, stood: false });
        }
        let two = c.fan_step();
        c.hands[1].cards.push(card(1));
        assert_eq!(two, c.fan_step(), "a third card doesn't change the overlap");
        c.hands[1].cards.pop();
        let mut gold = 100;
        c.split(&mut gold, card(5), card(6));
        let seats = |c: &Casino| c.hands.iter().map(|h| h.seat).collect::<Vec<_>>();
        assert_eq!(seats(&c), [0, 0, 1, 2]);
        assert!(c.paired(0, 1) && !c.paired(1, 2) && !c.paired(2, 3));
        c.turn = 2;
        c.split(&mut gold, card(5), card(6));
        c.turn = 4;
        c.split(&mut gold, card(5), card(6));
        assert_eq!(seats(&c), [0, 0, 1, 1, 2, 2]);
        assert!(!c.paired(1, 2) && !c.paired(3, 4), "three groups");
        for cards in 2..8 {
            c.hands[3].cards.resize_with(cards, || card(2));
            let (dealer_x, slots) = c.hand_slots();
            let wide = (CARD_W + c.fan_step() * (cards - 1) as f32) * c.hand_k(3);
            assert!(wide <= slots[3].1 + 0.01, "{cards} cards stay in their place");
            assert!(c.drop(2) == 0. && c.drop(3) > 0. && c.hand_k(3) < c.card_k(), "the second half steps down, and both are smaller");
            assert!(slots.windows(2).all(|s| s[0].0 + s[0].1 < s[1].0) && slots[5].0 + slots[5].1 < dealer_x);
        }
    }

    #[test]
    fn a_blackjack_goes_off_once_when_it_lands() {
        let mut c = table([1, 13], [10, 9]);
        let mut gold = 100;
        assert_eq!(c.hands[0].natural_at(), Some(c.hands[0].cards[1].born + 0.3));
        c.settle = None;
        c.turn = 0;
        for _ in 0..60 {
            c.tick_round(&mut gold, 1. / 30., false);
        }
        assert_eq!(c.coins.len(), 36);
        c.hands[0].split = true;
        assert_eq!(c.hands[0].natural_at(), None, "a 21 after a split isn't a blackjack");
    }

    #[test]
    fn any_two_face_cards_can_split() {
        for a in 1..=13 {
            for b in 1..=13 {
                let faces = a >= 11 && b >= 11;
                assert_eq!(table([a, b], [10, 8]).can_split(100), a == b || faces, "{a} and {b}");
            }
        }
        let mut c = table([11, 13], [10, 8]);
        let mut gold = 30;
        c.split(&mut gold, card(5), card(6));
        assert_eq!((gold, c.hands.len()), (20, 2));
        assert_eq!((ranks(&c.hands[0].cards), ranks(&c.hands[1].cards)), (vec![11, 5], vec![13, 6]));

        // enlarged: the second of two hands splits, and can split again
        let mut c = table([10, 8], [10, 8]);
        c.big = true;
        c.hands.push(Hand { cards: vec![card(11), card(13)], stake: 10, split: false, seat: 1, stood: false });
        let mut gold = 100;
        assert!(!c.can_split(gold));
        c.advance(true, 0.);
        c.split(&mut gold, card(12), card(6));
        assert_eq!((gold, c.hands.len(), c.turn), (90, 3, 1));
        assert_eq!((ranks(&c.hands[1].cards), ranks(&c.hands[2].cards)), (vec![11, 12], vec![13, 6]));
        assert!(c.can_split(gold), "a split hand can split again");
        assert!(!c.can_split(9), "if the bet is affordable");

        // three hands dealt: each splits into four, for twelve
        let mut c = table([11, 12], [10, 8]);
        c.big = true;
        for seat in 1..3 {
            c.hands.push(Hand { cards: vec![card(12), card(13)], stake: 10, split: false, seat, stood: false });
        }
        let mut gold = 200;
        for hand in 0..3 {
            assert_eq!(c.turn, hand * MAX_SPLIT);
            for _ in 1..MAX_SPLIT {
                assert!(c.can_split(gold));
                c.split(&mut gold, card(11), card(12));
            }
            for _ in 0..MAX_SPLIT {
                assert!(!c.can_split(gold), "four hands is the limit");
                assert!(c.valid_checkpoint());
                c.advance(true, 0.);
            }
        }
        assert_eq!((c.hands.len(), gold), (12, 110));
        let &(_, win, stake, _) = c.settle.as_ref().unwrap();
        assert_eq!((win, stake), (240, 120), "twelve 20s beat an 18");
        // all twelve fit on the table
        (c.grow, c.clock) = (1., 99.);
        c.hands[7].cards.resize_with(6, || card(2));
        let (dealer_x, slots) = c.hand_slots();
        assert!(slots.windows(2).all(|s| s[0].0 + s[0].1 < s[1].0) && slots[11].0 + slots[11].1 < dealer_x);
        for i in 0..12 {
            let fan = CARD_W + c.fan_step() * (c.hands[i].cards.len() - 1) as f32;
            assert!(c.fan_step() > 4. && fan * c.hand_k(i) <= slots[i].1 + 0.01);
            assert!(c.drop(i) + CARD_H * c.hand_k(i) <= 100.01, "no card hangs off the table");
        }

        // the small table stops at three
        let mut c = table([8, 8], [10, 8]);
        c.split(&mut gold, card(8), card(3));
        c.split(&mut gold, card(8), card(3));
        assert!(c.hands.len() == 3 && !c.can_split(gold));
    }

    #[test]
    fn split_requires_an_affordable_pair_and_pays_once_after_reload() {
        assert!(!table([10, 11], [10, 8]).can_split(100));
        let mut c = table([8, 8], [10, 8]);
        let mut gold = 9;
        c.split(&mut gold, card(3), card(10));
        assert_eq!((gold, c.hands.len()), (9, 1));
        gold = 30;
        c.split(&mut gold, card(3), card(10));
        assert_eq!((gold, c.turn), (20, 0));
        assert!(!c.can_split(gold));
        c.draw_one(&mut gold, card(10), true);
        assert_eq!((gold, c.turn), (10, 1));
        assert!(c.settle.is_none());
        let mut c: Casino = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert!(c.valid_checkpoint());
        c.advance(true, 0.1);
        let &(_, win, stake, _) = c.settle.as_ref().unwrap();
        assert_eq!((win, stake), (50, 30)); // doubled 21 wins, 18 pushes
        assert_eq!(c.pending, Some(Prize::Upgrade));
        let mut c: Casino = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        c.tick_round(&mut gold, 1., true);
        c.tick_round(&mut gold, 1., true);
        assert_eq!(gold, 60);
        assert!(!c.busy());
    }

    #[test]
    fn split_twenty_one_skips_completed_hands_and_pays_even_money() {
        let mut gold = 100;
        let mut c = table([10, 10], [10, 9]);
        c.split(&mut gold, card(1), card(6));
        assert_eq!(c.turn, 1);
        assert!(c.settle.is_none());
        c.draw_one(&mut gold, card(5), false);
        assert_eq!(c.turn, 2);
        assert_eq!(c.settle.unwrap().1, 40);

        let mut aces = table([1, 1], [10, 9]);
        aces.split(&mut gold, card(10), card(3));
        assert_eq!(aces.turn, 2);
        assert_eq!(aces.settle.unwrap().1, 20);
        assert_eq!(blackjack_payout(&[1, 10], &[1, 10], 10, true), 0);
    }

    #[test]
    fn three_hands_settle_each_on_their_own() {
        let mut c = table([1, 13], [10, 9]); // a natural, then 18 and a pair of 8s against the dealer's 19
        c.big = true;
        c.hands.push(Hand { cards: vec![card(10), card(8)], stake: 10, split: false, seat: 1, stood: false });
        c.hands.push(Hand { cards: vec![card(8), card(8)], stake: 10, split: false, seat: 2, stood: false });
        c.advance(false, 0.);
        assert_eq!(c.turn, 1, "the natural is done");
        c.advance(true, 0.);
        assert!(c.valid_checkpoint());
        assert!(c.can_split(100), "each hand dealt can split");
        c.advance(true, 0.);
        let &(_, win, stake, _) = c.settle.as_ref().unwrap();
        assert_eq!((win, stake), (25, 30), "only the natural wins, at 3:2");
        assert_eq!(c.splash.iter().map(|s| s.1).collect::<Vec<_>>(), [15, -10, -10], "only the winning hand splashes gold");

        let mut c = table([8, 8], [10, 9]);
        c.big = true;
        let mut gold = 100;
        c.split(&mut gold, card(8), card(3));
        c.split(&mut gold, card(5), card(6));
        assert_eq!((c.hands.len(), gold), (3, 80), "enlarged, a pair splits twice");
        assert!(c.hands.iter().all(|h| h.split));
    }

    #[test]
    fn blackjack_rules() {
        assert_eq!(hand_value(&[1, 1, 9]), 21);
        assert_eq!(hand_value(&[1, 13]), 21);
        assert_eq!(hand_value(&[10, 12, 5]), 25);
        assert_eq!(blackjack_payout(&[1, 13], &[10, 9], 10, false), 25); // natural 3:2
        assert_eq!(blackjack_payout(&[1, 13], &[1, 12], 10, false), 10); // both natural: push
        assert_eq!(blackjack_payout(&[10, 9, 5], &[10, 7], 10, false), 0); // bust
        assert_eq!(blackjack_payout(&[10, 9], &[10, 6, 8], 10, false), 20); // dealer bust
        assert_eq!(blackjack_payout(&[10, 7], &[10, 7], 10, false), 10); // push
        assert_eq!(blackjack_payout(&[10, 7], &[10, 8], 10, false), 0);
    }

    #[test]
    fn pip_counts_match_rank() {
        for r in 2..=10u8 {
            assert_eq!(pips(r).len(), r as usize);
        }
    }
}
