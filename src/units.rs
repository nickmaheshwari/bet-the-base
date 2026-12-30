//! Marching troops (Age of War style) and their goblin mirror images.
use crate::gfx::*;
use crate::fig::Fig;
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
    Artillery,
    // fire troops: hits set goblins burning, and the flames catch their neighbours
    Firestarter, Naphtha, Wizard, FireLancer, Flamethrower, PlasmaTrooper,
    // flyers: pass over the line, bomb what's below, and only ranged attackers can hit them
    Pterodactyl, Griffin, Wyvern, Balloon, Biplane, Jetpack,
    // tanks: huge health and little damage; they hold the line and batter the camp
    Mammoth, Elephant, Ram, WarWagon, Titan,
    Thief, Saboteur, Troll, TrollBoss, BatRider, Warchief, BatteringRam, // goblin-only creatures (never troops)
    HordeRider, // Genghis Khan's summoned mounted archers
}

impl Look {
    pub fn flies(self) -> bool {
        matches!(self, Look::Pterodactyl | Look::Griffin | Look::Wyvern | Look::Balloon | Look::Biplane | Look::Jetpack | Look::BatRider)
    }

    pub fn is_tank(self) -> bool {
        matches!(self, Look::Mammoth | Look::Elephant | Look::Ram | Look::WarWagon | Look::Tank | Look::Titan | Look::Troll)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Shot { Melee, Rock, Arrow, Javelin, Boulder, Bullet, Shell, Laser, Plasma, Fire, Bomb }

#[derive(Clone, Copy)]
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

/// How far every ranged fighter shoots, edge to edge (user request): it stands 3 times as far from its target
/// as two clubs do from each other. They fight with their middles 14 + 6 + 14 = 34 apart, so 102 for a
/// slinger (12) and a club (14).
pub const LONG: f32 = 3. * 34. - 12. - 14.;

/// Fast, lightly armoured cavalry summoned by Horde rather than bought in the shop
pub static HORDE_RIDER: Kind = Kind {
    name: "Khan's Horse Archer", look: Look::HordeRider, shot: Shot::Arrow, cost: 0,
    hp: 220., dmg: 24., range: LONG, cooldown: 0.95, speed: 64., size: 22., color: rgb(65, 95, 125),
};

/// Keep the cavalry relevant in later eras without borrowing siege-unit health or splash damage
pub fn horde_rider_scale(era: usize) -> (f32, f32) {
    let ranged = &KINDS[era][0];
    let base = &KINDS[2][0];
    (KINDS[era][1].hp / KINDS[2][1].hp, (ranged.dmg / ranged.cooldown) / (base.dmg / base.cooldown))
}

/// Each era's six troops, one per role: ranged, melee, cavalry/siege, fire, flyer, tank.
#[rustfmt::skip]
pub static KINDS: [[Kind; 6]; 6] = [
    [
        Kind { name: "Rock Slinger", look: Look::Slinger, shot: Shot::Rock, cost: 15, hp: 55., dmg: 9., range: LONG, cooldown: 1.3, speed: 42., size: 12., color: rgb(160, 120, 80) },
        Kind { name: "Club Caveman", look: Look::Caveman, shot: Shot::Melee, cost: 25, hp: 120., dmg: 18., range: 6., cooldown: 1.0, speed: 46., size: 14., color: rgb(175, 115, 75) },
        Kind { name: "Dino Rider", look: Look::DinoRider, shot: Shot::Melee, cost: 100, hp: 300., dmg: 44., range: 8., cooldown: 1.1, speed: 58., size: 26., color: rgb(125, 165, 95) },
        Kind { name: "Firestarter", look: Look::Firestarter, shot: Shot::Fire, cost: 40, hp: 70., dmg: 8., range: LONG, cooldown: 1.4, speed: 44., size: 12., color: rgb(215, 110, 50) },
        Kind { name: "Pterodactyl Rider", look: Look::Pterodactyl, shot: Shot::Bomb, cost: 70, hp: 90., dmg: 14., range: 22., cooldown: 1.6, speed: 56., size: 16., color: rgb(150, 120, 160) },
        Kind { name: "Woolly Mammoth", look: Look::Mammoth, shot: Shot::Melee, cost: 160, hp: 900., dmg: 14., range: 8., cooldown: 1.5, speed: 26., size: 32., color: rgb(130, 95, 70) },
    ],
    [
        Kind { name: "Spear Thrower", look: Look::Spear, shot: Shot::Javelin, cost: 30, hp: 90., dmg: 15., range: LONG, cooldown: 1.25, speed: 43., size: 12., color: rgb(190, 140, 90) },
        Kind { name: "Hoplite", look: Look::Hoplite, shot: Shot::Melee, cost: 55, hp: 220., dmg: 26., range: 8., cooldown: 1.0, speed: 42., size: 15., color: rgb(170, 60, 55) },
        Kind { name: "Chariot", look: Look::Chariot, shot: Shot::Melee, cost: 260, hp: 480., dmg: 55., range: 10., cooldown: 1.2, speed: 50., size: 30., color: rgb(190, 145, 70) },
        Kind { name: "Naphtha Slinger", look: Look::Naphtha, shot: Shot::Fire, cost: 88, hp: 128., dmg: 15., range: LONG, cooldown: 1.4, speed: 44., size: 12., color: rgb(200, 120, 60) },
        Kind { name: "Griffin Rider", look: Look::Griffin, shot: Shot::Bomb, cost: 154, hp: 165., dmg: 26., range: 22., cooldown: 1.6, speed: 56., size: 16., color: rgb(200, 160, 90) },
        Kind { name: "War Elephant", look: Look::Elephant, shot: Shot::Melee, cost: 352, hp: 1647., dmg: 26., range: 8., cooldown: 1.5, speed: 26., size: 32., color: rgb(150, 150, 160) },
    ],
    [
        Kind { name: "Archer", look: Look::Archer, shot: Shot::Arrow, cost: 60, hp: 140., dmg: 22., range: LONG, cooldown: 1.2, speed: 44., size: 12., color: rgb(105, 140, 95) },
        Kind { name: "Knight", look: Look::Knight, shot: Shot::Melee, cost: 110, hp: 320., dmg: 38., range: 6., cooldown: 1.0, speed: 42., size: 15., color: rgb(115, 125, 165) },
        Kind { name: "Catapult", look: Look::Catapult, shot: Shot::Boulder, cost: 600, hp: 600., dmg: 80., range: LONG, cooldown: 2.8, speed: 26., size: 28., color: rgb(150, 110, 75) },
        Kind { name: "Fire Wizard", look: Look::Wizard, shot: Shot::Fire, cost: 176, hp: 187., dmg: 21., range: LONG, cooldown: 1.4, speed: 44., size: 12., color: rgb(150, 70, 170) },
        Kind { name: "Kite Rider", look: Look::Wyvern, shot: Shot::Bomb, cost: 308, hp: 240., dmg: 37., range: 22., cooldown: 1.6, speed: 56., size: 16., color: rgb(90, 130, 100) },
        Kind { name: "Armoured War Horse", look: Look::Ram, shot: Shot::Melee, cost: 704, hp: 2403., dmg: 37., range: 8., cooldown: 1.5, speed: 26., size: 32., color: rgb(140, 100, 65) },
    ],
    [
        Kind { name: "Musketeer", look: Look::Musketeer, shot: Shot::Bullet, cost: 120, hp: 220., dmg: 40., range: LONG, cooldown: 2.0, speed: 42., size: 12., color: rgb(60, 80, 140) },
        Kind { name: "Swashbuckler", look: Look::Swashbuckler, shot: Shot::Melee, cost: 240, hp: 520., dmg: 50., range: 7., cooldown: 0.9, speed: 46., size: 15., color: rgb(165, 50, 60) },
        Kind { name: "Cannon", look: Look::Cannon, shot: Shot::Shell, cost: 1300, hp: 1100., dmg: 130., range: LONG, cooldown: 2.6, speed: 24., size: 30., color: rgb(130, 95, 60) },
        Kind { name: "Fire Lancer", look: Look::FireLancer, shot: Shot::Fire, cost: 384, hp: 303., dmg: 35., range: LONG, cooldown: 1.4, speed: 44., size: 12., color: rgb(190, 80, 50) },
        Kind { name: "Balloon Bomber", look: Look::Balloon, shot: Shot::Bomb, cost: 672, hp: 390., dmg: 61., range: 22., cooldown: 1.6, speed: 56., size: 16., color: rgb(200, 80, 70) },
        Kind { name: "War Wagon", look: Look::WarWagon, shot: Shot::Melee, cost: 1536, hp: 3897., dmg: 61., range: 8., cooldown: 1.5, speed: 26., size: 32., color: rgb(120, 90, 60) },
    ],
    [
        Kind { name: "Gunner", look: Look::Gunner, shot: Shot::Bullet, cost: 260, hp: 330., dmg: 14., range: LONG, cooldown: 0.35, speed: 48., size: 13., color: rgb(110, 140, 90) },
        Kind { name: "Riot Guard", look: Look::Riot, shot: Shot::Melee, cost: 520, hp: 900., dmg: 60., range: 6., cooldown: 1.0, speed: 40., size: 16., color: rgb(85, 95, 115) },
        Kind { name: "Field Artillery", look: Look::Artillery, shot: Shot::Shell, cost: 2800, hp: 2200., dmg: 160., range: LONG, cooldown: 2.0, speed: 30., size: 34., color: rgb(115, 145, 95) },
        Kind { name: "Flamethrower", look: Look::Flamethrower, shot: Shot::Fire, cost: 832, hp: 525., dmg: 60., range: LONG, cooldown: 1.4, speed: 44., size: 12., color: rgb(120, 110, 80) },
        Kind { name: "Jet Fighter", look: Look::Biplane, shot: Shot::Bomb, cost: 1456, hp: 675., dmg: 105., range: 22., cooldown: 1.6, speed: 56., size: 16., color: rgb(120, 140, 90) },
        Kind { name: "Tank", look: Look::Tank, shot: Shot::Melee, cost: 3328, hp: 6750., dmg: 105., range: 8., cooldown: 1.5, speed: 26., size: 32., color: rgb(115, 145, 95) },
    ],
    [
        Kind { name: "Laser Trooper", look: Look::Trooper, shot: Shot::Laser, cost: 550, hp: 650., dmg: 30., range: LONG, cooldown: 0.3, speed: 50., size: 13., color: rgb(225, 230, 240) },
        Kind { name: "Cyber Knight", look: Look::CyberKnight, shot: Shot::Melee, cost: 1100, hp: 1800., dmg: 120., range: 8., cooldown: 0.8, speed: 48., size: 16., color: rgb(70, 75, 95) },
        Kind { name: "Mech Walker", look: Look::Mech, shot: Shot::Plasma, cost: 6000, hp: 4800., dmg: 320., range: LONG, cooldown: 1.8, speed: 30., size: 34., color: rgb(150, 160, 180) },
        Kind { name: "Plasma Trooper", look: Look::PlasmaTrooper, shot: Shot::Fire, cost: 1760, hp: 1050., dmg: 120., range: LONG, cooldown: 1.4, speed: 44., size: 12., color: rgb(240, 120, 70) },
        Kind { name: "Jetpack Trooper", look: Look::Jetpack, shot: Shot::Bomb, cost: 3080, hp: 1350., dmg: 210., range: 22., cooldown: 1.6, speed: 56., size: 16., color: rgb(200, 205, 220) },
        Kind { name: "Titan Walker", look: Look::Titan, shot: Shot::Melee, cost: 7040, hp: 13500., dmg: 210., range: 8., cooldown: 1.5, speed: 26., size: 32., color: rgb(150, 160, 180) },
    ],
];

/// Special goblins mixed into later waves (stats are Stone Age; `game::spawn_enemy` scales them by era).
/// Thieves can't be hit by towers. Saboteurs knock nearby towers out for a few seconds.
/// Base stats for legends walking the road (their health and damage are set from the current era when sent).
pub static LEGEND: Kind = Kind { name: "Legend", look: Look::Knight, shot: Shot::Melee, cost: 0, hp: 1., dmg: 1., range: 10., cooldown: 0.9, speed: 46., size: 15., color: rgb(240, 190, 50) };
pub static BOMB_LEGEND: Kind = Kind { name: "Bomb Legend", look: Look::Knight, shot: Shot::Bomb, cost: 0, hp: 1., dmg: 1., range: LONG, cooldown: 1.35, speed: 46., size: 15., color: rgb(240, 190, 50) };
pub static THIEF: Kind = Kind { name: "Thief", look: Look::Thief, shot: Shot::Melee, cost: 0, hp: 70., dmg: 8., range: 6., cooldown: 0.8, speed: 58., size: 12., color: rgb(55, 50, 70) };
pub static TROLL: Kind = Kind { name: "Troll", look: Look::Troll, shot: Shot::Melee, cost: 0, hp: 420., dmg: 16., range: 8., cooldown: 1.4, speed: 24., size: 26., color: rgb(110, 130, 95) };
/// The armoured Troll that leads boss waves from wave 20 (same stats as a Troll; bosses get their own multiplier).
pub static TROLL_BOSS: Kind = Kind { name: "Troll Boss", look: Look::TrollBoss, ..TROLL };
pub static BAT_RIDER: Kind = Kind { name: "Bat Rider", look: Look::BatRider, shot: Shot::Bomb, cost: 0, hp: 70., dmg: 10., range: 20., cooldown: 1.2, speed: 62., size: 14., color: rgb(80, 60, 90) };
pub static WARCHIEF: Kind = Kind { name: "Warchief", look: Look::Warchief, shot: Shot::Melee, cost: 0, hp: 420., dmg: 26., range: 8., cooldown: 1.0, speed: 40., size: 18., color: rgb(170, 50, 45) };
pub static SABOTEUR: Kind = Kind { name: "Saboteur", look: Look::Saboteur, shot: Shot::Melee, cost: 0, hp: 90., dmg: 10., range: 6., cooldown: 1.0, speed: 40., size: 13., color: rgb(150, 95, 50) };
/// Slow and tough; it hits the casino door `RAM_HIT` times as hard as other goblins.
pub static BATTERING_RAM: Kind = Kind { name: "Battering Ram", look: Look::BatteringRam, shot: Shot::Melee, cost: 0, hp: 900., dmg: 30., range: 8., cooldown: 1.6, speed: 22., size: 28., color: rgb(120, 85, 55) };

const WOOD: Color = rgb(140, 100, 65);
const STEEL: Color = rgb(205, 210, 222);

#[derive(Clone, Copy, PartialEq)]
pub enum Hat { Visor, TopHat } // only the code-drawn tower characters use `person` now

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
/// Units without painted art are drawn as round sticker figures (`fig_unit`).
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
    // no art yet: borrow a related troop's painted strip and add the telltale extra (tanks draw bigger)
    if let Some((proxy, extra)) = stand_in(k.look) {
        let big = if k.look.is_tank() { 1.3 } else { 1. };
        if sprites::draw(proxy, x, gy + 2. * s, 56. * s * big, enemy, left, pose) {
            let mut f = Fig::new(x, gy, dir, s * big);
            add_extra(&mut f, extra, walk * 60.);
            f.draw(if flash { 1. } else { 0. }, 1., false);
            return;
        }
    }
    let x = if k.shot == Shot::Melee { x + dir * attack * 25. * s } else { x };
    let mut f = Fig::new(x, gy, dir, s);
    fig_unit(&mut f, k, enemy, walk * 60., (attack / 0.3).clamp(0., 1.), windup);
    f.draw(if flash { 1. } else { 0. }, 1., false);
}

/// The fallen version of a unit without painted art: it tips over and fades (`t` = seconds since death).
pub fn draw_fallen(k: &Kind, x: f32, gy: f32, s: f32, enemy: bool, left: bool, t: f32) {
    let tip = (t / 0.3).min(1.) * std::f32::consts::FRAC_PI_2;
    let fade = (1. - (t - 0.6) / 0.5).clamp(0., 1.);
    let mut f = Fig::new(x, gy, if left { -1. } else { 1. }, s).tipped(tip);
    fig_unit(&mut f, k, enemy, 0., 0., false);
    f.draw(0., fade, false);
}

const SKIN: Color = rgb(232, 168, 120);
const GOBLIN_SKIN: Color = rgb(140, 185, 90);
const BRONZE: Color = rgb(193, 127, 58);
const GUNMETAL: Color = rgb(93, 88, 100);
const SUIT: Color = rgb(233, 237, 242);
const FUR: Color = rgb(156, 90, 53);
const STONE: Color = rgb(150, 145, 140);

fn legs(f: &mut Fig, walk: f32, c: Color) {
    legs_at(f, 0., walk, c);
}

fn legs_at(f: &mut Fig, x: f32, walk: f32, c: Color) {
    let a = (walk * 0.16).sin() * 7.;
    f.cap((x - 4., 16.), (x - 4. + a, 3.), 3.6, c);
    f.cap((x + 4., 16.), (x + 4. - a, 3.), 3.6, c);
}

/// Head with an eye; goblins get pointy ears and a long nose. `(x, y)` is the head's centre.
fn head(f: &mut Fig, x: f32, y: f32, goblin: bool) {
    let skin = if goblin { GOBLIN_SKIN } else { SKIN };
    if goblin {
        f.poly(&[(x - 5., y + 4.), (x - 17., y + 9.), (x - 6., y - 3.)], skin);
    }
    f.dot(x, y, 9.5, skin);
    if goblin {
        f.cap((x + 7., y - 1.), (x + 13., y - 4.), 2.6, skin);
    }
    f.cap((x + 5.5, y - 1.), (x + 5.5, y + 1.4), 1.3, INK);
}

/// A plain body: legs, torso, head. Returns the sleeve colour for the arm.
fn body(f: &mut Fig, walk: f32, cloth: Color, pants: Color, goblin: bool) {
    legs(f, walk, pants);
    f.cap((0., 18.), (0., 28.), 8.5, cloth);
    head(f, 2., 43., goblin);
}

fn arm(f: &mut Fig, hand: (f32, f32), c: Color) {
    f.cap((1., 28.), hand, 3.3, c);
}

fn wheels(f: &mut Fig, at: &[f32], r: f32, walk: f32) {
    for &x in at {
        f.dot(x, r, r, rgb(120, 85, 55));
        let (c, s) = ((walk * 0.12).cos() * r * 0.7, (walk * 0.12).sin() * r * 0.7);
        f.cap((x - c, r - s), (x + c, r + s), 1.2, INK);
        f.dot(x, r, r * 0.3, STEEL);
    }
}

/// Builds the figure for `k`. `walk` grows while walking; `swing` runs 1 -> 0 right after an attack.
/// Stand-in for the new roles until they have art: (the figure to borrow, what to add on top).
fn stand_in(look: Look) -> Option<(Look, Extra)> {
    use Look::*;
    Some(match look {
        Firestarter => (Slinger, Extra::Flame),
        Naphtha => (Spear, Extra::Flame),
        Wizard => (Archer, Extra::Flame),
        FireLancer => (Musketeer, Extra::Flame),
        Flamethrower => (Gunner, Extra::Flame),
        PlasmaTrooper => (Trooper, Extra::Flame),
        Pterodactyl => (Slinger, Extra::Wings),
        Griffin => (Spear, Extra::Wings),
        Wyvern => (Knight, Extra::Wings),
        Balloon => (Musketeer, Extra::Balloon),
        Biplane => (Gunner, Extra::Wings),
        Jetpack => (Trooper, Extra::Jet),
        Mammoth | Elephant => (DinoRider, Extra::Tusks),
        Ram => (Catapult, Extra::None),
        WarWagon | Artillery => (Cannon, Extra::None),
        Titan => (Mech, Extra::None),
        Troll => (Caveman, Extra::None),
        BatRider => (Slinger, Extra::BatWings),
        Warchief => (Knight, Extra::Banner),
        BatteringRam => (Catapult, Extra::None),
        _ => return None,
    })
}

/// Draws a stand-in's telltale extra (flame, wings, balloon, jetpack or tusks) on its borrowed figure.
fn add_extra(f: &mut Fig, extra: Extra, walk: f32) {
    let flap = (walk * 0.3).sin() * 6.;
    match extra {
        Extra::Flame => {
            f.dot(16., 30., 5.5, rgb(255, 140, 40));
            f.dot(17., 33., 3., rgb(255, 230, 120));
        }
        Extra::Wings => {
            f.poly(&[(-4., 30.), (-30., 44. + flap), (-18., 30.)], rgb(150, 120, 160));
            f.poly(&[(-2., 32.), (-24., 52. + flap), (-12., 34.)], rgb(180, 150, 190));
        }
        Extra::Balloon => {
            f.cap((-8., 62.), (0., 56.), 1., INK);
            f.cap((8., 62.), (0., 56.), 1., INK);
            f.dot(0., 74., 15., rgb(220, 80, 70));
            f.dot(-5., 79., 5., rgb(250, 140, 120));
        }
        Extra::Jet => {
            f.cap((-8., 18.), (-8., 30.), 4., GUNMETAL);
            f.dot(-8., 12. + flap * 0.3, 4., rgb(255, 170, 60));
        }
        Extra::Tusks => {
            f.cap((22., 14.), (30., 22.), 2.5, CREAM);
            f.cap((26., 12.), (34., 18.), 2., CREAM);
        }
        Extra::BatWings => {
            f.poly(&[(-4., 32.), (-34., 50. + flap), (-26., 40.), (-20., 46. + flap), (-12., 34.)], rgb(60, 45, 70));
            f.poly(&[(4., 32.), (30., 48. - flap), (22., 40.), (16., 45. - flap), (10., 34.)], rgb(80, 60, 90));
        }
        Extra::Banner => {
            f.cap((-12., 0.), (-12., 70.), 1.5, rgb(110, 80, 55));
            f.poly(&[(-12., 70.), (8., 64.), (-12., 56.)], rgb(200, 45, 40));
            f.dot(-12., 72., 2.5, rgb(240, 190, 50));
        }
        Extra::None => {}
    }
}

#[derive(Clone, Copy)]
enum Extra { None, Flame, Wings, Balloon, Jet, Tusks, BatWings, Banner }

fn fig_unit(f: &mut Fig, k: &Kind, goblin: bool, walk: f32, swing: f32, windup: bool) {
    if let Some((proxy, extra)) = stand_in(k.look) {
        fig_unit(f, &Kind { look: proxy, ..*k }, goblin, walk, swing, windup);
        add_extra(f, extra, walk);
        return;
    }
    let cloth = if goblin { Color::new(k.color.r * 0.75 + 0.2, k.color.g * 0.5, k.color.b * 0.45, 1.) } else { k.color };
    let dark = mix(cloth, INK, 0.3);
    let skin = if goblin { GOBLIN_SKIN } else { SKIN };
    let hit = if swing > 0. { (1. - (swing - 0.5).abs() * 2.).max(0.) } else { 0. }; // thrust 0 -> 1 -> 0
    let raise = if windup { 1. } else { 0. };
    match k.look {
        Look::Slinger | Look::Caveman => {
            legs(f, walk, skin);
            f.poly(&[(-9., 13.), (9., 13.), (7., 29.), (-7., 29.)], FUR);
            head(f, 2., 43., goblin);
            f.cap((-6., 50.), (7., 51.), 4., rgb(90, 55, 35)); // shaggy hair
            if k.look == Look::Slinger {
                let a = walk * 0.2 + swing * 6.;
                let hand = (8., 38. + raise * 6.);
                arm(f, hand, skin);
                f.dot(hand.0 + a.cos() * 7., hand.1 + 6. + a.sin() * 3., 2.6, STONE);
            } else {
                let t = 1.4 - 2. * hit - raise * 0.8;
                let hand = (4. + 12. * t.cos(), 28. + 12. * t.sin());
                f.cap(hand, (hand.0 + 16. * (t + 0.5).cos(), hand.1 + 16. * (t + 0.5).sin()), 3.6, WOOD);
                arm(f, hand, skin);
            }
        }
        Look::DinoRider => {
            let g = (walk * 0.13).sin() * 8.;
            for (dx, d) in [(-10., g), (10., -g)] {
                f.cap((dx, 22.), (dx + d, 3.), 4.5, mix(cloth, INK, 0.15));
            }
            f.cap((-30., 30.), (-14., 26.), 5., cloth); // tail
            f.cap((-14., 26.), (14., 28.), 13., cloth);
            f.cap((16., 34.), (26., 46.), 7., cloth);
            f.cap((24., 48.), (36., 46.), 6., cloth);
            f.cap((32., 44.), (34., 44.), 1.3, INK);
            // rider
            f.cap((-2., 40.), (-1., 50.), 7., FUR);
            head(f, 0., 63., goblin);
            let t = 1.3 - 2. * hit;
            let hand = (4. + 10. * t.cos(), 50. + 10. * t.sin());
            f.cap(hand, (hand.0 + 14. * (t + 0.5).cos(), hand.1 + 14. * (t + 0.5).sin()), 3.2, WOOD);
            f.cap((0., 50.), hand, 3., skin);
        }
        Look::Spear => {
            body(f, walk, CREAM, skin, goblin);
            f.cap((-7., 20.), (7., 20.), 1.8, cloth);
            f.cap((-6., 48.), (9., 48.), 1.8, BRONZE);
            let ready = swing < 0.3;
            if ready {
                let up = 4. + raise * 6.;
                f.cap((-16., 40. + up), (24., 46. + up), 1.5, WOOD);
                f.poly(&[(23., 49.5 + up), (32., 47.5 + up), (24., 43. + up)], BRONZE);
                arm(f, (-2., 44. + up), skin);
            } else {
                arm(f, (16., 34.), skin);
            }
        }
        Look::Hoplite => {
            legs(f, walk, BRONZE);
            f.poly(&[(-9., 12.), (9., 12.), (7., 24.), (-7., 24.)], cloth);
            f.cap((0., 23.), (0., 29.), 8.5, BRONZE);
            head(f, 2., 43., goblin);
            f.poly(&[(-7., 36.), (-7., 48.), (2., 54.), (11., 50.), (13., 45.5), (1., 45.5), (-1., 37.)], BRONZE);
            f.cap((8., 56.), (-4., 57.), 2.8, cloth);
            f.cap((-4., 57.), (-10., 47.), 2.8, cloth);
            let x = hit * 10. - raise * 4.;
            f.cap((-10. + x, 27.), (30. + x, 33.), 1.6, WOOD);
            f.poly(&[(29. + x, 36.), (39. + x, 34.), (30. + x, 29.)], BRONZE);
            f.dot(9., 22., 11., BRONZE);
            f.dot(9., 22., 7.5, cloth);
            f.dot(9., 22., 2.8, GOLD_C);
        }
        Look::Chariot => {
            // horse in front, cart and driver behind
            let coat = if goblin { rgb(110, 95, 85) } else { rgb(150, 105, 70) };
            let x = 14.;
            let g = (walk * 0.13).sin() * 9.;
            for (dx, d) in [(-14., g), (-9., -g), (9., -g), (14., g)] {
                f.cap((x + dx, 22.), (x + dx + d, 4.), 3.4, mix(coat, INK, 0.15));
            }
            f.cap((x - 13., 32.), (x + 12., 33.), 11., coat);
            f.cap((x + 15., 37.), (x + 24., 54.), 6., coat);
            f.cap((x + 24., 56.), (x + 34., 50.), 4.6, coat);
            f.cap((x + 14., 46.), (x + 20., 62.), 2.5, INK);
            f.cap((x + 28., 56.), (x + 28., 57.), 1.2, INK);
            f.cap((-14., 26.), (2., 30.), 1.8, WOOD);
            wheels(f, &[-22.], 12., walk);
            f.poly(&[(-34., 20.), (-10., 20.), (-12., 36.), (-32., 36.)], cloth);
            f.cap((-22., 38.), (-22., 46.), 6.5, BRONZE);
            head(f, -20., 58., goblin);
            f.cap((-27., 63.), (-14., 64.), 2.5, BRONZE);
            let t = 0.5 - 0.6 * hit;
            f.cap((-22., 46.), (-22. + 14. * t.cos(), 46. + 14. * t.sin()), 2.8, skin);
            f.cap((-30. + 14. * t.cos(), 40. + 10. * t.sin()), (-4. + 30. * t.cos(), 46. + 16. * t.sin()), 1.4, WOOD);
        }
        Look::Archer => {
            body(f, walk, cloth, dark, goblin);
            f.poly(&[(-10., 38.), (-9., 50.), (1., 55.), (10., 50.), (11., 44.), (-3., 46.), (-4., 37.)], mix(cloth, INK, 0.15));
            f.cap((-9., 22.), (-12., 38.), 3., WOOD); // quiver
            let pull = if swing > 0.4 { 0. } else { 6. };
            let (bx, by) = (16., 34.);
            f.cap((bx, by - 13.), (bx + 5., by), 1.6, WOOD);
            f.cap((bx + 5., by), (bx, by + 13.), 1.6, WOOD);
            f.cap((bx - 1., by - 12.), (bx - pull, by), 0.6, CREAM);
            f.cap((bx - pull, by), (bx - 1., by + 12.), 0.6, CREAM);
            arm(f, (bx, by), cloth);
        }
        Look::Knight => {
            legs(f, walk, STEEL);
            f.cap((0., 18.), (0., 28.), 9., STEEL);
            f.cap((-6., 21.), (7., 21.), 2., cloth);
            f.dot(2., 44., 11., STEEL);
            f.cap((4., 43.), (11., 43.), 1.6, INK); // visor slit
            if goblin {
                f.poly(&[(-6., 47.), (-17., 53.), (-7., 40.)], GOBLIN_SKIN);
            }
            let t = 1.5 - 2.2 * hit + raise * 0.8;
            let hand = (4. + 12. * t.cos(), 28. + 12. * t.sin());
            f.cap(hand, (hand.0 + 22. * t.cos(), hand.1 + 22. * t.sin()), 2.2, STEEL);
            f.cap((hand.0 + 3. * (t + 1.57).cos(), hand.1 + 3. * (t + 1.57).sin()), (hand.0 - 3. * (t + 1.57).cos(), hand.1 - 3. * (t + 1.57).sin()), 1.6, GOLD_C);
            arm(f, hand, STEEL);
            f.poly(&[(4., 32.), (16., 32.), (16., 18.), (10., 10.), (4., 18.)], cloth);
            f.cap((10., 30.), (10., 14.), 1.6, GOLD_C);
        }
        Look::Catapult => {
            wheels(f, &[-16., 16.], 8., walk);
            f.cap((-24., 14.), (24., 14.), 4., WOOD);
            f.poly(&[(-6., 14.), (6., 14.), (2., 36.), (-2., 36.)], WOOD);
            let a = 2.4 - 1.6 * hit - raise * 0.4; // arm angle from the pivot
            let end = (2. + 30. * a.cos(), 34. + 30. * a.sin());
            f.cap((2., 34.), end, 2.4, WOOD);
            f.dot(end.0, end.1, 5., GUNMETAL);
            if swing < 0.4 {
                f.dot(end.0, end.1 + 3., 4., STONE);
            }
        }
        Look::Musketeer | Look::Swashbuckler => {
            let coat = if k.look == Look::Musketeer { cloth } else { mix(cloth, WHITE, 0.25) };
            body(f, walk, coat, rgb(225, 220, 205), goblin);
            if k.look == Look::Musketeer {
                // tricorn
                f.poly(&[(-11., 47.), (14., 47.), (10., 55.), (2., 52.), (-7., 55.)], INK);
                let kick = -5. * swing;
                f.cap((-6. + kick, 29.), (6. + kick, 33.), 3., WOOD);
                f.cap((6. + kick, 33.), (24. + kick, 35.), 2.2, WOOD);
                f.cap((10. + kick, 35.5), (36. + kick, 37.5), 1.4, STEEL);
                arm(f, (12. + kick, 32.), coat);
                if swing > 0.7 {
                    f.dot(39. + kick, 37.5, 3.5, rgb(255, 230, 140));
                }
            } else {
                f.cap((-8., 50.), (8., 51.), 3.8, RED_C); // bandana
                f.cap((-8., 50.), (-13., 44.), 1.6, RED_C);
                let x = 14. + hit * 9. - raise * 4.;
                f.cap((x, 25.), (x + 9., 32.), 1.7, STEEL);
                f.cap((x + 9., 32.), (x + 14., 41.), 1.5, STEEL);
                f.dot(x, 25., 2.8, GOLD_C);
                arm(f, (x, 25.), coat);
            }
        }
        Look::Cannon => {
            let kick = -6. * swing;
            f.cap((-14. + kick, 18.), (26. + kick, 26.), 6.5, GUNMETAL);
            f.cap((26. + kick, 26.), (29. + kick, 26.5), 7.5, GUNMETAL);
            wheels(f, &[0.], 11., walk);
            if swing > 0.6 {
                f.dot(36. + kick, 25., 5., rgb(255, 210, 120));
            }
            // a small gunner standing behind it
            legs_at(f, -30., walk, rgb(225, 220, 205));
            f.cap((-30., 18.), (-30., 27.), 7.5, cloth);
            head(f, -28., 41., goblin);
            f.poly(&[(-38., 45.), (-17., 45.), (-20., 52.), (-28., 50.), (-35., 52.)], INK);
            f.cap((-29., 26.), (-18., 21.), 2.8, cloth);
        }
        Look::Gunner => {
            let drab = mix(rgb(107, 115, 69), cloth, 0.35);
            body(f, walk, drab, mix(drab, INK, 0.3), goblin);
            f.poly(&[(-9., 44.), (-7., 52.), (2., 56.), (11., 52.), (13., 44.)], drab);
            f.cap((-8., 45.), (13., 45.), 1.4, cloth);
            let k = -4. * swing;
            f.cap((-6. + k, 30.), (6. + k, 33.), 3., WOOD);
            f.cap((6. + k, 33.), (32. + k, 34.), 1.7, GUNMETAL);
            arm(f, (11. + k, 31.), drab);
            if swing > 0.6 {
                f.dot(35. + k, 34., 3.5, rgb(255, 230, 140));
            }
        }
        Look::Riot => {
            body(f, walk, rgb(70, 78, 95), rgb(50, 55, 68), goblin);
            f.dot(2., 45., 10.5, rgb(60, 66, 80));
            f.cap((5., 43.), (12., 43.), 4., rgb(160, 200, 225)); // visor
            let t = 1.3 - 2. * hit;
            let hand = (4. + 11. * t.cos(), 28. + 11. * t.sin());
            f.cap(hand, (hand.0 + 12. * (t + 0.6).cos(), hand.1 + 12. * (t + 0.6).sin()), 2., INK);
            arm(f, hand, rgb(70, 78, 95));
            f.cap((14., 8.), (14., 40.), 6., rgb(170, 205, 230)); // tall shield
            f.cap((14., 12.), (14., 36.), 1.2, WHITE);
        }
        Look::Tank => {
            let drab = mix(rgb(107, 115, 69), cloth, 0.35);
            let k = -8. * swing;
            f.cap((-26., 10.), (26., 10.), 10., rgb(74, 70, 80));
            for i in 0..4 {
                let x = -22. + i as f32 * 15.;
                f.dot(x, 10., 5.5, STEEL);
                let a = walk * 0.12 + i as f32;
                f.dot(x + 3. * a.cos(), 10. + 3. * a.sin(), 1.4, INK);
            }
            f.poly(&[(-33., 18.), (35., 18.), (28., 33.), (-30., 33.)], drab);
            f.cap((8. + k, 42.), (48. + k, 45.), 3.4, mix(drab, INK, 0.25));
            f.poly(&[(-16., 32.), (16., 32.), (12., 50.), (-12., 50.)], drab);
            f.dot(-2., 41., 5., cloth);
            if swing > 0.8 {
                f.dot(52. + k, 45., 6., rgb(255, 210, 120));
            }
        }
        Look::Trooper | Look::CyberKnight => {
            legs(f, walk, SUIT);
            f.cap((-9., 20.), (-9., 31.), 4.5, GUNMETAL); // jet pack
            f.cap((0., 20.), (0., 29.), 9., SUIT);
            f.cap((-5., 22.), (6., 22.), 2., cloth);
            f.dot(1., 44., 12., SUIT);
            f.cap((3., 43.5), (8., 43.5), 6., if goblin { rgb(60, 110, 50) } else { rgb(38, 48, 74) });
            f.cap((4., 46.5), (8., 46.5), 1.3, mix(cloth, WHITE, 0.4));
            f.cap((-4., 56.), (-6., 63.), 1., STEEL);
            f.dot(-6., 64., 2., cloth);
            let glow = rgb(120, 235, 255);
            if k.look == Look::Trooper {
                let kick = -4. * swing;
                f.cap((-4. + kick, 30.), (18. + kick, 32.), 3.6, GUNMETAL);
                f.cap((18. + kick, 32.), (28. + kick, 33.), 1.8, glow);
                arm(f, (10. + kick, 30.), SUIT);
                if swing > 0.6 {
                    f.dot(31. + kick, 33., 4., glow);
                }
            } else {
                let t = 0.8 - 1.4 * hit + raise * 0.8; // energy sword held forward, raised before a strike
                let hand = (4. + 12. * t.cos(), 28. + 12. * t.sin());
                f.cap(hand, (hand.0 + 4. * t.cos(), hand.1 + 4. * t.sin()), 3., GUNMETAL);
                f.cap((hand.0 + 6. * t.cos(), hand.1 + 6. * t.sin()), (hand.0 + 27. * t.cos(), hand.1 + 27. * t.sin()), 2.5, glow);
                arm(f, hand, SUIT);
            }
        }
        Look::Mech => {
            let g = (walk * 0.12).sin() * 6.;
            for (dx, d) in [(-10., g), (10., -g)] {
                f.cap((dx, 30.), (dx + d, 4.), 5., GUNMETAL);
                f.cap((dx + d - 4., 3.), (dx + d + 6., 3.), 3., GUNMETAL);
            }
            f.poly(&[(-20., 28.), (20., 28.), (18., 56.), (-18., 56.)], cloth);
            f.dot(6., 50., 7., rgb(140, 210, 240)); // cockpit
            let kick = -6. * swing;
            f.cap((10. + kick, 40.), (42. + kick, 42.), 5., GUNMETAL);
            f.cap((42. + kick, 42.), (46. + kick, 42.), 6., mix(cloth, WHITE, 0.4));
            if swing > 0.6 {
                f.dot(52. + kick, 42., 6., rgb(150, 240, 255));
            }
        }
        Look::Thief => {
            let robe = rgb(55, 50, 70);
            f.dot(-10., 30., 8., rgb(150, 120, 80)); // loot sack
            f.cap((-13., 37.), (-7., 38.), 1.5, INK);
            f.dot(-8., 37., 2.6, GOLD_C);
            body(f, walk, robe, rgb(40, 38, 50), goblin);
            f.poly(&[(-11., 38.), (-10., 51.), (1., 56.), (11., 51.), (12., 45.), (-3., 47.), (-4., 37.)], mix(robe, INK, 0.2));
            f.cap((1., 43.), (11., 43.), 2.4, INK); // bandit mask
            let t = 1.2 - 1.8 * hit;
            let hand = (4. + 12. * t.cos(), 28. + 12. * t.sin());
            f.cap(hand, (hand.0 + 9. * t.cos(), hand.1 + 9. * t.sin()), 1.6, STEEL);
            arm(f, hand, robe);
        }
        Look::Saboteur => {
            body(f, walk, cloth, dark, goblin);
            f.cap((-6., 46.), (10., 46.), 2., rgb(90, 70, 50)); // goggle strap
            f.dot(7., 45., 3.4, rgb(140, 210, 230));
            let up = 6. * raise + 4. * swing;
            let b = (10., 40. + up);
            arm(f, (b.0 - 2., b.1 - 4.), cloth);
            f.dot(b.0, b.1, 6., rgb(45, 42, 50));
            f.cap((b.0 + 3., b.1 + 5.), (b.0 + 6., b.1 + 9.), 1.2, rgb(140, 110, 80));
            f.dot(b.0 + 7., b.1 + 10., 2.4, rgb(255, 200, 80));
        }
        _ => {} // the new roles draw through `stand_in`
    }
}

