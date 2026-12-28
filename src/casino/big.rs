//! The enlarged casino's games: a three-row slot machine with paylines and a lever, and roulette with a full
//! betting board. Blackjack only grows (see `Casino::blackjack`). Each slot line and each roulette spot keeps
//! the same house edge as the compact games (tested below).
use super::*;

/// The big machine's paylines: the row (0 top, 1 middle, 2 bottom) each one reads on reels 1, 2 and 3.
pub const LINES: [[usize; 3]; 5] = [[0, 0, 0], [1, 1, 1], [2, 2, 2], [0, 1, 2], [2, 1, 0]];
const LINE_NAMES: [&str; 5] = ["Top", "Middle", "Bottom", "Down", "Up"];
const LINE_COLORS: [Color; 5] = [rgb(90, 170, 235), rgb(245, 195, 50), rgb(120, 200, 110), rgb(235, 120, 200), rgb(250, 140, 60)];
/// Where the roulette board starts in the content column (the wheel has the column's left part).
pub(super) const BOARD_X: f32 = 200.;
const PITCH: f32 = 66.; // symbol spacing on the big reels (three rows show)
const TOP: f32 = 16.; // the reels' top: up in the header, between the gold and the tabs
const BELOW: f32 = 50.; // the paylines and info panel start under the header

/// The symbol reel `reel` shows in `row` (0 top, 1 middle, 2 bottom) when stopped at strip position `pos`.
pub fn reel_symbol(reel: usize, pos: i64, row: usize) -> usize {
    STRIPS[reel][(pos + 1 - row as i64).rem_euclid(5) as usize]
}

/// A big-machine spin's total return for `bet` per line on the `lines` played, and the prize it can drop
/// (three stars on any line bring a legend first).
pub fn lines_payout(pos: [i64; 3], lines: [bool; 5], bet: i32) -> (i32, Option<Prize>) {
    let (mut win, mut prize) = (0, None);
    for (rows, _) in LINES.iter().zip(lines).filter(|(_, on)| *on) {
        let syms = [0, 1, 2].map(|r| reel_symbol(r, pos[r], rows[r]));
        win += bet * slot_payout(syms);
        if let Some(p) = slot_prize(syms) {
            if prize.is_none() || matches!(p, Prize::Hero(_)) {
                prize = Some(p);
            }
        }
    }
    (win, prize)
}

/// Where chips can go on the roulette board.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot { Num(u32), Red, Black, Odd, Even, Low, High, Dozen(u32), Column(u32) }

/// Total return per chip on `s` when the ball lands on `n`: a number pays 35 to 1, dozens and columns 2 to 1,
/// the even-money bets 1 to 1, and zero loses everything but a bet on zero itself.
pub fn spot_payout(s: Spot, n: u32) -> i32 {
    if let Spot::Num(k) = s {
        return if k == n { 36 } else { 0 };
    }
    if n == 0 {
        return 0;
    }
    let red = REDS.contains(&n);
    let hit = match s {
        Spot::Red => red,
        Spot::Black => !red,
        Spot::Odd => n % 2 == 1,
        Spot::Even => n % 2 == 0,
        Spot::Low => n <= 18,
        Spot::High => n >= 19,
        Spot::Dozen(d) => (n - 1) / 12 == d,
        Spot::Column(c) => (n - 1) % 3 == c,
        Spot::Num(_) => unreachable!(),
    };
    match (hit, s) {
        (false, _) => 0,
        (true, Spot::Dozen(_) | Spot::Column(_)) => 3,
        (true, _) => 2,
    }
}

