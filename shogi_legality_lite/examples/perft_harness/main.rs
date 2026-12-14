use shogi_core::{PartialPosition, ToUsi};
use shogi_legality_lite::{all_legal_moves_partial, perft::perft};
use shogi_usi_parser::FromUsi;
use std::{
    collections::{hash_map::RandomState, BTreeMap},
    env,
    hash::BuildHasher,
    hint::black_box,
    path::Path,
    process::Command,
    time::Instant,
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

fn median(samples: &mut [f64]) -> f64 {
    samples.sort_by(f64::total_cmp);
    let n = samples.len();
    (samples[(n - 1) / 2] + samples[n / 2]) / 2.0
}

fn sample_sd(samples: &[f64]) -> Option<f64> {
    let n = samples.len();
    if n < 2 {
        return None;
    }
    let mean = samples.iter().sum::<f64>() / n as f64;
    let sum = samples.iter().map(|x| (x - mean).powi(2)).sum::<f64>();
    Some((sum / (n - 1) as f64).sqrt())
}

// Invert the two-sided sign test. Each excluded Binomial(n, 0.5) tail
// has probability at most 0.025. Use logs to avoid underflow for large n.
fn median_ci(sorted: &[f64]) -> Option<(f64, f64)> {
    let n = sorted.len();
    let mut log_mass = -(n as f64) * std::f64::consts::LN_2;
    let mut tail = 0.0;
    let mut interval = None;
    for k in 0..n / 2 {
        tail += log_mass.exp();
        if tail > 0.025 {
            break;
        }
        interval = Some((sorted[k], sorted[n - 1 - k]));
        log_mass += ((n - k) as f64 / (k + 1) as f64).ln();
    }
    interval
}

const DEFAULT_PAIRS: usize = 30;

fn first_runners(pairs: usize) -> Vec<usize> {
    // Shuffle distinct pair IDs using a fresh random key for each position.
    let key = RandomState::new();
    let mut ids: Vec<_> = (0..pairs).collect();
    ids.sort_unstable_by_key(|&id| key.hash_one(id));
    // For an odd number of pairs, randomize who gets the extra start.
    let offset = key.hash_one(pairs) as usize % 2;
    ids.into_iter().map(|id| (id + offset) % 2).collect()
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
    let order = first_runners(pairs);
    let starts: String = order
        .iter()
        .map(|&i| if i == 0 { 'B' } else { 'C' })
        .collect();
    eprintln!("{name} first in each pair (B=baseline, C=candidate): {starts}");
    for first in order {
        for i in [first, 1 - first] {
            times[i].push(sample(executables[i], repetitions));
        }
    }
    let mut savings: Vec<_> = times[0]
        .iter()
        .zip(&times[1])
        .map(|(a, b)| 100.0 * (1.0 - b / a))
        .collect();
    let wins = savings.iter().filter(|&&x| x > 0.0).count();
    let [before, after] = times.map(|mut samples| median(&mut samples));
    let saved = median(&mut savings);
    let sd = sample_sd(&savings).map_or_else(|| "—".into(), |x| format!("{x:.2}"));
    let ci = median_ci(&savings)
        .map_or_else(|| "—".into(), |(lo, hi)| format!("[{lo:+.2}%, {hi:+.2}%]"));
    println!("| {name} | {depth} | {expected} | {before:.3} | {after:.3} | {saved:+.2}% | {sd} | {ci} | {wins}/{pairs} |");
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let mut pairs = DEFAULT_PAIRS;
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
        println!("Median times over {pairs} pairs with randomized, balanced order. Positive savings mean the candidate was faster.\n");
        println!("Savings are computed per pair. SD is in percentage points. If the median’s 95% CI includes zero, the direction is unclear. Intervals are per position, without adjustment for multiple comparisons.\n");
        println!("| Position | Depth | Nodes | Baseline (ms) | Candidate (ms) | Median saved | SD (pp) | 95% CI | Faster pairs |");
        println!("|---|---:|---:|---:|---:|---:|---:|---:|---:|");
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn balanced_starts() {
        for pairs in [1, 2, 7, 12, DEFAULT_PAIRS] {
            let order = first_runners(pairs);
            let baseline = order.iter().filter(|&&i| i == 0).count();
            let candidate = order.iter().filter(|&&i| i == 1).count();
            assert_eq!(baseline + candidate, pairs);
            assert!(baseline.abs_diff(candidate) <= 1);
        }
    }

    #[test]
    fn paired_statistics() {
        let mut values = [2., -1., 1., 0.];
        assert_eq!(median(&mut values), 0.5);
        assert_eq!(sample_sd(&values), Some((5.0_f64 / 3.0).sqrt()));
        assert_eq!(sample_sd(&[1.]), None);
        assert_eq!(sample_sd(&[1.; 12]), Some(0.0));
    }

    #[test]
    fn sign_test_intervals() {
        let values = [-6., -5., -4., -3., -2., -1., 0., 1., 2., 3., 4., 5.];
        assert_eq!(median_ci(&values[..5]), None);
        assert_eq!(median_ci(&values[..6]), Some((-6., -1.)));
        assert_eq!(median_ci(&values), Some((-4., 3.)));
        let ranks: Vec<_> = (1..=30).map(f64::from).collect();
        assert_eq!(median_ci(&ranks), Some((10., 21.)));
    }
}
