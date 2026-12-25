# Bet the Base

An endless casino-themed tower defense game in Rust (macroquad). Your base is a **casino**. Goblins march along a winding road toward it. You defend it with **placed towers** (like Bloons TD) and **marching troops** (like Age of War). Gold can be spent on defenses or gambled at the casino panel.

## Design pillars (from the user)

- **Two kinds of defense:**
  - **Towers** are placed anywhere off the road, BTD style.
  - **Troops** walk out of the casino door and fight on the road, Age of War style. Troops that reach the goblin camp loot it for half their cost.
- **Casino base + gambling:** the bottom-right panel has slots, blackjack (with Double) and roulette. Bets use the same gold that buys defenses. **The house always keeps its edge.** Perks and upgrades must never improve casino-game odds; tests check RTP.
- **Casino heat** (`casino.rs` `heat_after`, bar in the casino panel's top-right):
  - Every settled bet adds a bit of heat, a win adds a big chunk, and a loss cools 15% of current heat (it dips but never empties). Gains scale with bet size relative to the bank, so minimum bets can't farm it.
  - After `HEAT_IDLE` (10s) without a bet, heat drains ~2%/s and the bar reads "Cooling... bet to heat up". It doesn't drain while paused.
  - Heat boosts Slot Machine towers: up to 2x payouts and 3x jackpot odds (`end_wave`). The house edge on the casino games themselves is untouched.
- **Gambling slows the battle:** while a spin or hand is in progress, the battle runs at **0.75x** (`GAMBLE_SLOW` in `game.rs`), because it's hard to manage units and gamble at once. The casino is closed while paused, so pausing can't be used to gamble for free.
- **Built for endless play and long-term hooks; progression is deliberately slow and deep:**
  - Waves go on forever. Goblin HP compounds 10% per wave (`HP_GROWTH`), there's a boss every 10 waves (6x HP and bounty), goblins age up every 12 waves, and waves 1-3 have no heavies.
  - **The user wants it quite challenging so players feel the need to gamble.** Bounty is tied to goblin *health* (`bounty()`, `BOUNTY_PER_HP`), not troop price. Advanced troops cost roughly 2x more per age, and heavies cost about 5x the basic troop of their age. Stone Age prices stay as they are.
  - **Balance bot (`src/sim.rs`, test-only):** `cargo test --release balance -- --ignored --nocapture` plays 12 headless runs per map, with and without gambling (a quarter of the bank on red each break), using the real `Game::update`. It's a greedy tower/upgrade buyer with troops for emergencies. It also has a troop-heavy style. Current median death waves: Forest ~29, Sands ~21, Glacier ~13 (troop-heavy Forest ~25, so troops and towers are both worth buying). Retune the knobs (`HP_GROWTH`, `BOUNTY_*`, `CLEAR_BONUS`, `BOSS_HP`, `TROOP_BUFF`, `TROOP_GROWTH`, map `hp_mul`/`speed_mul`) against it. Troops get `TROOP_BUFF` (goblins share `KINDS` but don't get it), plus veteran scaling with the wave (`troop_scale`); without it, troops fall behind the goblin health curve within an era. Note that with the house edge, gambling can't raise the *average* run; it only widens the spread.
  - **Six eras:** Stone Age → Bronze Age → Medieval → Gunpowder → Modern → Future (`AGES` in `game.rs`). Each has 3 troop types (cheap ranged, melee, heavy) in `units::KINDS`, and goblins use the same table.
  - Evolving the casino needs a lot of XP (3k / 8k / 18k / 40k / 90k). It unlocks troops, towers (Cold Deck in Bronze, High Roller in Gunpowder, Roulette in Modern) and more casino HP.
  - Each tower has 2 upgrade paths × 3 tiers. BTD crosspathing applies: one path can reach tier 3 and the other caps at 2. There are target modes (First/Last/Strong) and selling refunds 70%.
  - Slot Machine towers pay random gold (with jackpots) and XP each wave. Between waves you can send the next wave early for bonus gold.
  - **Meta progression:** each run earns **chips** (superlinear in the wave reached, multiplied per map). Chips buy permanent **Casino Perks** on the "Cash In Chips" screen. Saves go to `%APPDATA%\BetTheBase\save.txt`, with the best wave per map.
- **Front end (`menu.rs`):**
  - The title screen shows a "<STUDIO> PRESENTS" ribbon, the logo and a slowly flashing START GAME; any click/tap/key continues.
  - The main menu has Start Game (→ map select), Cash In Chips (→ permanent perks) and Shop (greyed out until microtransactions exist).
  - Finishing a run returns to the main menu.
  - `STUDIO` = "505 Games", at the user's explicit request. They were told it's an existing publisher's name and that using it could imply affiliation.
