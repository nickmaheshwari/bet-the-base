//! Painted sprite strips made by `cargo run --release --example sprites` (frame counts in assets/sprites/manifest.txt).
//! Unit frames: 0-3 walk cycle, 4 idle, 5 attack windup, 6 attack release, 7 hurt, 8 dying, 9 dead.
//! Tower frames: 0-3 idle loop, 4 charge, 5 fire, 6 recoil, 7 special.
//! Anything without a strip falls back to its procedural drawing.
use crate::gfx::{FIELD_H, W};
use crate::maps::Biome;
use crate::units::Look;
use macroquad::prelude::*;
use std::cell::RefCell;

#[derive(Clone, Copy, PartialEq)]
pub enum Key {
    Unit(Look, bool), // (look, goblin version?)
    Tower(usize),     // index into towers::TOWERS
    Base(bool, usize), // (goblin camp?, age)
    Prop(Biome, u8),   // map scenery: cell of that biome's 4x2 prop sheet
    Terrain,
    Landmarks,
    CasinoFloor,
}

struct Sheet { key: Key, tex: Texture2D, frames: f32, scale: f32 }

thread_local! {
    static SHEETS: RefCell<Vec<Sheet>> = const { RefCell::new(Vec::new()) };
    static LOGO: RefCell<Option<Texture2D>> = const { RefCell::new(None) };
}

/// The "Bet the Base" title logo (from assets/singles/app_logo).
pub fn logo() -> Option<Texture2D> {
    LOGO.with(|l| l.borrow().clone())
}

macro_rules! strip {
    ($name:literal) => {
        ($name, include_bytes!(concat!("../assets/sprites/", $name, ".png")) as &[u8])
    };
}

pub fn load() {
    let logo = Texture2D::from_file_with_format(include_bytes!("../assets/sprites/app_logo.png"), None);
    logo.set_filter(FilterMode::Linear);
    LOGO.with(|l| *l.borrow_mut() = Some(logo));

    let manifest = include_str!("../assets/sprites/manifest.txt");
    let frames_of = |name: &str| {
        manifest.lines().find_map(|l| l.split_once(' ').filter(|(n, _)| *n == name).and_then(|(_, f)| f.trim().parse::<f32>().ok())).unwrap_or(10.)
    };
    // (key, strip, draw scale relative to a foot soldier / a standard tower)
    #[rustfmt::skip]
    let list: Vec<(Key, (&str, &[u8]), f32)> = vec![
        (Key::Base(false, 0), strip!("stone_age_casino"), 1.),
        (Key::Base(true, 0), strip!("stone_age_goblin_camp"), 1.),
        (Key::Base(false, 1), strip!("bronze_age_casino"), 1.),
        (Key::Base(true, 1), strip!("bronze_age_goblin_camp"), 1.),
        (Key::Base(false, 2), strip!("medieval_age_casino"), 1.),
        (Key::Base(true, 2), strip!("medieval_goblin_camp"), 1.),
        (Key::Base(false, 3), strip!("gunpowder_age_casino"), 1.),
        (Key::Base(true, 3), strip!("gunpowder_age_goblin_camp"), 1.),
        (Key::Base(true, 4), strip!("modern_age_goblin_camp"), 1.),
        (Key::Base(false, 5), strip!("future_age_casino"), 1.),
        (Key::Base(true, 5), strip!("future_age_goblin_camp"), 1.),
        (Key::Unit(Look::Archer, false), strip!("archer"), 1.),
        (Key::Unit(Look::Archer, true), strip!("goblin_archer"), 1.),
        (Key::Unit(Look::Knight, false), strip!("human_knights"), 1.),
        (Key::Unit(Look::Knight, true), strip!("goblin_knights"), 1.),
        (Key::Unit(Look::Catapult, false), strip!("catapult"), 1.35),
        (Key::Unit(Look::Catapult, true), strip!("goblin_catapult"), 1.35),
        (Key::Prop(Biome::Forest, 0), strip!("forest_map_assets_0"), 1.),
        (Key::Prop(Biome::Forest, 1), strip!("forest_map_assets_1"), 1.),
        (Key::Prop(Biome::Forest, 2), strip!("forest_map_assets_2"), 1.),
        (Key::Prop(Biome::Forest, 3), strip!("forest_map_assets_3"), 1.),
        (Key::Prop(Biome::Forest, 4), strip!("forest_map_assets_4"), 1.),
        (Key::Prop(Biome::Forest, 5), strip!("forest_map_assets_5"), 1.),
        (Key::Prop(Biome::Forest, 6), strip!("forest_map_assets_6"), 1.),
        (Key::Prop(Biome::Forest, 7), strip!("forest_map_assets_7"), 1.),
        (Key::Prop(Biome::Desert, 0), strip!("desert_map_assets_0"), 1.),
        (Key::Prop(Biome::Desert, 1), strip!("desert_map_assets_1"), 1.),
        (Key::Prop(Biome::Desert, 2), strip!("desert_map_assets_2"), 1.),
        (Key::Prop(Biome::Desert, 3), strip!("desert_map_assets_3"), 1.),
        (Key::Prop(Biome::Desert, 4), strip!("desert_map_assets_4"), 1.),
        (Key::Prop(Biome::Desert, 5), strip!("desert_map_assets_5"), 1.),
        (Key::Prop(Biome::Desert, 6), strip!("desert_map_assets_6"), 1.),
        (Key::Prop(Biome::Desert, 7), strip!("desert_map_assets_7"), 1.),
        (Key::Prop(Biome::Arctic, 0), strip!("artic_map_assets_0"), 1.),
        (Key::Prop(Biome::Arctic, 1), strip!("artic_map_assets_1"), 1.),
        (Key::Prop(Biome::Arctic, 2), strip!("artic_map_assets_2"), 1.),
        (Key::Prop(Biome::Arctic, 3), strip!("artic_map_assets_3"), 1.),
        (Key::Prop(Biome::Arctic, 4), strip!("artic_map_assets_4"), 1.),
        (Key::Prop(Biome::Arctic, 5), strip!("artic_map_assets_5"), 1.),
        (Key::Prop(Biome::Arctic, 6), strip!("artic_map_assets_6"), 1.),
        (Key::Prop(Biome::Arctic, 7), strip!("artic_map_assets_7"), 1.),
        (Key::Terrain, ("terrain", include_bytes!("../assets/map_stuff/terrain.png")), 1.),
        (Key::Landmarks, ("landmarks", include_bytes!("../assets/map_stuff/landmarks.png")), 1.),
        (Key::CasinoFloor, ("casino_floor", include_bytes!("../assets/map_stuff/casino_floor.png")), 1.),

        (Key::Unit(Look::Slinger, false), strip!("slinger_caveman"), 1.),
        (Key::Unit(Look::Slinger, true), strip!("goblin_slinger"), 1.),
        (Key::Unit(Look::Caveman, false), strip!("clubber_caveman"), 1.),
        (Key::Unit(Look::Caveman, true), strip!("goblin_caveman"), 1.),
        (Key::Unit(Look::DinoRider, false), strip!("dino_rider"), 1.25),
        (Key::Unit(Look::DinoRider, true), strip!("goblin_dino_rider"), 1.25),
        (Key::Tower(0), strip!("dealer_tower"), 1.),
        (Key::Tower(1), strip!("dice_cannon_tower"), 1.15),
        (Key::Tower(2), strip!("slot_machine_tower"), 1.),
        (Key::Tower(3), strip!("cold_deck_tower"), 1.05),
        (Key::Tower(4), strip!("high_roller_tower"), 1.),
    ];
    SHEETS.with(|s| {
        let mut s = s.borrow_mut();
        for (key, (name, bytes), scale) in list {
            let tex = Texture2D::from_file_with_format(bytes, None);
            tex.set_filter(FilterMode::Linear);
            s.push(Sheet { key, tex, frames: frames_of(name), scale });
        }
    });
}

