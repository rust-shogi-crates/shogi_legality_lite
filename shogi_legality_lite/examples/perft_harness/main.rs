use shogi_core::{PartialPosition, ToUsi};
use shogi_legality_lite::{all_legal_moves_partial, perft::perft};
use shogi_usi_parser::FromUsi;
use std::{
    collections::BTreeMap, env, hint::black_box, path::Path, process::Command, time::Instant,
};

const CASES: &[(&str, &str)] = &[
    ("open", include_str!("open.txt")),
    ("exchange", include_str!("exchange.txt")),
    ("pins", include_str!("pins.txt")),
    ("check", include_str!("check.txt")),
    ("end", include_str!("end.txt")),
    ("white", include_str!("white.txt")),
    ("mid", include_str!("mid.txt")),
    ("no_king", include_str!("no_king.txt")),
    ("no_white_king", include_str!("no_white_king.txt")),
    ("no_king_hand", include_str!("no_king_hand.txt")),
];

fn position(sfen: &str) -> PartialPosition {
    PartialPosition::from_usi(&format!("sfen {sfen}")).unwrap()
}

fn verify(name: &str, sfen: &str, depth: usize, mut expected: BTreeMap<String, Vec<u64>>) {
    let pos = position(sfen);
    let moves = expected.len();
    for mv in all_legal_moves_partial(&pos) {
        let mut next = pos.clone();
        next.make_move(mv).unwrap();
        let counts: Vec<_> = (0..depth).map(|d| perft(next.clone(), d).all).collect();
        let key = mv.to_usi_owned();
        assert_eq!(expected.remove(&key), Some(counts), "{name} {key}");
    }
    assert!(expected.is_empty(), "{name} missing moves {expected:?}");
    println!("{name}: {moves} moves, depths 1..={depth} OK");
}

// Keep the timing protocol compatible with the probe attached to PR #23.
fn probe(sfen: &str, depth: usize, repetitions: usize) {
    let pos = position(sfen);
    assert!(repetitions > 0);
    let start = Instant::now();
    let mut nodes = 0;
    for _ in 0..repetitions {
        nodes = black_box(perft(black_box(pos.clone()), depth).all);
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0 / repetitions as f64;
    println!("{nodes} {ms}");
}

fn compare(name: &str, baseline: &Path, sfen: &str, depth: usize, expected: u64, pairs: usize) {
    let current = env::current_exe().unwrap();
    let sample = |exe: &Path, repetitions: usize| {
        let output = Command::new(exe)
            .args([sfen, &depth.to_string(), &repetitions.to_string()])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{exe:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let line = String::from_utf8(output.stdout).unwrap();
        let (nodes, ms) = line.trim().split_once(' ').unwrap();
        assert_eq!(nodes.parse::<u64>().unwrap(), expected, "{name} {exe:?}");
        ms.parse::<f64>().unwrap()
    };
    let slower = sample(baseline, 1).max(sample(&current, 1));
    let repetitions = ((100.0 / slower).round() as usize).max(1);
    let mut times = [Vec::new(), Vec::new()];
    let executables = [baseline, current.as_path()];
    for pair in 0..pairs {
        for i in [pair % 2, 1 - pair % 2] {
            times[i].push(sample(executables[i], repetitions));
        }
    }
    let wins = times[0]
        .iter()
        .zip(&times[1])
        .filter(|(a, b)| b < a)
        .count();
    let [before, after] = times.map(|mut samples| {
        samples.sort_by(f64::total_cmp);
        (samples[(pairs - 1) / 2] + samples[pairs / 2]) / 2.0
    });
    println!(
        "| {name} | {depth} | {expected} | {before:.3} | {after:.3} | {:+.1}% | {wins}/{pairs} |",
        100.0 * (1.0 - after / before)
    );
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let mut pairs = 12;
    let mut filter = None;
    let baseline = match args.as_slice() {
        [] => None,
        [cmd, path, rest @ ..] if cmd == "bench" && rest.len() <= 2 => {
            if let Some(n) = rest.first() {
                pairs = n.parse().unwrap();
                assert!(pairs > 0);
            }
            filter = rest.get(1);
            Some(Path::new(path))
        }
        [sfen, depth, n] => return probe(sfen, depth.parse().unwrap(), n.parse().unwrap()),
        _ => panic!("usage: perft_harness [bench BASELINE [PAIRS [CASE]]]"),
    };
    if let Some(case) = filter {
        assert!(
            CASES.iter().any(|(name, _)| name == case),
            "unknown case {case}"
        );
    }
    if baseline.is_some() {
        println!("| Position | Depth | Nodes | Baseline (ms) | Candidate (ms) | Time saved | Faster pairs |");
        println!("|---|---:|---:|---:|---:|---:|---:|");
    }
    for &(name, data) in CASES {
        if filter.is_some_and(|case| case != name) {
            continue;
        }
        let mut lines = data.lines();
        let sfen = lines.next().unwrap();
        let mut expected = BTreeMap::new();
        for line in lines {
            let mut fields = line.split_whitespace();
            let mv = fields.next().unwrap().to_owned();
            let counts: Vec<u64> = fields.map(|n| n.parse().unwrap()).collect();
            assert!(expected.insert(mv, counts).is_none());
        }
        let depth = expected.values().next().unwrap().len();
        if let Some(path) = baseline {
            let nodes = expected.values().map(|counts| counts[depth - 1]).sum();
            compare(name, path, sfen, depth, nodes, pairs);
        } else {
            verify(name, sfen, depth, expected);
        }
    }
}
