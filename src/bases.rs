//! The two bases, restyled for each age. The player's casino follows the player's age
//! (stone cave -> "Ye Olde Casino" -> neon casino); the goblin camp follows the goblins'
//! (hide tent -> log fort -> scrap bunker). `door` is where the road meets the building.
use crate::gfx::*;
use crate::sprites;
use macroquad::prelude::*;

const WOOD: Color = rgb(140, 100, 65);
const DARK_DOOR: Color = rgb(40, 28, 34);

/// Painted base art: (goblin camp?, age, doorway-bottom fraction of the image height, torch flames as image fractions).
/// Painted bases: (goblin camp?, age, doorway (x, bottom y) as image fractions, glow spots as image fractions).
#[rustfmt::skip]
const PAINTED: &[(bool, usize, (f32, f32), &[(f32, f32)])] = &[
    (false, 0, (0.5, 0.94), &[(0.22, 0.53), (0.77, 0.53)]),
    (true, 0, (0.51, 0.87), &[(0.75, 0.72)]),
    (false, 1, (0.5, 0.84), &[(0.21, 0.72), (0.78, 0.72)]),
    (true, 1, (0.245, 0.83), &[(0.86, 0.63)]), // two huts: goblins use the left door (right after mirroring)
    (false, 2, (0.375, 0.84), &[(0.21, 0.61), (0.54, 0.61)]),
    (true, 2, (0.505, 0.85), &[(0.22, 0.58), (0.78, 0.58)]),
    (false, 3, (0.5, 0.85), &[(0.22, 0.62), (0.75, 0.62)]),
    (true, 3, (0.62, 0.91), &[]),
    (false, 4, (0.5, 0.9), &[(0.285, 0.75), (0.715, 0.75)]), // the two wall lamps by the doors
    (true, 4, (0.49, 0.87), &[(0.64, 0.17)]), // siren light
    (false, 5, (0.5, 0.88), &[]), // the neon casino (it replaced the dome)
    (true, 5, (0.5, 0.8), &[(0.5, 0.09), (0.5, 0.77)]), // orb + portal
];
const BASE_H: f32 = 150.;

/// Draws the painted version of a base if one exists, with flickering glows over its torches
/// (none once a camp is destroyed, frame 3).
fn painted(goblin: bool, age: usize, door: Vec2, t: f32, frame: usize) -> bool {
    let Some(&(_, _, door_frac, flames)) = PAINTED.iter().find(|p| p.0 == goblin && p.1 == age) else { return false };
    let Some(r) = sprites::draw_base(goblin, age, door, BASE_H, door_frac, frame) else { return false };
    let lit = if frame == 3 { &[][..] } else { flames };
    for (i, &(fx, fy)) in lit.iter().enumerate() {
        let fx = if goblin { 1. - fx } else { fx }; // camps are drawn mirrored
        let f = 1. + (t * 17. + i as f32 * 2.3).sin() * 0.12 + (t * 29. + i as f32).sin() * 0.06;
        let (x, y) = (r.x + fx * r.w, r.y + fy * r.h);
        draw_circle(x, y, 16. * f, Color::new(1., 0.65, 0.25, 0.16));
        draw_circle(x, y, 8. * f, Color::new(1., 0.85, 0.45, 0.18));
    }
    true
}

pub fn casino(door: Vec2, age: usize, t: f32, snow: bool) {
    if painted(false, age, door, t, 0) {
        return;
    }
    let (x, y) = (door.x - 61., door.y); // x = left edge of the lot, y = ground
    match age {
        0 => cave(x, y, t, snow),
        1 => temple(x, y, t, snow),
        2 => tavern(x, y, t, snow),
        3 => saloon(x, y, t, snow),
        4 => neon(x, y, t, snow),
        _ => dome(x, y, t, snow),
    }
}

/// `frame`: 0 idle, 1 archer winding up, 2 throwing, 3 destroyed.
pub fn camp(door: Vec2, age: usize, t: f32, snow: bool, frame: usize) {
    if painted(true, age, door, t, frame) {
        return;
    }
    let (x, y) = (door.x + 61., door.y); // x = right edge of the lot
    match age {
        0 => hut(x, y, t, snow),
        1 => mud_huts(x, y, t, snow),
        2 => fort(x, y, t, snow),
        3 => stockade(x, y, t, snow),
        4 => bunker(x, y, t, snow),
        _ => spire(x, y, t, snow),
    }
}

