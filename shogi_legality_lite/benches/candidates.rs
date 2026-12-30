use criterion::{criterion_group, criterion_main, Criterion};
use shogi_core::{PartialPosition, Piece, Square};
use shogi_legality_lite::{drop_candidates, normal_to_candidates};
use shogi_usi_parser::FromUsi;
use std::hint::black_box;

fn bench_candidates(c: &mut Criterion) {
    let positions = [
        include_str!("../examples/perft_harness/open.txt"),
        include_str!("../examples/perft_harness/mid.txt"),
        include_str!("../examples/perft_harness/check.txt"),
        include_str!("../examples/perft_harness/end.txt"),
    ]
    .map(|data| {
        PartialPosition::from_usi(&format!("sfen {}", data.lines().next().unwrap())).unwrap()
    });
    let mut normal = Vec::new();
    let mut drops = Vec::new();
    for pos in &positions {
        for piece in Piece::all() {
            if piece.color() != pos.side_to_move() {
                continue;
            }
            if !pos.piece_bitboard(piece).is_empty() {
                normal.push((pos, piece));
            }
            if pos.hand(piece).unwrap_or(0) > 0 {
                drops.push((pos, piece));
            }
        }
    }
    c.bench_function("normal_to_candidates", |b| {
        b.iter(|| {
            for &(pos, piece) in black_box(&normal) {
                for to in Square::all() {
                    black_box(normal_to_candidates(pos, to, piece));
                }
            }
        })
    });
    c.bench_function("drop_candidates", |b| {
        b.iter(|| {
            for &(pos, piece) in black_box(&drops) {
                black_box(drop_candidates(pos, piece));
            }
        })
    });
}
criterion_group!(benches, bench_candidates);
criterion_main!(benches);