impl Casino {
    pub(super) fn slots_big(&mut self, gold: &mut i32, m: Vec2, idle: bool) {
        let l = self.lay();
        let played = self.lines.iter().filter(|&&on| on).count() as i32;
        let stake = self.bet * played;
        let can_pull = idle && played > 0 && *gold >= stake;
        // payline switches down the left, each in its line's colour
        for i in 0..5 {
            let r = Rect::new(l.cx, Y0 + BELOW + i as f32 * 33., 112., 28.);
            let on = self.lines[i];
            let label = format!("{} {}", if on { "ON" } else { "off" }, LINE_NAMES[i]);
            if button(r, &label, idle, m, if on { LINE_COLORS[i] } else { MAROON }, if on { DARK } else { CREAM }, 15.) && (!on || played > 1) {
                self.lines[i] = !on; // at least one line always stays on
            }
        }
        // three reels showing three rows each
        let (rx0, rw, rh) = (l.cx + 160., 152., 3. * PITCH); // clear of the gold (left) and the tabs (right)
        let glow = self.won && self.spin_t <= 0. && self.flash > 0.;
        for i in 0..3 {
            let r = Rect::new(rx0 + i as f32 * (rw + 10.), Y0 + TOP, rw, rh);
            if glow {
                rrect(r.x - 5., r.y - 5., r.w + 10., r.h + 10., 14., alpha(GOLD_C, 0.5 + 0.5 * (self.clock * 12.).sin()));
            }
            panel(r.x, r.y, r.w, r.h, 10., rgb(250, 244, 228));
            clip(Some(r));
            let pos = self.reel_pos[i];
            let base = pos.floor() as i64;
            let moving = self.spin_t > 0. && ((self.clock - self.spin_start) / REEL_STOP[i]) < 1.;
            for k in -3..=3 {
                let idx = base + k;
                let sy = r.y + r.h / 2. + (pos - idx as f32) * PITCH;
                draw_symbol_at(STRIPS[i][idx.rem_euclid(5) as usize], r.x + rw / 2., sy, 60.);
                if moving {
                    draw_rectangle(r.x, sy - 31., r.w, 62., Color::new(1., 0.98, 0.93, 0.35));
                }
            }
            clip(None);
        }
        // the lines being played, drawn across the reels
        let cell = |reel: usize, row: usize| vec2(rx0 + reel as f32 * (rw + 10.) + rw / 2., Y0 + TOP + (row as f32 + 0.5) * PITCH);
        for (n, rows) in LINES.iter().enumerate().filter(|(n, _)| self.lines[*n]) {
            let c = alpha(LINE_COLORS[n], 0.8);
            let (a, b, d) = (cell(0, rows[0]) - vec2(rw / 2., 0.), cell(1, rows[1]), cell(2, rows[2]) + vec2(rw / 2., 0.));
            draw_line(a.x, a.y, b.x, b.y, 3., c);
            draw_line(b.x, b.y, d.x, d.y, 3., c);
        }
        // the lever: click it (or press Space) to spin
        let (lx, top, bottom) = (rx0 + 3. * (rw + 10.) + 30., Y0 + 66., Y0 + 204.);
        self.lever_t = (self.lever_t - get_frame_time()).max(0.);
        let pull = if self.lever_t > 0. { (1. - (self.lever_t - 0.25).abs() / 0.25).clamp(0., 1.) } else { 0. };
        let knob_y = top + (bottom - 30. - top) * pull;
        rrect(lx - 9., Y0 + 124., 18., 88., 8., rgb(90, 90, 105)); // housing
        rrect(lx - 6., Y0 + 128., 12., 80., 6., rgb(60, 60, 72));
        draw_line(lx, Y0 + 154., lx, knob_y, 7., INK);
        draw_line(lx, Y0 + 154., lx, knob_y, 4., rgb(205, 210, 220));
        let hot = can_pull && Rect::new(lx - 26., top - 20., 52., bottom - top + 30.).contains(m);
        gloss(lx, knob_y, 17., if hot { rgb(245, 80, 80) } else { SPIN_RED });
        let pulled = (hot && is_mouse_button_pressed(MouseButton::Left)) || (can_pull && is_key_pressed(KeyCode::Space));
        // what's in play
        let ix = lx + 44.;
        let iw = l.cx + l.cw - ix;
        panel(ix, Y0 + BELOW, iw, 164., 12., rgb(70, 15, 32));
        let info = [
            (format!("{} line{} x {} = {}", played, if played == 1 { "" } else { "s" }, self.bet, stake), GOLD_C, 22.),
            ("Every line you play pays on its own".to_string(), CREAM, 15.),
            ("Pair 1x  ·  Triple 8x  ·  777 pays 25x".to_string(), CREAM, 15.),
            ("3 stars on a line: LEGEND".to_string(), GOLD_C, 15.),
            (if can_pull { "Pull the lever (Space)".to_string() } else { String::new() }, alpha(CREAM, 0.7), 14.),
        ];
        for (k, (t, c, sz)) in info.iter().enumerate() {
            text_c(t, ix + iw / 2., Y0 + 86. + k as f32 * 29., *sz, *c);
        }
        if pulled {
            self.lever_t = 0.5;
            // each reel stops anywhere on its strip; the star pity lines three stars up on a line being played
            let mut pos: [i64; 3] = [0, 1, 2].map(|_| rand::gen_range(0, 5) as i64);
            if rand::gen_range(0., 1.) < star_pity(self.star_spins) {
                let on: Vec<usize> = (0..5).filter(|&n| self.lines[n]).collect();
                let rows = LINES[on[rand::gen_range(0, on.len())]];
                for r in 0..3 {
                    pos[r] = (0..5).find(|&p| reel_symbol(r, p, rows[r]) == STAR).unwrap();
                }
            }
            let (win, prize) = lines_payout(pos, self.lines, self.bet);
            self.star_spins = if matches!(prize, Some(Prize::Hero(_))) { 0 } else { self.star_spins + 1 };
            self.pending = prize;
            for i in 0..3 {
                self.reels[i] = STRIPS[i][pos[i] as usize]; // the middle row, as the compact machine shows it
                let from = self.reel_pos[i];
                let mut to = from.round() + 14. + i as f32 * 5.;
                while (to as i64).rem_euclid(5) != pos[i] {
                    to += 1.;
                }
                self.reel_from[i] = from;
                self.reel_to[i] = to;
            }
            self.start_spin(gold, stake, win, REEL_STOP[2]);
        }
    }