/// Fire in a bronze bowl on a stand.
fn brazier(x: f32, y: f32, t: f32) {
    stick(x, y, x, y - 14., 2., rgb(150, 100, 50));
    poly(&[vec2(x - 7., y - 16.), vec2(x + 7., y - 16.), vec2(x + 4., y - 11.), vec2(x - 4., y - 11.)], rgb(200, 145, 65));
    torch(x, y + 2., t);
}

fn temple(x: f32, y: f32, t: f32, snow: bool) {
    let stone = rgb(226, 202, 156);
    let (l, r) = (x - 6., x + 106.);
    boxy(l - 6., y - 8., r - l + 12., 8., shade(stone, 0.88));
    boxy(l, y - 16., r - l, 8., shade(stone, 0.95));
    boxy(l + 4., y - 86., r - l - 8., 70., shade(stone, 0.72));
    let dc = x + 61.;
    boxy(dc - 17., y - 62., 34., 46., DARK_DOOR);
    draw_circle(dc, y - 30., 14., Color::new(1., 0.75, 0.35, 0.15));
    for cx in [l + 6., x + 24., x + 86., r - 18.] {
        boxy(cx, y - 84., 12., 68., stone);
        for f in 0..2 {
            draw_line(cx + 4. + f as f32 * 4., y - 82., cx + 4. + f as f32 * 4., y - 18., 1.2, shade(stone, 0.8));
        }
        boxy(cx - 3., y - 89., 18., 5., stone);
    }
    boxy(l - 4., y - 102., r - l + 8., 13., stone);
    title_c("CASINVM", x + 50., y - 91., 14., rgb(160, 100, 45));
    poly(&[vec2(l - 9., y - 102.), vec2(r + 9., y - 102.), vec2(x + 50., y - 134.)], stone);
    gloss(x + 50., y - 113., 6., rgb(210, 150, 60));
    if snow {
        draw_triangle(vec2(x + 50., y - 134.), vec2(x + 26., y - 122.), vec2(x + 74., y - 122.), WHITE);
    }
    brazier(l - 4., y - 8., t);
    brazier(r + 4., y - 8., t);
}

fn saloon(x: f32, y: f32, t: f32, snow: bool) {
    let wood = rgb(165, 112, 70);
    let (l, r) = (x - 8., x + 108.);
    boxy(l, y - 100., r - l, 100., wood);
    boxy(l + 14., y - 116., r - l - 28., 18., wood);
    for i in 1..10 {
        draw_line(l, y - i as f32 * 10., r, y - i as f32 * 10., 1.3, shade(wood, 0.85));
    }
    if snow {
        rrect(l + 12., y - 120., r - l - 24., 6., 3., WHITE);
        rrect(l - 2., y - 104., 18., 6., 3., WHITE);
        rrect(r - 16., y - 104., 18., 6., 3., WHITE);
    }
    panel(l + 18., y - 114., r - l - 36., 16., 3., rgb(240, 225, 185));
    title_c("CASINO", x + 50., y - 101., 14., rgb(170, 45, 50));
    for wx in [l + 10., r - 34.] {
        boxy(wx, y - 94., 24., 20., rgb(255, 220, 140));
        draw_triangle(vec2(wx, y - 94.), vec2(wx + 9., y - 94.), vec2(wx, y - 78.), RED_C);
        draw_triangle(vec2(wx + 24., y - 94.), vec2(wx + 15., y - 94.), vec2(wx + 24., y - 78.), RED_C);
    }
    // porch roof + posts
    boxy(l - 6., y - 60., r - l + 12., 6., shade(wood, 0.7));
    for px in [l - 2., r + 2.] {
        stick(px, y - 54., px, y, 2., shade(wood, 0.7));
    }
    title_c("SALOON", x + 50., y - 63., 13., rgb(255, 225, 140));
    // swinging doors
    let dc = x + 61.;
    boxy(dc - 20., y - 48., 40., 48., DARK_DOOR);
    let sw = (t * 2.).sin() * 2.;
    for side in [-1., 1.] {
        let (ox, ix) = (dc + side * 20., dc + side * (2. + sw.abs()));
        poly(&[vec2(ox, y - 40.), vec2(ix, y - 38.), vec2(ix, y - 16.), vec2(ox, y - 16.)], shade(wood, 1.1));
        draw_line((ox + ix) / 2., y - 38., (ox + ix) / 2., y - 17., 1.2, shade(wood, 0.7));
    }
    // lanterns under the porch
    for lx in [l + 8., r - 8.] {
        draw_circle(lx, y - 48., 10., Color::new(1., 0.8, 0.4, 0.2));
        blob(lx, y - 48., 3., rgb(255, 220, 120));
    }
    poly(&[vec2(r - 22., y), vec2(r - 6., y), vec2(r - 7., y - 18.), vec2(r - 21., y - 18.)], rgb(130, 90, 55));
    draw_line(r - 22., y - 9., r - 6., y - 9., 1.5, rgb(90, 90, 95));
}

