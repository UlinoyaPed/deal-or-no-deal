# Deal or No Deal Codex Notes

## Project Shape

- `src/main.rs` only starts the app.
- `src/game.rs` owns game state, rules, rounds, offers, and validation.
- `src/money.rs` owns money constants, formatting, and amount bands.
- `src/ui.rs` owns terminal rendering, mouse input, keyboard input, and paint caching.

## UI Rules

- Do not clear the whole screen during normal input; only clear on first draw or resize.
- Keep `BeginSynchronizedUpdate` / `EndSynchronizedUpdate` around a frame.
- Prefer cached line/case rendering for dynamic areas to avoid flicker.
- Keep keyboard controls working even when mouse support changes.
- After game end, keep hidden cases hidden until the player chooses `REVEAL ALL` / `A`.
- Once revealed, distinguish `O` opened during play, `U` unopened until the reveal, and `MY` the player's case.

## Money Rules

- Store all money in cents as `u64`; never use `f64` for game money.
- Use `MoneyBand::Large` for `$100,000..=$499,999`.
- Use `MoneyBand::Jackpot` for `$500,000+`.
- Large and jackpot amounts should be visually highlighted in the board, ladder, stats, offers, and final summary.

## Verification

- Run `cargo fmt`.
- Run `cargo check`.
- Run `cargo test`.
- Smoke-test `cargo run` in a terminal after UI changes.
