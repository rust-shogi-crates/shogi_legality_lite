#![cfg_attr(not(test), no_std)] // Forbids using std::*.
#![cfg_attr(docsrs, feature(doc_cfg))]
#![doc = include_str!("../README.md")]

#[cfg(feature = "alloc")]
extern crate alloc;

use prelegality::will_king_be_captured;
use shogi_core::{
    Bitboard, Color, IllegalMoveKind, LegalityChecker, Move, PartialPosition, Piece, PieceKind,
    PositionStatus, Square,
};

mod normal;
/// Legality checking without confirming king's safety.
pub mod prelegality;

#[doc(hidden)]
#[cfg(feature = "alloc")]
pub mod mate_solver;
#[doc(hidden)]
#[cfg(feature = "alloc")]
pub mod perft;

/// A type for legality checking.
///
/// Methods of this type do not use constant tables.
/// They do not allocate unless it is necessary.
pub struct LiteLegalityChecker;

impl LegalityChecker for LiteLegalityChecker {
    #[cfg(feature = "alloc")]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    #[inline(always)]
    fn status(&self, position: &shogi_core::Position) -> PositionStatus {
        crate::status(position)
    }

    #[inline(always)]
    fn status_partial(&self, position: &PartialPosition) -> PositionStatus {
        crate::status_partial(position)
    }

    #[inline(always)]
    fn is_legal_partial(
        &self,
        position: &PartialPosition,
        mv: Move,
    ) -> Result<(), IllegalMoveKind> {
        crate::is_legal_partial(position, mv)
    }

    #[inline(always)]
    fn is_legal_partial_lite(&self, position: &PartialPosition, mv: Move) -> bool {
        crate::is_legal_partial_lite(position, mv)
    }

    #[cfg(feature = "alloc")]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    #[inline(always)]
    fn all_legal_moves_partial(&self, position: &PartialPosition) -> alloc::vec::Vec<Move> {
        crate::all_legal_moves_partial(position)
    }

    #[inline(always)]
    fn normal_from_candidates(&self, position: &PartialPosition, from: Square) -> Bitboard {
        crate::normal_from_candidates(position, from)
    }

    #[inline(always)]
    fn normal_to_candidates(
        &self,
        position: &PartialPosition,
        to: Square,
        piece: Piece,
    ) -> Bitboard {
        crate::normal_to_candidates(position, to, piece)
    }

    #[inline(always)]
    fn drop_candidates(&self, position: &PartialPosition, piece: Piece) -> Bitboard {
        crate::drop_candidates(position, piece)
    }
}

/// Returns the status of this position.
///
/// Since: 0.1.1
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn status(position: &shogi_core::Position) -> PositionStatus {
    let result = status_partial(position.inner());
    if result != PositionStatus::InProgress {
        return result;
    }
    // repetition check, takes O(length^2)-time
    let moves = position.moves();
    let length = moves.len();
    let mut history = alloc::vec::Vec::with_capacity(length + 1);
    let mut current = position.initial_position().clone();
    let _ = current.ply_set(1);
    history.push(current.to_sfen_owned());
    let mut repeated = false;
    for i in 0..length {
        let result = current.make_move(moves[i]);
        if result.is_none() {
            return PositionStatus::Invalid;
        }
        let _ = current.ply_set(1);
        history.push(current.to_sfen_owned());
        debug_assert_eq!(history.len(), i + 2);
        let mut eq = 0;
        for j in 0..i + 1 {
            if history[i + 1] == history[j] {
                eq += 1;
            }
        }
        if eq >= 3 {
            // The same position appeared 4 times.
            repeated = true;
        }
    }
    if repeated {
        return PositionStatus::Draw;
    }
    PositionStatus::InProgress
}

