use image::RgbaImage;
use image::imageops::FilterType;
use libwayshot::WayshotConnection;

/// Find the first matching pixel in the screenshots of the available outputs.
pub fn find_pixel_color(
    wayshot: &WayshotConnection,
    target_rgb: (u8, u8, u8),
) -> Option<(String, RgbaImage, (i32, i32))> {
    for output in wayshot.get_all_outputs() {
        let Ok(dynamic_img) = wayshot.screenshot_single_output(output, false) else {
            continue;
        };
        let rgba_img = dynamic_img.to_rgba8();
        let width = rgba_img.width() as usize;
        if width == 0 {
            continue;
        }
        let found = rgba_img.pixels().enumerate().find_map(|(idx, pixel)| {
            if (pixel[0], pixel[1], pixel[2]) == target_rgb {
                Some(((idx % width) as i32, (idx / width) as i32))
            } else {
                None
            }
        });
        if let Some(point) = found {
            return Some((output.name.clone(), rgba_img, point));
        }
    }
    None
}

fn pixel_rgb(image: &RgbaImage, point: [i32; 2]) -> Option<[u8; 3]> {
    let x = u32::try_from(point[0]).ok()?;
    let y = u32::try_from(point[1]).ok()?;
    let pixel = image.get_pixel_checked(x, y)?;
    Some([pixel[0], pixel[1], pixel[2]])
}

/// Walk until the border is found, returning the last pixel before it.
/// An absent border or a scan leaving the image is treated as a failed scan.
fn find_edge(
    image: &RgbaImage,
    border: [u8; 3],
    start: [i32; 2],
    direction: [i32; 2],
) -> Option<[i32; 2]> {
    if pixel_rgb(image, start)? == border {
        return None;
    }
    let mut point = start;
    loop {
        let next = [
            point[0].checked_add(direction[0])?,
            point[1].checked_add(direction[1])?,
        ];
        if pixel_rgb(image, next)? == border {
            return Some(point);
        }
        point = next;
    }
}

/// Find the board's pixel boundaries from a pixel inside the board.
/// The right and bottom coordinates are exclusive, like image crop bounds.
/// Corners are ordered top-left, bottom-left, bottom-right, top-right.
pub fn find_corners(image: &RgbaImage, border: [u8; 3], start: [i32; 2]) -> Option<[[i32; 2]; 4]> {
    // Scan through the middle of the board for the horizontal edges.
    // Scanning along the top row can mistake rounded corners for the edge.
    let top = find_edge(image, border, start, [0, -1])?[1];
    let bottom = find_edge(image, border, start, [0, 1])?[1];
    let middle_y = top + (bottom - top) / 2;
    let middle = [start[0], middle_y];
    let left = find_edge(image, border, middle, [-1, 0])?[0];
    let right = find_edge(image, border, middle, [1, 0])?[0].checked_add(1)?;
    let bottom = bottom.checked_add(1)?;
    Some([[left, top], [left, bottom], [right, bottom], [right, top]])
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn finds_corners_inside_border() {
        let mut image = RgbaImage::from_pixel(8, 8, Rgba([48, 46, 43, 255]));
        for y in 2..6 {
            for x in 1..7 {
                image.put_pixel(x, y, Rgba([132, 118, 186, 255]));
            }
        }
        assert_eq!(
            find_corners(&image, [48, 46, 43], [3, 4]),
            Some([[1, 2], [1, 6], [7, 6], [7, 2]])
        );
    }

    #[test]
    fn missing_border_or_invalid_start_fails() {
        let image = RgbaImage::from_pixel(4, 4, Rgba([1, 2, 3, 255]));
        assert_eq!(find_corners(&image, [48, 46, 43], [1, 1]), None);
        assert_eq!(find_corners(&image, [48, 46, 43], [-1, 1]), None);
        assert_eq!(find_corners(&image, [1, 2, 3], [1, 1]), None);
    }
}

use crate::board::Board;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detection {
    pub output: String,
    pub image_size: (u32, u32),
    pub board: Board,
}

fn detect_board(wayshot: &WayshotConnection) -> Option<Detection> {
    let (output, image, (x, y)) = find_pixel_color(wayshot, (132, 118, 186))?;
    let corners = find_corners(&image, [48, 46, 43], [x, y])?;
    Some(Detection {
        output,
        image_size: image.dimensions(),
        board: Board::from_corners(corners),
    })
}

/// Capture on a worker thread so screenshots never block GTK's event loop.
pub fn start_tracking() -> Receiver<Option<Detection>> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        const INTERVAL: Duration = Duration::from_millis(500);
        let mut connection = None;
        loop {
            let started = Instant::now();
            if connection.is_none() {
                match WayshotConnection::new() {
                    Ok(wayshot) => connection = Some(wayshot),
                    Err(error) => eprintln!("Failed to connect to Wayland for capture: {error}"),
                }
            }
            let detection = connection.as_ref().and_then(detect_board);
            if sender.send(detection).is_err() {
                break;
            }
            std::thread::sleep(INTERVAL.saturating_sub(started.elapsed()));
        }
    });
    receiver
}

#[cfg(test)]
mod overlay_tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn captured_outline_does_not_expand_board_bounds() {
        let mut image = RgbaImage::from_pixel(100, 100, Rgba([48, 46, 43, 255]));
        for y in 10..90 {
            for x in 10..90 {
                image.put_pixel(x, y, Rgba([132, 118, 186, 255]));
            }
        }
        // The rendered outline occupies the outermost board pixels.
        for n in 10..90 {
            for (x, y) in [(10, n), (89, n), (n, 10), (n, 89)] {
                image.put_pixel(x, y, Rgba([255, 0, 0, 255]));
            }
        }
        assert_eq!(
            find_corners(&image, [48, 46, 43], [40, 40]),
            Some([[10, 10], [10, 90], [90, 90], [90, 10]])
        );
    }
}

/// Supply moving synthetic coordinates to exercise the same redraw path as capture.
pub fn start_motion_test(output: String, image_size: (u32, u32)) -> Receiver<Option<Detection>> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let (width, height) = (image_size.0 as i32, image_size.1 as i32);
        let side = (width.min(height) / 3).max(1);
        for step in (0..20).cycle() {
            let offset = if step < 10 { step } else { 19 - step };
            let x = width / 4 + offset * (width / 100);
            let y = height / 4;
            let corners = [[x, y], [x, y + side], [x + side, y + side], [x + side, y]];
            let detection = Detection {
                output: output.clone(),
                image_size,
                board: Board::from_corners(corners),
            };
            if sender.send(Some(detection)).is_err() {
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
    receiver
}

pub fn get_piece_at_square() {

}

#[cfg(test)]
mod pixel_tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn rounded_outer_corners_do_not_shrink_the_board() {
        let mut image = RgbaImage::from_pixel(672, 663, Rgba([48, 46, 43, 255]));
        for y in 7..655 {
            for x in 10..658 {
                image.put_pixel(x, y, Rgba([132, 118, 186, 255]));
            }
        }
        // Rounded corners leave the extreme pixels absent on the first row.
        for x in [10, 11, 12, 655, 656, 657] {
            image.put_pixel(x, 7, Rgba([48, 46, 43, 255]));
        }
        assert_eq!(
            find_corners(&image, [48, 46, 43], [94, 7]),
            Some([[10, 7], [10, 655], [658, 655], [658, 7]])
        );
        let board = Board::from_corners(find_corners(&image, [48, 46, 43], [94, 7]).unwrap());
        assert_eq!(board.squares[0].trc, [90, 574]);
        assert_eq!(board.squares[63].drc, [657, 87]);
    }
}
