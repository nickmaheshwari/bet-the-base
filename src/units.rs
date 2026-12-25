//! Marching troops (Age of War style) and their goblin mirror images.
use crate::gfx::*;
use crate::sprites::{self, Pose};
use macroquad::prelude::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    Slinger, Caveman, DinoRider,
    Spear, Hoplite, Chariot,
    Archer, Knight, Catapult,
    Musketeer, Swashbuckler, Cannon,
    Gunner, Riot, Tank,
    Trooper, CyberKnight, Mech,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Shot { Melee, Rock, Arrow, Javelin, Boulder, Bullet, Shell, Laser, Plasma }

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
pub static KINDS: [[Kind; 3]; 6] = [
    [
        Kind { name: "Rock Slinger", look: Look::Slinger, shot: Shot::Rock, cost: 15, hp: 55., dmg: 9., range: 150., cooldown: 1.3, speed: 42., size: 12., color: rgb(160, 120, 80) },
        Kind { name: "Club Caveman", look: Look::Caveman, shot: Shot::Melee, cost: 25, hp: 120., dmg: 18., range: 6., cooldown: 1.0, speed: 46., size: 14., color: rgb(175, 115, 75) },
        Kind { name: "Dino Rider", look: Look::DinoRider, shot: Shot::Melee, cost: 100, hp: 360., dmg: 34., range: 8., cooldown: 1.3, speed: 38., size: 26., color: rgb(125, 165, 95) },
    ],
    [
        Kind { name: "Spear Thrower", look: Look::Spear, shot: Shot::Javelin, cost: 30, hp: 90., dmg: 15., range: 170., cooldown: 1.25, speed: 43., size: 12., color: rgb(190, 140, 90) },
        Kind { name: "Hoplite", look: Look::Hoplite, shot: Shot::Melee, cost: 55, hp: 220., dmg: 26., range: 8., cooldown: 1.0, speed: 42., size: 15., color: rgb(170, 60, 55) },
        Kind { name: "Chariot", look: Look::Chariot, shot: Shot::Melee, cost: 260, hp: 480., dmg: 55., range: 10., cooldown: 1.2, speed: 50., size: 30., color: rgb(190, 145, 70) },
    ],
    [
        Kind { name: "Archer", look: Look::Archer, shot: Shot::Arrow, cost: 60, hp: 140., dmg: 22., range: 190., cooldown: 1.2, speed: 44., size: 12., color: rgb(105, 140, 95) },
        Kind { name: "Knight", look: Look::Knight, shot: Shot::Melee, cost: 110, hp: 320., dmg: 38., range: 6., cooldown: 1.0, speed: 42., size: 15., color: rgb(115, 125, 165) },
        Kind { name: "Catapult", look: Look::Catapult, shot: Shot::Boulder, cost: 600, hp: 600., dmg: 80., range: 240., cooldown: 2.8, speed: 26., size: 28., color: rgb(150, 110, 75) },
    ],
    [
        Kind { name: "Musketeer", look: Look::Musketeer, shot: Shot::Bullet, cost: 120, hp: 220., dmg: 40., range: 220., cooldown: 2.0, speed: 42., size: 12., color: rgb(60, 80, 140) },
        Kind { name: "Swashbuckler", look: Look::Swashbuckler, shot: Shot::Melee, cost: 240, hp: 520., dmg: 50., range: 7., cooldown: 0.9, speed: 46., size: 15., color: rgb(165, 50, 60) },
        Kind { name: "Cannon", look: Look::Cannon, shot: Shot::Shell, cost: 1300, hp: 1100., dmg: 130., range: 250., cooldown: 2.6, speed: 24., size: 30., color: rgb(130, 95, 60) },
    ],
    [
        Kind { name: "Gunner", look: Look::Gunner, shot: Shot::Bullet, cost: 260, hp: 330., dmg: 14., range: 210., cooldown: 0.35, speed: 48., size: 13., color: rgb(110, 140, 90) },
        Kind { name: "Riot Guard", look: Look::Riot, shot: Shot::Melee, cost: 520, hp: 900., dmg: 60., range: 6., cooldown: 1.0, speed: 40., size: 16., color: rgb(85, 95, 115) },
        Kind { name: "Tank", look: Look::Tank, shot: Shot::Shell, cost: 2800, hp: 2200., dmg: 160., range: 230., cooldown: 2.0, speed: 30., size: 34., color: rgb(115, 145, 95) },
    ],
    [
        Kind { name: "Laser Trooper", look: Look::Trooper, shot: Shot::Laser, cost: 550, hp: 650., dmg: 30., range: 240., cooldown: 0.3, speed: 50., size: 13., color: rgb(225, 230, 240) },
        Kind { name: "Cyber Knight", look: Look::CyberKnight, shot: Shot::Melee, cost: 1100, hp: 1800., dmg: 120., range: 8., cooldown: 0.8, speed: 48., size: 16., color: rgb(70, 75, 95) },
        Kind { name: "Mech Walker", look: Look::Mech, shot: Shot::Plasma, cost: 6000, hp: 4800., dmg: 320., range: 260., cooldown: 1.8, speed: 30., size: 34., color: rgb(150, 160, 180) },
    ],
];

const WOOD: Color = rgb(140, 100, 65);
const STEEL: Color = rgb(205, 210, 222);

#[derive(Clone, Copy, PartialEq)]
pub enum Hat { Hair, Hood, Helmet, Army, Riot, Visor, TopHat, Crest, Tricorn, Space }

