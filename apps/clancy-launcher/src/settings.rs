//! `launcher.ini`: the launcher's choices, as `launcher.ps1` kept them (the same keys, defaults,
//! order and format, so that an update keeps every choice). A line `key = value`; unknown keys
//! are dropped, a key missing takes its default. This fork adds `build`/`builds` (the build
//! selector, see `paths`), `card_budget` and the `preset` marker ("nosso" while the
//! "Série S — 8 GB (nosso)" preset is the active one), and defaults the console to `series-s`
//! with both budgets at 4000 MB.

use std::path::Path;

/// Every key with its default, in the order they are written.
pub const DEFAULTS: &[(&str, &str)] = &[
    ("ui_language", ""),
    ("game_dir", ""),
    ("build", ""),
    ("builds", ""),
    ("preset", ""),
    ("console", "series-s"),
    ("language", "auto"),
    ("skip_intro", "off"),
    ("window_mode", "borderless"),
    ("resolution", "default"),
    ("screen_size", "on"),
    ("frame_rate", "60"),
    ("hdr", "off"),
    ("exposure", "0"),
    ("upscaler", "fsr native"),
    ("fsr_version", "newest"),
    ("sharpening", "default"),
    ("frame_generation", "off"),
    ("texture_detail", "full"),
    ("stream_budget", "4000"),
    ("card_budget", "4000"),
    ("input", "auto"),
    ("darner_mouse", "on"),
    ("mouse_sens", "1.0"),
    ("invert_y", "off"),
    ("prompts", "xbox"),
    ("ds_triggers", "off"),
    ("first_person", "off"),
    ("perf_panel", "off"),
    ("audio_lock", "auto"),
    ("metrics", "off"),
    ("pipelines_all", "off"),
    ("pipeline_wait", "off"),
    ("extra", ""),
    ("close_on_play", "on"),
    ("last_tab", "game"),
    ("nv_heap", "ask"),
    ("nv_heap_crash", "0"),
    ("update_check", "on"),
    ("saves_import", "ask"),
    ("crash_seen", "0"),
];

/// The keys a Reset puts back to their defaults: every choice of the pages (the game folder is
/// kept by the caller); the language of the launcher and the hidden keys are not touched.
pub const RESET_KEEPS: &[&str] = &["ui_language", "game_dir", "build", "builds", "last_tab", "nv_heap", "nv_heap_crash", "update_check", "saves_import", "crash_seen"];

/// The keys the "Série S — 8 GB (nosso)" preset sets: changing any of them by hand clears
/// the `preset` marker (see `apply_nosso_preset`).
pub const PRESET_KEYS: &[&str] = &["console", "resolution", "upscaler", "sharpening", "frame_generation", "texture_detail", "stream_budget", "card_budget", "window_mode", "skip_intro"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    values: Vec<(&'static str, String)>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { values: DEFAULTS.iter().map(|&(k, v)| (k, v.to_owned())).collect() }
    }
}

impl Settings {
    pub fn get(&self, key: &str) -> &str {
        self.values.iter().find(|(k, _)| *k == key).map_or("", |(_, v)| v.as_str())
    }

    pub fn set(&mut self, key: &str, value: impl Into<String>) {
        if let Some(slot) = self.values.iter_mut().find(|(k, _)| *k == key) {
            slot.1 = value.into();
        }
    }

    pub fn on(&self, key: &str) -> bool {
        self.get(key) == "on"
    }

