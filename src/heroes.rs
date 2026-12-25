//! Heroes: figures from history (ported from the collaborator's BetTheBase: roster, bonuses, powers and drawings).
//! Every hero starts locked in the Heroes tab; a full heat bar or three stars on the slots unlocks one.
//! One hero at a time stands beside the road: it shoots (even at Thieves), gives a bonus just by being there,
//! and has a power on a cooldown. Unlocking a hero you already have levels yours up.
use crate::fig::Fig;
use crate::gfx::shadow;
use macroquad::prelude::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum HeroKind { Otzi, Gilgamesh, Ramesses, Leonidas, Joan, Leonardo, Lincoln, Napoleon, Turing, Roosevelt, Armstrong }

/// In the order of the ages they come from (Bronze Age first).
pub const HEROES: [HeroKind; 11] = [
    HeroKind::Otzi, HeroKind::Gilgamesh, HeroKind::Ramesses, HeroKind::Leonidas, HeroKind::Joan, HeroKind::Leonardo,
    HeroKind::Lincoln, HeroKind::Napoleon, HeroKind::Turing, HeroKind::Roosevelt, HeroKind::Armstrong,
];
pub const RANGE: f32 = 150.;
pub const POWER_CD: f32 = 40.;
const WARM_UP: f32 = 6.;

pub struct About { pub name: &'static str, pub who: &'static str, pub bonus: &'static str, pub power: &'static str, pub age: usize }

impl HeroKind {
    pub fn about(self) -> About {
        let (name, who, bonus, power, age) = match self {
            HeroKind::Otzi => ("Otzi", "the Iceman of the Alps", "Towers hit 15% harder", "Ice Age: freezes every goblin", 1),
            HeroKind::Gilgamesh => ("Gilgamesh", "the king of Uruk", "Troops have 20% more health", "Walls of Uruk: heals your casino, which can't be hurt for 10s", 1),
            HeroKind::Ramesses => ("Ramesses II", "the great pharaoh", "30% more gold for clearing waves", "Sandstorm: hurts and slows every goblin", 1),
            HeroKind::Leonidas => ("Leonidas", "the king of Sparta", "Melee troops hit 30% harder", "Last Stand: no troop can fall for 6s", 1),
            HeroKind::Joan => ("Joan of Arc", "the Maid of Orleans", "Troops hit 20% harder", "Miracle: heals all troops, who hit 50% harder for 8s", 2),
            HeroKind::Leonardo => ("Da Vinci", "the Renaissance master", "Towers and upgrades cost 15% less", "War Machines: towers fire 2.5x as fast for 7s", 2),
            HeroKind::Lincoln => ("Lincoln", "the 16th US president", "Troops train 30% faster", "Call to Arms: free volunteers march out", 3),
            HeroKind::Napoleon => ("Napoleon", "the emperor of the French", "Ranged troops hit 25% harder", "Grand Battery: cannonballs rain on the goblins", 3),
            HeroKind::Turing => ("Alan Turing", "the codebreaker", "Goblins walk 10% slower", "Code Cracked: every goblin walks backwards for 3.5s", 4),
            HeroKind::Roosevelt => ("Teddy Roosevelt", "the Rough Rider", "Troops walk 25% faster", "Charge!: troops run and strike twice as fast for 7s", 4),
            HeroKind::Armstrong => ("Armstrong", "the first on the Moon", "Towers fire 20% faster", "Giant Leap: a rocket hits every goblin", 5),
        };
        About { name, who, bonus, power, age }
    }

    /// How long a timed power lasts, in seconds (0 for instant ones).
    pub fn lasts(self) -> f32 {
        match self {
            HeroKind::Otzi => 4.,
            HeroKind::Gilgamesh => 10.,
            HeroKind::Ramesses => 5.,
            HeroKind::Leonidas => 6.,
            HeroKind::Joan => 8.,
            HeroKind::Leonardo | HeroKind::Roosevelt => 7.,
            HeroKind::Turing => 3.5,
            _ => 0.,
        }
    }
}

pub struct Hero { pub kind: HeroKind, pub pos: Vec2, pub cd: f32, pub anim: f32, pub aim: f32, pub power_cd: f32 }

