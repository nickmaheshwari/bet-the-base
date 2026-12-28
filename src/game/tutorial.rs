//! The first-run tutorial: it dims the screen, spotlights one part of the interface at a time and explains
//! it. It runs at the start of the first game (`Save::tutorial_done`), and Settings can replay it. While it's
//! up the game behind it gets no clicks or keys (`Game::frame`).
use super::*;

/// (title, explanation) per step; `Game::tutorial_spot` says what each one highlights.
const STEPS: [(&str, &str); 15] = [
    ("Welcome to Bet the Base!", "Goblins hoards are marching to your casino, aiming to loot and destroy it. Hold them off for as many waves as you can, and play casino games to earn extra gold and unlock Legends that will aid in your defense."),
    ("Protect your casino", "This is the casino. Goblins that make it to the door damage it, and when its health runs out, the slots stop spinning, game over!"),
    ("The goblin camp", "Goblins march out of their camp on the right. When you defeat a wave your troops can storm the camp for bonus gold. Be careful though, because the goblins will fight back!"),
    ("Your gold", "Defeating goblins and clearing waves earns gold. Spend it on towers and troops, or bet it at the casino to try and run up your winnings."),
    ("Towers", "The Casino's Towers can be placed around the map, and will permentately aid in your defenses. You can place a tower by tapping it, then clicking the spot on the map where you want to build it (or optionally drag the Tower there). Once placed, you can tap a built tower to upgrade or sell it."),
    ("Troops", "The Casino can hire Troops, who wait at the casino door and march down the road to fight when a new wave starts. However unlike towers, they can be lost in battle if their health falls to zero."),
    ("The hold line", "See the flag on the bridge over the lava? That's the hold line. During a wave your troops march up to it and stand their ground there, so build towers close enough to back them up. Once the wave is cleared, they can charge the goblin camp."),
    ("Start the wave", "Press Start when you're ready for the next wave. You can take breaks between waves for building up your defenses and hitting the casino. Click the 'Auto' button to start each wave for you automatically after a short break."),
    ("Speed and pause", "Fast-forward the battle up to 10x, or pause at any time."),
    ("The casino", "Hit the casino to bet your gold on slots, blackjack or roulette. Every bet heats the casino up, and a full heat bar gives everything double damage for 10 seconds. Big wins drop free prizes."),
    ("Expand the casino", "Tap the Expand Casino strip (or press C) between rounds for the big tables: slots with five paylines and a lever, a full roulette board, and blackjack with up to three hands. Tap Troops & Towers to slide back to the shop."),
    ("Legends", "Three stars on the slots win a legend from history: a powerful hero you send down the road from the Legends tab, with a one-time ability."),
    ("Evolve", "Defeating goblins earns XP. When this bar fills, evolve your casino into the next era for new troops, towers and legends."),
    ("Prizes and abilities", "Prizes from the casino and your legends' abilities will appear here in this corner when unlocked. Tap one to use it when you need it most!"),
    ("You're ready!", "Build a tower or two, train some troops, then start wave 1. Good luck, and remember: the house doesn't always win!"),
];

const HOLD_STEP: usize = 6; // the hold line's place in `STEPS`

impl Game {
    /// The part of the screen step `i` is about (`None` = just the explanation, centred); `k` is `hud_k()`.
    fn tutorial_spot(&self, i: usize, k: f32) -> Option<Rect> {
        let (casino, camp) = self.base_badges();
        let ((start, auto), (pause, speed)) = (Self::wave_controls(k), Self::play_controls(k));
        let union = |a: Rect, b: Rect| a.combine_with(b);
        match i {
            1 => Some(Rect::new(0., casino.y, 200., self.track.start().y + 24. - casino.y)),
            2 => Some(Rect::new(W - 200., camp.y, 200., self.track.end().y + 24. - camp.y)),
            3 => Some(Rect::new(10., 480., 200., 42.)),
            4 => Some(Rect::new(10., 524., 628., 184.)),
            5 => Some(Rect::new(214., 486., 83., 28.)),
            HOLD_STEP => {
                // the flag, its caption and the bridge it stands on
                let p = self.track.pos(self.hold_line());
                Some(Rect::new((p.x - 155.).clamp(6., W - 316.), p.y - 68., 310., 106.))
            }
            7 => Some(union(start, auto)),
            8 => Some(union(pause, speed)),
            9 => Some(Rect::new(646., 482., 622., 228.)),
            10 => Some(Rect::new(660., 498., 26., 196.)), // the expand strip down the casino's left side
            11 => Some(Rect::new(388., 486., 83., 28.)),
            12 => Some(Rect::new(476., 486., 154., 28.)),
            13 => Some((1..SHELF).fold(Self::shelf_rect(0), |r, k| union(r, Self::shelf_rect(k)))),
            _ => None,
        }
    }

