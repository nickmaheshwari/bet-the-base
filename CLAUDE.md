# Bet the Base

An endless casino-themed tower defense game in Rust (macroquad). Your base is a **casino**. Goblins march along a winding road toward it. You defend it with **placed towers** (like Bloons TD) and **marching troops** (like Age of War). Gold can be spent on defenses or gambled at the casino panel.

## Design pillars (from the user)

- **Two kinds of defense:**
  - **Towers** are placed anywhere off the road, BTD style.
  - **Troops** walk out of the casino door and fight on the road, Age of War style. They **train in a queue** first (max 6; 1s / 1.6s / 3s for basic / melee / heavy; tap an order to cancel for 80% back; Backspace cancels the last). Casino prize troops skip the queue. Survivors **carry over** between waves.
  - **Goblin camp has health and fights back** (borrowed from the collaborator's BetTheBase). When a wave is cleared, surviving troops **storm the camp**: they charge 3x faster, and the break clock pauses for up to 30s. Smashing it pays 2x the wave-clear bonus and leaves rubble until the next wave rebuilds it, tougher each wave and era. Camp archers shoot the nearest troop within 220px at any time. Troops hold at the camp door (`CAMP_FRONT`) instead of walking in. **Pull back (Z)** ends a siege early and sends troops home. **Troops can never march out between rounds** (user request, it wasn't fair): they wait at the casino door, including troops and legends bought before wave 1 (`retreat` starts true), and march when the player starts the wave.
  - **All six original towers are available from the start.** The Towers tab has 3 pages (`page_button` cycles them).
  - **Casino staff towers** (`towers.rs` index constants `LADY_LUCK`..`ROBO_DEALER`) unlock with the ages, themed to each era:
    - Stone: Lady Luck (towers in range +25% damage) and Card Shark: an actual shark that can only be placed in a lake; it **chomps** (one instant 60-damage bite every 2.6s, ~23 dmg/s, paths Bigger Bite / Feeding Frenzy) instead of throwing cards, so it isn't a weaker Card Dealer (`Game::tower_fits`, `Track::in_water`); towers in its range can hit Thieves.
    - Bronze: Pit Boss (goblins in range 30% slower) and Oracle (goblins in range take +20% damage, in `Game::damage`).
    - Medieval: Croupier (kills in range +50% bounty) and Jester (goblins in range attack 30% slower).
    - Gunpowder: Gunslinger (fast revolver).
    - Modern: Mobster (tommy gun, hits 3) and Showgirl (goblins in range deal 30% less damage).
    - Future: Robo-Dealer (towers in range fire 20% faster).
    - The Whale (Medieval+, `towers::WHALE`) is a second lake-only tower (`towers::in_water`), with big coin-splash throws.
    - Painted strips: every staff tower except the Jester and Gunslinger (sticker figures), plus Roulette. Water towers draw without a pad. The High Roller's idle loop skips the two hand-down frames.
    - All have 2x3 upgrade paths (range widens the aura) and are drawn as sticker figures (`towers::staff`). Aura helpers: `Game::tower_boost` and `Game::in_aura`.
  - **Legends** (shown as "Legends" everywhere; the code still calls them heroes: `heroes.rs`, `HeroKind`, `ShopTab::Heroes`). There are 16:
    - The 11 historical figures ported from BetTheBase (roster, bonuses, powers, Mark's drawings): Otzi, Gilgamesh, Ramesses, Leonidas, Joan, Da Vinci, Lincoln, Napoleon, Roosevelt and Armstrong.
    - Five crime/casino legends of our own:
      - Casanova: +20% bounty; Charm freezes goblins.
      - Doc Holliday: towers +10%; O.K. Corral rapid fire.
      - Wild Bill Hickok: shoots twice as fast; Dead Man's Hand hits the 8 toughest goblins.
      - Al Capone: Slot Machines pay 50% more; Protection Racket gives gold per goblin on the road.
      - Bugsy Siegel: casino heals 5% per wave; Flamingo Lights stops goblin attacks for 6s.
    - **Legends are temporary super-troops.** Three stars open a **legend picker** (`legend_choice`; the battle waits): choose from your era's legends, topped up to three from earlier eras (`legend_options`). The pick adds a charge to the **Legends tab**; tapping a card sends that legend down the road from the casino door (`Game::send_legend`).
    - A legend is a `Fighter` with `legend: Some(kind)` and the `units::LEGEND` base kind, with 1.5x the health and 1.75x the damage of this era's heavy troop (`LEGEND_BOOST`; halved health and 30% less damage after playtesting). It fights like a troop and is gone when it dies.
    - Its bonus applies while it's alive (`led_by` = any living legend of that kind), and sending it puts its **one-time ability** on the abilities shelf (`Prize::Power`, drawn as its portrait) for the player to fire whenever they need it (`use_prize` → `legend_power`, strength grows with your era); with a full shelf it fires straight away. **If the legend dies first, its unused ability is lost** (removed from the shelf, user request). Descriptions read "Passive: ..." and "One-time ability: ..." (user request).
    - Eras (`About::age`): Stone = Otzi, Gilgamesh, Ramesses; Bronze = Leonidas; Medieval = Joan, Da Vinci, Casanova; Gunpowder = Napoleon, Lincoln, Doc Holliday, Wild Bill; Modern = Capone, Bugsy, Roosevelt ; Future = Armstrong (Turing was removed).
    - Legend art lives in `assets/sheets/legends/`: a sheet per legend (Roosevelt's is `teddy`, Ramesses' `ramses`), or a folder `legends/<name>/` with one pose per image (Gilgamesh), which replaces a same-named sheet. **The converter doesn't cut legends from a grid**: `split_poses` finds each pose as a connected shape (sparkles and motion lines join the nearest pose; poses joined by a spear tip are split at their thinnest column) and copies only its own pixels, and `pose_strip` lines the frames up on a shared baseline, centred on each body's median column, so nothing slides or picks up neighbours. Pose folders are scaled to one height first (`stitch_poses`).
    - `sprites::legend_frames` says which frame each pose plays per legend: standard sheets are idle 0-3, steps 4-5, windup, attack, follow-through, power, and walk as step / stand / step / stand with a small bob; Ramesses, Joan (8 poses) and Gilgamesh (5) have their own rows (a test checks they fit the strips). The converter keeps manifest entries for strips whose source sheet was removed.
    - Legends use their painted strips (`Key::Legend`, `sprites::draw_legend`) with a gold glow, or Mark's sticker figure (`heroes::figure_at`) when there's no strip (Casanova, Doc Holliday, Wild Bill, Capone, Bugsy).
    - **Legends come only from three stars on the slots** (user request: other sources made them too easy). Three stars always drop a legend (no bet-size roll).
  - **When a round ends, every troop and legend teleports home** (`retreat`): after the camp is smashed, after the siege timer runs out, or straight away if there's no siege. They march out with the next wave. **Between rounds, troops at the door can be dragged to reorder the line**, which is their marching order (`Game::reorder`, `home_x` spaces them by size). A yellow help tip shows centred under the casino (kept on screen) for the first `DRAG_HINT_WAVES` (3) breaks.
- **Minimum bet** is 10% of your gold (`casino::min_bet`, at least 1), so tiny bets can't farm heat or prizes.
- **Betting with chips:** the bet starts at the minimum and **repeats after each round** (clamped to the minimum and your gold). Tap chips to add them to it (`chip_row` offers the largest denomination you can afford and the three below it). **ALL** goes all in (also key B), and **MIN** drops the bet back to the minimum (it replaced an undo button). The bet is shown as stacks of chips (`chips_for_bet`): white 1, black 5, red 10, blue 50, gold 100 (painted, `assets/icons/chips.jpeg` → `Key::Chip`), plus code-drawn purple 500 and green 1000. Slot reel symbols are painted too (`assets/icons/slot_icons.jpeg` → `Key::SlotIcon`, drawn by `casino::draw_symbol`; the bomb cell is unused). The converter splits `assets/icons` sheets into a grid (chips 5x2, slot_icons 3x2) and keeps their original colours. **Playing cards** are painted too: `assets/icons/<suit>_cards.jpeg` (13 cards, A..K, 7 over 6; the converter finds each card by the magenta gaps, `split_cards`) → `<suit>_cards_<rank-1>.png`, `Key::Card(suit, rank-1)`, drawn by `casino::draw_card` (`CARD_W` 42 to match their shape). All four suits are painted (`spades`, `heart`, `diamond`, `clubs`); face-down cards are code-drawn. The converter only splits `*_map_assets` files in `assets/map_stuff`; the other images there are atlases the game loads whole.
- **Three stars on the slots always unlock a legend** (and return the bet; they no longer pay 8x). A pity timer makes them likelier with every spin since the last ones (`star_pity`: +0.6% per spin, up to 60%), so every player gets legends. The pity only rewards a push plus the legend, so the slots keep their house edge.
- **Casino heat** (`casino.rs` `heat_after`, bar in the casino panel's top-right). The bar is icy blue with frost sparkles when cold ("ICE COLD"), warms through orange to red, and grows flames past 60% ("ON FIRE" past 85%).
  - Every settled bet adds a little heat (about 30 straight minimum-bet losses fill it), a win adds a big chunk, and **losing costs nothing**. Bets under 20% of the bank count for less.
  - **A full bar starts a hot streak:** 10s of double damage for every tower, troop and legend (`Casino::on_fire`, `FIRE_TIME`). The bar then empties, burning down while the streak runs and reading "DOUBLE DAMAGE  ·  Ns".
  - After `HEAT_IDLE` (10s) without a bet, heat drains ~2%/s and the bar reads "Cooling... bet to heat up". It doesn't drain while paused.
  - Heat boosts Slot Machine towers: up to 2x payouts and 3x jackpot odds (`end_wave`). The house edge on the casino games themselves is untouched.
- **Casino prizes** (`casino::Prize`, `slot_prize`, `prize_chance`; game side `award` / `use_prize` / `prize_shelf`):
  - Small wins pay gold. Big wins can also drop a prize:
    - slots 777 = Meteor, triple bells = free upgrade, any other triple = free squad;
    - blackjack natural = free heavy troop, a winning Double = free upgrade;
    - roulette straight-up 0 = Royal Flush.
  - The drop chance scales with bet size relative to the bank and with heat, so minimum bets can't farm prizes.
  - Squads and heavies deploy instantly as the current era's troops. Upgrades, Meteors and sent legends' abilities go on a 3-slot shelf in the field's bottom-right (only filled slots show, as plain black squares; hidden when empty); a full shelf cashes the prize in for gold. An Upgrade makes the next tower-popup upgrade free. A Meteor taps a spot on the road (95px blast). A Royal Flush hits every goblin.
  - Blast damage scales with a current heavy goblin's health (`heavy_hp`).
  - **Design rule (user-approved):** the house keeps its edge on *gold*; prizes are where players win. Prizes aren't in the balance bot yet.
- **Special goblins** (`units::THIEF`, `SABOTEUR`; rows of `game::UNIQUES`, see the goblin-only creatures above):
  - Thieves arrive from wave 8 (`THIEF_WAVE`). Towers can't target or splash them; only troops and casino prizes can.
  - Saboteurs arrive from wave 14 (`SABOTEUR_WAVE`). Every 6s they knock the nearest shooting tower within 130px out for 5s (`Tower::stun`), drawn grey with a countdown badge.
  - Both scale with the goblin era (`era_mul`).
  - Only the first wave a type ever appears gets a "NEW ENEMY" warning (`special_warning`); later waves aren't announced (user request).
  - Both use painted 10-frame unit strips (`goblin_thief`, `goblin_saboteur`); the procedural hooded thief / bomb saboteur remain as fallbacks.
- **Blackjack auto-stands on 21:** hitting to exactly 21 plays the hand out (no more Hit option), like a bust or a natural.
- **Gambling slows the battle:** while a spin or hand is in progress, the battle runs at **0.75x** (`GAMBLE_SLOW` in `game.rs`), because it's hard to manage units and gamble at once. The casino is closed while paused, so pausing can't be used to gamble for free.
- **Built for endless play and long-term hooks; progression is deliberately slow and deep:**
  - Waves go on forever. Goblin HP compounds 10% per wave (`HP_GROWTH`), there's a boss every 10 waves (6x HP and bounty), goblins age up every 12 waves, and waves 1-3 have no heavies.
  - **The user wants it quite challenging so players feel the need to gamble.** Bounty is tied to goblin *health* (`bounty()`, `BOUNTY_PER_HP`), not troop price. Advanced troops cost roughly 2x more per age, and heavies cost about 5x the basic troop of their age. Stone Age prices stay as they are.
  - **Balance bot (`src/sim.rs`, test-only):** `cargo test --release balance -- --ignored --nocapture` plays 12 headless runs per map, with and without gambling (a quarter of the bank on red each break), using the real `Game::update`. It's a greedy tower/upgrade buyer with troops for emergencies. It also has a troop-heavy style. Median death waves after the six-role update: Forest ~30, Sands ~13, Glacier ~11 (troop-heavy Forest ~28). Sands and Glacier had already dropped (from ~19 / ~14) before the new roles, from earlier changes; worth a retune. The bot now plays only the three classics (`take(3)`). Carry-over troops holding the camp door made short roads easier, which is why Sands/Glacier `hp_mul` are 1.9/2.3. Retune the knobs (`HP_GROWTH`, `BOUNTY_*`, `CLEAR_BONUS`, `BOSS_HP`, `TROOP_BUFF`, `TROOP_GROWTH`, map `hp_mul`/`speed_mul`) against it. Troops get `TROOP_BUFF` (goblins share `KINDS` but don't get it), plus veteran scaling with the wave (`troop_scale`); without it, troops fall behind the goblin health curve within an era. Note that with the house edge, gambling can't raise the *average* run; it only widens the spread.
  - **Six eras:** Stone Age → Bronze Age → Medieval → Gunpowder → Modern → Future (`AGES` in `game.rs`). **Each era has 6 troops, one per role** (`units::KINDS[era][role]`, roles 0 ranged, 1 melee, 2 cavalry/siege, 3 fire, 4 flyer, 5 tank). **Goblins only mirror roles 0-2**; instead of fire troops, flyers and tanks they get their own creatures (below, user request):
    - **Fire** (Firestarter, Naphtha Slinger, Fire Wizard, Fire Lancer, Flamethrower, Plasma Trooper; `Shot::Fire`): each hit sets the target and anyone within 30px burning for `BURN_TIME` (3s) at the hit's damage per second (`Game::ignite`). The Wizard casts chain lightning one time in three instead (`Game::lightning`: hits up to 3, slows them 40% for 2s).
    - **Flyers** (Pterodactyl Rider, Griffin Rider, Wyvern Rider, Balloon Bomber, Biplane, Jetpack Trooper; `Look::flies`, `Shot::Bomb` with splash): in `step_side` they're never blocked and block nobody, bomb whatever is below them, keep flying to the camp (or the casino, for goblins), and only ranged attackers can hit them. Drawn 34px above the road with a shadow.
    - **Tanks** (Woolly Mammoth, War Elephant, Battering Ram, War Wagon, Tank, Titan Walker; `Look::is_tank`): huge health, little damage, 3x damage to the camp. Modern's old heavy "Tank" moved here; its siege slot is now Field Artillery. The Dino Rider became fast shock cavalry (300 hp, 44 dmg, speed 58).
    - New-role stats scale from Stone Age bases by each era's melee health and price. Painted so far: Stone Age `firestarter_stone_age`, `pterodactyl_rider_stone_age` (1.25x), `mammoth_rider_stone_age` (1.75x), Bronze `naphtha_slinger`, `griffen_rider` (1.25x) and `war_elephant` (1.75x; its walk loops frames 1-3 because the first frame's spear is level); 16:9 sheets with 9+ separate poses are read as 5x2 (`process`). Walk cycles play at a rate scaled by the unit's speed. The rest have no art yet: `units::stand_in` borrows a related troop's painted strip (or sticker) and adds a flame, wings, balloon, jetpack or tusks (`add_extra`); tanks draw 1.3x.
    - **Goblin-only creatures** (`game::UNIQUES`: wave code, kind, first wave, one more every N waves, cap, warning text; one design per creature, toughened by the goblin era like the Thief): Thief (wave 8), Saboteur (14), **Bat Rider** (15; a goblin flyer that skips your troops and heads for the casino, so towers are the anti-air), **Troll** (20; huge and slow, no healing per the user), **Warchief** (26; goblins within `RALLY_R` move and hit `RALLY` = 1.3x faster/harder, shown as red rings; `Fighter::rallied`). Each gets a first-appearance "NEW ENEMY" warning. Painted: `goblin_bat_rider` (1.25x), `goblin_troll` (1.6x), `goblin_warchief` (1.1x). **From wave 20 every boss wave is led by a Troll Boss** (`goblin_troll_boss`, `TROLL_BOSS`: a Troll with the boss multiplier, drawn armoured) instead of that era's heavy goblin. Goblin-only creatures are recognised by `cost == 0` for bounty scaling. Introduced at waves 12/18/24 they cost the troop-heavy bot ~10 waves on Forest, hence the later waves and the Troll's 420 hp.
    - The Troops tab shows this era's six troops. **Keys 1-6 act on the open tab** (buy a troop, pick a tower on the current page, or send a legend; `NUM_KEYS`).
  - Evolving the casino needs total XP of 1.2k / 9k / 40k / 175k / 1.1M (`EVOLVE_XP`), tuned so a typical run reaches Bronze ~wave 10, Medieval ~20, Gunpowder ~30-35, Modern ~50, Future ~75 (user targets). XP is the bounty of every kill (plus Slot Machine XP upgrades); summing the bounty of every goblin gives ~1.8k by wave 10, 11k by 20, 36k by 30, 193k by 50 and 1.24M by 75, and the balance bot collects ~75% of that early and ~90% from wave 20. It unlocks troops, towers (Cold Deck in Bronze, High Roller in Gunpowder, Roulette in Modern) and more casino HP.
  - The tower popup shows what each next upgrade does in a green line under its row (`Up::describe`, built from the stat changes, so new upgrades describe themselves; a test checks every upgrade has an effect).
  - Each tower has 2 upgrade paths × 3 tiers. BTD crosspathing applies: one path can reach tier 3 and the other caps at 2. There are target modes (First/Last/Strong) and selling refunds 70%.
  - Slot Machine towers pay random gold (with jackpots) and XP each wave. **HUD controls (user request):** the top right corner holds **Start wave** and **Auto** (`wave_controls`), with two icon buttons a little below them (`play_controls`): fast forward then pause/play showing the speed (1x/2x/3x/10x). On touch screens these four are 1.5x bigger (`gfx::touch_ui` latches on the first touch; `hud_k`). The goblin camp's badge sits below that second row at its touch size, so it never moves. The wave message is centred at the top. While a wave is waiting, Start wave is bright red with a gentle pulse and soft glow; while one runs it stays, greyed out. The casino is drawn `CASINO_NUDGE` (14px) right of the road's start so it isn't cut off by the left edge. **Waves never start on their own** (user request): the player presses "Start wave N (N)" when ready, so breaks are for gambling, rearranging and building. An **Auto: on/off (A)** pill next to it brings back auto starting (`auto_start`, per run, off by default): waves start after a `WAVE_BREAK` countdown shown in the title. `break_t` also paces the balance bot (`sim.rs`).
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
  - Every map has at least two lakes (`Track::add_lakes` picks the two most open spots and sizes each lake to fit; tested). They're `PropKind::Pond` props drawn under everything; Card Sharks live in them. Mark's terrain styles never dress a lake as a landmark (`Style::dress` skips ponds; before that fix the biggest lake on most of his maps was hidden as a building). Velvet Royale has two hand-placed **fountains** (`PropKind::Fountain`, drawn in code by `maps::fountain`, beside the table gaps that must stay buildable) that count as water. A test requires every map to have a river or two visible medium (r >= 36) lakes/fountains. `maps::EXTRA_LAKES` hand-places more (Royal Flush Forest has two extra in the bottom-right for sharks and whales). **Scenery never blocks towers** (`Prop::overlaps`: only ponds/lakes, rivers and Velvet Royale's furniture do; user request), and towers can stand `TOWER_GAP` (30px) apart.
  - **Mark's map pack (merged from `new-maps`):** 51 more maps in `src/maps/*.rs` packs (15 Easy, 16 Medium, 15 Hard, 5 Expert), with themed terrain styles and landmarks (`maps/terrain.rs`, `assets/map_stuff/terrain.png` / `landmarks.png`), rivers and inlets with bridges (`maps/water.rs`; land towers can't go on water, and Card Sharks and Whales can swim in it: `Track::in_water` covers it, away from banks and bridges), and **Velvet Royale**, a casino-floor map with table/slot fixtures (`maps/floor.rs`, `casino_floor.png`, `Biome::Casino`, no lakes there). Map indices are save keys: append new maps at the end. The map select has shelves (Classics/Easy/Medium/Hard/Expert) and pages of 3. `Track::draw_bases` draws both bases (camp frame passed in from `Game::draw_bases`).
  - The map-select cards show a real miniature: `menu::render_preview` draws ground, road, props and the Stone Age bases into a render target, which is kept alive (dropping it discards the render pass) and drawn with `flip_y` because render targets come out upside down.