- **Maps** (`maps::MAPS`, Catmull-Rom roads through control points, casino door at x=61, camp door at x=1219):
  - **Royal Flush Forest (Easy):** a maze. Five tight vertical switchbacks, then a three-row snake. It has the longest road, and the pockets between lanes let one tower cover two or three lanes.
  - **Snake Eyes Sands (Medium):** a wide three-row snake with fewer multi-lane spots.
  - **Cold Deck Glacier (Hard):** one short sweeping S with long straights hugging the edges, so goblins arrive fast and there are few multi-lane spots.
  - Design rules, enforced by `maps` tests:
    - roads stay below the HUD (y > 90) and on the field;
    - doors sit at y > 200 so the ~150px bases clear the HUD bars;
    - the road never touches or crosses itself;
    - road length shrinks with difficulty (easy > 1.15x medium > 1.3x hard).
  - Lane gaps are either wide enough for towers (centers ≥ ~110px apart) or clearly too tight.
  - The map-select cards show a real miniature: `menu::render_preview` draws ground, road, props and the Stone Age bases into a render target, which is kept alive (dropping it discards the render pass) and drawn with `flip_y` because render targets come out upside down.
- **Art style:** match `assets/reference.png` (overall look) and `assets/blackjack.png` (casino panel), "but better":
  - Flat, cartoonish, top-down 3/4 view with thin dark outlines, muted palette, gloss highlights and rounded pill UI.
  - The bottom panel is maroon with cream cards.
  - The casino panel is red with chasing marquee bulbs, gold tabs, scrolling slot reels with icons, real playing cards (suits and pips) that slide in and flip, and a roulette ball that spirals in, plus a history strip, coin showers and a BIG WIN/JACKPOT banner.
  - Font: **Lilita One** everywhere (`assets/fonts`, OFL, compiled into the exe). The user wants a single consistent font, so it's both the default font and the "title" font used by `title_at`/`title_c`/`text_co`.
  - The title logo is a Gemini image (`assets/singles/app_logo.jpeg` → `assets/sprites/app_logo.png`), drawn by `menu.rs` with a bob, a shadow and twinkles on the title screen (large) and the main menu (small).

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