    /// Draws the current tutorial step on top of everything and handles its buttons (Back / Skip / Next).
    pub(super) fn tutorial_ui(&mut self, save: &mut Save, m: Vec2) {
        let Some(i) = self.tutorial else { return };
        let shade = Color::new(0.03, 0.01, 0.03, 0.62);
        let spot = self.tutorial_spot(i, hud_k()).map(|r| Rect::new(r.x - 6., r.y - 6., r.w + 12., r.h + 12.));
        match spot {
            // everything but the spotlight goes dark
            Some(s) => {
                draw_rectangle(0., 0., W, s.y, shade);
                draw_rectangle(0., s.bottom(), W, H - s.bottom(), shade);
                draw_rectangle(0., s.y, s.x, s.h, shade);
                draw_rectangle(s.right(), s.y, W - s.right(), s.h, shade);
                let glow = 0.55 + 0.45 * (self.clock * 4.).sin();
                draw_rectangle_lines(s.x, s.y, s.w, s.h, 4., alpha(GOLD_C, glow));
            }
            None => draw_rectangle(0., 0., W, H, shade),
        }
        // the explanation sits beside the spotlight (above it in the lower half of the screen, below it up top)
        let (title, body) = STEPS[i];
        let w = 500.;
        let lines = wrap(body, w - 40., 17.);
        let h = 112. + lines.len() as f32 * 21.;
        let (x, y) = match spot {
            Some(s) => {
                let x = (s.center().x - w / 2.).clamp(16., W - w - 16.);
                let y = if s.center().y > H / 2. { s.y - h - 18. } else { s.bottom() + 18. };
                (x, y.clamp(16., H - h - 16.))
            }
            None => ((W - w) / 2., (H - h) / 2.),
        };
        panel(x, y, w, h, 16., CREAM);
        title_at(title, x + 20., y + 36., 26., DARK);
        text_r(&format!("{}/{}", i + 1, STEPS.len()), x + w - 20., y + 32., 15., rgb(140, 110, 115));
        for (n, line) in lines.iter().enumerate() {
            draw_text(line, x + 20., y + 66. + n as f32 * 21., 17., rgb(90, 60, 70));
        }
        let by = y + h - 50.;
        let last = i + 1 == STEPS.len();
        let next = button(Rect::new(x + w - 150., by, 130., 36.), if last { "Let's play!" } else { "Next" }, true, m, GREEN_C, CREAM, 18.)
            || is_key_pressed(KeyCode::Enter)
            || is_key_pressed(KeyCode::Right);
        let back = i > 0 && (button(Rect::new(x + w - 270., by, 108., 36.), "Back", true, m, TEAL, CREAM, 18.) || is_key_pressed(KeyCode::Left));
        let skip = !last && (button(Rect::new(x + 20., by, 130., 36.), "Skip tutorial", true, m, rgb(120, 28, 48), CREAM, 16.) || is_key_pressed(KeyCode::Escape));
        if back {
            self.tutorial = Some(i - 1);
        } else if next && !last {
            self.tutorial = Some(i + 1);
        } else if next || skip {
            self.tutorial = None;
            save.tutorial_done = true;
            save.store();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hold_line_step_shows_the_flag() {
        assert_eq!(STEPS[HOLD_STEP].0, "The hold line");
        for &map in crate::maps::tables() {
            let g = Game::new(map, &Save::default());
            let flag = g.track.pos(g.hold_line());
            let spot = g.tutorial_spot(HOLD_STEP, 1.).unwrap();
            assert!(spot.contains(flag) && spot.contains(flag - vec2(0., 39.)), "{}", MAPS[map].name);
        }
    }

    #[test]
    fn every_tutorial_spotlight_is_on_screen() {
        for map in 0..MAPS.len() {
            let g = Game::new(map, &Save::default());
            for (i, k) in (0..STEPS.len()).flat_map(|i| [(i, 1.), (i, 1.5)]) {
                if let Some(r) = g.tutorial_spot(i, k) {
                    assert!(r.x >= 0. && r.y >= 0. && r.right() <= W && r.bottom() <= H && r.w > 0. && r.h > 0., "step {i} on map {map}: {r:?}");
                }
            }
        }
    }
}