- **Art style:** match `assets/reference.png` (overall look) and `assets/blackjack.png` (casino panel), "but better":
  - Flat, cartoonish, top-down 3/4 view with thin dark outlines, muted palette, gloss highlights and rounded pill UI.
  - The bottom panel is maroon with cream cards.
  - The casino panel is red with chasing marquee bulbs, gold tabs, scrolling slot reels with icons, real playing cards (suits and pips) that slide in and flip, and a roulette ball that spirals in, plus a history strip, coin showers and a BIG WIN/JACKPOT banner.
  - Font: **Lilita One** everywhere (`assets/fonts`, OFL, compiled into the exe). The user wants a single consistent font, so it's both the default font and the "title" font used by `title_at`/`title_c`/`text_co`.
  - The title logo is a Gemini image (`assets/singles/logo_final.jpeg` → `assets/sprites/logo_final.png`), drawn by `menu.rs` with a bob, a shadow and twinkles on the title screen (large) and the main menu (small).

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

1–6 act on the open shop tab: buy a troop, pick a tower on the current page, or send a legend (click to place towers, Shift keeps placing, right-click/Esc cancels), click a tower to upgrade/sell, Q/T shop tabs, E evolve, N send wave, A auto-start waves, F speed 1/2/3/10x, P/Esc pause. Casino: Space spin/deal, H/S/D hit/stand/double, B all in.