/// What a person looks like; shared by troops, goblins and the tower characters.
pub struct Body { pub skin: Color, pub shirt: Color, pub pants: Color, pub hat: Hat, pub goblin: bool }

/// Side-view person drawn with line-work limbs. `arm` is the front arm's angle
/// (0 = straight ahead, positive = down). Returns the front hand position.
#[allow(clippy::too_many_arguments)]
pub fn person(x: f32, gy: f32, s: f32, dir: f32, b: &Body, walk: f32, arm: f32, seated: bool) -> Vec2 {
    let polar = |a: f32, len: f32| vec2(dir * a.cos(), a.sin()) * len;
    let sw = (walk * 10.).sin();
    let y = gy - sw.abs() * 2. * s;
    let hip = vec2(x, y - 15. * s);
    let sh = vec2(x + dir * 1.5 * s, y - 27. * s);
    let boot = shade(b.pants, 0.55);
    let leg = |swing: f32, c: Color| {
        let (knee, foot) = if seated {
            (hip + vec2(dir * 6. * s, 2. * s), hip + vec2(dir * 5. * s, 11. * s))
        } else {
            (hip + vec2(dir * (swing * 4. + 2.) * s, 7.5 * s), vec2(x + dir * swing * 7. * s, gy - 2.5 * s))
        };
        stick(hip.x, hip.y, knee.x, knee.y, 3.4 * s, c);
        stick(knee.x, knee.y, foot.x, foot.y, 3. * s, c);
        draw_ellipse(foot.x + dir * 1.8 * s, foot.y, 4.6 * s + 2., 2.6 * s + 2., 0., INK);
        draw_ellipse(foot.x + dir * 1.8 * s, foot.y, 4.6 * s, 2.6 * s, 0., boot);
    };

    // back limbs, darker so the body reads in depth
    leg(-sw, shade(b.pants, 0.78));
    let back_hand = sh + vec2(-dir * sw * 4.5 * s, 11. * s);
    stick(sh.x - dir * 2. * s, sh.y + s, back_hand.x, back_hand.y, 3. * s, shade(b.shirt, 0.72));
    blob(back_hand.x, back_hand.y, 2. * s, shade(b.skin, 0.85));

    // torso: tapered, with a belt
    let p = |dx: f32, dy: f32| vec2(x + dir * dx * s, y + dy * s);
    poly(&[p(-5., -28.), p(6.5, -28.), p(5., -13.), p(-4.5, -13.)], b.shirt);
    draw_triangle(p(-4., -27.), p(1., -27.), p(-3.5, -16.), Color::new(1., 1., 1., 0.12));
    draw_line(p(-4.5, -16.).x, p(-4.5, -16.).y, p(5.2, -16.).x, p(5.2, -16.).y, 2.4 * s, shade(b.shirt, 0.55));
    leg(sw, b.pants);

    // head
    let head = vec2(x + dir * 2.5 * s, y - 35.5 * s);
    if b.goblin {
        poly(&[head + vec2(-dir * 4. * s, -3. * s), head + vec2(-dir * 15. * s, -10. * s), head + vec2(-dir * 5. * s, 3. * s)], b.skin);
    }
    blob(head.x, head.y, 7.5 * s, b.skin);
    draw_circle(head.x + dir * 1.2 * s, head.y - 0.6 * s, 6. * s, shade(b.skin, 1.06));
    match b.hat {
        Hat::Hair => {
            let hair = rgb(85, 55, 38);
            for k in 0..4 {
                let a = -2.6 + k as f32 * 0.45;
                let base = head + polar(a, 6. * s);
                tri(base + polar(a - 0.6, 2.5 * s), base + polar(a + 0.6, 2.5 * s), head + polar(a, 11. * s), hair);
            }
            draw_line(head.x - dir * 7. * s, head.y - 2. * s, head.x + dir * 6.5 * s, head.y - 3.5 * s, 2. * s, RED_C);
        }
        Hat::Hood => {
            poly(&[head + vec2(dir * 5. * s, -6. * s), head + vec2(-dir * 4. * s, -9. * s), head + vec2(-dir * 13. * s, -1. * s), head + vec2(-dir * 7. * s, 6. * s), head + vec2(-dir * 2. * s, -2. * s)], b.shirt);
        }
        Hat::Helmet => {
            poly(&[head + vec2(dir * 7.5 * s, -1. * s), head + vec2(dir * 5. * s, -7. * s), head + vec2(-dir * 3. * s, -9. * s), head + vec2(-dir * 8. * s, -3. * s), head + vec2(-dir * 7. * s, 3. * s), head + vec2(dir * 7.5 * s, 3. * s)], STEEL);
            draw_line(head.x + dir * 2. * s, head.y + 0.5 * s, head.x + dir * 7.5 * s, head.y + 0.5 * s, 1.6 * s, INK);
            stick(head.x - dir * 2. * s, head.y - 8.5 * s, head.x - dir * 9. * s, head.y - 13. * s, 2.2 * s, RED_C);
        }
        Hat::Army => {
            poly(&[head + vec2(dir * 8.5 * s, -1. * s), head + vec2(dir * 5. * s, -7. * s), head + vec2(-dir * 3. * s, -9. * s), head + vec2(-dir * 8.5 * s, -3. * s), head + vec2(-dir * 9. * s, -1. * s)], shade(b.shirt, 0.85));
        }
        Hat::Riot => {
            poly(&[head + vec2(dir * 8. * s, -2. * s), head + vec2(dir * 4. * s, -8.5 * s), head + vec2(-dir * 4. * s, -9. * s), head + vec2(-dir * 8.5 * s, -2. * s), head + vec2(-dir * 7. * s, 5. * s), head + vec2(dir * 3. * s, 5. * s)], rgb(55, 58, 70));
            draw_rectangle(head.x + if dir > 0. { 2.5 * s } else { -8.5 * s }, head.y - 4. * s, 6. * s, 6. * s, Color::new(0.6, 0.8, 0.95, 0.55));
        }
        Hat::Visor => {
            draw_line(head.x - dir * 7. * s, head.y - 3.5 * s, head.x + dir * 5. * s, head.y - 4. * s, 2.2 * s, rgb(70, 150, 105));
            poly(&[head + vec2(dir * 3. * s, -5. * s), head + vec2(dir * 12. * s, -3.5 * s), head + vec2(dir * 3. * s, -2.5 * s)], rgb(80, 170, 120));
        }
        Hat::TopHat => {
            let c = rgb(40, 36, 48);
            poly(&[head + vec2(-dir * 5. * s, -5. * s), head + vec2(dir * 6. * s, -5. * s), head + vec2(dir * 5. * s, -17. * s), head + vec2(-dir * 4.5 * s, -17. * s)], c);
            draw_line(head.x - dir * 9. * s, head.y - 5. * s, head.x + dir * 10. * s, head.y - 5. * s, 2.5 * s, c);
            draw_line(head.x - dir * 4.5 * s, head.y - 8. * s, head.x + dir * 5.5 * s, head.y - 8. * s, 2. * s, GOLD_C);
        }
        Hat::Crest => {
            let bronze = rgb(205, 150, 70);
            poly(&[head + vec2(-dir * 1. * s, -7. * s), head + vec2(dir * 3. * s, -12. * s), head + vec2(-dir * 11. * s, -14. * s), head + vec2(-dir * 9. * s, -6. * s)], RED_C);
            poly(&[head + vec2(dir * 7.5 * s, -1. * s), head + vec2(dir * 5. * s, -7. * s), head + vec2(-dir * 3. * s, -9. * s), head + vec2(-dir * 8. * s, -3. * s), head + vec2(-dir * 7. * s, 4. * s), head + vec2(dir * 1. * s, 3. * s)], bronze);
            draw_line(head.x + dir * 1. * s, head.y - 2. * s, head.x + dir * 1. * s, head.y + 3. * s, 1.6 * s, INK);
        }
        Hat::Tricorn => {
            let c = rgb(40, 36, 46);
            poly(&[head + vec2(-dir * 11. * s, -3. * s), head + vec2(dir * 11. * s, -3. * s), head + vec2(dir * 5. * s, -11. * s), head + vec2(-dir * 6. * s, -11. * s)], c);
            draw_line(head.x - dir * 10. * s, head.y - 4. * s, head.x + dir * 10. * s, head.y - 4. * s, 1.6 * s, GOLD_C);
        }
        Hat::Space => {
            blob(head.x, head.y - 0.5 * s, 8.8 * s, rgb(235, 238, 245));
            poly(&[head + vec2(dir * 1. * s, -4. * s), head + vec2(dir * 8. * s, -3. * s), head + vec2(dir * 8. * s, 3. * s), head + vec2(dir * 1. * s, 4. * s)], rgb(80, 210, 235));
            draw_line(head.x + dir * 3. * s, head.y - 2.5 * s, head.x + dir * 6. * s, head.y - 2.5 * s, 1.2 * s, Color::new(1., 1., 1., 0.7));
            stick(head.x - dir * 3. * s, head.y - 9. * s, head.x - dir * 5. * s, head.y - 14. * s, 0.8 * s, rgb(150, 150, 160));
        }
    }
    if b.hat == Hat::Space {
        // the visor hides the face
        let elbow = sh + polar(arm + 0.35, 6. * s);
        let hand = elbow + polar(arm - 0.15, 6.5 * s);
        stick(sh.x, sh.y, elbow.x, elbow.y, 3.4 * s, b.shirt);
        stick(elbow.x, elbow.y, hand.x, hand.y, 2.8 * s, shade(b.shirt, 0.9));
        blob(hand.x, hand.y, 2.2 * s, shade(b.shirt, 0.8));
        return hand;
    }
    // face
    let eye = head + vec2(dir * 3.6 * s, -0.8 * s);
    draw_circle(eye.x, eye.y, 1.3 * s, INK);
    if b.goblin {
        draw_line(eye.x - dir * 2.5 * s, eye.y - 3.2 * s, eye.x + dir * 1.8 * s, eye.y - 1.6 * s, 1.5 * s, INK);
        poly(&[head + vec2(dir * 6. * s, 0.), head + vec2(dir * 12. * s, 2.5 * s), head + vec2(dir * 6. * s, 3. * s)], b.skin);
        draw_line(head.x + dir * 2. * s, head.y + 4.5 * s, head.x + dir * 5.5 * s, head.y + 4. * s, 1.2 * s, INK);
        draw_triangle(head + vec2(dir * 3. * s, 4.3 * s), head + vec2(dir * 4.5 * s, 4.1 * s), head + vec2(dir * 3.7 * s, 6. * s), CREAM);
    } else {
        draw_line(eye.x - dir * 1.5 * s, eye.y - 2.6 * s, eye.x + dir * 1.5 * s, eye.y - 2.8 * s, 1. * s, INK);
        draw_line(head.x + dir * 7. * s, head.y + 0.5 * s, head.x + dir * 8.2 * s, head.y + 2. * s, 1.2 * s, shade(b.skin, 0.75));
        draw_line(head.x + dir * 3. * s, head.y + 4. * s, head.x + dir * 5.5 * s, head.y + 3.6 * s, 1. * s, INK);
    }

    // front arm: shirt sleeve to the elbow, then forearm
    let elbow = sh + polar(arm + 0.35, 6. * s);
    let hand = elbow + polar(arm - 0.15, 6.5 * s);
    stick(sh.x, sh.y, elbow.x, elbow.y, 3.4 * s, b.shirt);
    stick(elbow.x, elbow.y, hand.x, hand.y, 2.8 * s, shade(b.skin, 0.95));
    blob(hand.x, hand.y, 2.2 * s, b.skin);
    hand
}

