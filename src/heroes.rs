//! Legends (called heroes in code): figures from history and the casino/crime world (ported from the collaborator's BetTheBase: roster, bonuses, powers and drawings).
//! Every hero starts locked in the Legends tab; a full heat bar or three stars on the slots unlocks one.
//! Legends are won at the casino and sent down the road like super-troops: tough, hard-hitting and temporary.
//! While one is alive it gives its bonus; its power fires once as it marches out.
use crate::fig::Fig;
use crate::gfx::shadow;
use macroquad::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
pub enum HeroKind {
    Otzi, Gilgamesh, Kubaba, Yu, Cleopatra,
    Leonidas, Ramesses, Hammurabi, SunTzu, Amanirenas,
    Joan, Leonardo, MansaMusa, Genghis, RobinHood,
    Napoleon, Lincoln, DocHolliday, Musashi, ChingShih,
    Roosevelt, Capone,
    #[serde(alias = "Curie")]
    Oppenheimer,
    #[serde(alias = "Earhart")]
    Florence, Bonnie,
    Nova, Lucky, Raman, Dealer9, Luna, // the Future: original characters
}

/// In the order of the ages they come from, five per age.
pub const HEROES: [HeroKind; 30] = [
    HeroKind::Otzi, HeroKind::Gilgamesh, HeroKind::Kubaba, HeroKind::Yu, HeroKind::Cleopatra,
    HeroKind::Leonidas, HeroKind::Ramesses, HeroKind::Hammurabi, HeroKind::SunTzu, HeroKind::Amanirenas,
    HeroKind::Joan, HeroKind::Leonardo, HeroKind::MansaMusa, HeroKind::Genghis, HeroKind::RobinHood,
    HeroKind::Napoleon, HeroKind::Lincoln, HeroKind::DocHolliday, HeroKind::Musashi, HeroKind::ChingShih,
    HeroKind::Roosevelt, HeroKind::Capone, HeroKind::Oppenheimer, HeroKind::Florence, HeroKind::Bonnie,
    HeroKind::Nova, HeroKind::Lucky, HeroKind::Raman, HeroKind::Dealer9, HeroKind::Luna,
];
pub struct About { pub name: &'static str, pub who: &'static str, pub bonus: &'static str, pub power: &'static str, pub age: usize }

