# Bet the Base (beta)

An endless casino tower defense game. Goblins march down the road toward your casino. Place towers, send out troops, and gamble your gold at slots, blackjack and roulette, but the battle slows while you gamble, and the house always wins in the end.

**Play in your browser:** https://nickmaheshwari.github.io/bet-the-base/

## Controls

| | |
|---|---|
| 1–3 | Send troops |
| 4–9 | Pick a tower, click the map to place (Shift keeps placing) |
| Click a tower | Upgrade, change target, sell |
| E | Evolve your casino |
| N / F / P | Send next wave / speed 1–3x / pause |
| Space | Spin or deal |
| H / S / D | Blackjack hit / stand / double |
| B | All in |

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
