mod bases;
mod casino;
mod game;
mod fig;
mod gfx;
mod heroes;
mod leaderboard;
mod maps;
mod menu;
mod net;
mod prof;
mod save;
mod sfx;
mod sprites;
mod towers;
mod units;
mod unlocks;

use game::{Exit, Game};
use macroquad::prelude::*;
use menu::{Menu, Page};
use save::Save;

enum Screen {
    Menu(Menu),
    Play(Box<Game>),
}

fn conf() -> Conf {
    let mut conf = Conf { window_title: "Bet the Base".into(), window_width: gfx::W as i32, window_height: gfx::H as i32, window_resizable: true, icon: Some(icon()), ..Default::default() };
    if record_dir().is_some() {
        (conf.window_width, conf.window_height, conf.window_resizable) = (1920, 1080, false); // 1080p frames
    }
    if bench_map().is_some() {
        if std::env::var("BTB_VSYNC").is_err() {
            conf.platform.swap_interval = Some(0); // no vsync: measure what a frame really costs
        }
    }
    conf
}

/// The window/taskbar icon: the sign from the title art (assets/sprites/icon16/32/64.png).
fn icon() -> miniquad::conf::Icon {
    let rgba = |png: &[u8]| Image::from_file_with_format(png, None).expect("icon png").bytes;
    miniquad::conf::Icon {
        small: rgba(include_bytes!("../assets/sprites/icon16.png")).try_into().expect("16x16"),
        medium: rgba(include_bytes!("../assets/sprites/icon32.png")).try_into().expect("32x32"),
        big: rgba(include_bytes!("../assets/sprites/icon64.png")).try_into().expect("64x64"),
    }
}

/// `BTB_SHOTS=<dir>` (desktop): steps through the menus and the main in-game states, saving a screenshot of
/// each into <dir>, then quits. With `BTB_PHONE=1` it shows the phone layout. Use it with `BTB_SAVE`.
fn shots_dir() -> Option<String> {
    #[cfg(not(target_arch = "wasm32"))]
    return std::env::var("BTB_SHOTS").ok();
    #[cfg(target_arch = "wasm32")]
    None
}

/// `BTB_RECORD=<dir>` (desktop): plays each of `game::CLIPS` and saves every frame as <dir>/clip<N>/f00000.png at
/// 1920x1080 and a steady 30 fps, then quits. Turn them into videos with ffmpeg. Use it with `BTB_SAVE`.
fn record_dir() -> Option<String> {
    #[cfg(not(target_arch = "wasm32"))]
    return std::env::var("BTB_RECORD").ok();
    #[cfg(target_arch = "wasm32")]
    None
}

/// `BTB_BENCH=<map index>`: play a busy game by itself for 20 seconds and print the profiler's numbers.
fn bench_map() -> Option<usize> {
    #[cfg(not(target_arch = "wasm32"))]
    return std::env::var("BTB_BENCH").ok().and_then(|v| v.parse().ok());
    #[cfg(target_arch = "wasm32")]
    None
}

