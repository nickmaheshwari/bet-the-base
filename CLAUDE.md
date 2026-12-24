# Bet the Base

An endless casino-themed tower defense game in Rust (macroquad). Your base is a **casino**. Goblins march along a winding road toward it. You defend it with **placed towers** (like Bloons TD) and **marching troops** (like Age of War). Gold can be spent on defenses or gambled at the casino panel.

## Design pillars (from the user)

- **Two kinds of defense:**
  - **Towers** are placed anywhere off the road, BTD style.
  - **Troops** walk out of the casino door and fight on the road, Age of War style. Troops that reach the goblin camp loot it for half their cost.
- **Casino base + gambling:** the bottom-right panel has slots, blackjack (with Double) and roulette. Bets use the same gold that buys defenses. **The house always keeps its edge.** Perks and upgrades must never improve casino-game odds; tests check RTP.
- **Gambling slows the battle:** while a spin or hand is in progress, the battle runs at **0.75x** (`GAMBLE_SLOW` in `game.rs`), because it's hard to manage units and gamble at once. The casino is closed while paused, so pausing can't be used to gamble for free.
- **Built for endless play and long-term hooks; progression is deliberately slow and deep:**
  - Waves go on forever. Goblin HP compounds 4.5% per wave (`hp_scale`), there's a boss every 10 waves, and goblins age up every 15 waves.
  - Evolving the casino (Stone Age → Medieval → Modern) needs a lot of XP (4000 / 15000). It unlocks troops, towers and more casino HP.
  - Each tower has 2 upgrade paths × 3 tiers. BTD crosspathing applies: one path can reach tier 3 and the other caps at 2. There are target modes (First/Last/Strong) and selling refunds 70%.
  - Slot Machine towers pay random gold (with jackpots) and XP each wave. Between waves you can send the next wave early for bonus gold.
  - **Meta progression:** each run earns **chips** (superlinear in the wave reached, multiplied per map). Chips buy permanent **Casino Perks** in the main menu. Saves go to `%APPDATA%\BetTheBase\save.txt`, with the best wave per map.
- **Main menu** offers map choice plus the perk shop. Maps (with gambling names):
  - **Royal Flush Forest** (Easy, chips x1.0)
  - **Snake Eyes Sands** (Medium, desert, x1.3)
  - **Cold Deck Glacier** (Hard, arctic, x1.7)
  - Each map has its own long winding road, biome palette and props. Big props block tower placement.
- **Art style:** match `assets/reference.png` (overall look) and `assets/blackjack.png` (casino panel), "but better":
  - Flat, cartoonish, top-down 3/4 view with thin dark outlines, muted palette, gloss highlights and rounded pill UI.
  - The bottom panel is maroon with cream cards.
  - The casino panel is red with chasing marquee bulbs, gold tabs, scrolling slot reels with icons, real playing cards (suits and pips) that slide in and flip, and a roulette ball that spirals in, plus a history strip, coin showers and a BIG WIN/JACKPOT banner.
  - Text uses Fredoka SemiBold (`assets/fonts`, OFL), compiled into the exe. All art is procedural shapes; there are no sprites.

## Code map

- `main.rs`: screen state (menu ↔ run), font, save load.
- `gfx.rs`: shared drawing helpers, palette, buttons/cards, suits, chips, scissor `clip`, deterministic `Lcg`.
- `maps.rs`: `MAPS` definitions, Catmull-Rom road (`Track`), biome palettes, props and their drawing.
- `units.rs`: troop/goblin `KINDS` (3 ages × 3) and character drawing.
- `towers.rs`: `TOWERS` data (`Up` upgrade tiers via `..NO`), stats, crosspath rule, `farm_roll`, tower drawing.
- `game.rs`: a run, covering waves (`wave_plan`), lane combat (`step_side`; fighter `x` is distance along the road), tower firing, shop, HUD, upgrade popup, pause/game over.
- `casino.rs`: payout functions (pure, tested) + animated UI. `Casino::busy()` drives the 0.75x slowdown.
- `save.rs`: `Save` text format, `PERKS`, `Boosts`, `chips_for`.

## Controls

1–3 troops, 4–9 towers (click to place, Shift keeps placing, right-click/Esc cancels), click a tower to upgrade/sell, Q/T shop tabs, E evolve, N send wave, F speed 1/2/3x, P/Esc pause. Casino: Space spin/deal, H/S/D hit/stand/double, B all in.

## Build

`cargo run --release`, `cargo test`. Windows note: `.cargo/config.toml` points the GNU toolchain at a WinLibs MinGW linker, because Rust's bundled MinGW lacks `libimm32`. The path is machine-specific, so `.cargo/` is gitignored.

**Web / release:** repo https://github.com/nickmaheshwari/bet-the-base, playable at https://nickmaheshwari.github.io/bet-the-base/.
- `.github/workflows/pages.yml` builds `wasm32-unknown-unknown` on every push to `main` and deploys `web/` plus the `.wasm` to GitHub Pages.
- `web/mq_js_bundle.js` is macroquad 0.4.16's loader. Re-copy it from the crate's `js/` folder when upgrading macroquad.
- `web/index.html` CSS-scales the fixed 1280×720 canvas to the window and overrides `mouse_relative_position` to undo that scale.
- Don't use `std::time::SystemTime` (it panics on wasm); use `miniquad::date::now()`.
- Saves: desktop writes a file. Web uses localStorage through the `btb_storage` plugin in `index.html` (`btb_store`/`btb_load`, declared in `save.rs` with `#[link(wasm_import_module = "env")]`).

**Mobile (phone browsers) is a goal:** play is landscape only.
- `index.html` shows a "turn your phone" screen in portrait, a Fullscreen button (Android, also locks landscape), and home-screen/PWA support (`manifest.webmanifest`, `icon.svg`) for fullscreen on iPhone.
- Touch arrives as simulated mouse input (macroquad's default).
- Every control must have an on-screen button; keyboard keys are shortcuts only.
- Towers place on mouse/finger **release**, so dragging a card onto the map shows a preview. A Cancel button appears while placing.
- `button()` hit areas are 3px larger than drawn.
- Keep tap targets ≥ 28px in game units (the canvas scales to about 0.5x on phones).

**Art polish conventions:**
- `panel()` draws gradient fills (`rrect_grad`), and `gloss()` gives two-tone shading.
- The battlefield gets cloud shadows, per-biome ambient particles, a vignette and road texture.
- Juice: coins fly to the gold counter, screen shake (`ShakeCam`) on leaks and boss kills, a red edge flash on leaks, hit sparks, a WAVE banner, and a tower pop on place/upgrade.
- Effects run on real time (`tick_fx`), so they keep moving while paused.

## Not built yet (ideas)

Tier-3 special abilities (active skills), more maps/biomes, splitting in blackjack, more casino games (baccarat is in the mockup), achievements/daily challenges, sound.