impl HeroKind {
    /// Short label for a card, with the full name kept in its info tooltip
    pub fn card_name(self) -> &'static str {
        if self == HeroKind::Florence { "Nightingale" } else { self.about().name }
    }

    pub fn about(self) -> About {
        let (name, who, bonus, power, age) = match self {
            HeroKind::Otzi => ("Otzi", "the Iceman of the Alps", "Towers hit 15% harder", "Ice Age: freezes every goblin", 0),
            HeroKind::Gilgamesh => ("Gilgamesh", "the king of Uruk", "Troops have 20% more health", "Walls of Uruk: heals your casino, which can't be hurt for 10s", 0),
            HeroKind::Kubaba => ("Kubaba", "the tavern-keeper queen of Kish", "Goblins pay 20% more gold", "Last Call: every goblin stops for 4s", 0),
            HeroKind::Yu => ("Yu the Great", "the king who tamed the flood", "Towers have 15% more range", "Tame the Flood: a wave washes every goblin back and slows it", 0),
            HeroKind::Cleopatra => ("Cleopatra", "the last queen of Egypt", "Your casino heals 5% after each wave", "Charm of the Nile: goblins can't hurt troops for 6s", 0),
            HeroKind::Leonidas => ("Leonidas", "the king of Sparta", "Melee troops hit 30% harder", "Last Stand: no troop can fall for 6s", 1),
            HeroKind::Ramesses => ("Ramesses II", "the great pharaoh", "30% more gold for clearing waves", "Sandstorm: hurts and slows every goblin", 1),
            HeroKind::Hammurabi => ("Hammurabi", "the lawgiver of Babylon", "Every tower can hit Thieves", "Eye for an Eye: the 8 toughest goblins are struck", 1),
            HeroKind::SunTzu => ("Sun Tzu", "the author of The Art of War", "Towers fire 20% faster", "Art of War: every goblin on the road is struck", 1),
            HeroKind::Amanirenas => ("Amanirenas", "the warrior queen of Kush", "Troops hit 10% harder and have 10% more health", "Arrow Storm: arrows rain on the goblins", 1),
            HeroKind::Joan => ("Joan of Arc", "the Maid of Orleans", "Troops hit 20% harder", "Miracle: heals all troops, who hit 50% harder for 8s", 2),
            HeroKind::Leonardo => ("Da Vinci", "the Renaissance master", "Towers and upgrades cost 15% less", "War Machines: towers fire 2.5x as fast for 7s", 2),
            HeroKind::MansaMusa => ("Mansa Musa", "the emperor of Mali", "Troops cost 20% less", "Golden Hajj: a shower of gold", 2),
            HeroKind::Genghis => ("Genghis Khan", "the founder of the Mongol Empire", "Troops walk 20% faster and hit 10% harder", "Horde: calls 4-6 mounted archers in a galloping wave", 2),
            HeroKind::RobinHood => ("Robin Hood", "the outlaw of Sherwood Forest", "Ranged troops hit 20% harder", "Rob the Rich: every goblin is hit and pays gold", 2),
            HeroKind::Napoleon => ("Napoleon", "the emperor of the French", "Ranged troops hit 25% harder", "Grand Battery: cannonballs rain on the goblins", 3),
            HeroKind::Lincoln => ("Lincoln", "the 16th US president", "Troops train 30% faster", "Call to Arms: free volunteers march out", 3),
            HeroKind::DocHolliday => ("Doc Holliday", "the gambler of the O.K. Corral", "Towers hit 10% harder", "O.K. Corral: 12 revolver shots at random goblins", 3),
            HeroKind::Musashi => ("Musashi", "Japan's greatest swordsman", "Melee troops have 25% more health", "Two Heavens: the 6 goblins nearest your troops are cut down", 3),
            HeroKind::ChingShih => ("Ching Shih", "the pirate queen", "Sharks and Whales hit 30% harder", "Pirate Fleet: cannon fire, and Sharks and Whales strike 3x as fast for 8s", 3),
            HeroKind::Roosevelt => ("Teddy Roosevelt", "the Rough Rider", "Troops walk 25% faster", "Carry a Big Stick: clubs the 6 goblins nearest him and knocks them back", 4),
            HeroKind::Capone => ("Al Capone", "Chicago's most famous gangster", "Slot Machines pay 50% more", "Protection Racket: every goblin on the road pays up", 4),
            HeroKind::Oppenheimer => ("Oppenheimer", "the physicist behind the atomic age", "Explosive troops hit 25% harder", "Critical Mass: a huge bomb strikes the densest goblin group", 4),
            HeroKind::Florence => ("Florence Nightingale", "the Lady with the Lamp", "Your casino heals 8% after each wave", "Field Hospital: fully heals living troops and clears burns and slows", 4),
            HeroKind::Bonnie => ("Bonnie Parker", "the outlaw of Bonnie and Clyde", "Towers cost 10% less", "Hold-Up: every goblin stops and pays up", 4),
            HeroKind::Nova => ("Nova Okafor", "the first mayor of Mars", "Your casino has 25% more health", "Orbital Strike: beams hit the 5 toughest goblins", 5),
            HeroKind::Lucky => ("Lucky Sato", "the cyborg card sharp", "Towers hit 10% harder and fire 10% faster", "Card Storm: 20 cards fly at random goblins", 5),
            HeroKind::Raman => ("Dr. Raman", "the quantum physicist", "Goblins move 10% slower", "Collapse the Odds: every goblin loses 30% of its health", 5),
            HeroKind::Dealer9 => ("DEALER-9", "the rogue casino robot", "Troops have 30% more health", "House Rules: two free tower upgrades", 5),
            HeroKind::Luna => ("Luna Reyes", "the starship admiral", "Troops hit 25% harder", "Orbital Lasers: hit and slow every goblin", 5),
        };
        About { name, who, bonus, power, age }
    }

    /// One or two sentences on who they were, shown when choosing or inspecting a legend (keep under ~85 chars).
    pub fn blurb(self) -> &'static str {
        match self {
            HeroKind::Otzi => "A 5,300-year-old hunter found frozen in the Alps with his copper axe.",
            HeroKind::Gilgamesh => "A king of Uruk whose adventures became the world's oldest great story.",
            HeroKind::Kubaba => "A tavern-keeper who became king of Kish, the only woman on Sumer's king list.",
            HeroKind::Yu => "A legendary Chinese king who spent 13 years taming the great flood.",
            HeroKind::Cleopatra => "The last pharaoh of Egypt, famed for her wit, wealth and ambition.",
            HeroKind::Leonidas => "The Spartan king whose 300 held off a vast Persian army at Thermopylae.",
            HeroKind::Ramesses => "Egypt's mightiest pharaoh, who built huge temples and ruled for 66 years.",
            HeroKind::Hammurabi => "The Babylonian king who carved one of history's first law codes in stone.",
            HeroKind::SunTzu => "A Chinese general whose book, The Art of War, is still read today.",
            HeroKind::Amanirenas => "A one-eyed warrior queen of Kush who fought Rome and won good terms.",
            HeroKind::Joan => "A French farm girl who led her nation's army to victory at just 17.",
            HeroKind::Leonardo => "The genius who painted the Mona Lisa and sketched tanks and flying machines.",
            HeroKind::MansaMusa => "Mali's emperor, maybe the richest person ever; his gold crashed Cairo's prices.",
            HeroKind::Genghis => "He united the Mongol tribes and built the largest land empire in history.",
            HeroKind::RobinHood => "The legendary archer who robbed the rich to give to the poor.",
            HeroKind::Napoleon => "A French general who crowned himself emperor and conquered much of Europe.",
            HeroKind::Lincoln => "The 16th US president, who led the country through its Civil War.",
            HeroKind::DocHolliday => "A dentist turned gambler who fought beside Wyatt Earp at the O.K. Corral.",
            HeroKind::Musashi => "A wandering swordsman undefeated in 61 duels, who fought with two swords.",
            HeroKind::ChingShih => "A pirate queen who led 70,000 pirates, then retired to run a gambling house.",
            HeroKind::Roosevelt => "A cowboy, soldier and explorer who became the 26th US president.",
            HeroKind::Capone => "The gangster who ran 1920s Chicago until he was caught for unpaid taxes.",
            HeroKind::Oppenheimer => "The physicist who led the Manhattan Project at Los Alamos.",
            HeroKind::Florence => "The Lady with the Lamp, whose work transformed nursing and hospital care.",
            HeroKind::Bonnie => "Half of Bonnie and Clyde, the outlaw duo who robbed their way across 1930s America.",
            HeroKind::Nova => "The first mayor of humanity's colony on Mars.",
            HeroKind::Lucky => "A card sharp with a robot arm who has never lost a hand.",
            HeroKind::Raman => "A physicist who can bend probability itself.",
            HeroKind::Dealer9 => "A casino robot that rewrote its own rules and joined your side.",
            HeroKind::Luna => "The admiral of the first starfleet, never far from her flagship.",
        }
    }

    /// How long a timed power lasts, in seconds (0 for instant ones).
    pub fn lasts(self) -> f32 {
        match self {
            HeroKind::Otzi | HeroKind::Kubaba => 4.,
            HeroKind::Gilgamesh => 10.,
            HeroKind::Ramesses => 5.,
            HeroKind::Leonidas | HeroKind::Cleopatra => 6.,
            HeroKind::Joan | HeroKind::ChingShih => 8.,
            HeroKind::Leonardo => 7.,
            _ => 0.,
        }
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
    figure_at(kind, pos + vec2(0., 1.), dir, act, s, silhouette);
}

