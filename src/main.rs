mod board;
mod drawing;
mod finder;

use board::Square;

#[tokio::main]
async fn main() {
    let squares = vec![
        Square::new("a1"),
        Square::new("a2"),
        Square::new("a3"),
        Square::new("a4"),
    ];

    let _overlay = drawing::start(squares.clone());

    for square in &squares {
        square.wait_until_detected().await;
        println!("{:?}", square.dlc());
    }

    tokio::signal::ctrl_c()
        .await
        .expect("Failed to wait for Ctrl+C");
}
