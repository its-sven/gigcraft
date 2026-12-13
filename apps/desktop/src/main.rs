//! GigCraft desktop app.
//!
//! `gigcraft [LIBRARY] [--song TITLE|ID [--edit]] [--setlist NAME|ID [--perform]] [--rig] [--lang en|de] [--live [--share] | --join ADDRESS] [--live-panel window|side|apart] [--show-help]`

// No console window behind the app on Windows (release builds).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio_io;
mod live_io;
mod midi_io;

use gigcraft_ui_egui::{GigCraftApp, Hooks, Start};
use std::path::PathBuf;

fn parse_args() -> Result<Start, String> {
    let mut start = Start::default();
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let text = arg.to_string_lossy().into_owned();
        let mut value = |name: &str| {
            args.next()
                .map(|v| v.to_string_lossy().into_owned())
                .ok_or_else(|| format!("{name} needs a value"))
        };
        match text.as_str() {
            "--song" => start.song = Some(value("--song")?),
            "--setlist" => start.setlist = Some(value("--setlist")?),
            "--edit" => start.edit = true,
            "--perform" => start.perform = true,
            "--rig" => start.rig = true,
            "--lang" => start.language = Some(value("--lang")?),
            "--live" => start.live = true,
            "--show-help" => start.help = true,
            "--show-live" => start.show_live = true,
            "--screen2" => start.screen2 = Some(value("--screen2")?),
            "--play" => start.play = true,
            "--join" => start.join = Some(value("--join")?),
            "--live-panel" => start.live_panel = Some(value("--live-panel")?),
            "--share" => start.share = true,
            "--show-reference" => start.reference = true,
            "--chord" => start.chord = Some(value("--chord")?),
            "--instrument" => start.instrument = Some(value("--instrument")?),
            "--chord-strip" => start.chord_strip = true,
            "-h" | "--help" => {
                return Err(
                    "usage: gigcraft [LIBRARY] [--song TITLE|ID [--edit]] [--setlist NAME|ID [--perform]] [--rig] [--lang en|de] [--live | --join ADDRESS] [--live-panel window|side|apart] [--show-help] [--show-reference] [--chord NAME] [--instrument guitar|ukulele|piano] [--chord-strip]".into(),
                );
            }
            _ if text.starts_with('-') => return Err(format!("unknown option {text}")),
            _ => start.library = Some(PathBuf::from(arg)),
        }
    }
    Ok(start)
}

/// macOS can merge an app's windows into tabs; the Live panel and Screen 2
/// are meant to be windows of their own (another screen, a projector).
#[cfg(target_os = "macos")]
fn no_window_tabs() {
    if let Some(mtm) = objc2::MainThreadMarker::new() {
        objc2_app_kit::NSWindow::setAllowsAutomaticWindowTabbing(false, mtm);
    }
}

fn main() -> eframe::Result {
    #[cfg(target_os = "macos")]
    no_window_tabs();
    let start = match parse_args() {
        Ok(s) => s,
        Err(msg) => {
            eprintln!("{msg}");
            std::process::exit(2);
        }
    };
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("GigCraft")
            .with_inner_size([1100.0, 760.0])
            .with_min_inner_size([640.0, 420.0])
            .with_icon(eframe::egui::IconData {
                rgba: include_bytes!("../assets/icon-256.rgba").to_vec(),
                width: 256,
                height: 256,
            }),
        ..Default::default()
    };
    eframe::run_native(
        "GigCraft",
        options,
        Box::new(move |cc| {
            let hooks = Hooks {
                pick_folder: Some(Box::new(|| rfd::FileDialog::new().pick_folder())),
                pick_file: Some(Box::new(|| rfd::FileDialog::new().pick_file())),
                save_file: Some(Box::new(|name: &str| {
                    rfd::FileDialog::new().set_file_name(name).save_file()
                })),
                fetch_page: Some(Box::new(fetch_page)),
                midi: Some(Box::new(midi_io::Midir::new())),
                live: Some(Box::new(live_io::Net::default())),
                audio: Some(Box::new(audio_io::Cpal::default())),
                backup_dir: backup_dir(),
            };
            Ok(Box::new(GigCraftApp::new(cc, start, hooks)))
        }),
    )
}

/// Where the daily backups go: the system's folder for app data, never the
/// library itself (that may be a synced folder).
fn backup_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let base = if cfg!(target_os = "macos") {
        home.map(|h| h.join("Library/Application Support/GigCraft"))
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("GigCraft"))
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| home.map(|h| h.join(".local/share")))
            .map(|d| d.join("gigcraft"))
    };
    base.map(|b| b.join("Backups"))
}

/// Load a page on a worker thread (an Ultimate Guitar playlist the user
/// shared). Asks for the mobile site, as a phone browser would.
fn fetch_page(url: String) -> std::sync::mpsc::Receiver<Result<String, String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = std::thread::Builder::new()
        .name("gigcraft-fetch".into())
        .spawn(move || {
            let result = ureq::get(&url)
                .header(
                    "User-Agent",
                    "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1",
                )
                .config()
                .timeout_global(Some(std::time::Duration::from_secs(20)))
                .build()
                .call()
                .map_err(|e| e.to_string())
                .and_then(|mut r| {
                    r.body_mut()
                        .with_config()
                        .limit(16 << 20)
                        .read_to_string()
                        .map_err(|e| e.to_string())
                });
            let _ = tx.send(result);
        });
    rx
}
