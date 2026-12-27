use libwayshot::WayshotConnection;
use image::RgbaImage;
use gtk4::{self as gtk, prelude::*};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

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

fn find_top_left(image: &Option<RgbaImage>, gray: [u8; 3], start: [i32; 2]) -> [i32; 2] {
    let (mut x, mut y) = (start[0], start[1]);

    while pixel_rgb(image, x, y - 1) != gray {
        y -= 1;
    }

    while pixel_rgb(image, x - 1, y) != gray {
        x -= 1;
    }
    x -= 1;

    [x, y]
}

fn find_down_left(image: &Option<RgbaImage>, gray: [u8; 3], start: [i32; 2]) -> [i32; 2] {
    let (x, mut y) = (start[0], start[1]);

    while pixel_rgb(image, x, y + 1) != gray {
        y += 1;
    }
    y += 1;

    [x, y]
}

fn find_down_right(image: &Option<RgbaImage>, gray: [u8; 3], start: [i32; 2]) -> [i32; 2] {
    let (mut x, y) = (start[0], start[1]);

    while pixel_rgb(image, x + 1, y) != gray {
        x += 1;
    }
    x += 1;

    [x, y]
}

fn find_top_right(image: &Option<RgbaImage>, gray: [u8; 3], start: [i32; 2]) -> [i32; 2] {
    let (x, mut y) = (start[0], start[1]);

    while pixel_rgb(image, x, y - 1) != gray {
        y -= 1;
    }
    y -= 1;

    [x, y]
}


fn pixel_rgb(img: &Option<RgbaImage>, x: i32, y: i32) -> [u8; 3] {
      let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) else {
        return [0, 0, 0];
    };
    match img.as_ref().and_then(|i| i.get_pixel_checked(x, y)) {
        Some(p) => [p[0], p[1], p[2]],
        None => [0, 0, 0],
    }
}

pub fn find_pixel_color(
    wayshot: &WayshotConnection,
    target_rgb: (u8, u8, u8),
) -> Option<(String, RgbaImage, (i32, i32))> {
    for output in wayshot.get_all_outputs() {
        let Ok(dynamic_img) = wayshot.screenshot_single_output(output, false) else {
            continue;
        };

        let rgba_img = dynamic_img.to_rgba8();
        let width = rgba_img.width() as i32;
        let raw_pixels = rgba_img.as_raw();

        for (idx, chunk) in raw_pixels.chunks_exact(4).enumerate() {
            if let &[r, g, b, _] = chunk {
                if (r, g, b) == target_rgb {
                    let x = (idx as i32) % width;
                    let y = (idx as i32) / width;
                    return Some((output.name.clone(), rgba_img, (x, y)));
                }
            }
        }
    }

    None
}

fn draw_overlay(corners: [[i32; 2]; 4]) {
    let app = gtk::Application::builder().application_id("dev.local.overlay").build();

    app.connect_activate(move |app| {
            let css = gtk::CssProvider::new();
            css.load_from_data("window { background: transparent; }");
            gtk::style_context_add_provider_for_display(
                &gtk::gdk::Display::default().unwrap(),
                &css,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );

            let win = gtk::ApplicationWindow::new(app);

            win.init_layer_shell();
            win.set_layer(Layer::Overlay);
            win.set_exclusive_zone(-1);
            win.set_keyboard_mode(KeyboardMode::None);
            for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
                win.set_anchor(edge, true);
            }

            let area = gtk::DrawingArea::new();
            area.set_draw_func(move |_, cr, _, _| {
                cr.set_source_rgba(1.0, 0.0, 0.0, 1.0);
                cr.set_line_width(1.0);
                cr.move_to(corners[0][0] as f64, corners[0][1] as f64);
                for c in &corners[1..] {
                    cr.line_to(c[0] as f64,c[1] as f64);
                }
                cr.close_path();
                let _ = cr.stroke();
            });
            win.set_child(Some(&area));

            win.connect_realize(|w| {
                if let Some(s) = w.surface() {
                    s.set_input_region(Some(&gtk::cairo::Region::create()));
                }
            });

            win.present();
    });
    app.run_with_args::<&str>(&[]);
}

fn main() {
    let purple = [132, 118, 186];
    let white = [240, 241, 240];
    let gray = [48, 46, 43];
    let wayshot = WayshotConnection::new().expect("Failed to connect to Wayland");
    let target = (132, 118, 186);
    let mut coordinate_x: i32 = 0;
    let mut coordinate_y: i32 = 0;
    let mut image: Option<RgbaImage> = None;

    if let Some((screen, img, (x, y))) = find_pixel_color(&wayshot, target) {
        coordinate_x = x;
        coordinate_y = y;
        image = Some(img);
    } else {
        println!("Pixel not found.");
    }

    let top_left_corner = find_top_left(&image, gray, [coordinate_x, coordinate_y]);
    let down_left_corner = find_down_left(&image, gray, top_left_corner);
    let down_right_corner = find_down_right(&image, gray, down_left_corner);
    let top_right_corner = find_top_right(&image, gray, down_right_corner);
    println!("{:?}\n{:?}\n{:?}\n{:?}\n", top_left_corner, down_left_corner, down_right_corner, top_right_corner);

    let mut a1 = Position::new("a", "1", down_left_corner, None);

    println!("{:?}\n", a1);
    draw_overlay([top_left_corner, down_left_corner, down_right_corner, top_right_corner]);
}