/// Returns the status of this position.
///
/// Because [`PartialPosition`] does not have a move sequence in it,
/// it cannot return [`PositionStatus::Draw`] (which needs repetition check).
///
/// Since: 0.1.1
pub fn status_partial(position: &PartialPosition) -> PositionStatus {
    let side = position.side_to_move();
    if prelegality::will_king_be_captured(position) == Some(true) {
        return PositionStatus::Invalid;
    }
    if crate::prelegality::is_mate(position) == Some(true) {
        return [PositionStatus::WhiteWins, PositionStatus::BlackWins][side.array_index()];
    }
    let hand_b = position.hand_of_a_player(Color::Black);
    let hand_w = position.hand_of_a_player(Color::White);
    let max = [
        (PieceKind::Pawn, 18),
        (PieceKind::Lance, 4),
        (PieceKind::Knight, 4),
        (PieceKind::Silver, 4),
        (PieceKind::Gold, 4),
        (PieceKind::Bishop, 2),
        (PieceKind::Rook, 2),
    ];
    for (piece_kind, limit) in max {
        let mut bb = position.piece_kind_bitboard(piece_kind);
        if let Some(promoted) = piece_kind.promote() {
            bb |= position.piece_kind_bitboard(promoted);
        }
        // Safety: `piece_kind` is valid in hand
        let count = bb.count()
            + unsafe { hand_b.count(piece_kind).unwrap_unchecked() }
            + unsafe { hand_w.count(piece_kind).unwrap_unchecked() };
        if count > limit {
            return PositionStatus::Invalid;
        }
    }
    PositionStatus::InProgress
}

/// Finds if a move is legal in the given position.
///
/// If `position` is not in progress, no moves are considered to be legal.
/// If `is_legal_partial` returns `Ok(())`, `position.make_move(mv)` must succeed.
///
/// Since: 0.1.1
pub fn is_legal_partial(position: &PartialPosition, mv: Move) -> Result<(), IllegalMoveKind> {
    if prelegality::will_king_be_captured(position) == Some(true) {
        return Err(IllegalMoveKind::IncorrectMove);
    }
    prelegality::is_valid_with_error(position, mv)?;
    let mut next = position.clone();
    if next.make_move(mv).is_none() {
        return Err(IllegalMoveKind::IncorrectMove);
    }
    if prelegality::will_king_be_captured(&next) == Some(true) {
        return Err(IllegalMoveKind::IgnoredCheck);
    }
    Ok(())
}

/// Finds if a move is legal in the given position.
///
/// If `position` is not in progress, no moves are considered to be legal.
/// If `is_legal_partial_lite` returns `true`, `position.make_move(mv)` must succeed.
///
/// Since: 0.1.1
pub fn is_legal_partial_lite(position: &PartialPosition, mv: Move) -> bool {
    if prelegality::will_king_be_captured(position) == Some(true) {
        return false;
    }
    if !prelegality::is_valid(position, mv) {
        return false;
    }
    keeps_king_safe(position, mv)
}

fn keeps_king_safe(position: &PartialPosition, mv: Move) -> bool {
    let mut next = position.clone();
    next.make_move(mv).is_some() && will_king_be_captured(&next) != Some(true)
}

// Non-king replies must capture the checker or block its line of attack.
#[cfg(feature = "alloc")]
fn evasion_targets(position: &PartialPosition, king: Square) -> Bitboard {
    let occupied = !position.vacant_bitboard();
    let mut targets = Bitboard::empty();
    for from in position.player_bitboard(position.side_to_move().flip()) {
        let piece = position.piece_at(from).unwrap();
        let attacks = normal::from_candidates_without_assertion(
            occupied,
            position,
            piece,
            from.file(),
            from.rank(),
        );
        if !attacks.contains(king) {
            continue;
        }
        if !targets.is_empty() {
            return Bitboard::empty(); // Double check.
        }
        targets = Bitboard::single(from);
        if piece.piece_kind() == PieceKind::Knight {
            continue;
        }
        let df = king.file() as i8 - from.file() as i8;
        let dr = king.rank() as i8 - from.rank() as i8;
        let mut square = from;
        for _ in 1..df.abs().max(dr.abs()) {
            square = square.shift(df.signum(), dr.signum()).unwrap();
            targets |= square;
        }
    }
    targets
}