impl Hero {
    pub fn new(kind: HeroKind, pos: Vec2) -> Self {
        Hero { kind, pos, cd: 0., anim: 0., aim: 0., power_cd: WARM_UP }
    }
    /// Shot damage: grows with level and partly keeps pace with goblin health, so a hero alone can't hold the road.
    pub fn dmg(level: u32, hp_scale: f32) -> f32 {
        12. * 1.1f32.powi(level as i32 - 1) * hp_scale.powf(0.55)
    }
    pub fn power_ready(&self) -> bool {
        self.power_cd <= 0.
    }
    /// Where the power button floats.
    pub fn button(&self) -> Rect {
        Rect::new(self.pos.x - 36., self.pos.y - 96., 72., 22.)
    }
}

/// How strong powers are at `level`, compared with level 1.
pub fn strength(level: u32) -> f32 {
    1.14f32.powi(level as i32 - 1)
}

/// A gold pad with the hero standing on it, facing `dir`. `act` runs 1 -> 0 after each shot.
pub fn draw(kind: HeroKind, pos: Vec2, dir: f32, act: f32, s: f32, silhouette: bool) {
    if !silhouette {
        shadow(pos.x + 2., pos.y + 6. * s, 20. * s, 7. * s);
    }
    let mut pad = Fig::new(pos.x, pos.y, 1., s);
    pad.cap((-14., 0.), (14., 0.), 5., GOLD);
    pad.draw(0., 1., false);
    let mut f = Fig::new(pos.x, pos.y + 1., dir, s * 0.85);
    figure(&mut f, kind, rgb(0x2a9d9a), act);
    if silhouette {
        f.silhouette();
    } else {
        f.draw(0., 1., false);
    }
}

const fn rgb(h: u32) -> Color {
    Color::new(((h >> 16) & 255) as f32 / 255., ((h >> 8) & 255) as f32 / 255., (h & 255) as f32 / 255., 1.)
}
const INK: Color = rgb(0x2a1218);
const CREAM: Color = rgb(0xfbeccb);
const GOLD: Color = rgb(0xf4b833);
const SKIN: Color = rgb(0xe8a878);
const HAIR: Color = rgb(0x5b3320);
const WOOD: Color = rgb(0x9a6236);
const STEEL: Color = rgb(0xb9c3c9);
const BONE: Color = rgb(0xf5ead0);
const STONE: Color = rgb(0x8d8078);
const BRONZE: Color = rgb(0xc17f3a);
const GUNMETAL: Color = rgb(0x5d5864);
const SUIT: Color = rgb(0xe9edf2);