#[derive(Clone, Copy)]
pub enum Pose { Walk(f32), Idle, Windup, Release, Hurt }

const GOBLIN_TINT: Color = Color::new(0.68, 0.95, 0.55, 1.);

/// Finds the sheet for `key`; goblins without their own art borrow the human sheet (tinted).
fn with_sheet<R>(key: Key, f: impl FnOnce(&Sheet, bool) -> R) -> Option<R> {
    SHEETS.with(|s| {
        let s = s.borrow();
        if let Some(sh) = s.iter().find(|sh| sh.key == key) {
            return Some(f(sh, false));
        }
        match key {
            Key::Unit(look, true) => s.iter().find(|sh| sh.key == Key::Unit(look, false)).map(|sh| f(sh, true)),
            _ => None,
        }
    })
}

#[allow(clippy::too_many_arguments)]
fn blit(sh: &Sheet, frame: f32, x: f32, gy: f32, height: f32, flip: bool, color: Color, rotation: f32) {
    let (fw, fh) = (sh.tex.width() / sh.frames, sh.tex.height());
    let frame = frame.min(sh.frames - 1.);
    let h = height * sh.scale;
    let w = h * fw / fh;
    let params = DrawTextureParams {
        dest_size: Some(vec2(w, h)),
        source: Some(Rect::new(frame * fw, 0., fw, fh)),
        flip_x: flip,
        rotation,
        pivot: Some(vec2(x, gy)),
        ..Default::default()
    };
    draw_texture_ex(&sh.tex, x - w / 2., gy - h, color, params);
}

/// Draws a unit with its feet at (x, gy), about `height` pixels tall, facing left when `left`.
/// Returns false when the unit has no strip yet.
pub fn draw(look: Look, x: f32, gy: f32, height: f32, enemy: bool, left: bool, pose: Pose) -> bool {
    with_sheet(Key::Unit(look, enemy), |sh, tinted| {
        let frame = match pose {
            Pose::Walk(phase) => (phase.max(0.) as usize % 4) as f32,
            Pose::Idle => 4.,
            Pose::Windup => 5.,
            Pose::Release => 6.,
            Pose::Hurt => 7.,
        };
        let mut color = if tinted { GOBLIN_TINT } else { WHITE };
        if matches!(pose, Pose::Hurt) {
            color = Color::new(color.r, color.g * 0.65, color.b * 0.65, 1.);
        }
        blit(sh, frame, x, gy, height, left, color, 0.);
    })
    .is_some()
}

