mod board;
mod drawing;
mod finder;

use board::Square;

#[tokio::main]
async fn main() {
    let squares = vec![
        Square::new("a1"),
        Square::new("b2"),
        Square::new("c3"),
        Square::new("d4"),
    ];

    let _overlay = drawing::start(squares.clone());

    for square in &squares {
        square.wait_until_detected().await;
        println!("{}: {:?}", square.name, square.tlc());
    }

    tokio::signal::ctrl_c()
        .await
        .expect("Failed to wait for Ctrl+C");
}