#[macroquad::main(conf)]
async fn main() {
    // one font everywhere (Lilita One)
    let font = load_ttf_font_from_bytes(include_bytes!("../assets/fonts/LilitaOne-Regular.ttf")).expect("bundled font");
    set_default_font(font.clone());
    gfx::set_title_font(font.clone());
    // draw every common letter at every common size into the shared glyph texture now: macroquad re-uploads
    // the whole texture whenever a new letter or size first appears, which stuttered fights
    let chars: Vec<char> = (' '..='~').chain(['·', '…', '×', '—', '’', '½', '→']).collect();
    for size in (10..=32).chain((34..=60).step_by(2)) {
        font.populate_font_cache(&chars, size);
    }
    let t0 = get_time();
    sprites::load();
    let t1 = get_time();
    sfx::load().await;
    if bench_map().is_some() {
        println!("startup: art {:.0}ms, sounds {:.0}ms", (t1 - t0) * 1000., (get_time() - t1) * 1000.);
    }
    rand::srand(macroquad::miniquad::date::now() as u64); // SystemTime panics on the web build
    gfx::init_flags();
    let mut save = Save::load();
    if save.player.is_empty() {
        // a leaderboard id for this player (no accounts yet)
        save.player = leaderboard::new_player_id();
        save.name = leaderboard::default_name(&save.player);
        save.store();
    }
    sfx::set_volumes(save.volume);
    let mut screen = Screen::Menu(Menu::new(Page::Title, &save));
    #[cfg(not(target_arch = "wasm32"))]
    prevent_quit();
    let mut fullscreen = false;
    let bench = bench_map();
    let mut bench_frame = 0u32;
    let shots = shots_dir();
    let (mut shot, mut shot_frame) = (0usize, 0u32);
    if let Some(map) = bench {
        screen = Screen::Play(Box::new(Game::new(map, &save)));
        prof::enable();
    }
    let record = record_dir();
    let clip_map = |c: usize| maps::MAPS.iter().position(|m| m.name == game::CLIPS[c].0).expect("clip map");
    let (mut clip, mut clip_frame) = (0usize, 0u32);
    if record.is_some() {
        screen = Screen::Play(Box::new(Game::new(clip_map(0), &save)));
    }
    loop {
        prof::begin_frame();
        sprites::pump();
        if let (Some(_), Screen::Play(g)) = (bench, &mut screen) {
            g.bench_tick(bench_frame);
            bench_frame += 1;
        }
        if is_key_pressed(KeyCode::F11) {
            fullscreen = !fullscreen;
            set_fullscreen(fullscreen);
        }
        clear_background(BLACK); // letterbox bars
        gfx::use_screen();
        let dt = if record.is_some() { 1. / 30. } else { get_frame_time().min(0.05) };
        if let (Some(_), Screen::Play(g)) = (&record, &mut screen) {
            g.record_tick(clip, clip_frame);
        }
        let m = if shots.is_some() || record.is_some() { vec2(-1e4, -1e4) } else { gfx::to_game(mouse_position().into()) };
        let next = match &mut screen {
            Screen::Menu(menu) => {
                sfx::music(dt);
                menu.frame(&mut save, m, dt).map(Screen::Play)
            }
            Screen::Play(g) => match g.frame(&mut save, m, dt) {
                Exit::Stay => None,
                Exit::Menu => Some(Screen::Menu(Menu::new(Page::Main, &save))),
                Exit::Restart => Some(Screen::Play(Game::start(g.map, &mut save))),
            },
        };
        if let Some(s) = next {
            screen = s;
        }
        if save.failed {
            gfx::text_co("Save failed. Check available storage.", gfx::W / 2., 22., 18., gfx::GOLD_C);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if is_quit_requested() {
            if let Screen::Play(g) = &mut screen {
                g.checkpoint(&mut save);
            }
            break;
        }
        if let Some(dir) = &shots {
            // a picture every 40 frames, then on to the next state (menus first, then a game)
            shot_frame += 1;
            if shot_frame % 40 == 0 {
                let name = match &screen {
                    Screen::Menu(menu) => menu.shot_name(),
                    Screen::Play(g) => g.shot_name(shot),
                };
                unsafe { get_internal_gl().flush() };
                get_screen_data().export_png(&format!("{dir}/{name}.png"));
                shot += 1;
                let more = match &mut screen {
                    Screen::Menu(menu) => menu.shot(shot),
                    Screen::Play(g) => g.shot(shot),
                };
                if !more {
                    if matches!(screen, Screen::Play(_)) {
                        break;
                    }
                    // BTB_MAP=<index> picks the map
                    let map = std::env::var("BTB_MAP").ok().and_then(|v| v.parse().ok()).unwrap_or(maps::tables()[0]);
                    let mut g = Box::new(Game::new(map, &save));
                    g.shot(0);
                    (shot, screen) = (0, Screen::Play(g));
                }
            }
        }
        if let Some(dir) = &record {
            unsafe { get_internal_gl().flush() };
            if clip_frame > 0 {
                let out = format!("{dir}/clip{clip}");
                let _ = std::fs::create_dir_all(&out);
                get_screen_data().export_png(&format!("{out}/f{:05}.png", clip_frame - 1));
            }
            clip_frame += 1;
            if clip_frame > game::CLIP_FRAMES {
                clip += 1;
                if clip == game::CLIPS.len() {
                    break;
                }
                (clip_frame, screen) = (0, Screen::Play(Box::new(Game::new(clip_map(clip), &save))));
            }
        }
        if let Some(report) = prof::end_frame() {
            if bench.is_some() {
                println!("{report}");
                if get_time() > 22. {
                    break;
                }
            }
        }
        next_frame().await
    }
}