/// Finds all legal moves in the given position.
///
/// If `position` is not in progress, no moves are considered to be legal.
///
/// Since: 0.1.1
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn all_legal_moves_partial(position: &PartialPosition) -> alloc::vec::Vec<Move> {
    use shogi_core::Hand;

    if prelegality::will_king_be_captured(position) == Some(true) {
        return alloc::vec::Vec::new();
    }

    let side = position.side_to_move();
    let my_bb = position.player_bitboard(side);
    let king = position.king_position(side);
    let targets = king
        .filter(|_| is_in_check_partial_lite(position))
        .map(|king| evasion_targets(position, king));
    let in_check = targets.is_some();
    // The initial position has 30 moves. Checked positions often have very few.
    let mut result = alloc::vec::Vec::with_capacity(if in_check { 0 } else { 32 });
    let needs_check = match king {
        Some(king) if !in_check => {
            // Look through friendly pieces. If no enemy slider is visible on a
            // set of rays, moving a friendly blocker there cannot expose the king.
            let enemy = position.player_bitboard(side.flip());
            let orthogonal = normal::rook_range(king.file(), king.rank(), enemy);
            let diagonal = normal::bishop_range(king.file(), king.rank(), enemy);
            let orthogonal_sliders = position.piece_kind_bitboard(PieceKind::Rook)
                | position.piece_kind_bitboard(PieceKind::ProRook)
                | position.piece_kind_bitboard(PieceKind::Lance);
            let diagonal_sliders = position.piece_kind_bitboard(PieceKind::Bishop)
                | position.piece_kind_bitboard(PieceKind::ProBishop);
            let mut mask = position.piece_kind_bitboard(PieceKind::King);
            if !(orthogonal & enemy & orthogonal_sliders).is_empty() {
                mask |= orthogonal;
            }
            if !(diagonal & enemy & diagonal_sliders).is_empty() {
                mask |= diagonal;
            }
            mask
        }
        Some(_) => my_bb,
        None => Bitboard::empty(),
    };
    for from in my_bb {
        let check_safety = needs_check.contains(from);
        let to_candidates = prelegality::normal_from_candidates(position, from);
        for (index, mut to_candidates) in to_candidates.into_iter().enumerate() {
            if let Some(mask) = targets {
                if Some(from) != king {
                    to_candidates &= mask;
                }
            }
            let promote = index == 1;
            for to in to_candidates {
                let mv = Move::Normal { from, to, promote };
                if check_safety && !keeps_king_safe(position, mv) {
                    continue;
                }
                result.push(mv);
            }
        }
    }

    let my_hand = position.hand_of_a_player(side);
    if my_hand == Hand::new() {
        return result;
    }
    let mut drops = position.vacant_bitboard();
    if let Some(mask) = targets {
        drops &= mask;
    }
    for piece_kind in shogi_core::Hand::all_hand_pieces() {
        let count = unsafe { my_hand.count(piece_kind).unwrap_unchecked() };
        if count == 0 {
            continue;
        }
        let piece = Piece::new(piece_kind, side);
        for mv in prelegality::valid_drops(position, piece, drops) {
            // A drop can block an attack but cannot expose the king.
            if !in_check || keeps_king_safe(position, mv) {
                result.push(mv);
            }
        }
    }
    result
}

/// Finds all legal normal moves in the given position that move a piece from `from` to some square.
///
/// If `position` is not in progress, no moves are considered to be legal.
/// This function returns a [`Bitboard`] consisting of all destination squares.
///
/// Since: 0.1.1
pub fn normal_from_candidates(position: &PartialPosition, from: Square) -> Bitboard {
    let mut result = Bitboard::empty();
    let side = position.side_to_move();
    let my_bb = position.player_bitboard(side);
    if !my_bb.contains(from) {
        return Bitboard::empty();
    }
    let to_candidates = prelegality::normal_from_candidates(position, from);
    for (index, to_candidates) in to_candidates.into_iter().enumerate() {
        let promote = index == 1;
        for to in to_candidates {
            let mv = Move::Normal { from, to, promote };
            let mut next = position.clone();
            if next.make_move(mv).is_none() {
                continue;
            }
            if prelegality::will_king_be_captured(&next) == Some(true) {
                continue;
            }
            result |= to;
        }
    }
    result
}