fn dome(x: f32, y: f32, t: f32, snow: bool) {
    let (l, r) = (x - 8., x + 108.);
    let (cx, base) = (x + 50., y - 12.);
    boxy(l - 6., base, r - l + 12., 12., rgb(205, 210, 222));
    if snow {
        rrect(l - 6., base - 3., r - l + 12., 4., 2., WHITE);
    }
    let rad = 58.;
    let arc: Vec<Vec2> = (0..=16).map(|i| {
        let a = std::f32::consts::PI * (1. + i as f32 / 16.);
        vec2(cx + a.cos() * rad, base + a.sin() * rad)
    }).collect();
    poly(&arc, rgb(170, 215, 238));
    for k in 1..4 {
        let a = std::f32::consts::PI * (1. + k as f32 / 4.);
        draw_line(cx, base, cx + a.cos() * rad, base + a.sin() * rad, 1.5, rgb(130, 180, 210));
    }
    draw_line(cx - rad * 0.55, base - rad * 0.55, cx - rad * 0.2, base - rad * 0.8, 3., Color::new(1., 1., 1., 0.55));
    let glow = 0.25 + 0.15 * (t * 2.).sin();
    draw_circle(cx, base - 10., 30., Color::new(0.3, 0.9, 1., glow * 0.4));
    // hologram sign above the dome
    let (hx, hy) = (cx, base - rad - 34.);
    draw_triangle(vec2(cx - 4., base - rad), vec2(hx - 46., hy + 8.), vec2(hx + 46., hy + 8.), Color::new(0.3, 0.9, 1., 0.1));
    let jitter = if (t * 5.) as i32 % 17 == 0 { 2. } else { 0. };
    let cyan = rgb(110, 235, 255);
    for (dx, dy) in [(-2., 0.), (2., 0.), (0., -2.), (0., 2.)] {
        title_c("CASINO", hx + dx + jitter, hy + dy, 26., alpha(cyan, 0.25));
    }
    title_c("CASINO", hx + jitter, hy, 26., mix(cyan, WHITE, 0.4));
    for i in 0..5 {
        let ly = hy - 18. + i as f32 * 5. + (t * 20.) % 5.;
        draw_line(hx - 46., ly, hx + 46., ly, 1., Color::new(0.3, 0.9, 1., 0.12));
    }
    // glowing door
    let dc = x + 61.;
    draw_circle(dc, base - 20., 26., Color::new(0.3, 0.9, 1., 0.18));
    panel(dc - 16., base - 40., 32., 40., 14., rgb(60, 200, 230));
    draw_line(dc, base - 38., dc, base, 2., Color::new(1., 1., 1., 0.6));
    stick(l + 6., base, l + 6., base - 50., 1.5, rgb(170, 175, 190));
    blob(l + 6., base - 52., 3., if (t * 2.) as i32 % 2 == 0 { RED_C } else { rgb(90, 40, 40) });
}

