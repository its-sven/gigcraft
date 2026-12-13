//! Icons from the Phosphor icon font (MIT, see assets/fonts/LICENSE-Phosphor.txt).
//! Use them in labels: `icons::with(icons::PLAY, tr!("Perform"))`.
#![allow(dead_code, reason = "a set to pick from; not every icon is used yet")]

pub(crate) const PLAY: &str = "\u{E3D0}";
pub(crate) const STOP: &str = "\u{E46C}";
pub(crate) const PAUSE: &str = "\u{E39E}";
pub(crate) const PLUS: &str = "\u{E3D4}";
pub(crate) const MINUS: &str = "\u{E32A}";
pub(crate) const PENCIL_SIMPLE: &str = "\u{E3B4}";
pub(crate) const TRASH: &str = "\u{E4A6}";
pub(crate) const COPY: &str = "\u{E1CA}";
pub(crate) const ARROW_COUNTER_CLOCKWISE: &str = "\u{E038}";
pub(crate) const ARROW_CLOCKWISE: &str = "\u{E036}";
pub(crate) const BROADCAST: &str = "\u{E0F2}";
pub(crate) const SLIDERS_HORIZONTAL: &str = "\u{E434}";
pub(crate) const QUESTION: &str = "\u{E3E8}";
pub(crate) const FOLDER_OPEN: &str = "\u{E256}";
pub(crate) const FOLDER: &str = "\u{E24A}";
pub(crate) const DOWNLOAD_SIMPLE: &str = "\u{E20C}";
pub(crate) const CLIPBOARD_TEXT: &str = "\u{E198}";
pub(crate) const MUSIC_NOTES: &str = "\u{E340}";
pub(crate) const LIST_NUMBERS: &str = "\u{E2F6}";
pub(crate) const MAGNIFYING_GLASS: &str = "\u{E30C}";
pub(crate) const LINK: &str = "\u{E2E2}";
pub(crate) const MAP_PIN: &str = "\u{E316}";
pub(crate) const MAP_PIN_SIMPLE: &str = "\u{EE3E}";
pub(crate) const NOTE_PENCIL: &str = "\u{E34C}";
pub(crate) const CLOCK_COUNTER_CLOCKWISE: &str = "\u{E1A0}";
pub(crate) const FLOPPY_DISK: &str = "\u{E248}";
pub(crate) const X: &str = "\u{E4F6}";
pub(crate) const CARET_LEFT: &str = "\u{E138}";
pub(crate) const CARET_RIGHT: &str = "\u{E13A}";
pub(crate) const CARET_DOWN: &str = "\u{E136}";
pub(crate) const ARROW_LINE_DOWN: &str = "\u{E05C}";
pub(crate) const MONITOR: &str = "\u{E32E}";
pub(crate) const WARNING_OCTAGON: &str = "\u{E4E4}";
pub(crate) const SIGN_OUT: &str = "\u{E42A}";
pub(crate) const PAPERCLIP: &str = "\u{E39A}";
pub(crate) const TEXT_AA: &str = "\u{E6EE}";
pub(crate) const GLOBE: &str = "\u{E288}";
pub(crate) const SHARE_NETWORK: &str = "\u{E408}";
pub(crate) const ARROW_SQUARE_OUT: &str = "\u{E5DE}";
pub(crate) const BROWSER: &str = "\u{E0F4}";
pub(crate) const SIDEBAR_SIMPLE: &str = "\u{EC24}";
pub(crate) const MEGAPHONE: &str = "\u{E324}";
pub(crate) const CHECK: &str = "\u{E182}";
pub(crate) const CHECK_CIRCLE: &str = "\u{E184}";
pub(crate) const STAR: &str = "\u{E46A}";
pub(crate) const FILE_ARROW_DOWN: &str = "\u{E232}";
pub(crate) const ARCHIVE: &str = "\u{E00C}";
pub(crate) const PLAYLIST: &str = "\u{E6AA}";
pub(crate) const QUEUE: &str = "\u{E6AC}";
pub(crate) const GAUGE: &str = "\u{E628}";
pub(crate) const TIMER: &str = "\u{E492}";
pub(crate) const EXPORT: &str = "\u{EAF0}";
pub(crate) const UPLOAD_SIMPLE: &str = "\u{E4C0}";
pub(crate) const MICROPHONE_STAGE: &str = "\u{E75C}";
pub(crate) const GUITAR: &str = "\u{EA8A}";
pub(crate) const INFO: &str = "\u{E2CE}";
pub(crate) const DOTS_THREE_OUTLINE: &str = "\u{E204}";
pub(crate) const PLUGS_CONNECTED: &str = "\u{EB5A}";
pub(crate) const SPEAKER_HIGH: &str = "\u{E44A}";
pub(crate) const WAVEFORM: &str = "\u{E802}";
pub(crate) const HAND_POINTING: &str = "\u{E29A}";
pub(crate) const EYE: &str = "\u{E220}";
pub(crate) const EYE_SLASH: &str = "\u{E224}";
pub(crate) const USERS_THREE: &str = "\u{E68E}";

pub(crate) const CARET_UP: &str = "\u{E13C}";
pub(crate) const ARROW_UP: &str = "\u{E08E}";
pub(crate) const ARROW_DOWN: &str = "\u{E03E}";
pub(crate) const ARROW_BEND_DOWN_RIGHT: &str = "\u{E01A}";
pub(crate) const COFFEE: &str = "\u{E1C2}";
pub(crate) const CHECK_SQUARE: &str = "\u{E186}";
pub(crate) const MAGIC_WAND: &str = "\u{E6B6}";
pub(crate) const BOOK_OPEN: &str = "\u{E0E6}";
/// An icon and a text, for buttons and menu entries.
pub(crate) fn with(icon: &str, text: &str) -> String {
    format!("{icon}  {text}")
}

/// A button with an icon and a text; screen readers get the text only.
pub(crate) fn button(ui: &mut egui::Ui, icon: &str, text: &str) -> egui::Response {
    crate::named(ui.button(with(icon, text)), text)
}

/// A button with only an icon; the text is the tooltip and the name for
/// screen readers.
pub(crate) fn icon_button(ui: &mut egui::Ui, icon: &str, text: &str) -> egui::Response {
    crate::named(ui.button(egui::RichText::new(icon).size(16.0)), text).on_hover_text(text)
}