    pub(super) fn roulette_big(&mut self, gold: &mut i32, m: Vec2, idle: bool, action: Rect) {
        let l = self.lay();
        let (c, r) = (self.wheel_at(), self.wheel_r());
        self.draw_wheel(c.x, c.y, r);
        // the board: zero, three rows of numbers, the 2-to-1 columns, then dozens and the even-money bets
        let bx = l.cx + BOARD_X;
        let (zw, cw2) = (46., 58.);
        let nw = (l.cx + l.cw - bx - zw - cw2) / 12.;
        let (y0, nh) = (Y0 + 52., 34.);
        let mut spots: Vec<(Spot, Rect, String, Color)> = vec![(Spot::Num(0), Rect::new(bx, y0, zw, 3. * nh), "0".into(), pocket_color(0))];
        for n in 1..=36u32 {
            let (col, row) = ((n - 1) / 3, 2 - (n - 1) % 3);
            spots.push((Spot::Num(n), Rect::new(bx + zw + col as f32 * nw, y0 + row as f32 * nh, nw, nh), n.to_string(), pocket_color(n)));
        }
        for row in 0..3u32 {
            spots.push((Spot::Column(2 - row), Rect::new(bx + zw + 12. * nw, y0 + row as f32 * nh, cw2, nh), "2 to 1".into(), FELT));
        }
        for d in 0..3u32 {
            spots.push((Spot::Dozen(d), Rect::new(bx + zw + d as f32 * 4. * nw, y0 + 3. * nh + 2., 4. * nw, 24.), ["1st 12", "2nd 12", "3rd 12"][d as usize].into(), FELT));
        }
        let outside = [(Spot::Low, "1-18", FELT), (Spot::Even, "Even", FELT), (Spot::Red, "Red", pocket_color(1)), (Spot::Black, "Black", pocket_color(2)), (Spot::Odd, "Odd", FELT), (Spot::High, "19-36", FELT)];
        for (k, (s, name, c)) in outside.into_iter().enumerate() {
            spots.push((s, Rect::new(bx + zw + k as f32 * 2. * nw, y0 + 3. * nh + 28., 2. * nw, 24.), name.into(), c));
        }
        rrect(bx - 6., y0 - 6., l.cx + l.cw - bx + 12., 3. * nh + 64., 10., rgb(110, 70, 40)); // wooden rail
        let total: i32 = self.board.iter().map(|b| b.1).sum();
        let landed = (self.spin_t <= 0. && !self.history.is_empty()).then_some(self.wheel);
        let mut clicked = None;
        for (s, r, label, c) in &spots {
            let hot = idle && r.contains(m);
            let won = landed.is_some_and(|n| spot_payout(*s, n) > 0);
            let fill = if won { mix(*c, GOLD_C, 0.35 + 0.25 * (self.clock * 8.).sin()) } else if hot { shade(*c, 1.25) } else { *c };
            draw_rectangle(r.x, r.y, r.w, r.h, fill);
            draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.5, alpha(CREAM, 0.6));
            text_c(label, r.center().x, r.center().y + 6., if r.h > 30. && label.len() <= 2 { 18. } else { 14. }, CREAM);
            if let Some(&(_, chips)) = self.board.iter().find(|b| b.0 == *s) {
                let p = vec2(r.right() - 11., r.y + 11.);
                draw_circle(p.x, p.y, 10., INK);
                draw_circle(p.x, p.y, 8.5, GOLD_C);
                let t = if chips >= 1000 { format!("{}k", chips / 1000) } else { chips.to_string() };
                text_c(&t, p.x, p.y + 3.5, 10., DARK);
            }
            if hot && is_mouse_button_pressed(MouseButton::Left) {
                clicked = Some((*s, true));
            } else if hot && is_mouse_button_pressed(MouseButton::Right) {
                clicked = Some((*s, false));
            }
        }
        // left-click puts the bet down as a chip, right-click takes that spot's chips back
        match clicked {
            Some((s, true)) if total + self.bet <= *gold => {
                sfx::play(Sfx::Chip);
                match self.board.iter_mut().find(|b| b.0 == s) {
                    Some(b) => b.1 += self.bet,
                    None => self.board.push((s, self.bet)),
                }
            }
            Some((s, false)) => self.board.retain(|b| b.0 != s),
            _ => {}
        }
        let total: i32 = self.board.iter().map(|b| b.1).sum();
        let can_spin = idle && total > 0 && total >= min_bet(*gold) && total <= *gold;
        let spin = Rect::new(action.x, action.y, action.w, 54.);
        let need = min_bet(*gold);
        let sub = if total < need { format!("{total} of {need} min") } else { format!("{total} on the table") };
        // SPIN stays pressable between rounds: short of the minimum, it says why instead of doing nothing
        let pressed = big_button(spin, "SPIN", &sub, idle, m, self.clock) || (idle && is_key_pressed(KeyCode::Space));
        if pressed && !can_spin {
            sfx::play(Sfx::Deny);
            self.won = false;
            self.msg = if total == 0 { format!("Place chips on the board first (min {need})") } else { format!("Bet at least {need} to spin: {} more", need - total) };
            self.flash_warn = 1.;
        } else if pressed {
            self.wheel = rand::gen_range(0, 37);
            let slot = WHEEL.iter().position(|&n| n == self.wheel).unwrap_or(0);
            self.ball_target = (slot as f32 + 0.5) * TAU / 37.;
            self.ball_from = self.ball_target + 5. * TAU;
            let win = self.board.iter().map(|&(s, chips)| chips * spot_payout(s, self.wheel)).sum();
            self.start_spin(gold, total, win, WHEEL_SPIN);
        }
        if button(Rect::new(action.x, action.y + 60., action.w, 24.), "Clear the table", idle && total > 0, m, MAROON, CREAM, 14.) {
            self.board.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_payline_keeps_the_single_line_odds() {
        // the compact machine: three uniform random symbols on one line
        let mut single = 0;
        for a in 0..5 {
            for b in 0..5 {
                for c in 0..5 {
                    single += slot_payout([a, b, c]);
                }
            }
        }
        // the big machine: every stop position, one line at a time and then all five together
        let all_stops = || (0..125).map(|k| [k / 25, k / 5 % 5, k % 5].map(|p| p as i64));
        for line in 0..5 {
            let mut lines = [false; 5];
            lines[line] = true;
            let paid: i32 = all_stops().map(|pos| lines_payout(pos, lines, 1).0).sum();
            assert_eq!(paid, single, "line {line} pays like the compact machine");
        }
        let paid: i32 = all_stops().map(|pos| lines_payout(pos, [true; 5], 1).0).sum();
        assert_eq!(paid, 5 * single, "five lines pay five times one line, so the edge per gold is unchanged");
        assert!(single < 125, "the house keeps its edge");
    }

    #[test]
    fn every_roulette_spot_keeps_the_house_edge() {
        let mut spots = vec![Spot::Red, Spot::Black, Spot::Odd, Spot::Even, Spot::Low, Spot::High];
        spots.extend((0..=36).map(Spot::Num));
        spots.extend((0..3).map(Spot::Dozen));
        spots.extend((0..3).map(Spot::Column));
        for s in spots {
            assert_eq!((0..37).map(|n| spot_payout(s, n)).sum::<i32>(), 36, "{s:?} returns 36 per 37 chips");
        }
        assert_eq!(spot_payout(Spot::Red, 0), 0, "zero beats the outside bets");
        assert_eq!((spot_payout(Spot::Dozen(2), 36), spot_payout(Spot::Column(0), 34)), (3, 3));
    }
}