fn mud_huts(x: f32, y: f32, t: f32, snow: bool) {
    let mud = rgb(172, 122, 82);
    let straw = rgb(215, 180, 95);
    for (cx, w, h) in [(x - 112., 34., 34.), (x - 60., 50., 46.)] {
        poly(&[vec2(cx - w, y), vec2(cx + w, y), vec2(cx + w - 4., y - h), vec2(cx - w + 4., y - h)], mud);
        poly(&[vec2(cx - w - 8., y - h + 2.), vec2(cx + w + 8., y - h + 2.), vec2(cx, y - h - w * 1.1)], straw);
        for k in 1..4 {
            let f = k as f32 / 4.;
            let yy = y - h + 2. - f * w * 1.1;
            let half = (w + 8.) * (1. - f);
            draw_line(cx - half + 2., yy, cx + half - 2., yy, 1.5, shade(straw, 0.8));
        }
        if snow {
            draw_triangle(vec2(cx, y - h - w * 1.1), vec2(cx - w * 0.4, y - h - w * 0.65), vec2(cx + w * 0.4, y - h - w * 0.65), WHITE);
        }
    }
    let dc = x - 61.;
    arch(dc, y, 30., 36., DARK_DOOR);
    // bronze gong
    let gx = x - 140.;
    stick(gx - 10., y, gx - 10., y - 46., 2., WOOD);
    stick(gx + 10., y, gx + 10., y - 46., 2., WOOD);
    stick(gx - 12., y - 44., gx + 12., y - 44., 2., WOOD);
    let swing = (t * 1.5).sin() * 1.5;
    gloss(gx + swing, y - 30., 9., rgb(205, 150, 70));
    skull(gx + swing, y - 30., 0.45);
    torch(x - 20., y, t);
}

fn stockade(x: f32, y: f32, t: f32, snow: bool) {
    let wood = rgb(110, 80, 55);
    for i in 0..10 {
        let lx = x - 130. + i as f32 * 13.5;
        let h = 70. + ((i * 53) % 13) as f32;
        let c = if i % 2 == 0 { wood } else { shade(wood, 0.88) };
        poly(&[vec2(lx, y), vec2(lx + 12., y), vec2(lx + 12., y - h), vec2(lx + 6., y - h - 8.), vec2(lx, y - h)], c);
        if snow {
            draw_circle(lx + 6., y - h - 2., 4., WHITE);
        }
    }
    stick(x - 132., y - 50., x + 4., y - 50., 3., shade(wood, 0.6));
    let dc = x - 61.;
    boxy(dc - 22., y - 46., 44., 46., DARK_DOOR);
    // cannon poking through the wall
    stick(x - 118., y - 32., x - 142., y - 36., 6., rgb(55, 55, 62));
    blob(x - 112., y - 32., 6., rgb(55, 55, 62));
    for (bx, by) in [(x - 22., y), (x - 10., y)] {
        poly(&[vec2(bx - 6., by), vec2(bx + 6., by), vec2(bx + 5., by - 14.), vec2(bx - 5., by - 14.)], rgb(140, 95, 55));
        draw_line(bx - 6., by - 7., bx + 6., by - 7., 1.2, rgb(80, 80, 85));
    }
    // jolly roger
    let px = x - 110.;
    stick(px, y - 80., px, y - 140., 1.5, rgb(110, 100, 110));
    let w = (t * 3.).sin() * 2.;
    poly(&[vec2(px, y - 139.), vec2(px - 32., y - 137. + w), vec2(px - 32., y - 110. + w), vec2(px, y - 112.)], rgb(35, 32, 40));
    skull(px - 16., y - 126. + w, 0.6);
    torch(dc - 40., y, t);
}

fn spire(x: f32, y: f32, t: f32, snow: bool) {
    let metal = rgb(70, 52, 92);
    let cx = x - 62.;
    poly(&[vec2(cx - 52., y), vec2(cx + 52., y), vec2(cx + 18., y - 120.), vec2(cx - 18., y - 120.)], metal);
    for k in 0..4 {
        let f = k as f32 / 4.;
        let pulse = 0.4 + 0.4 * ((t * 3. - k as f32).sin() * 0.5 + 0.5);
        let half = 52. - f * 34. - 4.;
        draw_line(cx - half, y - 10. - f * 110., cx + half, y - 10. - f * 110., 2., Color::new(1., 0.25, 0.3, pulse));
    }
    if snow {
        rrect(cx - 20., y - 124., 40., 5., 2., WHITE);
    }
    let orb = vec2(cx, y - 134. + (t * 2.).sin() * 3.);
    draw_circle(orb.x, orb.y, 18., Color::new(1., 0.2, 0.3, 0.25));
    gloss(orb.x, orb.y, 8., rgb(240, 70, 80));
    // portal door
    let dc = x - 61.;
    draw_ellipse(dc, y - 22., 22., 26., 0., INK);
    draw_ellipse(dc, y - 22., 19.5, 23.5, 0., rgb(40, 10, 30));
    for i in 0..3 {
        let k = (t * 0.8 + i as f32 / 3.) % 1.;
        draw_ellipse_lines(dc, y - 22., 19. * (1. - k), 23. * (1. - k), 0., 2., Color::new(1., 0.3, 0.4, 0.7 * k));
    }
    skull(cx + 30., y - 60., 0.6);
}