/// `windup` = about to attack (stopped, attack almost ready); picks the windup frame for sprite units.
/// `left` = facing left (follows the road direction, so units never walk backwards).
#[allow(clippy::too_many_arguments)]
pub fn draw_figure(k: &Kind, x: f32, gy: f32, s: f32, enemy: bool, left: bool, walk: f32, attack: f32, flash: bool, windup: bool) {
    let pose = if attack > 0.15 {
        Pose::Release
    } else if flash {
        Pose::Hurt
    } else if windup {
        Pose::Windup
    } else if walk != 0. {
        Pose::Walk(walk * 7.)
    } else {
        Pose::Idle
    };
    if sprites::draw(k.look, x, gy + 2. * s, 56. * s, enemy, left, pose) {
        return;
    }
    let dir = if left { -1. } else { 1. };
    let tint = |c: Color| if flash { WHITE } else if enemy { Color::new(c.r * 0.75 + 0.2, c.g * 0.5, c.b * 0.45, 1.) } else { c };
    let skin = if flash { WHITE } else if enemy { rgb(150, 190, 95) } else { rgb(240, 200, 165) };
    let x = if k.shot == Shot::Melee { x + dir * attack * 25. * s } else { x };
    match k.look {
        Look::Catapult => catapult(x, gy, s, dir, tint(k.color), attack),
        Look::Tank => tank(x, gy, s, dir, tint(k.color), attack),
        Look::Cannon => cannon(x, gy, s, dir, tint(k.color), walk, attack),
        Look::Mech => mech(x, gy, s, dir, tint(k.color), walk, attack, enemy),
        Look::Chariot => {
            let (cart, horse) = (x - dir * 12. * s, x + dir * 16. * s);
            horse_draw(horse, gy, s, dir, if flash { WHITE } else if enemy { rgb(95, 80, 70) } else { rgb(150, 105, 70) }, walk);
            stick(cart, gy - 14. * s, horse - dir * 8. * s, gy - 20. * s, 1.8 * s, WOOD);
            soldier(Look::Spear, cart + dir * 1. * s, gy - 10. * s, s * 0.85, dir, skin, tint(rgb(175, 60, 55)), 0., attack, enemy, true);
            chariot_cart(cart, gy, s, dir, tint(k.color), walk);
        }
        Look::DinoRider => {
            let bob = (walk * 8.).sin().abs() * 3. * s;
            dino(x, gy, s, dir, tint(k.color), walk);
            soldier(Look::Caveman, x - dir * 3. * s, gy - 26. * s - bob, s * 0.85, dir, skin, tint(rgb(175, 115, 75)), 0., attack, enemy, true);
        }
        look => soldier(look, x, gy, s, dir, skin, tint(k.color), walk, attack, enemy, false),
    }
}

