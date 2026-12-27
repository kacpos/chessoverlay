use crate::{
    board::Board,
    finder::{self, Detection},
};
use gtk4::{self as gtk, prelude::*};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{cell::RefCell, rc::Rc, time::Duration};

struct RenderState {
    board: Board,
    image_size: (u32, u32),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Live,
    StaticTest,
    MotionTest,
}

pub fn run_live(print_squares: bool) {
    run(Mode::Live, print_squares);
}

pub fn test_motion(print_squares: bool) {
    run(Mode::MotionTest, print_squares);
}

/// Show a visible outline without requiring a detected chessboard.
pub fn test_overlay() {
    run(Mode::StaticTest, false);
}

fn find_monitor(display: &gtk::gdk::Display, output: Option<&str>) -> Option<gtk::gdk::Monitor> {
    let monitors = display.monitors();
    (0..monitors.n_items())
        .filter_map(|i| monitors.item(i)?.downcast::<gtk::gdk::Monitor>().ok())
        .find(|monitor| output.is_none_or(|name| monitor.connector().as_deref() == Some(name)))
}

fn run(mode: Mode, print_squares: bool) {
    // Layer shell requires a native Wayland surface, even when DISPLAY is set.
    gtk::gdk::set_allowed_backends("wayland");
    let app = gtk::Application::builder()
        .application_id("dev.local.overlay")
        .build();

    app.connect_activate(move |app| {
        let display = gtk::gdk::Display::default().expect("No graphical display");
        if !gtk4_layer_shell::is_supported() {
            eprintln!("This Wayland compositor does not support layer shell.");
            app.quit();
            return;
        }
        let css = gtk::CssProvider::new();
        css.load_from_data("window { background: transparent; }");
        gtk::style_context_add_provider_for_display(
            &display,
            &css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );

        let win = gtk::ApplicationWindow::new(app);
        win.init_layer_shell();
        win.set_namespace(Some("chessoverlay"));
        win.set_layer(Layer::Overlay);
        win.set_exclusive_zone(-1);
        win.set_keyboard_mode(KeyboardMode::None);
        for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            win.set_anchor(edge, true);
        }
        win.connect_realize(|window| {
            if let Some(surface) = window.surface() {
                surface.set_input_region(Some(&gtk::cairo::Region::create()));
            }
        });

        let state: Rc<RefCell<Option<RenderState>>> = Rc::new(RefCell::new(None));
        let area = gtk::DrawingArea::new();
        let draw_state = Rc::clone(&state);
        area.set_draw_func(move |_, cr, width, height| {
            let state = draw_state.borrow();
            let Some(state) = state.as_ref() else { return };
            let (image_width, image_height) = state.image_size;
            if image_width == 0 || image_height == 0 {
                return;
            }
            cr.scale(
                width as f64 / image_width as f64,
                height as f64 / image_height as f64,
            );
            cr.set_source_rgba(1.0, 0.0, 0.0, 1.0);
            cr.set_line_width(1.0);
            cr.set_antialias(gtk::cairo::Antialias::None);
            let [first, rest @ ..] = state.board.outline_corners();
            cr.move_to(first[0], first[1]);
            for corner in rest {
                cr.line_to(corner[0], corner[1]);
            }
            cr.close_path();
            let _ = cr.stroke();
        });
        win.set_child(Some(&area));

        if mode == Mode::StaticTest {
            let Some(monitor) = find_monitor(&display, None) else {
                eprintln!("No monitor found.");
                app.quit();
                return;
            };
            win.set_monitor(Some(&monitor));
            *state.borrow_mut() = Some(RenderState {
                board: Board::from_corners([[100, 100], [100, 500], [700, 500], [700, 100]]),
                image_size: (800, 600),
            });
            win.present();
            return;
        }

        let receiver = if mode == Mode::MotionTest {
            let Some(monitor) = find_monitor(&display, None) else {
                eprintln!("No monitor found.");
                app.quit();
                return;
            };
            let Some(output) = monitor.connector().map(|name| name.to_string()) else {
                eprintln!("The test monitor has no connector name.");
                app.quit();
                return;
            };
            let geometry = monitor.geometry();
            finder::start_motion_test(output, (geometry.width() as u32, geometry.height() as u32))
        } else {
            finder::start_tracking()
        };
        let hold = app.hold();
        let mut previous: Option<Detection> = None;
        let mut current_output: Option<String> = None;
        gtk::glib::timeout_add_local(Duration::from_millis(50), move || {
            // Keep the application alive while the board is absent and the window is hidden.
            let _hold = &hold;
            let mut latest = None;
            while let Ok(detection) = receiver.try_recv() {
                latest = Some(detection);
            }
            let Some(detection) = latest else {
                return gtk::glib::ControlFlow::Continue;
            };
            if detection == previous {
                return gtk::glib::ControlFlow::Continue;
            }
            match detection.as_ref() {
                Some(found) => {
                    if current_output.as_deref() != Some(found.output.as_str()) {
                        let Some(monitor) = find_monitor(&display, Some(&found.output)) else {
                            eprintln!("Could not find captured output in GTK: {}", found.output);
                            win.set_visible(false);
                            *state.borrow_mut() = None;
                            current_output = None;
                            previous = None;
                            return gtk::glib::ControlFlow::Continue;
                        };
                        win.set_visible(false);
                        win.set_monitor(Some(&monitor));
                        current_output = Some(found.output.clone());
                    }
                    println!(
                        "Board corners on {}: {:?}",
                        found.output, found.board.corners
                    );
                    if print_squares {
                        for square in &found.board.squares {
                            println!(
                                "{}{}: dl={:?} dr={:?} tl={:?} tr={:?}",
                                square.file,
                                square.rank,
                                square.dlc,
                                square.drc,
                                square.tlc,
                                square.trc
                            );
                        }
                    }
                    *state.borrow_mut() = Some(RenderState {
                        board: found.board.clone(),
                        image_size: found.image_size,
                    });
                    win.present();
                    area.queue_draw();
                }
                None => {
                    if previous.is_some() {
                        println!("Board lost; waiting for detection.");
                    }
                    win.set_visible(false);
                    *state.borrow_mut() = None;
                    current_output = None;
                }
            }
            previous = detection;
            gtk::glib::ControlFlow::Continue
        });
    });
    app.run_with_args::<&str>(&[]);
}
