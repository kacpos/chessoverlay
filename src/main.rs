mod board;
mod drawing;
mod finder;

fn main() {
    if std::env::args().any(|arg| arg == "--test-overlay") {
        drawing::test_overlay();
        return;
    }
    let print_squares = std::env::args().any(|arg| arg == "--print-coordinates");
    if std::env::args().any(|arg| arg == "--test-motion") {
        drawing::test_motion(print_squares);
    } else {
        drawing::run_live(print_squares);
    }
}