fn torch(x: f32, y: f32, t: f32) {
    stick(x, y, x, y - 18., 2.5, rgb(110, 75, 50));
    let f = 1. + (t * 18. + x).sin() * 0.15 + (t * 31.).sin() * 0.08;
    draw_circle(x, y - 24., 16. * f, Color::new(1., 0.6, 0.2, 0.14));
    let tip = vec2(x + (t * 9. + x).sin() * 1.5, y - 19. - 14. * f);
    draw_triangle(vec2(x - 5., y - 19.), vec2(x + 5., y - 19.), tip, rgb(240, 120, 40));
    draw_triangle(vec2(x - 3., y - 19.), vec2(x + 3., y - 19.), vec2(x, y - 19. - 8. * f), rgb(255, 220, 110));
}

fn flag(x: f32, top: f32, base: f32, dir: f32, c: Color, t: f32) {
    stick(x, base, x, top, 1.5, rgb(110, 100, 110));
    let w = (t * 3. + x).sin() * 3.;
    poly(&[vec2(x, top + 1.), vec2(x + dir * 26., top + 9. + w), vec2(x, top + 18.)], c);
}

/// Arched doorway, bottom-center at (cx, y).
fn arch(cx: f32, y: f32, w: f32, h: f32, c: Color) {
    let r = w / 2.;
    draw_circle(cx, y - h + r, r + 2.5, INK);
    draw_rectangle(cx - r - 2.5, y - h + r, w + 5., h - r, INK);
    draw_circle(cx, y - h + r, r, c);
    draw_rectangle(cx - r, y - h + r, w, h - r, c);
}

// ---------- the casino ----------

fn cave(x: f32, y: f32, t: f32, snow: bool) {
    let rock = rgb(150, 138, 125);
    let lumps = [(x + 6., y - 36., 44.), (x + 58., y - 50., 48.), (x + 104., y - 24., 28.), (x + 28., y - 82., 30.), (x + 80., y - 88., 26.)];
    for &(cx, cy, r) in &lumps {
        draw_circle(cx, cy, r + 2.5, INK);
    }
    for &(cx, cy, r) in &lumps {
        draw_circle(cx, cy, r, rock);
    }
    for &(cx, cy, r) in &lumps {
        draw_circle(cx - r * 0.3, cy - r * 0.35, r * 0.42, shade(rock, 1.1));
        draw_line(cx + r * 0.1, cy + r * 0.1, cx + r * 0.45, cy + r * 0.3, 2., shade(rock, 0.75));
        let cap = if snow { WHITE } else { rgb(110, 150, 85) };
        draw_ellipse(cx - r * 0.1, cy - r * 0.92, r * 0.45, r * 0.16, 0., cap);
    }
    let cx = x + 61.;
    arch(cx, y, 48., 54., DARK_DOOR);
    draw_circle(cx, y - 14., 18., Color::new(1., 0.72, 0.35, 0.18)); // lamplight from inside
    coin(cx - 9., y - 5., 4.);
    coin(cx + 7., y - 4., 4.);
    coin(cx - 1., y - 10., 4.);
    // carved stone slab
    let slab = rgb(188, 180, 166);
    poly(&[vec2(x + 6., y - 120.), vec2(x + 102., y - 124.), vec2(x + 106., y - 92.), vec2(x + 2., y - 88.)], slab);
    draw_line(x + 10., y - 117., x + 98., y - 121., 2., shade(slab, 1.1));
    let tw = title_w("CASINO", 26.);
    title_at("CASINO", x + 54. - tw / 2. + 1.2, y - 96.5, 26., shade(slab, 1.15)); // engraved highlight
    title_at("CASINO", x + 54. - tw / 2., y - 98., 26., rgb(92, 82, 76));
    torch(x + 28., y, t);
    torch(x + 95., y, t);
}