/// Finds all legal normal moves in the given position that move `piece` from some square to `to`.
///
/// If `position` is not in progress, no moves are considered to be legal.
/// This function returns a [`Bitboard`] consisting of all source squares.
///
/// Since: 0.1.1
pub fn normal_to_candidates(position: &PartialPosition, to: Square, piece: Piece) -> Bitboard {
    let mut result = Bitboard::empty();
    if piece.color() != position.side_to_move() {
        return result;
    }
    for from in position.piece_bitboard(piece) {
        if [false, true]
            .into_iter()
            .any(|promote| is_legal_partial_lite(position, Move::Normal { from, to, promote }))
        {
            result |= from;
        }
    }
    result
}

/// Finds all legal drop moves in the given position that drop `piece`.
///
/// If `position` is not in progress, no moves are considered to be legal.
/// This function returns a [`Bitboard`] consisting of all destination squares.
///
/// Since: 0.1.1
pub fn drop_candidates(position: &PartialPosition, piece: Piece) -> Bitboard {
    let mut result = Bitboard::empty();
    if piece.color() != position.side_to_move()
        || position.hand(piece).unwrap_or(0) == 0
        || will_king_be_captured(position) == Some(true)
    {
        return result;
    }
    for to in position.vacant_bitboard() {
        let mv = Move::Drop { piece, to };
        if prelegality::is_valid(position, mv) && keeps_king_safe(position, mv) {
            result |= to;
        }
    }
    result
}

/// Finds all checks.
///
/// Since: 0.1.1
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn all_checks_partial(position: &PartialPosition) -> alloc::vec::Vec<Move> {
    use shogi_core::Hand;

    let side = position.side_to_move();
    let king = match position.king_position(side.flip()) {
        Some(x) => x,
        None => return alloc::vec::Vec::new(),
    };
    let king_file = king.file();
    let king_rank = king.rank();
    let my_bb = position.player_bitboard(side);
    let mut result = alloc::vec::Vec::new();
    for from in my_bb {
        let to_candidates = prelegality::normal_from_candidates(position, from);
        for (index, to_candidates) in to_candidates.into_iter().enumerate() {
            let promote = index == 1;
            for to in to_candidates {
                let mv = Move::Normal { from, to, promote };
                let mut next = position.clone();
                if next.make_move(mv).is_none() {
                    continue;
                }
                if prelegality::will_king_be_captured(&next) == Some(true) {
                    continue;
                }
                if is_in_check_partial_lite(&next) {
                    result.push(mv);
                }
            }
        }
    }

    let my_hand = position.hand_of_a_player(side);
    if my_hand == Hand::new() {
        return result;
    }
    for piece_kind in shogi_core::Hand::all_hand_pieces() {
        let count = unsafe { my_hand.count(piece_kind).unwrap_unchecked() };
        if count == 0 {
            continue;
        }
        let bb = all_drop_checks_partial_sub(position, piece_kind, king_file, king_rank);
        for to in bb {
            let mv = Move::Drop {
                piece: Piece::new(piece_kind, side),
                to,
            };
            result.push(mv);
        }
    }
    result
}

/// Finds all checks that are drop moves.
#[no_mangle]
pub extern "C" fn all_drop_checks_partial(
    position: &PartialPosition,
    piece_kind: PieceKind,
) -> Bitboard {
    let side = position.side_to_move();
    let my_hand = position.hand_of_a_player(side);
    let count = unsafe { my_hand.count(piece_kind).unwrap_unchecked() };
    if count == 0 {
        return Bitboard::empty();
    }
    let king = match position.king_position(side.flip()) {
        Some(x) => x,
        None => return Bitboard::empty(),
    };
    all_drop_checks_partial_sub(position, piece_kind, king.file(), king.rank())
}