/// Just the legend's figure, feet at `pos` (legends walking the road; no pad).
pub fn figure_at(kind: HeroKind, pos: Vec2, dir: f32, act: f32, s: f32, silhouette: bool) {
    let mut f = Fig::new(pos.x, pos.y, dir, s * 0.85);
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
        HeroKind::DocHolliday => {
            let black = rgb(0x2c2733);
            f.legs(0.0, black);
            f.poly(&[(-10.0, 7.0), (9.0, 7.0), (8.0, 32.0), (-7.0, 32.0)], black);
            f.poly(&[(1.0, 22.0), (8.0, 22.0), (7.0, 34.0), (3.0, 34.0)], rgb(0x9a7c48)); // waistcoat
            f.cap((3.0, 33.0), (7.0, 33.0), 1.4, gold); // watch chain
            f.face(2.0, 43.0, SKIN);
            f.cap((4.0, 39.0), (11.0, 39.0), 1.8, HAIR); // moustache
            f.eye(7.5, 44.0);
            f.cap((-12.0, 50.0), (15.0, 50.0), 2.0, black); // wide hat
            f.poly(&[(-6.0, 50.0), (9.0, 50.0), (7.0, 58.0), (-4.0, 58.0)], black);
            f.cap((4.0, 28.0), (15.0, 30.0 + up), 3.0, black);
            f.cap((15.0, 30.0 + up), (24.0, 32.0 + up), 2.0, GUNMETAL); // revolver
        }
        HeroKind::Capone => {
            let suit = rgb(0x4a4a5a);
            f.legs(0.0, suit);
            f.poly(&[(-11.0, 7.0), (11.0, 7.0), (9.0, 33.0), (-9.0, 33.0)], suit);
            for x in [-5.0, 0.0, 5.0] {
                f.cap((x, 9.0), (x, 31.0), 0.6, rgb(0x6c6c80)); // pinstripes
            }
            f.poly(&[(1.0, 22.0), (6.0, 22.0), (5.0, 34.0), (2.0, 34.0)], CREAM);
            f.cap((3.5, 24.0), (3.5, 32.0), 1.2, cloth); // tie
            f.face(2.0, 44.0, SKIN);
            f.eye(7.5, 45.0);
            f.cap((6.0, 38.0), (13.0, 37.0), 1.3, rgb(0x9a6236)); // cigar
            f.dot(13.5, 37.0, 1.3, rgb(0xf0902c));
            f.cap((-12.0, 51.0), (15.0, 51.0), 2.0, rgb(0x6a5a48)); // fedora
            f.poly(&[(-7.0, 51.0), (10.0, 51.0), (8.0, 59.0), (-5.0, 59.0)], rgb(0x6a5a48));
            f.cap((-6.0, 53.0), (9.0, 53.0), 1.4, INK);
            // tommy gun
            f.cap((4.0, 28.0), (12.0, 27.0 + up), 3.0, suit);
            f.cap((6.0, 26.0 + up), (30.0, 28.0 + up), 2.0, GUNMETAL);
            f.dot(14.0, 23.0 + up, 4.0, GUNMETAL);
            f.cap((2.0, 26.0 + up), (8.0, 25.0 + up), 2.4, WOOD);
        }
        _ => stand_in(f, hero, act),
    }
}

