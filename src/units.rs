//! Marching troops (Age of War style) and their goblin mirror images.
use crate::gfx::*;
use macroquad::prelude::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Look { Slinger, Caveman, DinoRider, Archer, Knight, Catapult, Gunner, Riot, Tank }

#[derive(Clone, Copy, PartialEq)]
pub enum Shot { Melee, Rock, Arrow, Boulder, Bullet, Shell }

pub struct Kind {
    pub name: &'static str,
    pub look: Look,
    pub shot: Shot,
    pub cost: i32,
    pub hp: f32,
    pub dmg: f32,
    pub range: f32, // edge-to-edge, along the road
    pub cooldown: f32,
    pub speed: f32,
    pub size: f32, // half-width along the road
    pub color: Color,
}

#[rustfmt::skip]
pub static KINDS: [[Kind; 3]; 3] = [
    [
        Kind { name: "Rock Slinger", look: Look::Slinger, shot: Shot::Rock, cost: 15, hp: 55., dmg: 9., range: 150., cooldown: 1.3, speed: 42., size: 12., color: rgb(160, 120, 80) },
        Kind { name: "Club Caveman", look: Look::Caveman, shot: Shot::Melee, cost: 25, hp: 120., dmg: 18., range: 6., cooldown: 1.0, speed: 46., size: 14., color: rgb(175, 115, 75) },
        Kind { name: "Dino Rider", look: Look::DinoRider, shot: Shot::Melee, cost: 100, hp: 360., dmg: 34., range: 8., cooldown: 1.3, speed: 38., size: 26., color: rgb(125, 165, 95) },
    ],
    [
        Kind { name: "Archer", look: Look::Archer, shot: Shot::Arrow, cost: 50, hp: 140., dmg: 22., range: 190., cooldown: 1.2, speed: 44., size: 12., color: rgb(105, 140, 95) },
        Kind { name: "Knight", look: Look::Knight, shot: Shot::Melee, cost: 80, hp: 320., dmg: 38., range: 6., cooldown: 1.0, speed: 42., size: 15., color: rgb(115, 125, 165) },
        Kind { name: "Catapult", look: Look::Catapult, shot: Shot::Boulder, cost: 300, hp: 600., dmg: 80., range: 240., cooldown: 2.8, speed: 26., size: 28., color: rgb(150, 110, 75) },
    ],
    [
        Kind { name: "Gunner", look: Look::Gunner, shot: Shot::Bullet, cost: 150, hp: 330., dmg: 14., range: 210., cooldown: 0.35, speed: 48., size: 13., color: rgb(110, 140, 90) },
        Kind { name: "Riot Guard", look: Look::Riot, shot: Shot::Melee, cost: 250, hp: 900., dmg: 60., range: 6., cooldown: 1.0, speed: 40., size: 16., color: rgb(85, 95, 115) },
        Kind { name: "Tank", look: Look::Tank, shot: Shot::Shell, cost: 900, hp: 2200., dmg: 160., range: 230., cooldown: 2.0, speed: 30., size: 34., color: rgb(115, 145, 95) },
    ],
];

#[allow(clippy::too_many_arguments)]
pub fn draw_figure(k: &Kind, x: f32, gy: f32, s: f32, enemy: bool, walk: f32, attack: f32, flash: bool) {
    let dir = if enemy { -1. } else { 1. };
    let tint = |c: Color| if flash { WHITE } else if enemy { Color::new(c.r * 0.75 + 0.2, c.g * 0.5, c.b * 0.45, 1.) } else { c };
    let skin = if flash { WHITE } else if enemy { rgb(150, 190, 95) } else { rgb(240, 200, 165) };
    let x = if k.shot == Shot::Melee { x + dir * attack * 25. * s } else { x };
    match k.look {
        Look::Catapult => catapult(x, gy, s, dir, tint(k.color), attack),
        Look::Tank => tank(x, gy, s, dir, tint(k.color), attack),
        Look::DinoRider => {
            let bob = (walk * 8.).sin().abs() * 3. * s;
            dino(x, gy, s, dir, tint(k.color), walk);
            humanoid(x - dir * 3. * s, gy - 30. * s - bob, s * 0.8, dir, skin, tint(rgb(175, 115, 75)), Look::Caveman, 0., attack, enemy);
        }
        look => humanoid(x, gy, s, dir, skin, tint(k.color), look, walk, attack, enemy),
    }
}

