mod board;
mod drawing;
mod finder;

use board::{Piece, Square};

#[tokio::main]
async fn main() {
    let mut squares = Vec::with_capacity(64);

    for rank in 1..=8 {
        for file in b'a'..=b'h' {
            squares.push(Square::new(&format!("{}{}", file as char, rank)));
        }
    }

    let _overlay = drawing::start(squares.clone());

    for square in &squares {
        square.wait_until_detected().await;
        println!("{}: {:?}", square.name, square.dlc());
    }

    tokio::signal::ctrl_c()
        .await
        .expect("Failed to wait for Ctrl+C");
}
