//! Be9's desktop view. `layout` decides where things go, `app` holds the state, `paint` and `chrome` draw it.

/// The platform's main modifier: command on macOS, control elsewhere.
#[cfg(target_os = "macos")]
#[macro_export]
macro_rules! main_key {
    ($k:literal) => {
        concat!("cmd-", $k)
    };
}
#[cfg(not(target_os = "macos"))]
#[macro_export]
macro_rules! main_key {
    ($k:literal) => {
        concat!("ctrl-", $k)
    };
}

mod app;
mod chrome;
mod data;
mod input;
mod layout;
mod paint;
mod theme;

use gpui::{App, Bounds, KeyBinding, Menu, MenuItem, TitlebarOptions, WindowBounds, WindowOptions, actions, point, prelude::*, px, size};
use std::path::PathBuf;

actions!(be9, [Quit, Hide, HideOthers, Minimize, CloseWindow]);

const HELP: &str = "be9-desktop [path] [--sample] [--still]

  path      your project's folder, or any folder inside it. The current folder if left out.
  --sample  open a made-up project. Nothing you press leaves this window.
  --still   no motion.";

pub struct Options {
    pub path: PathBuf,
    pub sample: bool,
    pub still: bool,
    /// The project folder exists only in memory: a large made-up plan, for looking at scale.
    pub large: bool,
}

fn main() {
    let mut o = Options { path: PathBuf::from("."), sample: false, still: false, large: false };
    for a in std::env::args().skip(1) {
        match a.as_str() {
            "--sample" => o.sample = true,
            "--still" => o.still = true,
            "--large" => (o.sample, o.large) = (true, true),
            "-h" | "--help" => return println!("{HELP}"),
            // macOS hands this to apps opened from Finder.
            x if x.starts_with("-psn") => {}
            x if x.starts_with('-') => {
                eprintln!("be9-desktop does not know {x}.\n\n{HELP}");
                std::process::exit(2);
            }
            _ => o.path = PathBuf::from(a),
        }
    }
    o.still |= data::prefers_still();

    gpui_platform::application().run(move |cx: &mut App| {
        if let Err(e) = theme::load_fonts(cx) {
            eprintln!("The fonts could not be loaded: {e}");
        }
        cx.set_reduce_motion(o.still);
        input::bind(cx);
        cx.bind_keys([
            KeyBinding::new(crate::main_key!("q"), Quit, None),
            KeyBinding::new(crate::main_key!("w"), CloseWindow, None),
            #[cfg(target_os = "macos")]
            KeyBinding::new("cmd-h", Hide, None),
            #[cfg(target_os = "macos")]
            KeyBinding::new("alt-cmd-h", HideOthers, None),
            #[cfg(target_os = "macos")]
            KeyBinding::new("cmd-m", Minimize, None),
        ]);
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.on_action(|_: &Hide, cx| cx.hide());
        cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
        cx.set_menus([
            Menu::new("Be9").items([
                MenuItem::action("Hide Be9", Hide),
                MenuItem::action("Hide Others", HideOthers),
                MenuItem::separator(),
                MenuItem::action("Quit Be9", Quit),
            ]),
            Menu::new("Edit").items([
                MenuItem::action("Cut", input::Cut),
                MenuItem::action("Copy", input::Copy),
                MenuItem::action("Paste", input::Paste),
                MenuItem::action("Select All", input::SelectAll),
            ]),
            Menu::new("Window").items([MenuItem::action("Minimize", Minimize), MenuItem::action("Close", CloseWindow)]),
        ]);
        // One window is the whole app.
        cx.on_window_closed(|cx, _| cx.quit()).detach();

        let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("Be9".into()),
                appears_transparent: true,
                traffic_light_position: Some(point(px(20.), px(21.))),
            }),
            window_min_size: Some(size(px(960.), px(640.))),
            app_id: Some("be9".into()),
            ..Default::default()
        };
        let opened = cx.open_window(options, |window, cx| cx.new(|cx| app::Be9::new(o, window, cx)));
        cx.spawn(async move |cx| {
            if let Err(e) = opened.await {
                eprintln!("The window could not open: {e}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
}
