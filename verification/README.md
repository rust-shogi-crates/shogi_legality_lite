# Recursive calls in prelegality

Run from the workspace root with rustup, Node.js 18+, elan, curl, tar and
shasum on Apple Silicon macOS or Linux (x86-64 or arm64).

```sh
make setup-termination
make termination-lean
make check-termination
make test-termination
```

The last command includes generation and proof checking. Pass `ELAN=elan`
to make if elan is on PATH outside ~/.elan/bin. Setup downloads the
[Charon and Aeneas distribution](https://github.com/AeneasVerif/aeneas/releases/tag/nightly-2026.12.13-b89ab1e),
checks its SHA-256 and installs the required nightly and Lean toolchains.
The normal Rust build has no dependency on these tools.

## What is generated

Charon compiles the default-feature library with Cargo.lock and writes
`target/verification/shogi.llbc`. The entry point is `prelegality::is_mate`.
The extractor follows local references, the filter capture and the cloned
position in structured LLBC. It emits one Lean constructor per distinct
recursive edge, collapsing repeated compiler-generated paths and treating
the filter closure as part of iterator evaluation. The generated relation
and [proof](Proof.lean) form `target/verification/Termination.lean`.

Lean checks that every child has smaller rank than its parent. At a fixed
number of empty squares, mate checking precedes iteration, which precedes
move validation. A pawn drop reduces the number of empty squares by one.
The generated theorem rules out infinite chains in this relation.

The test uses temporary workspace copies. Passing the original position
instead of the updated clone must generate a non-decreasing edge and fail
the Lean arithmetic proof. Inverting the vacancy check must fail extraction.

## Trust boundary and updates

This is a specialized projection. Direct Aeneas translation failed on early
returns in loops and a recursive group containing closure trait implementations.
The Rust compiler, Charon, the extractor and these assumptions are trusted:

- Only the reviewed pawn drop reaches the recursive call. The guards ensure
  that make_move succeeds and fills exactly one empty square. The extractor
  recognizes the update and assumes its effect. It does not prove shogi_core.
- The standard iterator combinators visit finitely many candidates and pass
  the captured position to the predicate. Other helpers terminate, including
  the opaque normal module and will_king_be_captured.
- The three functions cover the relevant cycle. Review the separate callgraph
  report for new cycles, including changes outside these functions.

The proof does not cover panic freedom, stack capacity, unsafe operations,
other feature sets, perft or mate_solver. It does not establish equivalence
between the projection and arbitrary Rust code.

The extractor checks the source embedded in LLBC against the current file.
SHA-256 fingerprints cover the three function spans, including formatting
and comments, except for the two tested recursive argument forms. Changes
outside these spans are not generally guarded. After a mismatch, inspect
the Rust diff and the new LLBC, adapt extraction and tests as needed, then
update the reviewed digest in extract.mjs using the actual value reported
by the assertion. Review move and iterator semantics on shogi_core upgrades.
Keep the negative tests passing. The CI job runs the same test target.

A future improvement is to derive the vacancy and move-success conditions
from LLBC branch predicates to reduce the assumptions and manual review.