## Build

`cargo run --release`, `cargo test`. The desktop window is resizable and **F11** toggles fullscreen. Everything draws through `gfx::ScreenCam`, which letterboxes the fixed 1280×720 canvas into the window; `gfx::to_game` maps the mouse back and `gfx::clip` maps scissor rects. Use `gfx::use_screen()`, never `set_default_camera()`. Note: the PrintWindow screenshot harness captures resizable GL windows as white, so check rendering with in-game `get_screen_data()` captures instead. Windows note: `.cargo/config.toml` points the GNU toolchain at a WinLibs MinGW linker, because Rust's bundled MinGW lacks `libimm32`. The path is machine-specific, so `.cargo/` is gitignored.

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
- `assets/sprites/` is converter output only (its README says where art goes). Singles go in `assets/singles/` (logo, props; up to 760px) or `assets/bases/` (base buildings; up to 360px since they draw ~150px tall).
- `cargo run --release --example sprites` does the following:
  - keys out the magenta;
  - snaps every image except the logo to ONE shared 64-color palette (median cut over all inputs) so different generations match;
  - crops sheet frames with one shared box (feet stay planted; `FRAME_SCALES` fixes frames Gemini drew too small, e.g. the dino dead frame 1.6x);
  - downsizes to 128px-tall strips and adds a uniform 1.2px outer outline;
  - writes `assets/sprites/<name>.png` plus `manifest.txt` (frame counts read by the game).
  - Strips are compiled into the exe and the web build, so keep them small.