// Does not check if:
// - at least one piece of `piece_kind` is in hand
fn all_drop_checks_partial_sub(
    position: &PartialPosition,
    piece_kind: PieceKind,
    king_file: u8,
    king_rank: u8,
) -> Bitboard {
    let side = position.side_to_move();
    // Special handling for drop pawn mate
    if piece_kind == PieceKind::Pawn {
        let new_rank = match (side, king_rank) {
            (Color::Black, 9) | (Color::White, 1) => {
                return Bitboard::empty();
            }
            (Color::Black, x) => x + 1,
            (Color::White, x) => x - 1,
        };
        // There is at most one candidate square
        let candidate = unsafe { Square::new(king_file, new_rank).unwrap_unchecked() };
        // Is dropping a pawn there legal?
        let mv = Move::Drop {
            piece: Piece::new(PieceKind::Pawn, side),
            to: candidate,
        };
        if prelegality::is_valid(position, mv) {
            return Bitboard::single(candidate);
        } else {
            return Bitboard::empty();
        }
    }
    let piece = Piece::new(piece_kind, side.flip());
    let in_range = crate::normal::from_candidates_without_assertion(
        position.occupied_bitboard(),
        position,
        piece,
        king_file,
        king_rank,
    );
    // If a drop move is stuck, it cannot be a check.
    position.vacant_bitboard() & in_range
}

