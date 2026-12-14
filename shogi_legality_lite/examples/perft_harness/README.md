# Perft harness

From the workspace root, check the legal moves and subtree counts for each position.

```sh
cargo run --release --locked --example perft_harness
```

To compare builds, save the baseline before editing the move generator.

```sh
cp target/release/examples/perft_harness target/perft-before
# Make your changes, then run
cargo run --release --locked --example perft_harness
target/release/examples/perft_harness bench ./target/perft-before
```

Use `bench BASELINE [PAIRS [CASE]]` to change the sample count or select a position.
Positive savings mean the candidate ran faster. If the confidence interval includes zero, the direction is unclear.

The original [PR #23](https://github.com/rust-shogi-crates/shogi_legality_lite/pull/23) fixtures use cshogi 1.3.4 counts, except for the missing-king positions, which were cross-checked on `3bdcdcd` and `dd9f81f`.