/// A troop/goblin: a `person` plus the weapon for its look.
#[allow(clippy::too_many_arguments)]
fn soldier(look: Look, x: f32, gy: f32, s: f32, dir: f32, skin: Color, shirt: Color, walk: f32, attack: f32, enemy: bool, seated: bool) {
    let polar = |a: f32, len: f32| vec2(dir * a.cos(), a.sin()) * len;
    let k = attack / 0.3; // 1 right after striking, easing back to 0
    let sw = (walk * 10.).sin();
    let hat = match look {
        Look::Archer => Hat::Hood,
        Look::Knight => Hat::Helmet,
        Look::Gunner => Hat::Army,
        Look::Riot => Hat::Riot,
        Look::Hoplite => Hat::Crest,
        Look::Musketeer | Look::Swashbuckler => Hat::Tricorn,
        Look::Trooper | Look::CyberKnight => Hat::Space,
        _ => Hat::Hair,
    };
    let pants = match look {
        Look::Slinger | Look::Caveman | Look::DinoRider | Look::Spear => shade(shirt, 0.7),
        Look::Knight => rgb(150, 155, 170),
        Look::Hoplite => rgb(150, 110, 70),
        Look::Musketeer => rgb(225, 220, 205),
        Look::Trooper => rgb(190, 195, 210),
        Look::CyberKnight => rgb(45, 48, 62),
        _ => rgb(70, 68, 80),
    };
    let ready = attack < 0.1; // between shots/throws
    let arm = match look {
        Look::Caveman | Look::Knight | Look::Riot | Look::Swashbuckler | Look::CyberKnight => if attack > 0. { 0.9 - 2.1 * k } else { 0.25 + sw * 0.25 },
        Look::Archer => -0.05,
        Look::Gunner | Look::Musketeer | Look::Trooper => 0.05,
        Look::Hoplite => 0.1,
        Look::Spear => if ready { -1.3 } else { 0.7 },
        _ => 0.15 + sw * 0.15,
    };
    let body = Body { skin, shirt, pants, hat, goblin: enemy };
    let y = gy - sw.abs() * 2. * s;
    if look == Look::Knight {
        // shield worn on the near side
        let c = vec2(x + dir * 8. * s, y - 20. * s);
        poly(&[c + vec2(-5. * s, -7. * s), c + vec2(5. * s, -7. * s), c + vec2(5. * s, 2. * s), c + vec2(0., 9. * s), c + vec2(-5. * s, 2. * s)], rgb(205, 170, 70));
        draw_line(c.x, c.y - 6. * s, c.x, c.y + 7. * s, 2. * s, RED_C);
        draw_line(c.x - 4.5 * s, c.y - 2. * s, c.x + 4.5 * s, c.y - 2. * s, 2. * s, RED_C);
    }
    let hand = person(x, gy, s, dir, &body, walk, arm, seated);
    match look {
        Look::Slinger => {
            // sling whirls in a circle above the hand
            let a = walk * 12. + attack * 30. + 1.;
            let pouch = hand + vec2(dir * 2. * s, -9. * s) + vec2(a.cos() * 7., a.sin() * 3.5) * s;
            draw_line(hand.x, hand.y, pouch.x, pouch.y, 1.3 * s, rgb(95, 70, 50));
            gloss(pouch.x, pouch.y, 2.6 * s, rgb(150, 150, 155));
        }
        Look::Caveman | Look::DinoRider => {
            let tip = hand + polar(arm - 1.25, 15. * s);
            stick(hand.x, hand.y, tip.x, tip.y, 2.6 * s, WOOD);
            gloss(tip.x, tip.y, 4. * s, WOOD);
            draw_circle(tip.x + 1.5 * s, tip.y - 1.5 * s, 1. * s, shade(WOOD, 0.7));
        }
        Look::Knight => {
            let d = polar(arm - 1.35, 1.);
            let tip = hand + d * 18. * s;
            stick(hand.x, hand.y, tip.x, tip.y, 1.8 * s, STEEL);
            let g = hand + d * 2.5 * s;
            let n = vec2(-d.y, d.x) * 4. * s;
            stick(g.x - n.x, g.y - n.y, g.x + n.x, g.y + n.y, 1.6 * s, GOLD_C);
        }
        Look::Archer => {
            let (top, mid, bot) = (hand + vec2(-dir * 2. * s, -11. * s), hand + vec2(dir * 2.5 * s, 0.), hand + vec2(-dir * 2. * s, 11. * s));
            stick(top.x, top.y, mid.x, mid.y, 2. * s, WOOD);
            stick(mid.x, mid.y, bot.x, bot.y, 2. * s, WOOD);
            let pull = if attack > 0.15 { 0. } else { 7. * s }; // string drawn back between shots
            let nock = hand + vec2(-dir * pull, 0.);
            draw_line(top.x, top.y, nock.x, nock.y, 1., CREAM);
            draw_line(nock.x, nock.y, bot.x, bot.y, 1., CREAM);
            if pull > 0. {
                stick(nock.x, nock.y, hand.x + dir * 6. * s, hand.y, 1. * s, WOOD);
            }
        }
        Look::Gunner => {
            let (back, front) = (hand + vec2(-dir * 9. * s, 1. * s), hand + vec2(dir * 11. * s, -1. * s));
            stick(back.x, back.y, front.x, front.y, 2.4 * s, rgb(60, 62, 58));
            stick(back.x, back.y, back.x + dir * 4. * s, back.y + 2. * s, 3.5 * s, WOOD);
            if attack > 0.2 {
                let f = front + vec2(dir * 4. * s, 0.);
                draw_circle(f.x, f.y, 5. * s, Color::new(1., 0.85, 0.4, 0.5));
                blob(f.x, f.y, 2.5 * s, rgb(255, 230, 140));
            }
        }
        Look::Riot => {
            let tip = hand + polar(arm - 1.2, 12. * s);
            stick(hand.x, hand.y, tip.x, tip.y, 2.2 * s, rgb(45, 45, 55));
            let sx = x + dir * 11. * s;
            poly(&[vec2(sx - 3. * s, y - 37. * s), vec2(sx + 3. * s, y - 37. * s), vec2(sx + 3. * s, y - 4. * s), vec2(sx - 3. * s, y - 4. * s)], Color::new(0.68, 0.8, 0.9, 1.));
            draw_line(sx, y - 34. * s, sx, y - 8. * s, 1.5 * s, Color::new(1., 1., 1., 0.6));
        }
        Look::Spear => {
            if ready {
                let d = polar(-0.5, 1.);
                let (tail, tip) = (hand - d * 10. * s, hand + d * 14. * s);
                stick(tail.x, tail.y, tip.x, tip.y, 1.4 * s, WOOD);
                let n = vec2(-d.y, d.x) * 2.2 * s;
                draw_triangle(tip + d * 5. * s, tip + n, tip - n, rgb(205, 150, 70));
            }
        }
        Look::Hoplite => {
            let (tail, tip) = (hand - vec2(dir * 12. * s, 0.), hand + vec2(dir * 16. * s, -1. * s));
            stick(tail.x, tail.y, tip.x, tip.y, 1.5 * s, WOOD);
            draw_triangle(tip + vec2(dir * 5. * s, 0.), tip + vec2(0., -2. * s), tip + vec2(0., 2. * s), rgb(205, 150, 70));
            let c = vec2(x + dir * 7. * s, y - 20. * s);
            blob(c.x, c.y, 9. * s, rgb(205, 150, 70));
            draw_circle_lines(c.x, c.y, 6.5 * s, 1.5 * s, shade(rgb(205, 150, 70), 0.75));
            gloss(c.x, c.y, 2.5 * s, rgb(230, 185, 95));
        }
        Look::Musketeer => {
            let (back, front) = (hand + vec2(-dir * 10. * s, 1. * s), hand + vec2(dir * 16. * s, -2. * s));
            stick(back.x, back.y, hand.x + dir * 4. * s, hand.y, 2.8 * s, WOOD);
            stick(hand.x, hand.y - 0.5 * s, front.x, front.y, 1.4 * s, rgb(90, 92, 98));
            if attack > 0.05 {
                let f = front + vec2(dir * 3. * s, 0.);
                for i in 0..3 {
                    let r = (3. + i as f32 * 2.5) * s * (1.4 - k * 0.4);
                    draw_circle(f.x + dir * i as f32 * 4. * s, f.y - i as f32 * 2. * s, r, Color::new(0.85, 0.85, 0.85, 0.5 * k));
                }
                if attack > 0.2 {
                    blob(f.x, f.y, 2.5 * s, rgb(255, 230, 140));
                }
            }
        }
        Look::Swashbuckler => {
            let d = polar(arm - 1.3, 1.);
            let n = vec2(-d.y, d.x) * dir;
            let (mid, tip) = (hand + d * 9. * s + n * 1.5 * s, hand + d * 16. * s + n * 4. * s);
            stick(hand.x, hand.y, mid.x, mid.y, 1.8 * s, STEEL);
            stick(mid.x, mid.y, tip.x, tip.y, 1.5 * s, STEEL);
            draw_circle_lines(hand.x, hand.y, 3. * s, 1.4 * s, GOLD_C);
        }
        Look::Trooper => {
            let (back, front) = (hand + vec2(-dir * 7. * s, 1. * s), hand + vec2(dir * 12. * s, -1. * s));
            stick(back.x, back.y, front.x, front.y, 2.8 * s, rgb(235, 238, 245));
            draw_line(hand.x, hand.y - 0.3 * s, front.x, front.y - 0.3 * s, 1. * s, rgb(80, 220, 240));
            if attack > 0.15 {
                draw_circle(front.x + dir * 3. * s, front.y, 6. * s, Color::new(0.3, 0.9, 1., 0.45));
                blob(front.x + dir * 3. * s, front.y, 2.2 * s, rgb(200, 250, 255));
            }
        }
        Look::CyberKnight => {
            let tip = hand + polar(arm - 1.35, 19. * s);
            draw_line(hand.x, hand.y, tip.x, tip.y, 6. * s, Color::new(0.3, 0.9, 1., 0.3));
            draw_line(hand.x, hand.y, tip.x, tip.y, 2.4 * s, rgb(120, 235, 255));
            draw_line(hand.x, hand.y, tip.x, tip.y, 1. * s, WHITE);
            blob(hand.x, hand.y, 2.4 * s, rgb(60, 62, 75));
        }
        _ => {}
    }
}

