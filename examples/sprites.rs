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
const LEVER_H: u32 = 200; // the slot lever strip; it draws ~150px tall
const ICON_MAX: u32 = 128; // casino icons (chips, slot symbols) draw ~25-60px
const BASE_MAX: u32 = 360;
const BASE_FRAME_H: u32 = 300; // base sheet frames draw ~150-190px tall; 2x headroom // bases draw ~160px tall; 2x headroom for hi-dpi without bloating the web build
const OUTLINE: [u8; 3] = [52, 42, 55];
const PALETTE_SIZE: usize = 64;
/// Sub-folders of assets/sheets and assets/sheets/legends that hold sheets (not legend pose folders).
const SHEET_FOLDERS: [&str; 8] = ["stone", "bronze", "medieval", "gunpowder", "modern", "future", "goblins", "towers"];
const OUTLINE_PX: f32 = 1.2; // uniform outer outline on sheets, in output pixels

/// Per-sheet fixes for frames the generator drew at the wrong scale: (name contains, frame index, scale).
/// Gemini drew the dino riders' "dead" frame at roughly 60% size.
const FRAME_SCALES: &[(&str, usize, f32)] = &[("dino", 9, 1.6)];

/// Images kept in their original colors (gradients/glows that a small palette would band).
fn keeps_colors(name: &str) -> bool {
    name.contains("logo") || name == "goblin_map_assets" || name.starts_with("chips") || name.starts_with("slot_icons") || name.ends_with("_cards") || name == "slot_machine_lever" || name == "modern_age_casino" || name == "future_age_casino" || name == "lock_and_coin"
}