    /// The defaults with every line of `text` that names a known key (`key = value`).
    pub fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        for line in text.lines() {
            let line = line.trim_start_matches('\u{feff}');
            let Some((key, value)) = line.split_once('=') else { continue };
            let key = key.trim();
            if key.is_empty() || !key.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') {
                continue;
            }
            s.set(key, value.trim());
        }
        s
    }

    pub fn load(path: &Path) -> Settings {
        std::fs::read_to_string(path).map(|t| Settings::parse(&t)).unwrap_or_default()
    }

    pub fn text(&self) -> String {
        let mut out = String::from("; Clancy launcher settings (written by the Clancy launcher)\r\n");
        for (k, v) in &self.values {
            out.push_str(k);
            out.push_str(" = ");
            out.push_str(v);
            out.push_str("\r\n");
        }
        out
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        std::fs::write(path, self.text())
    }

    /// Applies the "Série S — 8 GB (nosso)" preset (the 8 GB card profile: Series S,
    /// 1600x900, DLSS quality, DLSS 3x frame generation, texture one level down, both
    /// budgets at 4000 MB, borderless, intro skipped) and marks it active (`preset =
    /// nosso`), which is what makes PLAY also write the `[untested]` quality keys.
    pub fn apply_nosso_preset(&mut self) {
        for (k, v) in [
            ("console", "series-s"),
            ("resolution", "1600x900"),
            ("upscaler", "dlss quality"),
            ("sharpening", "default"),
            ("frame_generation", "dlss 3x"),
            ("texture_detail", "1 level down"),
            ("stream_budget", "4000"),
            ("card_budget", "4000"),
            ("window_mode", "borderless"),
            ("skip_intro", "on"),
        ] {
            self.set(k, v);
        }
        self.set("preset", "nosso");
    }

    /// Whether the "nosso" preset is the active one.
    pub fn nosso_active(&self) -> bool {
        self.get("preset") == "nosso"
    }

    /// The choices back to their defaults, but the game folder (`game_dir`) and what
    /// [`RESET_KEEPS`] names.
    pub fn reset(&mut self, game_dir: &str) {
        for (k, v) in DEFAULTS {
            if !RESET_KEEPS.contains(k) {
                self.set(k, *v);
            }
        }
        self.set("game_dir", game_dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_keys_are_read_unknown_ones_dropped_and_missing_ones_defaulted() {
        let s = Settings::parse("; comment\r\ngame_dir = D:\\Games\\x \r\nupscaler=dlss quality\nbogus = 1\nKEY = 2\n");
        assert_eq!(s.get("game_dir"), "D:\\Games\\x");
        assert_eq!(s.get("upscaler"), "dlss quality");
        assert_eq!(s.get("console"), "series-s");
        assert_eq!(s.get("stream_budget"), "4000");
        assert_eq!(s.get("card_budget"), "4000");
        assert_eq!(s.get("bogus"), "");
        let back = Settings::parse(&s.text());
        assert_eq!(back, s);
    }

    #[test]
    fn the_nosso_preset_sets_its_values_and_marks_itself() {
        let mut s = Settings::default();
        s.set("console", "series-x");
        s.set("extra", "LARP_X = 1");
        s.apply_nosso_preset();
        assert!(s.nosso_active());
        assert_eq!(s.get("console"), "series-s");
        assert_eq!(s.get("resolution"), "1600x900");
        assert_eq!(s.get("upscaler"), "dlss quality");
        assert_eq!(s.get("frame_generation"), "dlss 3x");
        assert_eq!(s.get("texture_detail"), "1 level down");
        assert_eq!(s.get("stream_budget"), "4000");
        assert_eq!(s.get("card_budget"), "4000");
        assert_eq!(s.get("window_mode"), "borderless");
        assert_eq!(s.get("skip_intro"), "on");
        // A hand change of a preset key clears the marker (the caller clears it).
        assert!(PRESET_KEYS.contains(&"resolution"));
        // The build keys survive a round trip, separators and all.
        let mut s = Settings::default();
        s.set("build", "1.2.3 nosso áudio");
        s.set("builds", r"1.2.3 nosso áudio|F:\JOGOS\larp-123;1.3.1-rc2 pura|F:\JOGOS\larp-131-pure");
        assert_eq!(Settings::parse(&s.text()), s);
    }

    #[test]
    fn reset_keeps_the_folder_and_the_hidden_keys() {
        let mut s = Settings::default();
        s.set("upscaler", "game taa");
        s.set("crash_seen", "42");
        s.set("ui_language", "pt");
        s.reset("C:\\g");
        assert_eq!(s.get("upscaler"), "fsr native");
        assert_eq!(s.get("crash_seen"), "42");
        assert_eq!(s.get("ui_language"), "pt");
        assert_eq!(s.get("game_dir"), "C:\\g");
    }
}
