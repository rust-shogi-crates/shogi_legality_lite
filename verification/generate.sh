#!/bin/sh
set -eu
tools=$(cd "$(dirname "$0")" && pwd)
bin="$tools/../target/verification"
out="$PWD/target/verification"
mkdir -p "$out"
"$bin/charon" cargo --preset=aeneas --no-dedup-serialized-ast --sysroot default \
    --start-from crate::prelegality::is_mate --opaque crate::normal \
    --opaque crate::prelegality::will_king_be_captured \
    --dest-file "$out/shogi.llbc" -- -p shogi_legality_lite --lib --locked
node "$tools/extract.mjs" "$out/shogi.llbc" > "$out/Termination.lean.tmp"
cat "$tools/Proof.lean" >> "$out/Termination.lean.tmp"
mv "$out/Termination.lean.tmp" "$out/Termination.lean"