fn horse_draw(x: f32, gy: f32, s: f32, dir: f32, c: Color, walk: f32) {
    let p = |dx: f32, dy: f32| vec2(x + dir * dx * s, gy + dy * s);
    let g = (walk * 12.).sin();
    let dark = shade(c, 0.78);
    for (hx, ph, col) in [(-9., g, dark), (8., -g, dark), (-7., -g, c), (10., g, c)] {
        let hip = p(hx, -17.);
        let knee = p(hx + ph * 3., -9.);
        let hoof = vec2(x + dir * (hx + ph * 6.) * s, gy - 1.5 * s);
        stick(hip.x, hip.y, knee.x, knee.y, 2.8 * s, col);
        stick(knee.x, knee.y, hoof.x, hoof.y, 2.4 * s, col);
    }
    stick(p(-13., -22.).x, p(-13., -22.).y, p(-19., -12.).x, p(-19., -12.).y, 2.5 * s, rgb(70, 50, 40));
    poly(&[p(-14., -25.), p(9., -27.), p(14., -21.), p(10., -15.), p(-13., -15.)], c);
    poly(&[p(8., -25.), p(14., -36.), p(18., -36.), p(15., -22.)], c);
    poly(&[p(14., -38.), p(24., -33.), p(23., -29.), p(14., -32.)], c);
    draw_line(p(10., -27.).x, p(10., -27.).y, p(14., -38.).x, p(14., -38.).y, 2.5 * s, rgb(70, 50, 40));
    draw_circle(p(17., -35.).x, p(17., -35.).y, 1.2 * s, INK);
}