/// Little gold crown for boss goblins.
pub fn crown(x: f32, y: f32, s: f32) {
    let g = rgb(250, 205, 60);
    boxy(x - 9. * s, y, 18. * s, 5. * s, g);
    for dx in [-7., 0., 7.] {
        tri(vec2(x + (dx - 3.5) * s, y), vec2(x + (dx + 3.5) * s, y), vec2(x + dx * s, y - 8. * s), g);
    }
    draw_circle(x, y + 2.5 * s, 1.8 * s, RED_C);
}

#[allow(clippy::too_many_arguments)]
fn humanoid(x: f32, gy: f32, s: f32, dir: f32, skin: Color, shirt: Color, look: Look, walk: f32, attack: f32, enemy: bool) {
    let step = (walk * 10.).sin();
    let y = gy - step.abs() * 3. * s;
    let boot = rgb(85, 65, 55);
    blob(x - 5. * s + step * 3. * s, gy - 4. * s, 4. * s, boot);
    blob(x + 5. * s - step * 3. * s, gy - 4. * s, 4. * s, boot);
    gloss(x, y - 17. * s, 11. * s, shirt);
    draw_rectangle(x - 10. * s, y - 15. * s, 20. * s, 3. * s, shade(shirt, 0.7)); // belt
    let (hx, hy) = (x + dir * 2. * s, y - 35. * s);
    if enemy {
        for side in [-1., 1.] {
            draw_triangle(vec2(hx + side * 6. * s, hy - 5. * s), vec2(hx + side * 20. * s, hy - 11. * s), vec2(hx + side * 6. * s, hy + 5. * s), INK);
            draw_triangle(vec2(hx + side * 7. * s, hy - 3. * s), vec2(hx + side * 17. * s, hy - 8.5 * s), vec2(hx + side * 7. * s, hy + 3. * s), skin);
        }
    }
    gloss(hx, hy, 10. * s, skin);
    match look {
        Look::Slinger | Look::Caveman => blob(hx - dir * 4. * s, hy - 8. * s, 6. * s, rgb(95, 65, 45)),
        Look::Archer => {
            blob(hx - dir * 2. * s, hy - 5. * s, 9. * s, shirt);
            draw_triangle(vec2(hx - dir * 6. * s, hy - 12. * s), vec2(hx - dir * 17. * s, hy - 20. * s), vec2(hx - dir * 10. * s, hy - 3. * s), shirt);
        }
        Look::Knight => {
            gloss(hx, hy - 3. * s, 10. * s, rgb(175, 180, 195));
            draw_rectangle(hx + dir * 1. * s - 1., hy - 13. * s, 2., 6. * s, RED_C);
        }
        Look::Gunner => blob(hx, hy - 5. * s, 9.5 * s, shade(shirt, 0.85)),
        Look::Riot => gloss(hx, hy - 4. * s, 10. * s, rgb(55, 55, 65)),
        _ => {}
    }
    for ex in [hx + dir * 2. * s, hx + dir * 6.5 * s] {
        draw_circle(ex, hy, 1.7 * s, INK);
    }
    if enemy {
        draw_line(hx - dir * s, hy - 5.5 * s, hx + dir * 9. * s, hy - 2.5 * s, 1.8 * s, INK);
        draw_line(hx + dir * 3. * s, hy + 5. * s, hx + dir * 8. * s, hy + 4. * s, 1.4 * s, INK);
    } else {
        draw_line(hx + dir * 3. * s, hy + 4.5 * s, hx + dir * 7. * s, hy + 4. * s, 1.2 * s, INK);
    }

    let (wx, wy) = (x + dir * 10. * s, y - 17. * s);
    let swing = |len: f32| {
        let a = -1.1 + (attack / 0.3) * 1.6;
        vec2(wx + dir * a.cos() * len, wy + a.sin() * len)
    };
    match look {
        Look::Slinger => {
            let a = walk * 8. + attack * 40.;
            let r = vec2(wx + dir * a.cos() * 9. * s, wy - 10. * s + a.sin() * 9. * s);
            draw_line(wx, wy, r.x, r.y, 2. * s, rgb(95, 70, 50));
            blob(r.x, r.y, 3. * s, rgb(150, 150, 155));
        }
        Look::Caveman => {
            let t = swing(16. * s);
            stick(wx, wy, t.x, t.y, 4. * s, rgb(140, 100, 65));
            gloss(t.x, t.y, 5. * s, rgb(140, 100, 65));
        }
        Look::Knight => {
            let t = swing(20. * s);
            stick(wx, wy, t.x, t.y, 3. * s, rgb(215, 218, 228));
            gloss(x + dir * 7. * s, y - 16. * s, 7. * s, rgb(200, 165, 70));
            draw_circle(x + dir * 7. * s, y - 16. * s, 2.5 * s, RED_C);
        }
        Look::Archer => {
            let (top, mid, bot) = (vec2(wx - dir * 2. * s, wy - 13. * s), vec2(wx + dir * 4. * s, wy - 2. * s), vec2(wx - dir * 2. * s, wy + 9. * s));
            stick(top.x, top.y, mid.x, mid.y, 2.5 * s, rgb(140, 100, 65));
            stick(mid.x, mid.y, bot.x, bot.y, 2.5 * s, rgb(140, 100, 65));
            draw_line(top.x, top.y, bot.x, bot.y, 1., CREAM);
        }
        Look::Gunner => {
            let gx = if dir > 0. { wx - 4. * s } else { wx - 14. * s };
            boxy(gx, wy - 3. * s, 18. * s, 5. * s, rgb(75, 80, 70));
            if attack > 0.2 {
                blob(wx + dir * 17. * s, wy - s, 4. * s, rgb(250, 220, 120));
            }
        }
        Look::Riot => {
            let t = swing(14. * s);
            stick(wx, wy, t.x, t.y, 3. * s, rgb(60, 60, 70));
            boxy(x + dir * 12. * s - 3. * s, y - 36. * s, 7. * s, 34. * s, rgb(175, 200, 215));
            draw_rectangle(x + dir * 12. * s - 1., y - 32. * s, 2., 26. * s, Color::new(1., 1., 1., 0.5));
        }
        _ => {}
    }
}