/// Draws tower `def` (frame per the tower layout above) standing at (x, gy). Returns false without a strip.
pub fn draw_tower(def: usize, frame: usize, x: f32, gy: f32, height: f32, flip: bool) -> bool {
    with_sheet(Key::Tower(def), |sh, _| blit(sh, frame as f32, x, gy, height, flip, WHITE, 0.)).is_some()
}

/// Draws a base `height` px tall with its doorway (`door_frac` = (x, bottom y) as image fractions)
/// on the road's door point. Returns the drawn rect, or None without art.
pub fn draw_base(goblin: bool, age: usize, door: Vec2, height: f32, door_frac: (f32, f32)) -> Option<Rect> {
    with_sheet(Key::Base(goblin, age), |sh, _| {
        let h = height * sh.scale;
        let w = h * sh.tex.width() / sh.tex.height();
        let r = Rect::new(door.x - door_frac.0 * w, door.y + 6. - door_frac.1 * h, w, h);
        draw_texture_ex(&sh.tex, r.x, r.y, WHITE, DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() });
        r
    })
}

/// Sample inside each strip so linear filtering never picks up a neighboring biome
pub fn draw_terrain(row: u8, tint: Color, offset: f32, flip_x: bool) {
    with_sheet(Key::Terrain, |sh, _| {
        let (w, h) = (sh.tex.width(), sh.tex.height() / 3.);
        let source = Rect::new(w * offset, row as f32 * h + 1., w * 0.76, h - 2.);
        draw_texture_ex(&sh.tex, 0., 0., tint, DrawTextureParams {
            source: Some(source), dest_size: Some(vec2(W, FIELD_H)), flip_x, ..Default::default()
        });
    });
}

/// Draw one of the nine casino floor sprites at its display aspect ratio
pub fn draw_fixture(cell: u8, center: Vec2, size: Vec2) {
    with_sheet(Key::CasinoFloor, |sh, _| {
        let side = sh.tex.width() / 3.;
        let source = Rect::new((cell % 3) as f32 * side, (cell / 3) as f32 * side, side, side);
        let p = center - size * 0.5;
        draw_texture_ex(&sh.tex, p.x, p.y, WHITE, DrawTextureParams {
            source: Some(source), dest_size: Some(size), ..Default::default()
        });
    });
}

/// Square cutouts in a 4x3 atlas with transparent gutters
pub fn draw_landmark(cell: u8, feet: Vec2, size: f32, lean: f32) {
    with_sheet(Key::Landmarks, |sh, _| {
        let side = sh.tex.width() / 4.;
        let source = Rect::new((cell % 4) as f32 * side, (cell / 4) as f32 * side, side, side);
        draw_texture_ex(&sh.tex, feet.x - size / 2., feet.y - size, WHITE, DrawTextureParams {
            source: Some(source), dest_size: Some(vec2(size, size)), rotation: lean, pivot: Some(feet), ..Default::default()
        });
    });
}

/// Draws map prop `i` of `biome` `w` px wide, its bottom edge at `gy`, tilted by `lean` radians around
/// its base (breeze sway). Returns false without art.
pub fn draw_prop(biome: Biome, i: u8, x: f32, gy: f32, w: f32, lean: f32) -> bool {
    with_sheet(Key::Prop(biome, i), |sh, _| {
        let h = w * sh.tex.height() / sh.tex.width();
        let params = DrawTextureParams { dest_size: Some(vec2(w, h)), rotation: lean, pivot: Some(vec2(x, gy)), ..Default::default() };
        draw_texture_ex(&sh.tex, x - w / 2., gy - h, WHITE, params);
    })
    .is_some()
}

/// Death animation, `t` = seconds since death (lasts `CORPSE_TIME`): the dying frame, then lying dead, then a fade.
/// Strips without death frames tip the idle frame over instead. Returns false when there is no strip.
pub const CORPSE_TIME: f32 = 1.1;
pub fn draw_corpse(look: Look, x: f32, gy: f32, height: f32, enemy: bool, left: bool, t: f32) -> bool {
    with_sheet(Key::Unit(look, enemy), |sh, tinted| {
        let fade = (1. - (t - 0.6) / (CORPSE_TIME - 0.6)).clamp(0., 1.);
        let base = if tinted { GOBLIN_TINT } else { WHITE };
        let color = Color { a: fade, ..base };
        if sh.frames >= 10. {
            blit(sh, if t < 0.28 { 8. } else { 9. }, x, gy, height, left, color, 0.);
        } else {
            let tip = (t / 0.3).min(1.) * std::f32::consts::FRAC_PI_2;
            blit(sh, 4., x, gy, height, left, color, if left { tip } else { -tip });
        }
    })
    .is_some()
}