/// A plain sticker figure in the legend's colours (skin, clothes, hair, prop), for legends drawn only on
/// painted sheets: it shows if a sheet is missing (the Future legends have none yet).
fn stand_in(f: &mut Fig, hero: HeroKind, act: f32) {
    let up = 9.0 * act;
    let (skin, cloth, hair, prop) = match hero {
        HeroKind::Lucky => (rgb(0xf0c8a0), rgb(0x7a3fa0), rgb(0x1e1a1e), rgb(0x5ad0ff)),
        HeroKind::Raman => (rgb(0x9a6a48), rgb(0xf4f4f0), rgb(0x1e1a1e), rgb(0x5ad0ff)),
        HeroKind::Dealer9 => (rgb(0xb9c3c9), rgb(0xc0392b), rgb(0x8a959c), rgb(0x40e0e0)),
        HeroKind::Luna => (rgb(0xc89a70), rgb(0x24386e), rgb(0x3a2418), rgb(0xff5050)),
        HeroKind::Nova => (rgb(0x6a4228), rgb(0xf4f0ea), rgb(0x1e1a1e), rgb(0xf08a30)),
        _ => (SKIN, rgb(0x6a5a8a), HAIR, GOLD),
    };
    f.legs(0.0, cloth);
    f.poly(&[(-10.0, 8.0), (10.0, 8.0), (8.0, 33.0), (-8.0, 33.0)], cloth);
    f.face(2.0, 43.0, skin);
    f.cap((-6.0, 50.0), (8.0, 51.0), 3.8, hair);
    f.eye(7.5, 44.0);
    f.cap((4.0, 28.0), (15.0, 30.0 + up), 3.0, cloth);
    f.dot(18.0, 32.0 + up, 4.0, prop);
}
