mod bases;
mod casino;
mod game;
mod fig;
mod gfx;
mod heroes;
mod maps;
mod menu;
mod save;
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
    Conf { window_title: "Bet the Base".into(), window_width: gfx::W as i32, window_height: gfx::H as i32, window_resizable: true, ..Default::default() }
}

#[macroquad::main(conf)]
async fn main() {
    // one font everywhere (Lilita One)
    let font = load_ttf_font_from_bytes(include_bytes!("../assets/fonts/LilitaOne-Regular.ttf")).expect("bundled font");
    set_default_font(font.clone());
    gfx::set_title_font(font);
    sprites::load();
    rand::srand(macroquad::miniquad::date::now() as u64); // SystemTime panics on the web build
    let mut save = Save::load();
    let mut screen = Screen::Menu(Menu::new(Page::Title, &save));
    #[cfg(not(target_arch = "wasm32"))]
    prevent_quit();
    let mut fullscreen = false;
    loop {
        if is_key_pressed(KeyCode::F11) {
            fullscreen = !fullscreen;
            set_fullscreen(fullscreen);
        }
        clear_background(BLACK); // letterbox bars
        gfx::use_screen();
        let dt = get_frame_time().min(0.05);
        let m = gfx::to_game(mouse_position().into());
        let next = match &mut screen {
            Screen::Menu(menu) => menu.frame(&mut save, m, dt).map(Screen::Play),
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
        next_frame().await
    }
}