- `sprites::load()` maps strips to `Key::Unit(look, goblin)` or `Key::Tower(index)` with a draw scale. To add art, convert it and add a line there.
- Units: walk cycle while moving (the goblin chariot loops only its first two walk frames; its later ones swing the spear too fast), windup before an attack, release after, hurt on hit. Deaths leave a `Corpse` (dying, dead, fade); strips without death frames tip over.
- Towers: `towers::sprite_frame` picks idle loop / charge (cd < 0.25) / fire / recoil, plus the special frame for 0.6s after an upgrade. The Slot Machine plays lever, spin and payout at wave end, with the special frame on a jackpot. Towers flip to face their target. The pad and upgrade pips are drawn in code.
- Bases: `bases::PAINTED` lists painted bases as (goblin?, age, doorway (x, bottom y) image fractions, glow-spot fractions). The doorway x matters because many doors aren't centered, e.g. the Medieval casino and the two-hut Bronze camp (goblins use the right door). Painted bases draw centered on the road's door point with flickering torch glows; eras without art keep the procedural building. Adding one means converting it, registering `Key::Base(goblin, age)` in `sprites::load()` and adding a `PAINTED` row. Done: casinos for every era except Modern (still procedural neon). **Goblin camps are 4-frame sheets** (`assets/bases/<era>_age_goblin_base_sheet.jpeg`, one row: idle, archer windup, throw, destroyed; the converter turns `*_sheet` files in `assets/bases` into 300px-tall strips). They're drawn mirrored so the archer faces the casino (door/glow fractions are measured on the unmirrored art and flipped in `sprites::draw_base` / `bases::painted`), at 1.3 scale. `Game::draw_base` picks the frame: destroyed when the camp is smashed, throw for 0.3s after the camp archers fire (`camp_anim`), windup just before a shot while troops are in reach.  If the road's end cap peeks out under a camp, lower its doorway y fraction.
- Map props: `assets/map_stuff/<biome>_map_assets.jpeg` are 4x2 prop sheets. The converter splits each into 8 tightly cropped images (`<name>_<i>.png`, up to 200px). `maps::painted()` maps every `PropKind` to (biome sheet, cell, width / r, ground line / r, sway?, shadow?). Props draw from their footprint radius `r`, with a code-drawn shadow and a breeze lean for foliage. The cells are: Forest = tree, pine, bush, rock, pond, flowers, mushrooms, dice; Desert = saguaro, mesa, barrel cactus, sandstone, skull, bones, tumbleweed, chips; Arctic = snow pine, small snow pine (used when r < 15.5), snowman, ice rock, frozen pond, frosty tuft, snowdrift, frozen ace.
- Goblins without their own strip borrow the human one with a green tint. Anything without a strip uses the procedural drawing.
- Done: Stone Age units (`slinger_caveman`, `goblin_slinger`, `clubber_caveman`, `goblin_caveman`, `dino_rider`, `goblin_dino_rider`), Bronze units (`spearman`, `gladiator` (Hoplite), `chariot` at 1.35, each with a `goblin_` twin), Medieval units (`archer`, `goblin_archer`, `human_knights`, `goblin_knights`, `catapult`/`goblin_catapult` at 1.35 scale) and the towers `dealer_tower`, `dice_cannon_tower`, `slot_machine_tower`, `cold_deck_tower`, `high_roller_tower`. Roulette is still procedural.