/// Mark's hero drawings, unchanged apart from the builder calls.
fn figure(f: &mut Fig, hero: HeroKind, cloth: Color, act: f32) {
    let up = 9.0 * act;
    let gold = GOLD;
    match hero {
        HeroKind::Otzi => {
            let fur = rgb(0x8a6340);
            // A grass cape, striped fur and a bearskin cap
            f.poly(&[(-15.0, 9.0), (4.0, 9.0), (4.0, 36.0), (-7.0, 36.0)], rgb(0xb79a55));
            f.legs(0.0, rgb(0x6f4c33));
            f.poly(&[(-10.0, 10.0), (10.0, 10.0), (8.0, 34.0), (-7.0, 34.0)], fur);
            for x in [-4.0, 4.0] {
                f.cap((x, 13.0), (x, 30.0), 1.4, rgb(0xd9bd92));
            }
            f.cap((-8.0, 19.0), (9.0, 19.0), 1.8, cloth);
            f.face(2.0, 43.0, SKIN);
            f.poly(&[(-5.0, 40.0), (12.0, 40.0), (9.0, 30.0), (2.0, 27.0), (-3.0, 32.0)], HAIR);
            f.eye(7.5, 44.0);
            f.cap((-6.0, 51.0), (7.0, 52.0), 5.5, rgb(0x4d3324));
            // The copper axe
            f.cap((15.0, 17.0 + up), (20.0, 48.0 + up), 1.8, WOOD);
            f.poly(&[(17.0, 50.0 + up), (30.0, 54.0 + up), (31.0, 44.0 + up), (18.0, 45.0 + up)], rgb(0xd97b3f));
            f.cap((4.0, 28.0), (16.0, 26.0 + up), 3.2, fur);
        }
        HeroKind::Ramesses => {
            let skin = rgb(0xc98a55);
            f.legs(0.0, skin);
            f.poly(&[(-10.0, 10.0), (10.0, 10.0), (7.0, 23.0), (-7.0, 23.0)], CREAM);
            f.poly(&[(-3.0, 9.0), (4.0, 9.0), (3.0, 22.0), (-1.0, 22.0)], cloth);
            f.cap((0.0, 23.0), (0.0, 29.0), 8.0, skin);
            f.cap((-6.0, 33.0), (7.0, 33.0), 3.6, gold);
            // The striped headcloth with a cobra on the brow, and the false beard
            f.poly(&[(-13.0, 29.0), (-10.0, 50.0), (0.0, 57.0), (10.0, 52.0), (11.0, 47.0), (0.0, 46.0), (-3.0, 29.0)], rgb(0x2b5fa8));
            for (y, x) in [(34.0, -11.0), (40.0, -10.5), (46.0, -9.5)] {
                f.cap((x, y), (x + 7.0, y), 1.3, gold);
            }
            f.face(3.0, 42.0, skin);
            f.cap((-7.0, 50.0), (10.0, 50.0), 1.9, gold);
            f.dot(11.0, 54.0, 2.4, gold);
            f.eye(8.0, 42.5);
            f.cap((9.0, 33.0), (10.0, 27.0), 1.8, rgb(0x2b5fa8));
            // The crook
            f.cap((17.0, 8.0 + up), (17.0, 46.0 + up), 1.7, gold);
            f.cap((17.0, 46.0 + up), (22.0, 51.0 + up), 1.7, gold);
            f.cap((22.0, 51.0 + up), (26.0, 46.0 + up), 1.7, gold);
            f.cap((5.0, 28.0), (17.0, 26.0 + up), 3.0, skin);
        }
        HeroKind::Joan => {
            // Her white banner flies behind her.
            f.cap((-13.0, 6.0), (-13.0, 70.0), 1.6, WOOD);
            f.poly(&[(-14.0, 69.0), (-14.0, 47.0), (-42.0, 52.0), (-35.0, 59.0), (-42.0, 66.0)], CREAM);
            f.cap((-24.0, 54.0), (-24.0, 63.0), 1.8, gold);
            f.cap((-28.0, 58.0), (-20.0, 58.0), 1.6, gold);
            f.legs(0.0, STEEL);
            f.poly(&[(-9.0, 12.0), (9.0, 12.0), (7.0, 23.0), (-7.0, 23.0)], cloth);
            f.cap((0.0, 23.0), (0.0, 29.0), 8.5, STEEL);
            f.cap((-2.0, 27.0), (5.0, 27.0), 1.2, WHITE);
            // Short hair cut like a page's
            f.cap((-6.0, 39.0), (-5.0, 48.0), 5.0, HAIR);
            f.face(2.0, 43.0, SKIN);
            f.cap((-5.0, 51.0), (7.0, 51.0), 4.0, HAIR);
            f.eye(7.5, 42.5);
            f.cap((-8.0, 28.0), (-13.0, 32.0), 3.0, STEEL);
            f.cap((16.0, 25.0 + up), (32.0, 45.0 + up), 1.8, rgb(0xe4eaec));
            f.cap((13.0, 30.0 + up), (20.0, 25.0 + up), 1.6, gold);
            f.cap((5.0, 28.0), (15.0, 24.0 + up), 3.1, STEEL);
        }
        HeroKind::Lincoln => {
            let black = rgb(0x2c2733);
            f.legs(0.0, black);
            f.poly(&[(-10.0, 7.0), (9.0, 7.0), (8.0, 32.0), (-7.0, 32.0)], black);
            f.poly(&[(1.0, 21.0), (8.0, 21.0), (7.0, 35.0), (3.0, 35.0)], CREAM);
            f.poly(&[(3.0, 32.0), (8.0, 34.0), (8.0, 29.0)], cloth);
            f.face(2.0, 45.0, SKIN);
            // A beard without a moustache, and the tall hat
            f.cap((-5.0, 43.0), (-1.0, 37.5), 2.6, HAIR);
            f.cap((-1.0, 37.0), (8.0, 36.5), 3.2, HAIR);
            f.eye(7.5, 46.0);
            f.poly(&[(-7.0, 52.0), (9.0, 52.0), (8.0, 76.0), (-6.0, 76.0)], black);
            f.cap((-11.0, 52.0), (13.0, 52.0), 1.8, black);
            f.cap((-5.5, 56.0), (7.5, 56.0), 1.6, cloth);
            // A speech in his hand
            f.poly(&[(14.0, 20.0 + up), (27.0, 23.0 + up), (25.0, 39.0 + up), (12.0, 36.0 + up)], CREAM);
            for y in [27.0, 31.0] {
                f.cap((16.5, y + up), (22.0, y + 1.0 + up), 0.7, STONE);
            }
            f.cap((4.0, 29.0), (15.0, 25.0 + up), 3.2, black);
        }
        HeroKind::Turing => {
            // His machine, full of turning drums
            f.poly(&[(-34.0, 2.0), (-11.0, 2.0), (-11.0, 42.0), (-34.0, 42.0)], GUNMETAL);
            for i in 0..6 {
                let (x, y) = (-28.0 + (i % 2) as f32 * 11.0, 10.0 + (i / 2) as f32 * 12.0);
                f.dot(x, y, 3.6, [gold, cloth, rgb(0xd86a4a)][i / 2]);
            }
            let tweed = rgb(0x8a7552);
            f.legs(0.0, rgb(0x4c4a55));
            f.cap((0.0, 18.0), (0.0, 29.0), 8.5, tweed);
            f.poly(&[(2.0, 23.0), (8.0, 25.0), (7.0, 36.0), (3.0, 36.0)], CREAM);
            f.cap((6.0, 24.0), (6.0, 32.0), 1.3, cloth);
            f.face(2.0, 43.0, SKIN);
            // Dark hair with a neat parting
            f.cap((-6.0, 43.0), (-5.0, 50.0), 3.0, INK);
            f.cap((-4.0, 51.5), (9.0, 51.0), 3.4, rgb(0x3a2a2c));
            f.eye(7.5, 43.0);
            // A strip of code
            f.poly(&[(13.0, 24.0 + up), (36.0, 28.0 + up), (36.0, 35.0 + up), (13.0, 31.0 + up)], CREAM);
            for i in 0..4 {
                f.dot(17.5 + i as f32 * 5.0, 28.4 + i as f32 * 0.9 + up, 0.9, INK);
            }
            f.cap((3.0, 28.0), (14.0, 26.0 + up), 3.1, tweed);
        }
        HeroKind::Armstrong => {
            // A flag on a stiff wire, since there is no wind up there
            f.cap((-17.0, 2.0), (-17.0, 66.0), 1.4, STEEL);
            f.poly(&[(-18.0, 65.0), (-18.0, 48.0), (-44.0, 48.0), (-44.0, 65.0)], cloth);
            f.dot(-31.0, 56.5, 4.0, WHITE);
            f.cap((-5.0, 15.0), (-6.0, 4.0), 5.0, SUIT);
            f.cap((5.0, 15.0), (6.0, 4.0), 5.0, SUIT);
            f.cap((-11.0, 20.0), (-11.0, 36.0), 5.5, STEEL);
            f.cap((0.0, 20.0), (0.0, 31.0), 11.0, SUIT);
            f.poly(&[(1.0, 20.0), (9.0, 20.0), (9.0, 28.0), (1.0, 28.0)], GUNMETAL);
            f.dot(3.5, 24.0, 1.4, rgb(0xd86a4a));
            f.dot(6.8, 24.0, 1.4, cloth);
            f.dot(2.0, 48.0, 13.0, SUIT);
            // The golden visor, with a glint
            f.cap((4.0, 48.0), (9.0, 48.0), 7.5, rgb(0xe0a030));
            f.cap((8.0, 52.0), (11.0, 51.0), 1.3, WHITE);
            f.cap((5.0, 30.0), (19.0, 29.0 + up), 4.6, SUIT);
            f.dot(20.0, 29.0 + up, 4.0, GUNMETAL);
        }
        HeroKind::Gilgamesh => {
            let skin = rgb(0xc98a55);
            f.legs(0.0, skin);
            f.poly(&[(-11.0, 9.0), (11.0, 9.0), (8.0, 24.0), (-8.0, 24.0)], rgb(0xb5603a));
            for x in [-7.0, 0.0, 7.0] {
                f.cap((x, 9.0), (x, 6.0), 1.5, gold);
            }
            f.cap((-1.0, 24.0), (1.0, 32.0), 10.0, skin);
            f.cap((-9.0, 35.0), (8.0, 20.0), 2.6, cloth);
            f.face(2.0, 47.0, skin);
            // The long curled beard of a king of Uruk, and his horned crown
            f.poly(&[(-4.0, 45.0), (12.0, 45.0), (11.0, 28.0), (4.0, 24.0), (-2.0, 30.0)], INK);
            for y in [31.0, 36.0] {
                f.cap((0.0, y), (9.0, y), 0.8, rgb(0x5a4a55));
            }
            f.eye(7.5, 49.0);
            f.poly(&[(-8.0, 53.0), (11.0, 53.0), (9.0, 66.0), (-6.0, 66.0)], gold);
            f.cap((-9.0, 56.0), (-14.0, 65.0), 1.9, BONE);
            f.cap((12.0, 56.0), (17.0, 65.0), 1.9, BONE);
            // A mace with a round head
            f.cap((17.0, 14.0 + up), (21.0, 40.0 + up), 1.9, WOOD);
            f.dot(22.0, 45.0 + up, 6.0, BRONZE);
            f.cap((6.0, 31.0), (18.0, 24.0 + up), 3.8, skin);
        }
        HeroKind::Leonidas => {
            // The red cloak
            f.poly(&[(-20.0, 5.0), (-3.0, 7.0), (4.0, 34.0), (-7.0, 35.0)], rgb(0xb3282a));
            f.legs(0.0, SKIN);
            f.poly(&[(-9.0, 11.0), (9.0, 11.0), (7.0, 23.0), (-7.0, 23.0)], rgb(0x7a4a2c));
            f.cap((0.0, 24.0), (0.0, 30.0), 8.5, SKIN);
            f.face(2.0, 44.0, SKIN);
            f.poly(&[(0.0, 41.0), (11.0, 41.0), (8.0, 31.0), (3.0, 32.0)], INK);
            f.eye(8.0, 44.5);
            f.poly(&[(-8.0, 37.0), (-8.0, 50.0), (0.0, 56.0), (9.0, 52.0), (11.0, 47.0), (0.0, 47.0), (-2.0, 37.0)], BRONZE);
            f.cap((8.0, 58.0), (-4.0, 60.0), 3.4, rgb(0xb3282a));
            f.cap((-4.0, 60.0), (-14.0, 48.0), 3.4, rgb(0xb3282a));
            // Spear and round shield
            f.cap((-12.0, 34.0 + up), (36.0, 40.0 + up), 1.6, WOOD);
            f.poly(&[(35.0, 43.5 + up), (46.0, 41.0 + up), (35.0, 37.0 + up)], STEEL);
            f.dot(14.0, 21.0, 12.0, BRONZE);
            f.dot(14.0, 21.0, 8.5, cloth);
            f.cap((10.0, 16.0), (14.0, 27.0), 1.3, CREAM);
            f.cap((14.0, 27.0), (18.0, 16.0), 1.3, CREAM);
        }
        HeroKind::Leonardo => {
            let robe = rgb(0x8a3a52);
            f.poly(&[(-12.0, 3.0), (12.0, 3.0), (8.0, 34.0), (-7.0, 34.0)], robe);
            f.cap((0.0, 5.0), (1.0, 30.0), 1.5, gold);
            f.cap((-8.0, 19.0), (9.0, 19.0), 1.8, cloth);
            let grey = rgb(0xd9d3cb);
            f.cap((-7.0, 34.0), (-6.0, 48.0), 4.6, grey);
            f.face(2.0, 45.0, SKIN);
            f.poly(&[(-3.0, 42.0), (12.0, 42.0), (9.0, 27.0), (3.0, 23.0), (-2.0, 30.0)], grey);
            f.eye(7.5, 46.0);
            f.cap((-6.0, 54.0), (6.0, 54.0), 5.0, rgb(0x5a2438));
            f.cap((-9.0, 52.0), (11.0, 51.0), 2.2, rgb(0x5a2438));
            // The flying screw he drew
            f.cap((24.0, 22.0 + up), (24.0, 48.0 + up), 1.5, WOOD);
            f.cap((15.0, 22.0 + up), (33.0, 22.0 + up), 1.7, WOOD);
            for (y, w) in [(32.0, 12.0), (40.0, 9.0), (47.0, 5.0)] {
                f.poly(&[(24.0 - w, y + up), (24.0 + w, y + 3.0 + up), (24.0, y - 3.0 + up)], CREAM);
            }
            f.cap((5.0, 29.0), (18.0, 22.0 + up), 3.4, robe);
        }
        HeroKind::Napoleon => {
            let navy = rgb(0x2c3a66);
            f.legs(0.0, INK);
            f.cap((-3.0, 16.0), (4.0, 16.0), 5.0, CREAM);
            f.poly(&[(-15.0, 8.0), (-3.0, 12.0), (-1.0, 34.0), (-8.0, 34.0)], rgb(0x7d8288));
            f.cap((0.0, 22.0), (0.0, 29.0), 8.5, navy);
            f.poly(&[(1.0, 17.0), (8.0, 19.0), (7.0, 35.0), (2.0, 35.0)], CREAM);
            f.dot(-6.0, 33.0, 2.8, gold);
            f.face(2.0, 43.0, SKIN);
            f.cap((-5.0, 47.0), (-4.0, 42.0), 2.4, HAIR);
            f.eye(7.5, 43.0);
            // The hat, worn sideways, and a hand in the waistcoat
            f.poly(&[(-17.0, 49.0), (21.0, 49.0), (13.0, 58.0), (2.0, 64.0), (-9.0, 58.0)], INK);
            f.dot(5.0, 56.0, 3.0, cloth);
            f.dot(5.0, 56.0, 1.3, CREAM);
            f.cap((-3.0, 28.0), (4.0, 22.0), 2.8, navy);
            f.cap((5.0, 29.0), (16.0, 28.0 + up), 3.0, navy);
            f.cap((16.0, 28.0 + up), (36.0, 40.0 + up), 1.6, STEEL);
            f.cap((14.0, 31.0 + up), (19.0, 26.0 + up), 1.6, gold);
        }
        HeroKind::Roosevelt => {
            let khaki = rgb(0xb89a5e);
            f.legs(0.0, khaki);
            for x in [-4.0, 4.0] {
                f.cap((x, 3.0), (x, 9.0), 3.9, HAIR);
            }
            f.cap((0.0, 19.0), (0.0, 30.0), 10.0, khaki);
            f.cap((-9.0, 19.0), (9.0, 19.0), 2.0, HAIR);
            f.poly(&[(1.0, 37.0), (10.0, 35.0), (5.0, 28.0)], cloth);
            f.face(2.0, 45.0, SKIN);
            // Glasses, moustache and the Rough Riders' hat
            f.dot(8.0, 46.5, 3.2, gold);
            f.dot(8.0, 46.5, 2.0, WHITE);
            f.eye(8.5, 46.5);
            f.cap((3.0, 40.0), (12.0, 40.0), 2.3, HAIR);
            f.cap((-13.0, 52.0), (17.0, 52.0), 2.2, rgb(0x9a7c48));
            f.poly(&[(-7.0, 53.0), (10.0, 53.0), (8.0, 64.0), (1.0, 62.0), (-5.0, 64.0)], rgb(0x9a7c48));
            f.cap((-7.0, 55.0), (10.0, 55.0), 1.4, HAIR);
            // Speak softly and carry a big stick
            f.cap((14.0, 10.0 + up), (25.0, 46.0 + up), 3.6, WOOD);
            f.dot(26.0, 49.0 + up, 5.0, WOOD);
            f.cap((6.0, 30.0), (17.0, 22.0 + up), 3.6, khaki);
        }
    }
}
