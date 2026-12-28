mod bases;
mod casino;
mod game;
mod fig;
mod gfx;
mod heroes;
mod maps;
mod menu;
mod prof;
mod save;
mod sfx;
mod sprites;
mod towers;
mod units;

use game::{Exit, Game};
use macroquad::prelude::*;
use menu::{Menu, Page};
use save::Save;

enum Screen {
    Menu(Menu),
    Play(Box<Game>),
}

fn conf() -> Conf {
    let mut conf = Conf { window_title: "Bet the Base".into(), window_width: gfx::W as i32, window_height: gfx::H as i32, window_resizable: true, ..Default::default() };
    if bench_map().is_some() {
        if std::env::var("BTB_VSYNC").is_err() {
            conf.platform.swap_interval = Some(0); // no vsync: measure what a frame really costs
        }
    }
    conf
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
    let mut save = Save::load();
    sfx::set_volumes(save.volume);
    let mut screen = Screen::Menu(Menu::new(Page::Title, &save));
    #[cfg(not(target_arch = "wasm32"))]
    prevent_quit();
    let mut fullscreen = false;
    let bench = bench_map();
    let mut bench_frame = 0u32;
    if let Some(map) = bench {
        screen = Screen::Play(Box::new(Game::new(map, &save)));
        prof::enable();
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
        let dt = get_frame_time().min(0.05);
        let m = gfx::to_game(mouse_position().into());
        let next = match &mut screen {
            Screen::Menu(menu) => {
                sfx::music(false, dt);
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
        if let (Ok(p), 60) = (std::env::var("BTB_SHOT"), bench_frame) { let mut i = get_screen_data(); i.bytes.chunks_mut(4).for_each(|px| px[3] = 255); i.export_png(&p); break; } // TEMP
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
