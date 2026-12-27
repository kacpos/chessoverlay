use gtk4::{self as gtk, prelude::*};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

/// Draw the board outline in a transparent, click-through layer.
pub fn draw_overlay(corners: [[i32; 2]; 4], output_name: String, image_size: (u32, u32)) {
    show_overlay(corners, Some(output_name), image_size);
}

/// Show a visible outline without requiring a detected chessboard.
pub fn test_overlay() {
    show_overlay(
        [[100, 100], [100, 500], [700, 500], [700, 100]],
        None,
        (800, 600),
    );
}

fn show_overlay(corners: [[i32; 2]; 4], output_name: Option<String>, image_size: (u32, u32)) {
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
        // Screenshot coordinates are relative to the output that was captured.
        let monitors = display.monitors();
        let monitor = (0..monitors.n_items())
            .filter_map(|i| monitors.item(i)?.downcast::<gtk::gdk::Monitor>().ok())
            .find(|monitor| {
                output_name
                    .as_deref()
                    .is_none_or(|name| monitor.connector().as_deref() == Some(name))
            });
        let Some(monitor) = monitor else {
            eprintln!("Could not find the requested output in GTK: {output_name:?}");
            app.quit();
            return;
        };
        win.set_monitor(Some(&monitor));
        eprintln!("Requesting overlay layer on {:?}", monitor.connector());
        for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            win.set_anchor(edge, true);
        }

        let area = gtk::DrawingArea::new();
        area.set_draw_func(move |_, cr, width, height| {
            if image_size.0 == 0 || image_size.1 == 0 {
                return;
            }
            cr.scale(
                width as f64 / image_size.0 as f64,
                height as f64 / image_size.1 as f64,
            );
            cr.set_source_rgba(1.0, 0.0, 0.0, 1.0);
            cr.set_line_width(1.0);
            cr.move_to(corners[0][0] as f64, corners[0][1] as f64);
            for corner in &corners[1..] {
                cr.line_to(corner[0] as f64, corner[1] as f64);
            }
            cr.close_path();
            let _ = cr.stroke();
        });
        win.set_child(Some(&area));
        win.connect_realize(|window| {
            if let Some(surface) = window.surface() {
                surface.set_input_region(Some(&gtk::cairo::Region::create()));
            }
        });
        win.present();
    });
    app.run_with_args::<&str>(&[]);
}
