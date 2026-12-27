mod drawing;
mod finder;

use libwayshot::WayshotConnection;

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

impl Position {
    const SIZE: i32 = 107;

    pub fn new(
        file: impl Into<String>,
        rank: impl Into<String>,
        dlc: [i32; 2],
        piece: Option<Piece>,
    ) -> Self {
        let drc = [dlc[0] + Self::SIZE, dlc[1]];
        let tlc = [dlc[0], dlc[1] - Self::SIZE];
        let trc = [dlc[0] + Self::SIZE, dlc[1] - Self::SIZE];

        Self {
            file: file.into(),
            rank: rank.into(),
            dlc,
            drc,
            tlc,
            trc,
            piece,
        }
    }
}

fn main() {
    if std::env::args().any(|arg| arg == "--test-overlay") {
        drawing::test_overlay();
        return;
    }
    let wayshot = WayshotConnection::new().expect("Failed to connect to Wayland");
    let Some((screen, image, (x, y))) = finder::find_pixel_color(&wayshot, (132, 118, 186)) else {
        eprintln!("Board color not found on any output.");
        return;
    };
    let Some(corners) = finder::find_corners(&image, [48, 46, 43], [x, y]) else {
        eprintln!("Could not find the board border on {screen}.");
        return;
    };

    println!("Board corners: {corners:?}");
    let a1 = Position::new("a", "1", corners[1], None);
    println!("{a1:?}");
    drawing::draw_overlay(corners, screen, image.dimensions());
}