fn tavern(x: f32, y: f32, t: f32, snow: bool) {
    let plaster = rgb(236, 222, 192);
    let beam = rgb(105, 70, 44);
    let roof = rgb(168, 74, 56);
    let (l, r) = (x - 8., x + 108.);
    let cx = x + 50.;
    // chimney + smoke sit behind the roof
    boxy(x + 74., y - 140., 13., 34., rgb(150, 142, 138));
    for i in 0..3 {
        let k = (t * 0.4 + i as f32 / 3.) % 1.;
        draw_circle(x + 80. + k * 14., y - 146. - k * 36., 5. + k * 7., Color::new(0.85, 0.85, 0.85, 0.5 * (1. - k)));
    }
    boxy(l, y - 14., r - l, 14., rgb(150, 145, 140));
    for i in 0..6 {
        draw_line(l + 4. + i as f32 * 20., y - 14., l + 4. + i as f32 * 20., y, 1.5, rgb(120, 115, 112));
    }
    boxy(l, y - 86., r - l, 72., plaster);
    for bx in [l + 2., x + 32., x + 90., r - 3.] {
        draw_line(bx, y - 86., bx, y - 14., 5., beam);
    }
    draw_line(l, y - 52., r, y - 52., 5., beam);
    draw_line(l + 2., y - 52., x + 32., y - 86., 4., beam);
    draw_line(x + 90., y - 86., r - 3., y - 52., 4., beam);
    for wx in [l + 9., r - 25.] {
        boxy(wx, y - 44., 18., 18., rgb(255, 225, 130));
        draw_line(wx + 9., y - 44., wx + 9., y - 26., 2., beam);
        draw_line(wx, y - 35., wx + 18., y - 35., 2., beam);
    }
    // roof with tile rows
    let (rl, rr, apex) = (l - 12., r + 12., vec2(cx, y - 152.));
    poly(&[vec2(rl, y - 86.), vec2(rr, y - 86.), apex], roof);
    for k in 1..5 {
        let f = k as f32 / 5.;
        let yy = y - 86. - f * 66.;
        let half = (rr - rl) / 2. * (1. - f);
        draw_line(cx - half + 3., yy, cx + half - 3., yy, 2., shade(roof, 0.78));
    }
    if snow {
        draw_triangle(apex, vec2(cx - (rr - rl) * 0.17, y - 129.), vec2(cx + (rr - rl) * 0.17, y - 129.), WHITE);
        draw_rectangle(rl + 2., y - 89., rr - rl - 4., 4., WHITE);
    }
    flag(cx, y - 186., y - 152., 1., TEAL, t);
    // arched wooden door
    let dc = x + 61.;
    arch(dc, y, 42., 48., WOOD);
    for i in 0..3 {
        let px = dc - 10.5 + i as f32 * 10.5;
        draw_line(px, y - 40., px, y, 1.5, shade(WOOD, 0.7));
    }
    draw_circle_lines(dc + 11., y - 22., 3., 1.5, rgb(70, 70, 75));
    // hanging sign on the gable
    let (sx, sy) = (cx - 50., y - 116.);
    draw_line(sx + 12., sy - 10., sx + 12., sy, 1.5, rgb(70, 70, 75));
    draw_line(sx + 88., sy - 10., sx + 88., sy, 1.5, rgb(70, 70, 75));
    panel(sx, sy, 100., 22., 4., rgb(128, 84, 50));
    title_c("Ye Olde Casino", sx + 50., sy + 16., 15., rgb(250, 225, 150));
}

