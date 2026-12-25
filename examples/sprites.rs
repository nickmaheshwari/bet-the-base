//! Dev tool: turns AI-generated art into the small, consistent sprites the game embeds.
//!
//! Sheets: assets/sheets/<name>.(png|jpg|jpeg) on a magenta background, either
//!         4x2 = 8 frames or 5x2 = 10 frames (grid detected from the aspect ratio: 2:1 or 16:9 -> 4 columns,
//!         2.5:1 -> 5). Output: assets/sprites/<name>.png, frames side by side, FRAME_H tall.
//! Singles: assets/singles/<name> (logo, props; up to SINGLE_MAX) and assets/bases/<name> (up to BASE_MAX),
//!         on magenta -> keyed, trimmed and scaled so the longest side fits the limit.
//!
//! To make art from many generations read as one set ("less AI slop"):
//! - every image except the logo is snapped to ONE shared palette built from all inputs (median cut), and
//! - every sheet gets the same uniform outer outline after downscaling.
//!
//! Also writes assets/sprites/manifest.txt ("<name> <frames>") so the game knows each strip's frame count.
//!
//! Run: cargo run --release --example sprites
use image::{imageops, Rgba, RgbaImage};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const ROWS: u32 = 2;
const FRAME_H: u32 = 128; // units draw ~45-70px tall, so this leaves headroom for hi-dpi without bloating the web build
const SINGLE_MAX: u32 = 760; // the logo draws at most ~600px wide on the 1280x720 canvas
const PROP_MAX: u32 = 200; // map props draw ~20-70px; ~3x headroom
const ICON_MAX: u32 = 128; // casino icons (chips, slot symbols) draw ~25-60px
const BASE_MAX: u32 = 360;
const BASE_FRAME_H: u32 = 300; // base sheet frames draw ~150-190px tall; 2x headroom // bases draw ~160px tall; 2x headroom for hi-dpi without bloating the web build
const OUTLINE: [u8; 3] = [52, 42, 55];
const PALETTE_SIZE: usize = 64;
const OUTLINE_PX: f32 = 1.2; // uniform outer outline on sheets, in output pixels

/// Per-sheet fixes for frames the generator drew at the wrong scale: (name contains, frame index, scale).
/// Gemini drew the dino riders' "dead" frame at roughly 60% size.
const FRAME_SCALES: &[(&str, usize, f32)] = &[("dino", 9, 1.6)];

/// Images kept in their original colors (gradients/glows that a small palette would band).
fn keeps_colors(name: &str) -> bool {
    name.contains("logo") || name.starts_with("chips") || name.starts_with("slot_icons") || name.ends_with("_cards")
}

