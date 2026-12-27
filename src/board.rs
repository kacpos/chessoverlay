#[allow(dead_code)] // Reserved for piece detection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Piece {
    King,
    Queen,
    Rook,
    Bishop,
    Knight,
    Pawn,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Position {
    pub file: String,
    pub rank: String,
    pub dlc: [i32; 2],
    pub drc: [i32; 2],
    pub tlc: [i32; 2],
    pub trc: [i32; 2],
    pub piece: Option<Piece>,
}

/// Coordinates are relative to the captured output, in screenshot pixels.
/// The board is assumed to have a1 at the bottom left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Board {
    /// Pixel boundaries in top-left, bottom-left, bottom-right, top-right order.
    /// The right and bottom boundaries are exclusive.
    pub corners: [[i32; 2]; 4],
    pub squares: Vec<Position>,
}

impl Board {
    pub fn from_corners(corners: [[i32; 2]; 4]) -> Self {
        let mut board = Self {
            corners,
            squares: Vec::with_capacity(64),
        };
        for rank in 0..8 {
            for file in 0..8 {
                let left = file as f64 / 8.0;
                let right = (file + 1) as f64 / 8.0;
                let top = (7 - rank) as f64 / 8.0;
                let bottom = (8 - rank) as f64 / 8.0;
                let round = |p: [f64; 2]| [p[0].round() as i32, p[1].round() as i32];
                board.squares.push(Position {
                    file: char::from(b'a' + file).to_string(),
                    rank: (rank + 1).to_string(),
                    dlc: round(board.point(left, bottom)),
                    drc: round(board.point(right, bottom)),
                    tlc: round(board.point(left, top)),
                    trc: round(board.point(right, top)),
                    piece: None,
                });
            }
        }
        board
    }

    /// Pixel centers for a one-pixel outline on the outermost board pixels.
    /// The stored corners use exclusive right and bottom boundaries.
    pub fn outline_corners(&self) -> [[f64; 2]; 4] {
        let [tl, bl, br, tr] = self.corners;
        [
            [tl[0] as f64 + 0.5, tl[1] as f64 + 0.5],
            [bl[0] as f64 + 0.5, bl[1] as f64 - 0.5],
            [br[0] as f64 - 0.5, br[1] as f64 - 0.5],
            [tr[0] as f64 - 0.5, tr[1] as f64 + 0.5],
        ]
    }

    /// Interpolate between the four corners. u runs left to right and v top to bottom.
    pub fn point(&self, u: f64, v: f64) -> [f64; 2] {
        let [tl, bl, br, tr] = self.corners;
        let mut p = [0.0; 2];
        for i in 0..2 {
            let top = tl[i] as f64 * (1.0 - u) + tr[i] as f64 * u;
            let bottom = bl[i] as f64 * (1.0 - u) + br[i] as f64 * u;
            p[i] = top * (1.0 - v) + bottom * v;
        }
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squares_follow_board_size_and_location() {
        let board = Board::from_corners([[10, 20], [10, 100], [90, 100], [90, 20]]);
        assert_eq!(board.squares.len(), 64);
        let a1 = &board.squares[0];
        assert_eq!((&a1.file[..], &a1.rank[..]), ("a", "1"));
        assert_eq!(a1.dlc, [10, 100]);
        assert_eq!(a1.trc, [20, 90]);
        let h8 = &board.squares[63];
        assert_eq!((&h8.file[..], &h8.rank[..]), ("h", "8"));
        assert_eq!(h8.tlc, [80, 20]);
        assert_eq!(h8.drc, [90, 30]);
    }

    #[test]
    fn outline_uses_outermost_pixel_centers() {
        let board = Board::from_corners([[10, 7], [10, 655], [658, 655], [658, 7]]);
        assert_eq!(
            board.outline_corners(),
            [[10.5, 7.5], [10.5, 654.5], [657.5, 654.5], [657.5, 7.5]]
        );
        assert_eq!(board.squares[0].trc, [91, 574]);
    }

    #[test]
    fn interpolates_skewed_corners() {
        let board = Board::from_corners([[0, 0], [8, 80], [88, 88], [80, 8]]);
        assert_eq!(board.point(0.5, 0.5), [44.0, 44.0]);
    }
}