fn neon(x: f32, y: f32, t: f32, snow: bool) {
    let wall = rgb(58, 44, 80);
    let (l, r) = (x - 8., x + 108.);
    for (i, side) in [(0, -1.), (1, 1.)] {
        let a = (t * 0.7 + i as f32 * 1.7).sin() * 0.35 + side * 0.25;
        let base = vec2(if i == 0 { l + 10. } else { r - 10. }, y - 136.);
        let (d1, d2) = (vec2((a - 0.12).sin(), -(a - 0.12).cos()) * 170., vec2((a + 0.12).sin(), -(a + 0.12).cos()) * 170.);
        draw_triangle(base, base + d1, base + d2, Color::new(1., 0.95, 0.7, 0.08));
    }
    // rounded sticker shapes: dark outline under each fill
    let sticker = |x: f32, y: f32, w: f32, h: f32, r: f32, c: Color| {
        rrect(x - 3., y - 3., w + 6., h + 6., r + 3., INK);
        rrect(x, y, w, h, r, c);
    };
    sticker(l, y - 130., r - l, 132., 18., wall);
    for i in 0..5 {
        let glow = 0.25 + 0.2 * ((t * 3. + i as f32).sin() * 0.5 + 0.5);
        rrect(l + 10. + i as f32 * 23.5, y - 78., 5., 58., 2.5, Color::new(1., 0.45, 0.8, glow));
    }
    sticker(l - 6., y - 146., r - l + 12., 18., 9., rgb(240, 200, 70));
    for i in 0..12 {
        let on = ((t * 8.) as i32 + i) % 3 != 0;
        draw_circle(l + 2. + i as f32 * 10.2, y - 135., 2.4, if on { WHITE } else { rgb(190, 140, 60) });
    }
    if snow {
        rrect(l - 6., y - 146., r - l + 12., 7., 3., WHITE);
    }
    // star on top
    let (sx, sy) = (x + 50., y - 156.);
    let pulse = 1. + (t * 4.).sin() * 0.08;
    draw_circle(sx, sy, 16. * pulse, Color::new(1., 0.85, 0.3, 0.2));
    for k in 0..5 {
        let a = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::TAU / 5.;
        let (b1, b2) = (a - 0.6, a + 0.6);
        draw_triangle(vec2(sx + a.cos() * 13. * pulse, sy + a.sin() * 13. * pulse), vec2(sx + b1.cos() * 5., sy + b1.sin() * 5.), vec2(sx + b2.cos() * 5., sy + b2.sin() * 5.), GOLD_C);
    }
    draw_circle(sx, sy, 5., GOLD_C);
    // neon sign
    sticker(x + 1., y - 120., 100., 34., 17., rgb(28, 20, 38));
    let flicker = (t * 7.) as i32 % 29 == 0;
    let pink = rgb(255, 95, 185);
    let (tw, size) = (title_w("CASINO", 26.), 26.);
    let (tx, ty) = (x + 51. - tw / 2., y - 94.);
    if !flicker {
        for (dx, dy) in [(-2., 0.), (2., 0.), (0., -2.), (0., 2.), (-3., -1.), (3., 1.)] {
            title_at("CASINO", tx + dx, ty + dy, size, alpha(pink, 0.22));
        }
    }
    title_at("CASINO", tx, ty, size, if flicker { shade(pink, 0.5) } else { mix(pink, WHITE, 0.45) });
    // glass doors
    let dc = x + 61.;
    sticker(dc - 24., y - 52., 48., 54., 20., rgb(150, 200, 230)); // round-topped glass doors
    draw_line(dc, y - 50., dc, y, 2.5, GOLD_C);
    draw_line(dc - 14., y - 8., dc - 6., y - 40., 3., Color::new(1., 1., 1., 0.45));
    draw_line(dc + 6., y - 8., dc + 14., y - 40., 3., Color::new(1., 1., 1., 0.45));
    sticker(dc - 32., y - 64., 64., 9., 4.5, rgb(200, 45, 70)); // awning
}

// ---------- the goblin camp ----------

fn hut(x: f32, y: f32, t: f32, snow: bool) {
    let cx = x - 62.;
    let hide = rgb(190, 150, 105);
    stick(cx - 10., y - 92., cx + 16., y - 122., 2.5, WOOD);
    stick(cx + 10., y - 92., cx - 15., y - 120., 2.5, WOOD);
    poly(&[vec2(cx - 60., y), vec2(cx + 60., y), vec2(cx, y - 100.)], hide);
    poly(&[vec2(cx + 18., y - 60.), vec2(cx + 34., y - 58.), vec2(cx + 38., y - 34.), vec2(cx + 22., y - 36.)], shade(hide, 0.85));
    draw_line(cx, y - 100., cx - 32., y, 1.5, shade(hide, 0.75));
    draw_line(cx, y - 100., cx + 32., y, 1.5, shade(hide, 0.75));
    if snow {
        draw_triangle(vec2(cx, y - 100.), vec2(cx - 17., y - 72.), vec2(cx + 17., y - 72.), WHITE);
    }
    poly(&[vec2(cx - 22., y), vec2(cx + 22., y), vec2(cx, y - 52.)], DARK_DOOR);
    // skull totem
    let tx = cx - 50.;
    stick(tx, y, tx, y - 78., 3., WOOD);
    skull(tx, y - 84., 0.9);
    tri(vec2(tx - 9., y - 90.), vec2(tx - 4., y - 92.), vec2(tx - 16., y - 102.), CREAM);
    tri(vec2(tx + 9., y - 90.), vec2(tx + 4., y - 92.), vec2(tx + 16., y - 102.), CREAM);
    stick(cx + 42., y - 3., cx + 56., y - 7., 1.5, CREAM);
    torch(cx + 48., y, t);
}

