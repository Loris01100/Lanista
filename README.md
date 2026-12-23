# Lanista

A gladiator-management game: recruit fighters, train and heal them, send them into the arena, and climb the colosseum rankings. Combats are real-time simulations that you can watch, and the same seed always replays the same fight.

Written in Rust with macroquad and egui, for Windows and Linux (Steam Deck). Planned for a free release on Steam.

> Early development (phases 0 to 6 bis and 7 bis of the [roadmap](docs/feuille_de_route/README.md) done): the game is playable with placeholder graphics. You run a club week after week among dozens of rival clubs from around the world, in duels and a season-opening melee of up to 20, watch your fights together, and build your ludus while rival clubs build theirs. The learned AI plays in the game, with placeholder models until the real training.

## Build

Requires stable Rust (`rustup`) and Git LFS (`git lfs install`) for the assets. On Linux, also the ALSA headers (`libasound2-dev` on Debian/Ubuntu).

```sh
git config core.hooksPath .githooks   # format check before each commit
cargo run -p lanista
cargo test
```

## Layout

| Crate | Role |
| --- | --- |
| `lanista_core` | Game logic, no graphics: combat, AI, fighters, world, economy, saves |
| `reesch` | Generic engine: game loop, sprites, input, audio, egui screens |
| `lanista` | The game executable |
| `lanista_py` | Python module (PyO3) for training the combat AI |
| `lanista_ia_onnx` | Checks the exported AI models with `tract`, in tests only; the game plays the learned AI in `lanista_core::learned` |
| `tools` | Command-line tools: simulations, balance batches, calibration |

## Contributing

Issues and pull requests are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md).

## License

The code is licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. The game's assets (graphics, sounds, texts, AI models) are all rights reserved, except files taken from elsewhere, which keep their own license; see [assets/LICENSE](assets/LICENSE).