**Shop cards:**
- Icons are static (idle frame, no animation).
- Each card has an (i) badge instead of a key number (the keys 1-9 still work): hover to peek, tap to pin, any other tap closes. The tooltip shows a short description plus dmg/s and range for towers, or dmg/s, hp and melee/ranged for troops. Area towers show dmg/s to all in range, and the Slot Machine shows ~gold per wave.
- Descriptions live in `tower_desc` / `troop_desc` in `game.rs`.
- Card Dealer costs 150 (the user wants towers and troops to both be real buys). Troops draw at `FIG` = 1.05 so they read next to towers. Troop cards show no stats (they're in the (i)) and draw their figure at 1.25x.
- Troop tab: six cards, this era's three troops then the next era's three, greyed with "Unlocks in <age>" (`locked_overlay`, shared with locked towers). Evolving shifts the row left.
- The XP/evolve control is a blue bar in the shop's top-right (`evolve_bar`). When full, it pulses and becomes the "EVOLVE to <age> (E)" button.
- Units face the way they walk along the road (`Game::faces_left`), so they never moonwalk on right-to-left stretches. Corpses keep the facing they died with.

**Mobile (phone browsers) is a goal:** play is landscape only.
- `index.html` shows a "turn your phone" screen in portrait, a Fullscreen button (Android, also locks landscape), and home-screen/PWA support (`manifest.webmanifest`, `icon.svg`) for fullscreen on iPhone.
- Touch arrives as simulated mouse input (macroquad's default).
- Every control must have an on-screen button; keyboard keys are shortcuts only.
- Towers place on mouse/finger **release**, so dragging a card onto the map shows a preview. A Cancel button appears while placing.
- `button()` hit areas are 3px larger than drawn.
- Keep tap targets ≥ 28px in game units (the canvas scales to about 0.5x on phones).

**Bases follow the ages (`bases.rs`):**
- The player's casino follows the player's age: stone cave with a carved sign → Bronze temple "CASINVM" → "Ye Olde Casino" → Wild West saloon → neon casino → sci-fi dome with a hologram sign.
- The goblin camp follows the goblins: hide tent → mud-and-straw huts with a gong → log fort → pirate stockade with a cannon → scrap bunker → alien spire.
- The goblin camp follows the goblin age (by wave): hide tent with a skull totem → spiked log fort → scrap-metal bunker.
- In each case the road meets the building's doorway.

**Painted sprites (the user generates them with Gemini; the converter makes them consistent):**
- Sheets go in `assets/sheets/<name>.(jpeg|png)` on flat magenta (#FF00FF), facing right. The grid is detected from the aspect ratio:
  - 5x2 = 10 frames: unit walk 1-4, idle, windup, release, hurt, dying, dead.
  - 4x2 = 8 frames: units without death frames, or towers: idle 1-4, charge, fire, recoil, special.
- Singles go in `assets/singles/` (logo, props; up to 760px) or `assets/bases/` (base buildings; up to 360px since they draw ~150px tall).
- `cargo run --release --example sprites` does the following:
  - keys out the magenta;
  - snaps every image except the logo to ONE shared 64-color palette (median cut over all inputs) so different generations match;
  - crops sheet frames with one shared box (feet stay planted; `FRAME_SCALES` fixes frames Gemini drew too small, e.g. the dino dead frame 1.6x);
  - downsizes to 128px-tall strips and adds a uniform 1.2px outer outline;
  - writes `assets/sprites/<name>.png` plus `manifest.txt` (frame counts read by the game).
  - Strips are compiled into the exe and the web build, so keep them small.
- `sprites::load()` maps strips to `Key::Unit(look, goblin)` or `Key::Tower(index)` with a draw scale. To add art, convert it and add a line there.
- Units: walk cycle while moving, windup before an attack, release after, hurt on hit. Deaths leave a `Corpse` (dying, dead, fade); strips without death frames tip over.
- Towers: `towers::sprite_frame` picks idle loop / charge (cd < 0.25) / fire / recoil, plus the special frame for 0.6s after an upgrade. The Slot Machine plays lever, spin and payout at wave end, with the special frame on a jackpot. Towers flip to face their target. The pad and upgrade pips are drawn in code.
- Bases: `bases::PAINTED` lists painted bases as (goblin?, age, doorway (x, bottom y) image fractions, glow-spot fractions). The doorway x matters because many doors aren't centered, e.g. the Medieval casino and the two-hut Bronze camp (goblins use the right door). Painted bases draw centered on the road's door point with flickering torch glows; eras without art keep the procedural building. Adding one means converting it, registering `Key::Base(goblin, age)` in `sprites::load()` and adding a `PAINTED` row. Done: casinos for every era except Modern (still procedural neon), and goblin camps for every era. If the road's end cap peeks out under a camp, lower its doorway y fraction.
- Map props: `assets/map_stuff/<biome>_map_assets.jpeg` are 4x2 prop sheets. The converter splits each into 8 tightly cropped images (`<name>_<i>.png`, up to 200px). `maps::painted()` maps every `PropKind` to (biome sheet, cell, width / r, ground line / r, sway?, shadow?). Props draw from their footprint radius `r`, with a code-drawn shadow and a breeze lean for foliage. The cells are: Forest = tree, pine, bush, rock, pond, flowers, mushrooms, dice; Desert = saguaro, mesa, barrel cactus, sandstone, skull, bones, tumbleweed, chips; Arctic = snow pine, small snow pine (used when r < 15.5), snowman, ice rock, frozen pond, frosty tuft, snowdrift, frozen ace.
- Goblins without their own strip borrow the human one with a green tint. Anything without a strip uses the procedural drawing.
- Done: Stone Age units (`slinger_caveman`, `goblin_slinger`, `clubber_caveman`, `goblin_caveman`, `dino_rider`, `goblin_dino_rider`), Medieval units (`archer`, `goblin_archer`, `human_knights`, `goblin_knights`, `catapult`/`goblin_catapult` at 1.35 scale) and the towers `dealer_tower`, `dice_cannon_tower`, `slot_machine_tower`, `cold_deck_tower`, `high_roller_tower`. Roulette is still procedural.

**Characters are line art, not stacked circles:**
- `units::person()` draws a side-view body with outlined limbs (thigh/shin, upper arm/forearm), a tapered polygon torso, hats and a face, and returns the hand position so callers attach weapons.
- Troops, goblins (pointy ears and nose) and the tower characters (Card Dealer, High Roller) all use it.
- Use `poly()` for outlined shapes.
- The road has no edge decorations, just the dark outline.
- The blackjack table is green felt with a wooden rail.

**Art polish conventions:**
- `panel()` draws gradient fills (`rrect_grad`), and `gloss()` gives two-tone shading.
- The battlefield gets cloud shadows, per-biome ambient particles, a vignette and road texture.
- Juice: coins fly to the gold counter, screen shake (`ShakeCam`) on leaks and boss kills, a red edge flash on leaks, hit sparks, a WAVE banner, and a tower pop on place/upgrade.
- Effects run on real time (`tick_fx`), so they keep moving while paused.

## Not built yet (ideas)

Tier-3 special abilities (active skills), more maps/biomes, splitting in blackjack, more casino games (baccarat is in the mockup), achievements/daily challenges, sound.
