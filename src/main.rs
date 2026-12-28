mod board;
mod drawing;
mod finder;

use board::{Piece, Square};

#[tokio::main]
async fn main() {
    let mut squares = vec![];

    let mut a1 = Square::new("a1");
    a1.piece = Some(Piece::Rook);
    squares.push(a1);

    let mut f5 = Square::new("f5");
    f5.piece = Some(Piece::Rook);
    squares.push(f5);

    let _overlay = drawing::start(squares.clone());

    for square in &squares {
        square.wait_until_detected().await;
        println!("{}: {:?}", square.name, square.dlc());
    }

    tokio::signal::ctrl_c()
        .await
        .expect("Failed to wait for Ctrl+C");
}
