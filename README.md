# Rust shogi crates: Legality Checker (lite version)
[![Rust](https://github.com/rust-shogi-crates/shogi_legality_lite/actions/workflows/rust.yml/badge.svg?branch=main)](https://github.com/rust-shogi-crates/shogi_legality_lite/actions/workflows/rust.yml?query=branch%3Amain)
[![C bindings](https://github.com/rust-shogi-crates/shogi_legality_lite/actions/workflows/c-bindings.yml/badge.svg?branch=main)](https://github.com/rust-shogi-crates/shogi_legality_lite/actions/workflows/c-bindings.yml?query=branch%3Amain)
![Rust Version](https://img.shields.io/badge/rustc-1.60+-blue.svg)
[![license](https://img.shields.io/badge/license-MIT-blue.svg)](https://opensource.org/licenses/mit-license.php)

This repository handles legality checking of moves in shogi. It consists of two crates: a library crate that defines items (`rlib` crate), and a library crate that defines C bindings to them (`cdylib` crate).

Functions in the `rlib` crate use no constant tables. Crates in this repository are `no_std`-aware, which means they are useful in embedded systems as well as ordinary applications.

Benchmark results are available at: <https://rust-shogi-crates.github.io/shogi_legality_lite/dev/bench/>

## Perft regression checks and paired benchmarks

Run the ten positions from [PR #23](https://github.com/rust-shogi-crates/shogi_legality_lite/pull/23) from the workspace root.

```sh
cargo run --release --locked --example perft_harness
```

The harness checks each legal first move and its subtree size at every recorded depth.
Each [fixture](shogi_legality_lite/examples/perft_harness) starts with SFEN followed by one row per USI move with counts for depths 1 through 3 or 4.
The first seven positions use the cshogi 1.3.4 results from PR #23.
For the three positions with a missing king, revisions `3bdcdcd` and `dd9f81f` agreed on all counts.

Save the baseline executable after running the check above, then rebuild after changing the move generator.

```sh
cp target/release/examples/perft_harness target/perft-before
# Apply the change, then verify and compare.
cargo run --release --locked --example perft_harness
target/release/examples/perft_harness bench ./target/perft-before
# Repeat only the position in check with 30 pairs.
target/release/examples/perft_harness bench ./target/perft-before 30 check
```

The benchmark shuffles the order independently for each position. In the default 30 pairs, each build runs first 15 times.
For an odd pair count, a random build gets the extra start. The benchmark logs the first build of each pair to stderr.
It checks total nodes at the deepest recorded depth and reports median milliseconds per run, excluding process startup and SFEN parsing.

On pull requests targeting `main`, the Perft workflow builds the base and head commits with the same PR harness and fixtures on one runner.
It verifies both builds and publishes the comparison in the job summary.
For same-repository PRs other than Dependabot updates, it also updates one PR comment.
Timing differences are informational and do not gate merging.

### Reading the comparison

For each pair, time saved is `100 × (1 − candidate / baseline)`.
The table reports the median of these savings and their sample standard deviation (SD) in percentage points.
The median can differ from the savings calculated from the two median times.

The 95% confidence interval for the median uses a two-sided sign test assuming independent pairs with a common median.
With 30 pairs the bounds are the 10th and 21st smallest savings (95.7% coverage for continuous data).
An interval containing zero leaves the direction unclear. Shared runner load can correlate samples, and the intervals are per position without correction for multiple comparisons.
Repeat small effects on another run. A dash indicates fewer than two pairs for SD or six for a finite interval.
