//! Main menu: pick a map, spend chips on permanent Casino Perks.
use crate::gfx::*;
use crate::maps::{palette, Track, MAPS, ROAD_W};
use crate::save::{Save, PERKS};
use macroquad::prelude::*;

pub struct Menu {
    tracks: Vec<Track>,
    time: f32,
}

impl Menu {
    pub fn new() -> Self {
        Menu { tracks: MAPS.iter().enumerate().map(|(i, m)| Track::new(m, i as u64 + 1)).collect(), time: 0. }
    }

    /// Returns the chosen map index when the player starts a run.
    pub fn frame(&mut self, save: &mut Save, m: Vec2, dt: f32) -> Option<usize> {
        self.time += dt;
        let t = self.time;
        clear_background(PANEL_BG);
        for i in 0..28 {
            let x = (i * 173 % 1280) as f32 + (t * 0.4 + i as f32).sin() * 24.;
            let y = H + 60. - (t * (14. + (i % 5) as f32 * 4.) + i as f32 * 67.) % (H + 120.);
            suit((i % 4) as u8, x, y, 10. + (i % 3) as f32 * 5., Color::new(1., 0.9, 0.8, 0.06));
        }

        // marquee title
        let (tx, ty, tw, th) = (W / 2. - 330., 18., 660., 92.);
        panel(tx, ty, tw, th, 20., rgb(185, 35, 55));
        for i in 0..30 {
            let on = ((t * 6.) as usize + i) % 3 != 0;
            let c = if on { rgb(255, 240, 190) } else { rgb(140, 50, 55) };
            let bx = tx + 16. + i as f32 * (tw - 32.) / 29.;
            draw_circle(bx, ty + 8., 3.2, c);
            draw_circle(bx, ty + th - 8., 3.2, c);
        }
        text_co("BET THE BASE", W / 2., ty + 66., 62., GOLD_C);
        text_c("Defend your casino. Gamble your gold. Survive forever.", W / 2., ty + th + 28., 20., CREAM);

        chip(W - 150., 46., 16., RED_C);
        draw_text(&format!("{} chips", save.chips), W - 126., 56., 28., CREAM);
        draw_text(&format!("Runs played: {}", save.runs), 24., 56., 18., alpha(CREAM, 0.7));

        let mut chosen = None;
        for (i, (map, track)) in MAPS.iter().zip(&self.tracks).enumerate() {
            let r = Rect::new(40. + i as f32 * 410., 150., 380., 258.);
            let (clicked, lift) = card(r, true, m, CREAM);
            if clicked {
                chosen = Some(i);
            }
            let (x, y) = (r.x, r.y + lift);
            // mini map preview
            let (px, py, pw, ph) = (x + 14., y + 14., 352., 128.);
            let pal = palette(map.biome);
            panel(px, py, pw, ph, 8., pal.ground);
            let (sx, sy) = (pw / W, ph / FIELD_H);
            let at = |p: Vec2| vec2(px + p.x * sx, py + p.y * sy);
            for p in track.props.iter().filter(|p| p.blocks()) {
                let q = at(p.pos);
                draw_circle(q.x, q.y, (p.r * sx).max(2.), shade(pal.patch, 0.75));
            }
            for (k, c, r) in [(0, pal.edge, ROAD_W / 2. + 5.), (1, pal.road, ROAD_W / 2.)] {
                let _ = k;
                for p in track.pts.iter().step_by(2) {
                    let q = at(*p);
                    draw_circle(q.x, q.y, r * sx, c);
                }
            }
            let (s, e) = (at(track.start()), at(track.end()));
            panel(px + 2., s.y - 10., 14., 14., 2., rgb(195, 40, 55));
            panel(px + pw - 16., e.y - 10., 14., 14., 2., rgb(150, 135, 130));

            draw_text(map.name, x + 16., y + 172., 26., DARK);
            draw_text(map.tagline, x + 16., y + 194., 15., rgb(120, 90, 95));
            let dc = match map.difficulty { "Easy" => GREEN_C, "Medium" => rgb(235, 165, 60), _ => RED_C };
            panel(x + 16., y + 210., 80., 24., 12., dc);
            text_c(map.difficulty, x + 56., y + 227., 15., CREAM);
            draw_text(&format!("Best: wave {}", save.best[i]), x + 110., y + 228., 17., DARK);
            text_r(&format!("Chips x{:.1}", map.chip_mul), x + r.w - 16., y + 228., 17., rgb(185, 35, 55));
        }

        // perk shop
        let (bx, by, bw, bh) = (40., 428., 1200., 278.);
        panel(bx, by, bw, bh, 16., rgb(120, 28, 48));
        draw_text("Casino Perks", bx + 20., by + 34., 26., GOLD_C);
        draw_text("Permanent upgrades. Every run earns chips; deeper waves pay far more.", bx + 190., by + 32., 16., alpha(CREAM, 0.8));
        for (i, perk) in PERKS.iter().enumerate() {
            let (col, row) = (i % 4, i / 4);
            let (x, y) = (bx + 18. + col as f32 * 294., by + 52. + row as f32 * 108.);
            panel(x, y, 280., 96., 10., CREAM);
            draw_text(perk.name, x + 12., y + 24., 19., DARK);
            let lvl = save.perks[i];
            for k in 0..perk.max {
                let c = if k < lvl { GOLD_C } else { rgb(215, 205, 192) };
                draw_circle(x + 16. + k as f32 * 13., y + 40., 4.5, INK);
                draw_circle(x + 16. + k as f32 * 13., y + 40., 3.2, c);
            }
            draw_text(&format!("{} per level", perk.per), x + 12., y + 62., 13., rgb(120, 90, 95));
            let maxed = lvl >= perk.max;
            let cost = save.cost(i);
            let label = if maxed { "Maxed".to_string() } else { format!("Buy · {cost} chips") };
            if button(Rect::new(x + 12., y + 68., 256., 22.), &label, !maxed && save.chips >= cost, m, RED_C, CREAM, 14.) {
                save.buy(i);
            }
        }
        text_c("Click a map to open the casino doors.", W / 2., H - 4., 14., alpha(CREAM, 0.6));
        chosen
    }
}
