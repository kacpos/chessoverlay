use image::RgbaImage;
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

/// Find the board corners from a pixel inside the board.
/// The order is top-left, bottom-left, bottom-right, top-right.
pub fn find_corners(image: &RgbaImage, border: [u8; 3], start: [i32; 2]) -> Option<[[i32; 2]; 4]> {
    let top = find_edge(image, border, start, [0, -1])?;
    let top_left = find_edge(image, border, top, [-1, 0])?;
    let bottom_left = find_edge(image, border, top_left, [0, 1])?;
    let bottom_right = find_edge(image, border, bottom_left, [1, 0])?;
    let top_right = find_edge(image, border, bottom_right, [0, -1])?;
    Some([top_left, bottom_left, bottom_right, top_right])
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
            Some([[1, 2], [1, 5], [6, 5], [6, 2]])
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