/// Determines if king is in check.
///
/// Since: 0.1.1
#[no_mangle]
pub extern "C" fn is_in_check_partial_lite(position: &PartialPosition) -> bool {
    let mut next = position.clone();
    next.side_to_move_set(next.side_to_move().flip());
    matches!(will_king_be_captured(&next), Some(true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use shogi_usi_parser::FromUsi;

    #[test]
    fn candidate_queries_match_legal_moves() {
        for sfen in [
            "sfen 8k/4P4/9/9/9/9/9/9/4K4 b PLNG 1",
            "sfen 4k4/9/4g4/9/9/9/4s4/9/4R3K w pbg 1",
            "sfen 4r3k/9/9/9/9/9/3G5/9/4K4 b BS 1",
            "sfen 7lk/7p1/7G1/9/9/9/9/9/4K4 b P 1",
            "sfen 3g1ks2/6g2/4S4/7B1/9/9/9/9/9 b G 1",
        ] {
            let position = PartialPosition::from_usi(sfen).unwrap();
            let moves = all_legal_moves_partial(&position);
            for piece in Piece::all() {
                let mut drops = Bitboard::empty();
                let mut sources = [Bitboard::empty(); 81];
                for &mv in &moves {
                    match mv {
                        Move::Drop { piece: p, to } if p == piece => drops |= to,
                        Move::Normal { from, to, .. } if position.piece_at(from) == Some(piece) => {
                            sources[to.index() as usize - 1] |= from;
                        }
                        _ => {}
                    }
                }
                assert_eq!(drop_candidates(&position, piece), drops, "{sfen} {piece:?}");
                for to in Square::all() {
                    assert_eq!(
                        normal_to_candidates(&position, to, piece),
                        sources[to.index() as usize - 1],
                        "{sfen} {piece:?} {to:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn all_legal_moves_partial_works_0() {
        let position = PartialPosition::startpos();
        let first_moves = all_legal_moves_partial(&position);
        assert_eq!(first_moves.len(), 30);
    }

    #[test]
    fn all_legal_moves_partial_works_1() {
        let position =
            PartialPosition::from_usi("sfen 7l1/7pk/7n1/8R/7N1/9/9/9/9 w r2b4g4s2n3l17p 1")
                .unwrap();
        let result = all_legal_moves_partial(&position);
        assert_eq!(result.len(), 7);
    }

    #[test]
    fn legal_moves_match_individual_checks() {
        for sfen in [
            "sfen 4r3k/9/9/9/4G4/9/2S6/9/4K4 b N 1",   // rook pin
            "sfen 4l3k/9/9/9/4G4/9/9/9/4K4 b - 1",     // lance pin
            "sfen 4+r3k/9/9/9/4G4/9/9/9/4K4 b - 1",    // dragon pin
            "sfen 4k4/9/6s2/9/8+B/9/9/9/K8 w - 1",     // horse pin
            "sfen 8k/9/9/9/b8/9/2S6/9/4K4 b - 1",      // bishop pin
            "sfen 8k/9/9/9/9/9/3n5/3G5/4K4 b BS 1",    // knight check
            "sfen 4r3k/9/9/9/b8/9/9/9/4K4 b GS 1",     // double check
            "sfen 4k4/9/9/9/8+B/9/9/9/K8 w gs 1",      // diagonal check
            "sfen 4l3k/9/9/9/9/9/3G5/9/4K4 b BS 1",    // lance check
            "sfen 4r3k/9/9/9/9/9/3G5/9/4K4 b BS 1",    // in check, can interpose
            "sfen 3g1ks2/6g2/4S4/7B1/9/9/9/9/9 b G 1", // no king for Black
            // Drop restrictions for both colors, including promoted pawns.
            "sfen 4k4/9/9/9/1P2P3+P/9/9/9/4K4 b RBGSNLP 1",
            "sfen 4k4/9/9/9/1p2p3+p/9/9/9/4K4 w rbgsnlp 1",
            "sfen 7lk/7p1/7G1/9/9/9/9/9/4K4 b P 1", // pawn-drop mate
        ] {
            let position = PartialPosition::from_usi(sfen).unwrap();
            let moves = all_legal_moves_partial(&position);
            for &mv in &moves {
                assert!(is_legal_partial_lite(&position, mv), "{sfen} {mv:?}");
            }
            for mv in prelegality::all_valid_moves(&position) {
                assert_eq!(
                    moves.contains(&mv),
                    is_legal_partial_lite(&position, mv),
                    "{sfen} {mv:?}"
                );
            }
        }
    }

    #[test]
    fn issue_18_malformed_position_does_not_hang() {
        let position = PartialPosition::from_usi(
            "sfen G1S3+R1l/3k1+N3/1+B1sp2p1/2lp2P2/p4S1Pp/1PPb5/PKN3N1P/1gg6/L1+s5L b R4Pgn3p 121",
        )
        .unwrap();
        let moves = all_legal_moves_partial(&position);
        assert!(moves.is_empty());
        assert_eq!(status_partial(&position), PositionStatus::Invalid);
    }

    #[test]
    fn status_works() {
        let position = shogi_core::Position::startpos();
        let result = status(&position);
        assert_eq!(result, PositionStatus::InProgress);

        let moves_a = [
            Move::Normal {
                from: Square::SQ_5I,
                to: Square::SQ_5H,
                promote: false,
            },
            Move::Normal {
                from: Square::SQ_5A,
                to: Square::SQ_5B,
                promote: false,
            },
            Move::Normal {
                from: Square::SQ_5H,
                to: Square::SQ_5I,
                promote: false,
            },
            Move::Normal {
                from: Square::SQ_5B,
                to: Square::SQ_5A,
                promote: false,
            },
        ];

        // Slightly different from moves_a
        let moves_b = [
            Move::Normal {
                from: Square::SQ_5I,
                to: Square::SQ_4H,
                promote: false,
            },
            Move::Normal {
                from: Square::SQ_5A,
                to: Square::SQ_6B,
                promote: false,
            },
            Move::Normal {
                from: Square::SQ_4H,
                to: Square::SQ_5I,
                promote: false,
            },
            Move::Normal {
                from: Square::SQ_6B,
                to: Square::SQ_5A,
                promote: false,
            },
        ];
        let mut moves = vec![];
        for _ in 0..3 {
            moves.extend_from_slice(&moves_a);
        }
        let mut position = shogi_core::Position::startpos();
        for mv in moves {
            position.make_move(mv).unwrap();
        }
        let result = status(&position);
        assert_eq!(result, PositionStatus::Draw);

        // Even if exactly the same sequence of moves are not made three times, it is considered repetition.
        let mut moves = vec![];
        moves.extend_from_slice(&moves_a);
        moves.extend_from_slice(&moves_b);
        moves.extend_from_slice(&moves_a);
        let mut position = shogi_core::Position::startpos();
        for mv in moves {
            position.make_move(mv).unwrap();
        }
        let result = status(&position);
        assert_eq!(result, PositionStatus::Draw);
    }

    #[test]
    fn status_partial_works() {
        let position = PartialPosition::startpos();
        let result = status_partial(&position);
        assert_eq!(result, PositionStatus::InProgress);
        // One of the shortest mate sequences
        let moves = [
            Move::Normal {
                from: Square::SQ_2G,
                to: Square::SQ_2F,
                promote: false,
            },
            Move::Normal {
                from: Square::SQ_5A,
                to: Square::SQ_4B,
                promote: false,
            },
            Move::Normal {
                from: Square::SQ_2F,
                to: Square::SQ_2E,
                promote: false,
            },
            Move::Normal {
                from: Square::SQ_4B,
                to: Square::SQ_3B,
                promote: false,
            },
            Move::Normal {
                from: Square::SQ_2E,
                to: Square::SQ_2D,
                promote: false,
            },
            Move::Normal {
                from: Square::SQ_8B,
                to: Square::SQ_4B,
                promote: false,
            },
            Move::Normal {
                from: Square::SQ_2D,
                to: Square::SQ_2C,
                promote: true,
            },
        ];
        let mut position = PartialPosition::startpos();
        for mv in moves {
            position.make_move(mv).unwrap();
        }
        let result = status_partial(&position);
        assert_eq!(result, PositionStatus::BlackWins);
    }

    #[test]
    fn all_checks_partial_works_0() {
        // From https://github.com/koba-e964/shogi-mate-problems/blob/d58d61336dd82096856bc3ac0ba372e5cd722bc8/2022-05-18/mate5.psn#L3
        let position =
            PartialPosition::from_usi("sfen 3g1ks2/6g2/4S4/7B1/9/9/9/9/9 b G2rbg2s4n4l18p 1")
                .unwrap();
        let checks = all_checks_partial(&position);
        assert_eq!(checks.len(), 9);
        assert_eq!(checks.iter().filter(|mv| mv.is_drop()).count(), 3);
    }

    #[test]
    fn all_checks_partial_works_1() {
        // From https://github.com/koba-e964/shogi-mate-problems/blob/d58d61336dd82096856bc3ac0ba372e5cd722bc8/2022-05-18/mate9.psn#L3
        let position =
            PartialPosition::from_usi("sfen 5kgnl/9/4+B1pp1/8p/9/9/9/9/9 b 2S2rb3g2s3n3l15p 1")
                .unwrap();
        let checks = all_checks_partial(&position);
        assert_eq!(checks.len(), 7);
        assert_eq!(checks.iter().filter(|mv| mv.is_drop()).count(), 3);
    }

    #[test]
    fn all_checks_partial_works_2() {
        // From https://github.com/koba-e964/shogi-mate-problems/blob/d58d61336dd82096856bc3ac0ba372e5cd722bc8/2022-05-19/dpm.psn#L3
        let position =
            PartialPosition::from_usi("sfen 7nk/9/6PB1/6NP1/9/9/9/9/9 b P2rb4g4s2n4l15p 1")
                .unwrap();
        let checks = all_checks_partial(&position);
        assert_eq!(checks.len(), 2);
        assert_eq!(checks.iter().filter(|mv| mv.is_drop()).count(), 0);
    }

    #[test]
    fn all_checks_partial_terminates_on_nested_drop_pawn_mate_position() {
        let position = PartialPosition::from_usi(
            "sfen 1ng1kBR+P1/3s2Gp1/3sNs3/4Pp1P1/1N4Pb1/1PpP1P2p/1r7/1+l1K2S2/2G1LG1NL w L5P2p 132",
        )
        .unwrap();
        assert!(!all_checks_partial(&position).is_empty());
    }
}
