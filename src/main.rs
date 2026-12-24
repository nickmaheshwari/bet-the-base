mod casino;
mod game;
mod gfx;
mod maps;
mod menu;
mod save;
mod towers;
mod units;

use game::{Exit, Game};
use macroquad::prelude::*;
use menu::Menu;
use save::Save;

enum Screen {
    Menu(Menu),
    Play(Box<Game>),
}

fn conf() -> Conf {
    Conf { window_title: "Bet the Base".into(), window_width: gfx::W as i32, window_height: gfx::H as i32, window_resizable: false, ..Default::default() }
}

#[macroquad::main(conf)]
async fn main() {
    let font = load_ttf_font_from_bytes(include_bytes!("../assets/fonts/Fredoka-SemiBold.ttf")).expect("bundled font");
    set_default_font(font);
    rand::srand(macroquad::miniquad::date::now() as u64); // SystemTime panics on the web build
    let mut save = Save::load();
    let mut screen = Screen::Menu(Menu::new());
    loop {
        let dt = get_frame_time().min(0.05);
        let m: Vec2 = mouse_position().into();
        let next = match &mut screen {
            Screen::Menu(menu) => menu.frame(&mut save, m, dt).map(|map| Screen::Play(Box::new(Game::new(map, &save)))),
            Screen::Play(g) => match g.frame(&mut save, m, dt) {
                Exit::Stay => None,
                Exit::Menu => Some(Screen::Menu(Menu::new())),
                Exit::Restart => Some(Screen::Play(Box::new(Game::new(g.map, &save)))),
            },
        };
        if let Some(s) = next {
            screen = s;
        }
        next_frame().await
    }
}