fn chariot_cart(x: f32, gy: f32, s: f32, dir: f32, c: Color, walk: f32) {
    let p = |dx: f32, dy: f32| vec2(x + dir * dx * s, gy + dy * s);
    poly(&[p(-10., -22.), p(8., -22.), p(10., -10.), p(-10., -10.)], c);
    draw_line(p(-9., -19.).x, p(-9., -19.).y, p(8., -19.).x, p(8., -19.).y, 1.5 * s, shade(c, 0.7));
    let (wx, wy) = (x, gy - 9. * s);
    blob(wx, wy, 9. * s, shade(c, 0.6));
    draw_circle(wx, wy, 7. * s, WOOD);
    for k in 0..4 {
        let a = walk * 6. * dir + k as f32 * std::f32::consts::FRAC_PI_4;
        draw_line(wx - a.cos() * 7. * s, wy - a.sin() * 7. * s, wx + a.cos() * 7. * s, wy + a.sin() * 7. * s, 1.3 * s, shade(WOOD, 0.6));
    }
    blob(wx, wy, 2. * s, GOLD_C);
}

fn cannon(x: f32, gy: f32, s: f32, dir: f32, c: Color, walk: f32, attack: f32) {
    let p = |dx: f32, dy: f32| vec2(x + dir * dx * s, gy + dy * s);
    let recoil = attack * 14.;
    poly(&[p(-24. - recoil, -10.), p(6. - recoil, -16.), p(10. - recoil, -9.), p(-22. - recoil, -3.)], c);
    let (base, muzzle) = (p(-10. - recoil, -16.), p(26. - recoil, -24.));
    stick(base.x, base.y, muzzle.x, muzzle.y, 7. * s, rgb(60, 60, 68));
    blob(base.x, base.y, 5. * s, rgb(60, 60, 68));
    draw_line(base.x, base.y - 3. * s, muzzle.x, muzzle.y - 3. * s, 1.4 * s, Color::new(1., 1., 1., 0.25));
    let w = p(-6. - recoil, -9.);
    blob(w.x, w.y, 9. * s, shade(c, 0.6));
    draw_circle(w.x, w.y, 7. * s, WOOD);
    for k in 0..4 {
        let a = walk * 5. * dir + k as f32 * std::f32::consts::FRAC_PI_4;
        draw_line(w.x - a.cos() * 7. * s, w.y - a.sin() * 7. * s, w.x + a.cos() * 7. * s, w.y + a.sin() * 7. * s, 1.3 * s, shade(WOOD, 0.6));
    }
    if attack > 0.05 {
        let k = attack / 0.3;
        for i in 0..4 {
            let r = (5. + i as f32 * 3.) * s * (1.5 - k * 0.5);
            draw_circle(muzzle.x + dir * (6. + i as f32 * 5.) * s, muzzle.y - i as f32 * 3. * s, r, Color::new(0.85, 0.85, 0.85, 0.5 * k));
        }
        if attack > 0.2 {
            blob(muzzle.x + dir * 4. * s, muzzle.y, 5. * s, rgb(255, 230, 140));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn mech(x: f32, gy: f32, s: f32, dir: f32, c: Color, walk: f32, attack: f32, enemy: bool) {
    let sw = (walk * 7.).sin();
    let y = gy - sw.abs() * 3. * s;
    let p = |dx: f32, dy: f32| vec2(x + dir * dx * s, y + dy * s);
    let dark = shade(c, 0.7);
    for (side, ph, col) in [(-1., -sw, dark), (1., sw, c)] {
        let hip = p(side * 6., -26.);
        let knee = p(side * 6. + 8. + ph * 4., -14.);
        let foot = vec2(x + dir * (side * 6. + ph * 9.) * s, gy - 3. * s);
        stick(hip.x, hip.y, knee.x, knee.y, 5. * s, col);
        stick(knee.x, knee.y, foot.x, foot.y, 4.5 * s, col);
        poly(&[foot + vec2(-dir * 5. * s, -2. * s), foot + vec2(dir * 8. * s, -2. * s), foot + vec2(dir * 8. * s, 2. * s), foot + vec2(-dir * 5. * s, 2. * s)], shade(col, 0.8));
        blob(knee.x, knee.y, 3. * s, shade(col, 0.85));
    }
    poly(&[p(-16., -50.), p(14., -52.), p(18., -34.), p(-14., -26.)], c);
    draw_line(p(-13., -46.).x, p(-13., -46.).y, p(12., -48.).x, p(12., -48.).y, 2. * s, shade(c, 1.2));
    let glass = if enemy { rgb(240, 80, 80) } else { rgb(90, 215, 240) };
    poly(&[p(2., -48.), p(13., -49.), p(15., -40.), p(4., -40.)], glass);
    stick(p(-8., -52.).x, p(-8., -52.).y, p(-10., -62.).x, p(-10., -62.).y, 1. * s, rgb(150, 150, 160));
    blob(p(-10., -63.).x, p(-10., -63.).y, 1.8 * s, if (walk * 4.) as i32 % 2 == 0 { glass } else { dark });
    let (sh, muzzle) = (p(4., -36.), p(30. - attack * 10., -38.));
    stick(sh.x, sh.y, muzzle.x, muzzle.y, 5. * s, dark);
    blob(sh.x, sh.y, 5. * s, c);
    if attack > 0.15 {
        draw_circle(muzzle.x + dir * 4. * s, muzzle.y, 10. * s, Color::new(glass.r, glass.g, glass.b, 0.4));
        blob(muzzle.x + dir * 4. * s, muzzle.y, 4. * s, mix(glass, WHITE, 0.6));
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

fn dino(x: f32, gy: f32, s: f32, dir: f32, c: Color, walk: f32) {
    let step = (walk * 8.).sin();
    let y = gy - step.abs() * 3. * s;
    let p = |dx: f32, dy: f32| vec2(x + dir * dx * s, y + dy * s);
    let dark = shade(c, 0.78);
    // far legs, tail, body, near legs, neck and head
    for (hx, sw, col) in [(-8., -step, dark), (9., step, dark)] {
        let hip = p(hx, -14.);
        let knee = p(hx + 3. + sw * 4., -7.);
        let foot = vec2(x + dir * (hx + sw * 7.) * s, gy - 2. * s);
        stick(hip.x, hip.y, knee.x, knee.y, 4. * s, col);
        stick(knee.x, knee.y, foot.x, foot.y, 3.4 * s, col);
    }
    poly(&[p(-12., -24.), p(-36., -13.), p(-12., -12.)], c);
    poly(&[p(-14., -26.), p(-4., -33.), p(10., -32.), p(17., -24.), p(13., -13.), p(-12., -11.)], c);
    draw_triangle(p(-10., -27.), p(2., -31.), p(-4., -22.), Color::new(1., 1., 1., 0.15));
    for (dx, dy) in [(-6., -20.), (3., -18.), (-1., -26.)] {
        draw_circle(x + dir * dx * s, y + dy * s, 2.2 * s, dark);
    }
    for i in 0..4 {
        let bx = -10. + i as f32 * 6.;
        tri(p(bx - 2.5, -31.5), p(bx + 2.5, -32.5), p(bx - 0.5, -38.), shade(c, 0.7));
    }
    stick(p(13., -26.).x, p(13., -26.).y, p(18., -36.).x, p(18., -36.).y, 6. * s, c);
    poly(&[p(14., -41.), p(23., -42.), p(30., -38.), p(29., -34.), p(18., -32.)], c);
    poly(&[p(18., -34.), p(28., -34.), p(26., -30.), p(18., -31.)], dark);
    draw_triangle(p(21., -34.), p(23., -34.), p(22., -32.), CREAM);
    draw_triangle(p(25., -34.), p(27., -34.), p(26., -32.), CREAM);
    draw_circle(p(21., -39.).x, p(21., -39.).y, 1.5 * s, INK);
    for (hx, sw) in [(-8., step), (9., -step)] {
        let hip = p(hx, -14.);
        let knee = p(hx + 3. + sw * 4., -7.);
        let foot = vec2(x + dir * (hx + sw * 7.) * s, gy - 2. * s);
        stick(hip.x, hip.y, knee.x, knee.y, 4.4 * s, c);
        stick(knee.x, knee.y, foot.x, foot.y, 3.6 * s, c);
    }
}

fn catapult(x: f32, gy: f32, s: f32, dir: f32, c: Color, attack: f32) {
    let dark = shade(c, 0.65);
    boxy(x - 24. * s, gy - 20. * s, 48. * s, 8. * s, c);
    stick(x - 20. * s, gy - 12. * s, x + 20. * s, gy - 12. * s, 2. * s, dark);
    gloss(x - 16. * s, gy - 8. * s, 7. * s, dark);
    gloss(x + 16. * s, gy - 8. * s, 7. * s, dark);
    for w in [-16., 16.] {
        for a in 0..3 {
            let ang = a as f32 * 1.047;
            draw_line(x + (w - ang.cos() * 6.) * s, gy - 8. * s - ang.sin() * 6. * s, x + (w + ang.cos() * 6.) * s, gy - 8. * s + ang.sin() * 6. * s, 1.2 * s, shade(c, 0.45));
        }
    }
    stick(x - 6. * s, gy - 20. * s, x, gy - 34. * s, 3.5 * s, c);
    stick(x + 6. * s, gy - 20. * s, x, gy - 34. * s, 3.5 * s, c);
    let fired = attack / 0.3;
    let th = 2.8 + (1.2 - 2.8) * fired;
    let tip = vec2(x + dir * th.cos() * 26. * s, gy - 32. * s - th.sin() * 26. * s);
    stick(x, gy - 32. * s, tip.x, tip.y, 3.5 * s, c);
    blob(tip.x, tip.y, 5. * s, dark);
    if fired < 0.2 {
        gloss(tip.x, tip.y - 3. * s, 4. * s, rgb(150, 150, 155));
    }
}

fn tank(x: f32, gy: f32, s: f32, dir: f32, c: Color, attack: f32) {
    let p = |dx: f32, dy: f32| vec2(x + dir * dx * s, gy + dy * s);
    poly(&[p(-30., -16.), p(30., -16.), p(34., -8.), p(28., 0.), p(-28., 0.), p(-34., -8.)], rgb(70, 70, 76));
    for i in 0..6 {
        blob(x - 25. * s + i as f32 * 10. * s, gy - 7. * s, 3. * s, rgb(140, 140, 146));
    }
    poly(&[p(-27., -30.), p(22., -30.), p(28., -16.), p(-28., -16.)], c);
    draw_line(p(-25., -26.).x, p(-25., -26.).y, p(21., -26.).x, p(21., -26.).y, 2. * s, shade(c, 1.18));
    let tip = p(36. - attack * 20., -38.);
    stick(p(4., -36.).x, p(4., -36.).y, tip.x, tip.y, 4.5 * s, c);
    poly(&[p(-12., -30.), p(-8., -42.), p(8., -42.), p(12., -30.)], shade(c, 0.92));
    draw_circle(p(0., -38.).x, p(0., -38.).y, 2. * s, shade(c, 0.6));
    if attack > 0.2 {
        draw_circle(tip.x + dir * 6. * s, tip.y, 9. * s, Color::new(1., 0.85, 0.4, 0.45));
        blob(tip.x + dir * 6. * s, tip.y, 5. * s, rgb(255, 230, 140));
    }
}