fn main() {
    let out_dir = Path::new("assets/sprites");
    std::fs::create_dir_all(out_dir).expect("create assets/sprites");
    // (folder, max size of the longest side for single images; 0 = frame sheet)
    let mut inputs: Vec<(PathBuf, String, u32, RgbaImage)> = vec![];
    // map_stuff holds 4x2 prop sheets that get split into one image per prop
    // sheets are sorted into era folders (plus goblins/ and towers/) only for the user's convenience; the
    // output name is the file name, so a sheet can sit in any of them (or loose in assets/sheets)
    for (dir, single) in [("assets/sheets", 0), ("assets/sheets/legends", 0), ("assets/singles", SINGLE_MAX), ("assets/bases", BASE_MAX), ("assets/map_stuff", PROP_MAX), ("assets/icons", ICON_MAX)] {
        let sub = if dir.starts_with("assets/sheets") { SHEET_FOLDERS.as_slice() } else { &[] };
        let mut paths: Vec<PathBuf> = std::iter::once(dir.to_string()).chain(sub.iter().map(|f| format!("{dir}/{f}")))
            .filter_map(|d| std::fs::read_dir(d).ok())
            .flatten()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .collect();
        // by file name, not folder: the shared palette depends on input order, so moving a sheet between
        // folders must not change the art
        paths.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
        for path in paths.clone() {
            // legends/<name>/ holds one pose per image (for sheets Gemini couldn't draw cleanly); it replaces <name>.jpeg
            if path.is_dir() {
                let folder = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !dir.starts_with("assets/sheets/legends") || SHEET_FOLDERS.contains(&folder) {
                    continue;
                }
                if let Some(img) = stitch_poses(&path) {
                    inputs.push((path.clone(), path.file_name().unwrap().to_string_lossy().to_string(), single, img));
                }
                continue;
            }
            let has_poses = |d: &PathBuf| std::fs::read_dir(d).is_ok_and(|mut e| e.any(|f| f.is_ok_and(|f| f.path().is_file())));
            if paths.iter().any(|p| p.is_dir() && p.file_name() == path.file_stem() && has_poses(p)) {
                continue;
            }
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
                    let name = path.file_stem().unwrap().to_string_lossy().to_string();
                    let (cw, ch) = (img.width() / 4, img.height() / 2);
                    for (x, y, p) in img.enumerate_pixels_mut() {
                        // the goblin props have see-through steam and thin twigs; two of the cells are truly purple
                        let purple = matches!((x / cw, y / ch), (2, _));
                        if name == "goblin_map_assets" && !purple { unmix(p) } else { key(p) }
                    }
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
        if name == "slot_machine_lever" {
            // five poses in a row (up, tilting, level, tilting down, down), cut with one shared box so the pivot stays put
            let (result, frames) = process(img, &name, 1, LEVER_H, Some(5));
            result.save(out_dir.join(format!("{name}.png"))).expect("write sprite");
            manifest += &format!("{name} {frames}
");
            println!("{} -> {name}.png ({}x{}, {frames} frames)", path.display(), result.width(), result.height());
            continue;
        }
        if single == PROP_MAX || single == ICON_MAX {
            // icon sheets: chips are 5x2 (1, 5, 10, 50, 100; then stacks), slot icons 3x2 (7, star, bell, bomb, cherry, coin),
            // lock_and_coin 2x1 (padlock, gold coin)
            let (cols, rows) = if name == "slot_icons" { (3, 2) } else if name == "lock_and_coin" { (2, 1) } else if single == ICON_MAX { (5, 2) } else { (4, 2) };
            for (i, prop) in split_grid(&img, cols, rows).into_iter().enumerate() {
                let name = format!("{name}_{i}");
                // the goblins' flowers and mushrooms are drawn tiny; shrinking them here keeps their colors
                let max = if matches!(name.as_str(), "goblin_map_assets_5" | "goblin_map_assets_6") { 90 } else { single };
                let result = process_single(prop, &name, max);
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
            // legend poses are found as separate shapes and lined up on their feet and body, not cut from a grid
            let legend = path.components().any(|c| c.as_os_str() == "legends");
            // tower sheets are always 4x2; sparkles around a pose can make the pose count guess 5x2
            let tower = path.components().any(|c| c.as_os_str() == "towers");
            if legend { pose_strip(split_poses(&img), FRAME_H) } else { process(img, &name, ROWS, FRAME_H, tower.then_some(4)) }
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

/// Takes the magenta back out of see-through and edge pixels. Only for art with no purple or pink of its own.
fn unmix(p: &mut Rgba<u8>) {
    let [r, g, b, _] = p.0.map(f32::from);
    let a = 1. - (r.min(b) - g - 8.).max(0.) / 247.;
    let un = |c: f32, bg: f32| ((c - (1. - a) * bg) / a).clamp(0., 255.) as u8;
    p.0 = if a < 0.12 { [OUTLINE[0], OUTLINE[1], OUTLINE[2], 0] } else { [un(r, 255.), un(g, 0.), un(b, 255.), (a * 255.) as u8] };
    if (0.12..0.8).contains(&a) && g > 40. {
        p.0 = [168, 214, 104, p.0[3]]; // steam: green, like the pool it rises from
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
fn split_grid(img: &RgbaImage, cols: u32, rows: u32) -> Vec<RgbaImage> {
    let (cw, ch) = (img.width() / cols, img.height() / rows);
    (0..cols * rows).map(|i| imageops::crop_imm(img, (i % cols) * cw, (i / cols) * ch, cw, ch).to_image()).collect()
}

/// Loads every image in a pose folder (sorted by file name), crops each to its figure, scales them to one
/// height (Gemini draws some poses smaller) and lays them side by side with transparent gaps.
fn stitch_poses(dir: &Path) -> Option<RgbaImage> {
    const POSE_H: u32 = 700;
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.is_file()).collect();
    files.sort();
    let poses: Vec<RgbaImage> = files.iter().filter_map(|p| image::open(p).ok()).map(|i| {
        let mut img = i.to_rgba8();
        img.pixels_mut().for_each(key);
        let b = content_box(&img, 0, 0, img.width(), img.height()).expect("pose image has a figure");
        let crop = imageops::crop_imm(&img, b.0 as u32, b.1 as u32, (b.2 - b.0) as u32 + 1, (b.3 - b.1) as u32 + 1).to_image();
        let k = POSE_H as f32 / crop.height() as f32;
        imageops::resize(&crop, (crop.width() as f32 * k).round() as u32, POSE_H, imageops::FilterType::Lanczos3)
    }).collect();
    if poses.is_empty() {
        return None;
    }
    let gap = 80;
    let mut out = RgbaImage::new(poses.iter().map(|p| p.width() + gap).sum::<u32>() + gap, POSE_H + 2 * gap);
    let mut x = gap;
    for p in &poses {
        imageops::overlay(&mut out, p, x as i64, gap as i64);
        x += p.width() + gap;
    }
    Some(out)
}

type Comp = (u32, u32, u32, u32, usize); // (x0, y0, x1, y1, cells) in mask cells

/// Finds the separate figures on a sheet: connected shapes on a coarse mask, with small bits (sparkles,
/// motion lines, a detached staff tip) joined to the nearest figure. Each figure is copied with only its own
/// pixels, so a neighbour's spear reaching into its box never comes along. Ordered in rows, left to right.
fn split_poses(img: &RgbaImage) -> Vec<RgbaImage> {
    const K: u32 = 3; // mask cell size in pixels
    let (mw, mh) = (img.width() / K, img.height() / K);
    let solid: Vec<bool> = (0..mw * mh).map(|i| {
        let (cx, cy) = (i % mw, i / mw);
        (0..K * K).any(|j| img.get_pixel(cx * K + j % K, cy * K + j / K)[3] > 128)
    }).collect();
    // label connected cells (8-neighbour flood fill)
    let mut label = vec![u32::MAX; solid.len()];
    let mut comps: Vec<Comp> = vec![];
    for start in 0..solid.len() {
        if !solid[start] || label[start] != u32::MAX {
            continue;
        }
        let id = comps.len() as u32;
        let mut c: Comp = (u32::MAX, u32::MAX, 0, 0, 0);
        let mut stack = vec![start];
        label[start] = id;
        while let Some(i) = stack.pop() {
            let (x, y) = (i as u32 % mw, i as u32 / mw);
            c = (c.0.min(x), c.1.min(y), c.2.max(x), c.3.max(y), c.4 + 1);
            for (dx, dy) in [(-1i32, -1i32), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx < 0 || ny < 0 || nx >= mw as i32 || ny >= mh as i32 {
                    continue;
                }
                let n = (ny as u32 * mw + nx as u32) as usize;
                if solid[n] && label[n] == u32::MAX {
                    label[n] = id;
                    stack.push(n);
                }
            }
        }
        comps.push(c);
    }
    // big shapes are figures; the rest join the figure whose box is nearest
    let biggest = comps.iter().map(|c| c.4).max().unwrap_or(0);
    let figures: Vec<usize> = (0..comps.len()).filter(|&i| comps[i].4 * 6 >= biggest).collect();
    let gap = |a: &Comp, b: &Comp| {
        let dx = (a.0 as i32 - b.2 as i32).max(b.0 as i32 - a.2 as i32).max(0);
        let dy = (a.1 as i32 - b.3 as i32).max(b.1 as i32 - a.3 as i32).max(0);
        dx * dx + dy * dy
    };
    let owner: Vec<usize> = (0..comps.len()).map(|i| if figures.contains(&i) { i } else { *figures.iter().min_by_key(|&&f| gap(&comps[i], &comps[f])).unwrap() }).collect();
    // order: rows by vertical centre (a new row starts half a figure height down), then left to right
    let centre = |f: usize| ((comps[f].0 + comps[f].2) / 2, (comps[f].1 + comps[f].3) / 2);
    let mut by_y = figures.clone();
    by_y.sort_by_key(|&f| centre(f).1);
    let tall = by_y.iter().map(|&f| comps[f].3 - comps[f].1).max().unwrap_or(1);
    let mut rows: Vec<Vec<usize>> = vec![];
    for f in by_y {
        match rows.last_mut() {
            Some(r) if centre(f).1 < centre(r[0]).1 + tall / 2 => r.push(f),
            _ => rows.push(vec![f]),
        }
    }
    rows.iter_mut().for_each(|r| r.sort_by_key(|&f| centre(f).0));
    let mut poses: Vec<RgbaImage> = rows.into_iter().flatten().map(|f| {
        // union box of the figure and the bits it owns, copying only pixels whose cell belongs to them
        let mine: Vec<usize> = (0..comps.len()).filter(|&i| owner[i] == f).collect();
        let (x0, y0) = (mine.iter().map(|&i| comps[i].0).min().unwrap() * K, mine.iter().map(|&i| comps[i].1).min().unwrap() * K);
        let (x1, y1) = ((mine.iter().map(|&i| comps[i].2).max().unwrap() + 1) * K, (mine.iter().map(|&i| comps[i].3).max().unwrap() + 1) * K);
        let mut out = RgbaImage::new(x1 - x0, y1 - y0);
        for y in y0..y1 {
            for x in x0..x1 {
                let l = label[((y / K).min(mh - 1) * mw + (x / K).min(mw - 1)) as usize];
                if l != u32::MAX && owner[l as usize] == f {
                    out.put_pixel(x - x0, y - y0, *img.get_pixel(x, y));
                }
            }
        }
        out
    }).collect();
    // poses that touch (a spear tip on the next figure) come out as one wide shape: split it at its thinnest column
    loop {
        let mut widths: Vec<u32> = poses.iter().map(|p| p.width()).collect();
        widths.sort_unstable();
        let median = widths[widths.len() / 2] as f32;
        let Some(i) = poses.iter().position(|p| p.width() as f32 > median * 1.6) else { break };
        let p = poses.remove(i);
        let count = |x: u32| (0..p.height()).filter(|&y| p.get_pixel(x, y)[3] > 128).count();
        let cut = (p.width() * 3 / 10..p.width() * 7 / 10).min_by_key(|&x| count(x)).unwrap();
        for (x0, w) in [(0, cut), (cut, p.width() - cut)] {
            let half = imageops::crop_imm(&p, x0, 0, w, p.height()).to_image();
            let b = content_box(&half, 0, 0, half.width(), half.height()).expect("both halves hold a figure");
            let tight = imageops::crop_imm(&half, b.0 as u32, b.1 as u32, (b.2 - b.0) as u32 + 1, (b.3 - b.1) as u32 + 1).to_image();
            poses.insert(i + (x0 > 0) as usize, tight);
        }
    }
    poses
}

/// Lines poses up into one strip: every frame shares a scale, stands on the same baseline, and is centred on
/// its body (the median column of its pixels, which a thin staff or spear barely moves), so nothing slides.
fn pose_strip(poses: Vec<RgbaImage>, frame_h: u32) -> (RgbaImage, usize) {
    let anchor = |p: &RgbaImage| {
        let mut xs: Vec<u32> = p.enumerate_pixels().filter(|(_, _, c)| c[3] > 128).map(|(x, _, _)| x).collect();
        xs.sort_unstable();
        xs.get(xs.len() / 2).copied().unwrap_or(p.width() / 2) as f32
    };
    let ax: Vec<f32> = poses.iter().map(anchor).collect();
    let half = poses.iter().zip(&ax).map(|(p, &a)| a.max(p.width() as f32 - a)).fold(0., f32::max);
    let tall = poses.iter().map(|p| p.height()).max().unwrap_or(1) as f32;
    let pad = 24.;
    let s = frame_h as f32 / (tall + 2. * pad);
    let fw = ((2. * half + 2. * pad) * s).round() as u32;
    let mut strip = RgbaImage::new(fw * poses.len() as u32, frame_h);
    for (i, (p, a)) in poses.iter().zip(&ax).enumerate() {
        let small = imageops::resize(p, ((p.width() as f32 * s).round() as u32).max(1), ((p.height() as f32 * s).round() as u32).max(1), imageops::FilterType::Lanczos3);
        let dx = (pad + half - a) * s;
        let dy = (pad + tall - p.height() as f32) * s;
        imageops::overlay(&mut strip, &small, i as i64 * fw as i64 + dx.round() as i64, dy.round() as i64);
    }
    add_outline(&mut strip, OUTLINE_PX);
    let n = poses.len();
    (strip, n)
}

/// Returns the frame strip and its frame count.
/// `rows` = 2 for unit/tower sheets, 1 for base sheets; `frame_h` = output frame height.
/// `cols` forces the column count; otherwise it's guessed from the aspect ratio (4 or 5).
fn process(img: RgbaImage, name: &str, rows: u32, frame_h: u32, cols: Option<u32>) -> (RgbaImage, usize) {
    let guess = ((img.width() as f32 * rows as f32 / img.height() as f32).round() as u32).clamp(4, 5);
    // a 16:9 sheet looks like 4x2 by its shape; if it actually holds 9+ separate poses it's 5x2
    let guess = if guess == 4 && rows == ROWS && split_poses(&img).len() >= 9 { 5 } else { guess };
    let cols = cols.unwrap_or(guess);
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