fn fort(x: f32, y: f32, t: f32, snow: bool) {
    for i in 0..10 {
        let lx = x - 130. + i as f32 * 13.5;
        let h = 76. + ((i * 37) % 9) as f32;
        let c = if i % 2 == 0 { WOOD } else { shade(WOOD, 0.88) };
        poly(&[vec2(lx, y), vec2(lx + 12., y), vec2(lx + 12., y - h), vec2(lx + 6., y - h - 10.), vec2(lx, y - h)], c);
        if snow {
            draw_circle(lx + 6., y - h - 3., 4., WHITE);
        }
    }
    stick(x - 132., y - 58., x + 4., y - 58., 3., shade(WOOD, 0.65));
    stick(x - 132., y - 24., x + 4., y - 24., 3., shade(WOOD, 0.65));
    let dc = x - 61.;
    boxy(dc - 22., y - 48., 44., 48., DARK_DOOR);
    poly(&[vec2(dc - 22., y - 48.), vec2(dc - 34., y - 44.), vec2(dc - 34., y + 2.), vec2(dc - 22., y)], shade(WOOD, 0.8));
    poly(&[vec2(dc + 22., y - 48.), vec2(dc + 34., y - 44.), vec2(dc + 34., y + 2.), vec2(dc + 22., y)], shade(WOOD, 0.8));
    torch(dc - 42., y, t);
    torch(dc + 42., y, t);
    let px = x - 118.;
    stick(px, y - 90., px, y - 140., 1.5, rgb(110, 100, 110));
    let w = (t * 3.).sin() * 2.;
    poly(&[vec2(px, y - 139.), vec2(px - 30., y - 137. + w), vec2(px - 30., y - 110. + w), vec2(px, y - 112.)], RED_C);
    skull(px - 15., y - 126. + w, 0.55);
}

fn bunker(x: f32, y: f32, t: f32, snow: bool) {
    let metal = rgb(118, 116, 124);
    for i in 0..7 {
        let sx = x - 126. + i as f32 * 20.;
        tri(vec2(sx, y - 94.), vec2(sx + 10., y - 94.), vec2(sx + 5., y - 108.), rgb(160, 160, 168));
    }
    poly(&[vec2(x - 134., y), vec2(x + 8., y), vec2(x + 8., y - 94.), vec2(x - 124., y - 94.)], metal);
    for i in 0..13 {
        let lx = x - 126. + i as f32 * 10.;
        draw_line(lx, y - 90., lx, y - 4., 1.5, shade(metal, 0.82));
    }
    draw_rectangle(x - 128., y - 94., 136., 6., shade(metal, 0.7));
    if snow {
        rrect(x - 128., y - 100., 138., 7., 3., WHITE);
    }
    draw_circle(x - 30., y - 66., 17., alpha(RED_C, 0.85));
    skull(x - 30., y - 66., 1.05);
    // warning light
    let on = (t * 3.) as i32 % 2 == 0;
    if on {
        draw_circle(x - 100., y - 102., 12., Color::new(1., 0.2, 0.2, 0.25));
    }
    blob(x - 100., y - 100., 4.5, if on { rgb(255, 70, 60) } else { rgb(130, 40, 40) });
    // garage gate with hazard stripes
    let dc = x - 61.;
    boxy(dc - 25., y - 46., 50., 46., rgb(45, 40, 52));
    for i in 0..3 {
        draw_line(dc - 25., y - 35. + i as f32 * 11., dc + 25., y - 35. + i as f32 * 11., 2., rgb(80, 75, 92));
    }
    draw_rectangle(dc - 25., y - 56., 50., 9., rgb(240, 190, 50));
    for i in 0..6 {
        let sx = dc - 25. + i as f32 * 9.;
        draw_triangle(vec2(sx, y - 47.), vec2(sx + 4., y - 47.), vec2(sx + 8., y - 56.), INK);
        draw_triangle(vec2(sx, y - 47.), vec2(sx + 8., y - 56.), vec2(sx + 4., y - 56.), INK);
    }
    flag(x - 8., y - 140., y - 94., -1., RED_C, t);
}
