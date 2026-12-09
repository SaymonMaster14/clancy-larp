//! The Clancy launcher (`Clancy Launcher.exe`): what `launcher.ps1` did, as a native window with
//! no script behind it.
//!
//! Arguments: `--lang en|pt` (the launcher's language, over `launcher.ini`); `--page 0..5` (the
//! page it opens on); `--dry-run` (no window: prints what PLAY would write and start for the
//! selected build, to the console it was started from); `--update` (no window: updates are
//! disabled in this fork, it only says so); `--get-deps` (no window: the DLLs a new folder is
//! offered, fetched and checked).
#![windows_subsystem = "windows"]

mod deps;
mod paths;
mod play;
mod services;
mod settings;
mod system;
mod texts;
mod ui;
mod update;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let lang = args.iter().position(|a| a == "--lang").and_then(|i| args.get(i + 1)).cloned();
    let page = args.iter().position(|a| a == "--page").and_then(|i| args.get(i + 1)).and_then(|p| p.parse::<usize>().ok());
    let root = paths::Root::find();
    if args.iter().any(|a| a == "--dry-run") {
        std::process::exit(dry_run(&root));
    }
    if args.iter().any(|a| a == "--update") {
        std::process::exit(update_now(&root));
    }
    if args.iter().any(|a| a == "--get-deps") {
        std::process::exit(get_deps(&root));
    }
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([940.0, 720.0])
            .with_min_inner_size([760.0, 480.0])
            .with_title("Clancy")
            .with_icon(std::sync::Arc::new(ui::window_icon())),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "Clancy",
        options,
        Box::new(move |cc| {
            ui::fonts(&cc.egui_ctx);
            ui::style(&cc.egui_ctx);
            Ok(Box::new(ui::App::new(root, lang, page)))
        }),
    )
}

/// `--dry-run`: the files and the environment PLAY would write and the command it would start
/// for the selected build, printed to the console this was started from; 1 when the selected
/// build has no engine executable or there is no game folder.
fn dry_run(root: &paths::Root) -> i32 {
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    // SAFETY: the parent's console, if it has one.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    let s = settings::Settings::load(&root.ini());
    let selected = root.selected_build();
    if let Some(b) = selected {
        println!("build: {} ({})", b.name, b.root.display());
    }
    let Some(layer) = &root.layer else {
        match selected {
            Some(b) if !b.root.is_dir() => println!("build folder not found: {}", b.root.display()),
            Some(b) => println!("no engine executable in {} (bin\\jaylu.exe, bin\\larp.exe, bin\\clancy.exe, or at its root)", b.root.display()),
            None => println!("no build selected"),
        }
        return 1;
    };
    if paths::game_exe(s.get("game_dir")) != paths::GameExe::Ok {
        println!("game folder not set or wrong in {}", root.ini().display());
        return 1;
    }
    let id = paths::title_id(s.get("game_dir")).unwrap_or_else(|| play::FALLBACK_TITLE_ID.to_owned());
    let data = layer.home.join("data").join(&id);
    for (sec, k, v) in play::settings_choices(&s, Some(layer)) {
        println!("{}: [{sec}] {k} = {v}", data.join("settings.ini").display());
    }
    let (_, menu) = play::menu_choices(&s, Some(layer));
    for (k, v) in &menu {
        println!("{}: {k} = {v}", data.join("menu_style.ini").display());
    }
    for (k, v) in play::environment(&s, layer) {
        println!("{k}={v}");
    }
    println!("{} {}", layer.exe.display(), play::arguments(&s).join(" "));
    println!("log: {}", layer.home.join("logs").join("play.log").display());
    0
}

/// `--update`: updates are disabled in this fork (an upstream release must never overwrite
/// the build folders around the launcher); it only says so, and touches nothing.
fn update_now(_root: &paths::Root) -> i32 {
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    // SAFETY: the parent's console, if it has one.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    println!("updates are disabled in this fork: build folders are never overwritten from here (update by hand from the fork's page)");
    1
}

/// `--get-deps`: the Agility SDK, FSR and (with an NVIDIA card) DLSS into the layer's `bin`, as
/// a new folder is offered them; 0 when every one is in place.
fn get_deps(root: &paths::Root) -> i32 {
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    // SAFETY: the parent's console, if it has one.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    let Some(layer) = &root.layer else {
        println!("no engine executable in the selected build");
        return 1;
    };
    let mut sets = vec![deps::Set::Agility, deps::Set::Fsr];
    if system::has_nvidia() {
        sets.push(deps::Set::Dlss);
    }
    let progress: update::Progress = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let mut failed = 0;
    for set in sets {
        match deps::install(&layer.bin, set, &progress) {
            Ok(lines) => lines.iter().for_each(|l| println!("{l}")),
            Err(e) => {
                failed += 1;
                println!("{set:?}: FAILED - {e:#}");
            }
        }
    }
    i32::from(failed > 0)
}