fn main() {
    let out_dir = Path::new("assets/sprites");
    std::fs::create_dir_all(out_dir).expect("create assets/sprites");
    // (folder, max size of the longest side for single images; 0 = frame sheet)
    let mut inputs: Vec<(PathBuf, String, u32, RgbaImage)> = vec![];
    // map_stuff holds 4x2 prop sheets that get split into one image per prop
    for (dir, single) in [("assets/sheets", 0), ("assets/sheets/legends", 0), ("assets/singles", SINGLE_MAX), ("assets/bases", BASE_MAX), ("assets/map_stuff", PROP_MAX), ("assets/icons", ICON_MAX)] {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
        paths.sort();
        for path in paths {
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            if !matches!(ext.as_str(), "png" | "jpg" | "jpeg") {
                continue;
            }
            // map_stuff also holds whole-image atlases the game loads directly (terrain, landmarks, casino_floor)
            if dir == "assets/map_stuff" && !path.to_string_lossy().contains("_map_assets") {
                continue;
            }
            match image::open(&path) {
                Ok(i) => {
                    let mut img = i.to_rgba8();
                    img.pixels_mut().for_each(key);
                    let name = path.file_stem().unwrap().to_string_lossy().to_string();
                    inputs.push((path, name, single, img));
                }
                Err(e) => eprintln!("skipping {}: {e}", path.display()),
            }
        }
    }

    // one palette for everything (except images that keep their colors)
    let mut samples = vec![];
    for (_, name, _, img) in &inputs {
        if keeps_colors(name) {
            continue;
        }
        samples.extend(img.pixels().step_by(7).filter(|p| p[3] == 255).map(|p| [p[0], p[1], p[2]]));
    }
    let palette = median_cut(samples, PALETTE_SIZE);
    println!("shared palette: {} colors", palette.len());

    let mut manifest = String::new();
    for (path, name, single, mut img) in inputs {
        if !keeps_colors(&name) {
            quantize(&mut img, &palette);
        }
        if name.ends_with("_cards") {
            // a suit of playing cards, A..K: 7 on the top row, 6 below, found by the magenta gaps between them
            let cards = split_cards(&img);
            assert_eq!(cards.len(), 13, "{name}: expected 13 cards, found {}", cards.len());
            for (i, card) in cards.into_iter().enumerate() {
                let name = format!("{name}_{i}");
                let k = ICON_MAX as f32 / card.height() as f32;
                let result = imageops::resize(&card, (card.width() as f32 * k).round() as u32, ICON_MAX, imageops::FilterType::Lanczos3);
                result.save(out_dir.join(format!("{name}.png"))).expect("write sprite");
                manifest += &format!("{name} 1
");
            }
            println!("{} -> 13 cards", path.display());
            continue;
        }
        if single == PROP_MAX || single == ICON_MAX {
            // icon sheets: chips are 5x2 (1, 5, 10, 50, 100; then stacks), slot icons 3x2 (7, star, bell, bomb, cherry, coin)
            let cols = if name == "slot_icons" { 3 } else if single == ICON_MAX { 5 } else { 4 };
            for (i, prop) in split_grid(&img, cols).into_iter().enumerate() {
                let name = format!("{name}_{i}");
                let result = process_single(prop, &name, single);
                result.save(out_dir.join(format!("{name}.png"))).expect("write sprite");
                manifest += &format!("{name} 1
");
                println!("{} #{i} -> {name}.png ({}x{})", path.display(), result.width(), result.height());
            }
            continue;
        }
        // `*_sheet` images in assets/bases are one-row animation strips (idle, windup, throw, destroyed)
        let (result, frames) = if single == BASE_MAX && name.ends_with("_sheet") {
            process(img, &name, 1, BASE_FRAME_H, None)
        } else if single > 0 {
            (process_single(img, &name, single), 1)
        } else {
            // legend sheets are always 5x2 (idle 1-4, walk 5-6, windup, attack, follow-through, power), but their cells are wide
            let cols = path.parent().is_some_and(|d| d.ends_with("legends")).then_some(5);
            process(img, &name, ROWS, FRAME_H, cols)
        };
        let out = out_dir.join(format!("{name}.png"));
        result.save(&out).expect("write sprite");
        manifest += &format!("{name} {frames}\n");
        println!("{} -> {} ({}x{}, {frames} frame{})", path.display(), out.display(), result.width(), result.height(), if frames == 1 { "" } else { "s" });
    }
    // keep entries for strips whose source sheet was removed (e.g. older legend strips still in use)
    let old = std::fs::read_to_string(out_dir.join("manifest.txt")).unwrap_or_default();
    let have: std::collections::HashSet<String> = manifest.lines().filter_map(|l| l.split(' ').next()).map(String::from).collect();
    for line in old.lines() {
        let name = line.split(' ').next().unwrap_or("");
        if !have.contains(name) && out_dir.join(format!("{name}.png")).exists() {
            manifest += &format!("{line}
");
        }
    }
    std::fs::write(out_dir.join("manifest.txt"), manifest).expect("write manifest");
}

/// Magenta background -> transparent. Soft edge pixels take the outline color so no pink fringe survives
/// the JPEG artifacts or the downscale.
fn key(p: &mut Rgba<u8>) {
    let [r, g, b, _] = p.0;
    let magenta = r.min(b) as f32 - g as f32;
    let a = ((190. - magenta) / 110.).clamp(0., 1.);
    if a < 1. {
        p.0 = [OUTLINE[0], OUTLINE[1], OUTLINE[2], (a * 255.) as u8];
    }
}

/// Median-cut palette: repeatedly split the color box with the widest spread (weighted by size).
fn median_cut(samples: Vec<[u8; 3]>, n: usize) -> Vec<[u8; 3]> {
    if samples.is_empty() {
        return vec![OUTLINE];
    }
    let spread = |b: &[[u8; 3]]| {
        (0..3).map(|c| {
            let (lo, hi) = b.iter().fold((255u8, 0u8), |(lo, hi), p| (lo.min(p[c]), hi.max(p[c])));
            (c, (hi - lo) as usize)
        }).max_by_key(|t| t.1).unwrap()
    };
    let mut boxes = vec![samples];
    while boxes.len() < n {
        let Some((i, ch)) = boxes.iter().enumerate().filter(|(_, b)| b.len() > 1).map(|(i, b)| {
            let (c, r) = spread(b);
            (i, c, r * b.len())
        }).filter(|t| t.2 > 0).max_by_key(|t| t.2).map(|t| (t.0, t.1)) else { break };
        let mut b = boxes.swap_remove(i);
        b.sort_unstable_by_key(|p| p[ch]);
        let hi = b.split_off(b.len() / 2);
        boxes.push(b);
        boxes.push(hi);
    }
    boxes.iter().map(|b| {
        let s = b.iter().fold([0u64; 3], |a, p| [a[0] + p[0] as u64, a[1] + p[1] as u64, a[2] + p[2] as u64]);
        let n = b.len() as u64;
        [(s[0] / n) as u8, (s[1] / n) as u8, (s[2] / n) as u8]
    }).collect()
}

fn nearest(palette: &[[u8; 3]], c: [u8; 3]) -> [u8; 3] {
    *palette.iter().min_by_key(|p| {
        let d = |i: usize, w: i32| w * (p[i] as i32 - c[i] as i32).pow(2);
        d(0, 2) + d(1, 4) + d(2, 3)
    }).unwrap()
}

/// Snap opaque pixels to the shared palette (edges stay soft; they already carry the outline color).
fn quantize(img: &mut RgbaImage, palette: &[[u8; 3]]) {
    let mut cache: HashMap<[u8; 3], [u8; 3]> = HashMap::new();
    for p in img.pixels_mut().filter(|p| p[3] == 255) {
        let c = [p[0], p[1], p[2]];
        let q = *cache.entry(c).or_insert_with(|| nearest(palette, c));
        p.0 = [q[0], q[1], q[2], 255];
    }
}

/// Uniform outer outline: transparent pixels near solid ones become outline color (anti-aliased by distance).
fn add_outline(img: &mut RgbaImage, r: f32) {
    let src = img.clone();
    let (w, h) = (img.width() as i32, img.height() as i32);
    let ri = r.ceil() as i32;
    for y in 0..h {
        for x in 0..w {
            let p = *src.get_pixel(x as u32, y as u32);
            if p[3] >= 250 {
                continue;
            }
            let mut d = f32::MAX;
            for dy in -ri..=ri {
                for dx in -ri..=ri {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx >= 0 && ny >= 0 && nx < w && ny < h && src.get_pixel(nx as u32, ny as u32)[3] >= 160 {
                        d = d.min(((dx * dx + dy * dy) as f32).sqrt());
                    }
                }
            }
            let oa = (r + 0.5 - d).clamp(0., 1.);
            if oa <= 0. {
                continue;
            }
            let fa = p[3] as f32 / 255.;
            let out_a = fa + oa * (1. - fa);
            let mix = |c: u8, o: u8| ((c as f32 * fa + o as f32 * oa * (1. - fa)) / out_a.max(1e-3)).round() as u8;
            img.put_pixel(x as u32, y as u32, Rgba([mix(p[0], OUTLINE[0]), mix(p[1], OUTLINE[1]), mix(p[2], OUTLINE[2]), (out_a * 255.).round() as u8]));
        }
    }
}

/// Content box of one cell in cell coordinates: (x0, y0, x1, y1), inclusive.
fn content_box(img: &RgbaImage, ox: u32, oy: u32, cw: u32, ch: u32) -> Option<(f32, f32, f32, f32)> {
    let (mut x0, mut y0, mut x1, mut y1) = (cw, ch, 0, 0);
    for y in 0..ch {
        for x in 0..cw {
            if img.get_pixel(ox + x, oy + y)[3] > 40 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    (x1 > x0 && y1 > y0).then_some((x0 as f32, y0 as f32, x1 as f32, y1 as f32))
}

fn process_single(img: RgbaImage, name: &str, max: u32) -> RgbaImage {
    let (w, h) = (img.width(), img.height());
    let b = content_box(&img, 0, 0, w, h).unwrap_or_else(|| panic!("{name}: no content (is the background magenta?)"));
    let pad = 8.;
    let (x0, y0) = ((b.0 - pad).max(0.) as u32, (b.1 - pad).max(0.) as u32);
    let (x1, y1) = ((b.2 + pad).min(w as f32 - 1.) as u32, (b.3 + pad).min(h as f32 - 1.) as u32);
    let crop = imageops::crop_imm(&img, x0, y0, x1 - x0 + 1, y1 - y0 + 1).to_image();
    let k = (max as f32 / crop.width().max(crop.height()) as f32).min(1.);
    imageops::resize(&crop, (crop.width() as f32 * k).round() as u32, (crop.height() as f32 * k).round() as u32, imageops::FilterType::Lanczos3)
}

/// Finds the cards on a playing-card sheet: in each half (row), runs of columns with card pixels, each cropped
/// tight to its card. Left to right, top row first.
fn split_cards(img: &RgbaImage) -> Vec<RgbaImage> {
    let half = img.height() / 2;
    let mut out = vec![];
    for oy in [0, half] {
        let solid = |x: u32| (oy..oy + half).filter(|&y| img.get_pixel(x, y)[3] > 128).count() > 40;
        let mut x = 0;
        while x < img.width() {
            if !solid(x) {
                x += 1;
                continue;
            }
            let x0 = x;
            while x < img.width() && solid(x) {
                x += 1;
            }
            if x - x0 > 40 {
                let b = content_box(img, x0, oy, x - x0, half).expect("card");
                let (bx, by) = (x0 + b.0 as u32, oy + b.1 as u32);
                out.push(imageops::crop_imm(img, bx, by, (b.2 - b.0) as u32 + 1, (b.3 - b.1) as u32 + 1).to_image());
            }
        }
    }
    out
}

/// Cuts a `cols`x2 sheet into its cells (left to right, top row first).
fn split_grid(img: &RgbaImage, cols: u32) -> Vec<RgbaImage> {
    let (cw, ch) = (img.width() / cols, img.height() / ROWS);
    (0..cols * ROWS).map(|i| imageops::crop_imm(img, (i % cols) * cw, (i / cols) * ch, cw, ch).to_image()).collect()
}

/// Returns the frame strip and its frame count.
/// `rows` = 2 for unit/tower sheets, 1 for base sheets; `frame_h` = output frame height.
/// `cols` forces the column count; otherwise it's guessed from the aspect ratio (4 or 5).
fn process(img: RgbaImage, name: &str, rows: u32, frame_h: u32, cols: Option<u32>) -> (RgbaImage, usize) {
    let cols = cols.unwrap_or(((img.width() as f32 * rows as f32 / img.height() as f32).round() as u32).clamp(4, 5));
    let n = (cols * rows) as usize;
    let (cw, ch) = (img.width() / cols, img.height() / rows);
    let scale = |i: usize| FRAME_SCALES.iter().find(|(s, f, _)| name.contains(s) && *f == i).map_or(1., |e| e.2);
    let boxes: Vec<_> = (0..n)
        .map(|i| content_box(&img, (i as u32 % cols) * cw, (i as u32 / cols) * ch, cw, ch).unwrap_or_else(|| panic!("{name}: frame {} is empty (is the background magenta?)", i + 1)))
        .collect();
    // Rescaled frames grow around the cell's center line and the feet line (bottom of the unscaled frames).
    let feet = (0..n).filter(|&i| scale(i) == 1.).map(|i| boxes[i].3).fold(0., f32::max);
    let cx = cw as f32 / 2.;
    let placed: Vec<(f32, f32, f32, f32)> = boxes.iter().enumerate().map(|(i, b)| {
        let k = scale(i);
        (cx + (b.0 - cx) * k, feet + (b.1 - feet) * k, cx + (b.2 - cx) * k, feet + (b.3 - feet) * k)
    }).collect();
    // One frame box (the union over all frames) keeps every frame aligned; the padding leaves room for the outline.
    let pad = 24.;
    let ux0 = placed.iter().map(|b| b.0).fold(f32::MAX, f32::min) - pad;
    let uy0 = placed.iter().map(|b| b.1).fold(f32::MAX, f32::min) - pad;
    let ux1 = placed.iter().map(|b| b.2).fold(f32::MIN, f32::max) + pad;
    let uy1 = placed.iter().map(|b| b.3).fold(f32::MIN, f32::max) + pad;
    let s = frame_h as f32 / (uy1 - uy0);
    let fw = ((ux1 - ux0) * s).round() as u32;
    let mut strip = RgbaImage::new(fw * n as u32, frame_h);
    for i in 0..n {
        let b = boxes[i];
        let (bw, bh) = ((b.2 - b.0 + 1.) as u32, (b.3 - b.1 + 1.) as u32);
        let cell = imageops::crop_imm(&img, (i as u32 % cols) * cw + b.0 as u32, (i as u32 / cols) * ch + b.1 as u32, bw, bh).to_image();
        let k = scale(i) * s;
        let small = imageops::resize(&cell, ((bw as f32 * k).round() as u32).max(1), ((bh as f32 * k).round() as u32).max(1), imageops::FilterType::Lanczos3);
        let (dx, dy) = ((placed[i].0 - ux0) * s, (placed[i].1 - uy0) * s);
        imageops::overlay(&mut strip, &small, i as i64 * fw as i64 + dx.round() as i64, dy.round() as i64);
    }
    add_outline(&mut strip, OUTLINE_PX);
    (strip, n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_magenta_but_keeps_art() {
        let mut bg = Rgba([255, 0, 255, 255]);
        key(&mut bg);
        assert_eq!(bg[3], 0);
        for c in [[240, 200, 165], [200, 60, 60], [52, 42, 55], [110, 80, 55]] {
            let mut p = Rgba([c[0], c[1], c[2], 255]);
            key(&mut p);
            assert_eq!(p[3], 255, "{c:?} should stay opaque");
        }
    }

    #[test]
    fn palette_snaps_to_nearest() {
        let pal = median_cut(vec![[250, 10, 10]; 50].into_iter().chain(vec![[10, 10, 250]; 50]).collect(), 2);
        assert_eq!(pal.len(), 2);
        assert_eq!(nearest(&pal, [230, 30, 20]), [250, 10, 10]);
        assert_eq!(nearest(&pal, [20, 40, 220]), [10, 10, 250]);
    }

    #[test]
    fn outline_rings_solid_pixels() {
        let mut img = RgbaImage::new(7, 7);
        img.put_pixel(3, 3, Rgba([255, 255, 255, 255]));
        add_outline(&mut img, 1.2);
        assert_eq!(img.get_pixel(3, 3)[0], 255); // the art itself is untouched
        assert!(img.get_pixel(4, 3)[3] > 150); // neighbor became (anti-aliased) outline
        assert_eq!(img.get_pixel(6, 6)[3], 0); // far pixels stay clear
    }
}
