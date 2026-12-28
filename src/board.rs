#[allow(dead_code)] // Reserved for piece detection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Piece {
    King,
    Queen,
    Rook,
    Bishop,
    Knight,
    Pawn,
    None,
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

use tokio::sync::watch;

#[derive(Debug, Clone, Copy, Default)]
struct Coordinates {
    #[allow(dead_code)]
    tlc: [i32; 2],
    trc: [i32; 2],
    dlc: [i32; 2],
    drc: [i32; 2],
}

/// Clones share live coordinates with the background tracker.
#[derive(Debug, Clone)]
pub struct Square {
    pub name: String,
    pub piece: Option<Piece>,
    coordinates: watch::Sender<Option<Coordinates>>,
}

impl Square {
    pub fn new(name: &str) -> Self {
        let name = name.to_ascii_lowercase();
        let bytes = name.as_bytes();
        assert!(
            bytes.len() == 2
                && (b'a'..=b'h').contains(&bytes[0])
                && (b'1'..=b'8').contains(&bytes[1]),
            "Square must be a name from a1 to h8"
        );
        let (coordinates, _) = watch::channel(None);
        Self {
            name,
            piece: None,
            coordinates,
        }
    }

    fn coordinates(&self) -> Coordinates {
        self.coordinates.borrow().unwrap_or_default()
    }

    /// The latest top-left coordinate, or [0, 0] before detection.
    #[allow(dead_code)]
    pub fn tlc(&self) -> [i32; 2] {
        self.coordinates().tlc
    }
    #[allow(dead_code)]
    pub fn trc(&self) -> [i32; 2] {
        self.coordinates().trc
    }
    #[allow(dead_code)]
    pub fn dlc(&self) -> [i32; 2] {
        self.coordinates().dlc
    }
    #[allow(dead_code)]
    pub fn drc(&self) -> [i32; 2] {
        self.coordinates().drc
    }

    #[allow(dead_code)]
    pub fn is_detected(&self) -> bool {
        self.coordinates.borrow().is_some()
    }

    /// Wait asynchronously until this square has coordinates.
    #[allow(dead_code)]
    pub async fn wait_until_detected(&self) {
        let mut receiver = self.coordinates.subscribe();
        loop {
            if receiver.borrow_and_update().is_some() {
                return;
            }
            if receiver.changed().await.is_err() {
                return;
            }
        }
    }

    pub(crate) fn update(&self, board: Option<&Board>) {
        let position = board.and_then(|board| {
            board
                .squares
                .iter()
                .find(|position| position.file == self.name[..1] && position.rank == self.name[1..])
        });
        let coordinates = position.map(|position| Coordinates {
            tlc: position.tlc,
            trc: position.trc,
            dlc: position.dlc,
            drc: position.drc,
        });
        self.coordinates.send_replace(coordinates);
    }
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
                // Square corners are the outermost pixels of the square.
                // Right and bottom grid boundaries are exclusive.
                let tlc = round(board.point(left, top));
                let mut trc = round(board.point(right, top));
                let mut dlc = round(board.point(left, bottom));
                let mut drc = round(board.point(right, bottom));
                trc[0] -= 1;
                dlc[1] -= 1;
                drc[0] -= 1;
                drc[1] -= 1;
                board.squares.push(Position {
                    file: char::from(b'a' + file).to_string(),
                    rank: (rank + 1).to_string(),
                    dlc,
                    drc,
                    tlc,
                    trc,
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

    #[tokio::test]
    async fn waiting_square_receives_shared_coordinates() {
        let square = Square::new("e4");
        let tracker_square = square.clone();
        let task = tokio::spawn(async move {
            tracker_square.update(Some(&Board::from_corners([
                [0, 0],
                [0, 80],
                [80, 80],
                [80, 0],
            ])));
        });
        tokio::time::timeout(
            std::time::Duration::from_secs(1),
            square.wait_until_detected(),
        )
        .await
        .unwrap();
        task.await.unwrap();
        assert_eq!(square.tlc(), [40, 40]);
    }

    #[test]
    fn selected_square_updates_and_clears() {
        let square = Square::new("e4");
        let tracker_square = square.clone();
        assert!(!square.is_detected());
        let board = Board::from_corners([[0, 0], [0, 80], [80, 80], [80, 0]]);
        tracker_square.update(Some(&board));
        assert_eq!(square.tlc(), [40, 40]);
        let moved = Board::from_corners([[10, 20], [10, 100], [90, 100], [90, 20]]);
        tracker_square.update(Some(&moved));
        assert_eq!(square.tlc(), [50, 60]);
        tracker_square.update(None);
        assert!(!square.is_detected());
    }

    #[test]
    fn squares_follow_board_size_and_location() {
        let board = Board::from_corners([[10, 20], [10, 100], [90, 100], [90, 20]]);
        assert_eq!(board.squares.len(), 64);
        let a1 = &board.squares[0];
        assert_eq!((&a1.file[..], &a1.rank[..]), ("a", "1"));
        assert_eq!(a1.dlc, [10, 99]);
        assert_eq!(a1.trc, [19, 90]);
        let h8 = &board.squares[63];
        assert_eq!((&h8.file[..], &h8.rank[..]), ("h", "8"));
        assert_eq!(h8.tlc, [80, 20]);
        assert_eq!(h8.drc, [89, 29]);
    }

    #[test]
    fn square_corners_are_outermost_pixels() {
        let board = Board::from_corners([[447, 124], [447, 988], [1311, 988], [1311, 124]]);
        assert_eq!(board.squares[0].dlc, [447, 987]);
        assert_eq!(board.squares[8].dlc, [447, 879]);
        assert_eq!(board.squares[16].dlc, [447, 771]);
        assert_eq!(board.squares[24].dlc, [447, 663]);
        assert_eq!(board.squares[0].drc, [554, 987]);
        assert_eq!(board.squares[9].dlc, [555, 879]);
    }

    #[test]
    fn outline_uses_outermost_pixel_centers() {
        let board = Board::from_corners([[10, 7], [10, 655], [658, 655], [658, 7]]);
        assert_eq!(
            board.outline_corners(),
            [[10.5, 7.5], [10.5, 654.5], [657.5, 654.5], [657.5, 7.5]]
        );
        assert_eq!(board.squares[0].trc, [90, 574]);
    }

    #[test]
    fn interpolates_skewed_corners() {
        let board = Board::from_corners([[0, 0], [8, 80], [88, 88], [80, 8]]);
        assert_eq!(board.point(0.5, 0.5), [44.0, 44.0]);
    }
}