fn dino(x: f32, gy: f32, s: f32, dir: f32, c: Color, walk: f32) {
    let step = (walk * 8.).sin();
    let y = gy - step.abs() * 3. * s;
    stick(x - dir * 12. * s, y - 20. * s, x - dir * 32. * s, y - 10. * s, 7. * s, c);
    blob(x - 8. * s + step * 3. * s, gy - 5. * s, 5. * s, c);
    blob(x + 8. * s - step * 3. * s, gy - 5. * s, 5. * s, c);
    gloss(x, y - 20. * s, 15. * s, c);
    gloss(x + dir * 18. * s, y - 34. * s, 9. * s, c);
    draw_circle(x + dir * 21. * s, y - 37. * s, 1.8 * s, INK);
    for (dx, dy) in [(-5., -24.), (4., -16.), (-2., -12.)] {
        draw_circle(x + dir * dx * s, y + dy * s, 2.5 * s, shade(c, 0.8));
    }
    for i in 0..3 {
        let bx = x - dir * (4. - i as f32 * 5.) * s;
        draw_triangle(vec2(bx - 3. * s, y - 33. * s), vec2(bx + 3. * s, y - 33. * s), vec2(bx, y - 39. * s), shade(c, 0.75));
    }
}

fn catapult(x: f32, gy: f32, s: f32, dir: f32, c: Color, attack: f32) {
    let dark = shade(c, 0.65);
    boxy(x - 24. * s, gy - 20. * s, 48. * s, 8. * s, c);
    gloss(x - 16. * s, gy - 8. * s, 7. * s, dark);
    gloss(x + 16. * s, gy - 8. * s, 7. * s, dark);
    stick(x, gy - 20. * s, x, gy - 32. * s, 4. * s, c);
    let fired = attack / 0.3;
    let th = 2.8 + (1.2 - 2.8) * fired;
    let tip = vec2(x + dir * th.cos() * 26. * s, gy - 32. * s - th.sin() * 26. * s);
    stick(x, gy - 32. * s, tip.x, tip.y, 4. * s, c);
    blob(tip.x, tip.y, 5. * s, dark);
    if fired < 0.2 {
        gloss(tip.x, tip.y - 3. * s, 4. * s, rgb(150, 150, 155));
    }
}

fn tank(x: f32, gy: f32, s: f32, dir: f32, c: Color, attack: f32) {
    boxy(x - 32. * s, gy - 16. * s, 64. * s, 16. * s, rgb(80, 80, 85));
    for i in 0..5 {
        blob(x - 24. * s + i as f32 * 12. * s, gy - 8. * s, 3.5 * s, rgb(140, 140, 145));
    }
    boxy(x - 26. * s, gy - 30. * s, 52. * s, 14. * s, c);
    draw_rectangle(x - 26. * s, gy - 30. * s, 52. * s, 4. * s, shade(c, 1.15));
    let tip = vec2(x + dir * (34. - attack * 20.) * s, gy - 38. * s);
    stick(x + dir * 4. * s, gy - 36. * s, tip.x, tip.y, 5. * s, c);
    gloss(x - dir * 2. * s, gy - 36. * s, 11. * s, c);
    if attack > 0.2 {
        blob(tip.x + dir * 6. * s, tip.y, 6. * s, rgb(250, 220, 120));
    }
}
