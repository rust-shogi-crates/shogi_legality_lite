use criterion::{criterion_group, criterion_main, Criterion};
use shogi_core::PartialPosition;
use shogi_legality_lite::perft::perft;

// Table is retrieved from https://qiita.com/ak11/items/8bd5f2bb0f5b014143c8.
const TABLE_ALL: [u64; 9] = [
    1,
    30,
    900,
    25470,
    719731,
    19861490,
    547581517,
    15086269607,
    416062133009,
];

fn bench_perft(c: &mut Criterion) {
    let mut group = c.benchmark_group("perft");
    group.sample_size(10);
    #[allow(clippy::needless_range_loop)]
    for depth in 0..=4 {
        group.bench_function(format!("perft {depth}"), |b| {
            let expected = TABLE_ALL[depth];
            b.iter(|| {
                let pos = PartialPosition::startpos();
                let result = perft(pos, depth);
                assert_eq!(result.all, expected);
            })
        });
    }
}

fn bench_valid_moves(c: &mut Criterion) {
    use shogi_legality_lite::prelegality::all_valid_moves;
    use shogi_usi_parser::FromUsi;
    use std::hint::black_box;

    let mut group = c.benchmark_group("all_valid_moves");
    for (name, data) in [
        ("open", include_str!("../examples/perft_harness/open.txt")),
        ("mid", include_str!("../examples/perft_harness/mid.txt")),
        ("check", include_str!("../examples/perft_harness/check.txt")),
    ] {
        let sfen = data.lines().next().unwrap();
        let position = PartialPosition::from_usi(&format!("sfen {sfen}")).unwrap();
        group.bench_function(name, |b| {
            b.iter(|| all_valid_moves(black_box(&position)).map(black_box).count())
        });
    }
}

criterion_group!(benches, bench_perft, bench_valid_moves);
criterion_main!(benches);
