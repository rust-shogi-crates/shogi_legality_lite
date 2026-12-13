#!/bin/sh
set -eu
root=$PWD
tmp=$(mktemp -d "$root/target/verification/test.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
cp Cargo.toml Cargo.lock "$tmp"
cp -R shogi_legality_lite shogi_legality_lite_c "$tmp"
cd "$tmp"
src=shogi_legality_lite/src/prelegality.rs
sed 's/if is_mate(\&next) == Some(true)/if is_mate(position) == Some(true)/' "$root/$src" > "$src"
sh "$root/verification/generate.sh"
file=target/verification/Termination.lean
grep -Fq 'Calls (.is_mate (n + 1)) (.is_valid (n + 1))' "$file"
if "$1" run "$2" lean "$file" > lean.log 2>&1; then
    echo "Accepted a non-decreasing call" >&2
    exit 1
fi
grep -Fq 'omega could not prove' lean.log || { cat lean.log; exit 1; }

# A changed guard invalidates the reviewed assumption about empty squares.
sed 's/if position.piece_at(to).is_some()/if position.piece_at(to).is_none()/' "$root/$src" > "$src"
if sh "$root/verification/generate.sh" > guard.log 2>&1; then
    echo "Accepted an unreviewed guard change" >&2
    exit 1
fi
grep -Fq 'Review control flow and assumptions for is_valid' guard.log || { cat guard.log; exit 1; }
echo "Rejected both the non-decreasing call and the unreviewed guard change."
