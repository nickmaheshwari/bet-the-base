# Bet the Base (beta)

An endless casino tower defense game. Goblins march down the road toward your casino. Place towers, send out troops, and gamble your gold at slots, blackjack and roulette, but the battle slows while you gamble, and the house always wins in the end.

**Play in your browser:** https://nickmaheshwari.github.io/bet-the-base/

## Maps

Every map splits down the middle: green land around your casino, and a volcanic goblin wasteland around their camp. A lava rift runs between them, and your troops hold the line where the road crosses it.

Pick from 26 maps: 3 Easy, 6 Medium, 12 Hard and 5 Expert. Use the numbered buttons or left and right arrow keys to browse each difficulty. Expert maps pay double chips.

Each map has a fixed terrain style. Forest routes range from cherry groves to mossy ruins, deserts feature palm oases and gold mines, and arctic routes include snowy passes and amethyst fields. The map cards show the same terrain and obstacles you’ll see in play.

On 22 routes, rivers, lakes, oasis pools and icy inlets shape your defenses. Build towers on dry ground. Troops and goblins follow the road across wooden bridges.

## Controls

| | |
|---|---|
| 1–6 | The card in that spot on the open tab: train a troop, pick a tower (click the map to place; Shift keeps placing) or send a legend |
| Click a tower | Upgrade, change target, sell |
| E | Evolve your casino |
| N / A / F / P | Start the next wave / auto-start waves / cycle speed 1x → 2x → 3x → 10x → 1x / pause |
| Space | Spin or deal |
| H / S / D / X | Blackjack hit / stand / double / split |
| B | All in |

Blackjack automatically stands on 21. Split an opening pair of the same rank, or any two face cards (J, Q, K) for a second equal bet, and split again if you get another pair (up to four hands from each one dealt, three on the small table). Play the highlighted hand first. Split aces get one extra card each. A split 21 pays even money, and an opening blackjack pays 3 to 2.

## Saving a run

The game saves one active run on this device, including upgrades, troops, the current wave and unfinished bets. It saves after actions and every two seconds during play. Press **P** and choose **Save & Main Menu** to leave, then **Continue** to pick up where you left off.

Cashing out or losing ends the run and banks your chips. Starting a new run asks before replacing a saved one. Perks bought in the menu apply to new runs.

Browser saves use local storage for the current site and browser profile. Windows saves use `%APPDATA%\BetTheBase\save.txt`. Keep the same location when updating the game.

## Build it yourself

Needs [Rust](https://rustup.rs).

```
cargo run --release                                     # desktop
cargo build --release --target wasm32-unknown-unknown   # web; serve web/ plus the .wasm
```

Pushing to `main` rebuilds and redeploys the web version via GitHub Actions.

**On a phone:** play in landscape. On Android tap *Fullscreen*; on iPhone use Share → *Add to Home Screen* for a fullscreen app. Tap a tower card, then tap (or drag onto) the map to place it.

## Known beta limits

- Progress (chips, perks, best waves) is saved per browser/device.
- Balance is a first pass.

Font: [Lilita One](https://fonts.google.com/specimen/Lilita+One) (SIL Open Font License, see `assets/fonts/LilitaOne-OFL.txt`).

The dev balance pass reduces health by 30% for both armies, VIPs and both bases
Normal 1x now runs at the previous 2x pace; the new 5x maximum matches the previous 10x pace
Existing dev saves preserve their health percentages when converted