**Anything without painted art uses round "sticker" figures** (the user prefers the collaborator's BetTheBase style over the old angular line art):
- `fig.rs` ports BetTheBase's `Fig` builder: a figure is a list of capsules (`cap`, `dot`) and polygons (`poly`) in local units (y up, feet at 0, facing right). One dark outline is drawn under all the fills, like a sticker. `tipped()` rotates around the feet (corpses), and `draw(flash, fade, dim)` handles the hit flash, corpse fade and greyed-out state.
- `units::fig_unit` draws every troop/goblin look this way. It's used only when `sprites::draw` has no strip; `draw_fallen` is the tip-over death for those units. Goblins get green skin, pointy ears, a long nose and reddened cloth.
- Proportions follow BetTheBase: head r 9.5 at (2, 43), torso capsule (0, 18)-(0, 28), legs swinging with `sin(walk * 0.16)`.
- Heroes (`heroes::draw`), the Roulette tower and the Modern casino (`bases::neon`, outlined rounded rects) use the same style.
- `units::person` (old line-art people) is only left for the code-drawn fallbacks of towers that already have painted strips.
- The road has no edge decorations, just the dark outline. The blackjack table is green felt with a wooden rail.

**Art polish conventions:**
- `panel()` draws gradient fills (`rrect_grad`), and `gloss()` gives two-tone shading.
- The battlefield gets cloud shadows, per-biome ambient particles, a vignette and road texture.
- Juice: coins fly to the gold counter, screen shake (`ShakeCam`) on leaks and boss kills, a red edge flash on leaks, hit sparks, a WAVE banner, and a tower pop on place/upgrade.
- Effects run on real time (`tick_fx`), so they keep moving while paused.

## Not built yet (ideas)

Tier-3 special abilities (active skills), more maps/biomes, splitting in blackjack, more casino games (baccarat is in the mockup), achievements/daily challenges, sound.
