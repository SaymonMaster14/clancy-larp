//! PLAY: the choices as the game's own files take them (`settings.ini`, section-aware, and
//! `menu_style.ini` in the title's data folder), the `LARP_*` environment our engine builds
//! are started with, and the start.

use std::path::Path;

use crate::paths::{GAME_EXE, Layer};
use crate::settings::Settings;

pub fn has_fsr(layer: Option<&Layer>) -> bool {
    layer.is_some_and(|l| l.bin.join("fsr").join("amd_fidelityfx_loader_dx12.dll").is_file())
}

pub fn has_dlss(layer: Option<&Layer>) -> bool {
    layer.is_some_and(|l| l.bin.join("dlss").join("nvngx_dlss.dll").is_file())
}

pub fn has_xess(layer: Option<&Layer>) -> bool {
    layer.is_some_and(|l| l.bin.join("xess").join("libxess_fg.dll").is_file() && l.bin.join("xess").join("libxell.dll").is_file())
}

pub fn has_agility(layer: Option<&Layer>) -> bool {
    layer.is_some_and(|l| l.bin.join("D3D12").join("D3D12Core.dll").is_file())
}

pub fn has_streamline(layer: Option<&Layer>) -> bool {
    layer.is_some_and(|l| l.bin.join("streamline").is_dir())
}

/// The `[untested]` quality keys of the "nosso" preset (written only while it is active):
/// the 8 GB profile's shadow/LOD/volume choices, as JayLu's launched builds carry them.
pub const NOSSO_UNTTESTED: [(&str, &str); 15] = [
    ("shadow_soft_shadows", "low"),
    ("vrs_enabled", "off"),
    ("lod_scale", "0.75"),
    ("grass_lod", "0.5"),
    ("small_cull_threshold", "2"),
    ("shadow_grass_shadows", "low"),
    ("shadow_long_shadows", "off"),
    ("shadow_particle_shadows", "off"),
    ("shadow_alpha_shadow_quality", "low"),
    ("shadow_alpha_tinted_shadows", "off"),
    ("rt_lod_light_shadows", "off"),
    ("tree_tessellation_enabled", "off"),
    ("vehicle_hd_count", "2"),
    ("volumetrics_quality", "high"),
    ("volumetrics_lighting_quality", "default"),
];

/// An ordered list of `key = value` choices.
pub type Values = Vec<(&'static str, String)>;

fn mode_of(upscaler: &str, prefix: &str) -> Option<&'static str> {
    let mode = upscaler.strip_prefix(prefix)?;
    ["native", "quality", "balanced", "performance"].into_iter().find(|m| *m == mode)
}

fn frame_generation(file: &mut Values, choice: &str) {
    let (generator, factor) = match choice {
        "dlss 2x" => ("dlss", "2x"),
        "dlss 3x" => ("dlss", "3x"),
        "dlss 4x" => ("dlss", "4x"),
        "fsr 2x" => ("fsr", "2x"),
        "mvfg 2x" => ("mvfg", "2x"),
        "mvfg 3x" => ("mvfg", "3x"),
        "mvfg 4x" => ("mvfg", "4x"),
        _ => {
            file.push(("frame_generation", "off".into()));
            return;
        }
    };
    file.push(("frame_generator", generator.into()));
    file.push(("frame_generation", factor.into()));
}

/// The menu's exposure steps; the slider's value goes to the nearest (the first of two as near).
fn exposure(value: &str) -> String {
    const STEPS: [f64; 13] = [-2.0, -1.5, -1.0, -0.75, -0.5, -0.25, 0.0, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0];
    let v: f64 = value.trim().parse().unwrap_or(0.0);
    let mut near = STEPS[0];
    for s in STEPS {
        if (s - v).abs() < (near - v).abs() {
            near = s;
        }
    }
    if near == 0.0 {
        return "default".into();
    }
    // `+0.0#;-0.0#`: one decimal at least, two at most, the sign always.
    let two = format!("{:.2}", near.abs());
    let shown = if two.ends_with('0') { format!("{:.1}", near.abs()) } else { two };
    format!("{}{shown}", if near < 0.0 { '-' } else { '+' })
}

/// One `settings.ini` entry: its section, its key and its value.
pub type Sectioned = Vec<(&'static str, &'static str, String)>;

/// What `settings.ini` takes, by section: `[picture]` always (resolution, frame rate,
/// upscaler and mode, sharpening, frame generation, texture detail, language, plus the
/// exposure and first-person choices upstream kept there), and `[untested]` only while
/// the "nosso" preset is active. `darner_mouse` is not written: our engine has no such
/// key (upstream's fork-only feature).
pub fn settings_choices(s: &Settings, layer: Option<&Layer>) -> Sectioned {
    let mut file: Sectioned = Vec::new();
    let pic = |file: &mut Sectioned, k: &'static str, v: String| file.push(("picture", k, v));
    pic(&mut file, "language", if s.get("language") == "auto" { "default".into() } else { s.get("language").into() });
    pic(&mut file, "resolution", s.get("resolution").into());
    pic(&mut file, "frame_rate", s.get("frame_rate").into());
    // A DLSS choice with no DLSS here (the DLL not fetched, or another card now): the same mode by FSR.
    let mut up = s.get("upscaler").to_owned();
    if let Some(mode) = mode_of(&up, "dlss ")
        && !has_dlss(layer)
    {
        up = format!("fsr {mode}");
    }
    // Frame generation as flat keys first, then lifted into [picture] below.
    let mut fg: Values = Vec::new();
    if let Some(mode) = mode_of(&up, "dlss ") {
        pic(&mut file, "upscaler", "dlss".into());
        pic(&mut file, "upscaler_mode", mode.into());
        pic(&mut file, "upscaler_sharpening", s.get("sharpening").into());
        frame_generation(&mut fg, s.get("frame_generation"));
    } else if let Some(mode) = mode_of(&up, "fsr ")
        && has_fsr(layer)
    {
        pic(&mut file, "upscaler", "fsr".into());
        pic(&mut file, "upscaler_mode", mode.into());
        pic(&mut file, "upscaler_sharpening", s.get("sharpening").into());
        frame_generation(&mut fg, s.get("frame_generation"));
    } else {
        pic(&mut file, "upscaler", "off".into());
        fg.push(("frame_generation", "off".into()));
    }
    // An OptiScaler build: the layer must keep asking Streamline for DLSS-G (that request
    // is what OptiScaler intercepts and answers with XeFG), so the session's frame
    // generation is forced to dlss 2x whatever the picker says. The real multiplier is
    // OptiScaler's own InterpolationCount, not this value.
    if layer.is_some_and(|l| l.optiscaler) {
        fg = vec![("frame_generator", "dlss".into()), ("frame_generation", "2x".into())];
    }
    for (k, v) in fg {
        pic(&mut file, k, v);
    }
    pic(&mut file, "exposure", exposure(s.get("exposure")));
    pic(&mut file, "texture_detail", s.get("texture_detail").into());
    pic(&mut file, "first_person", s.get("first_person").into());
    if s.nosso_active() {
        for &(k, v) in &NOSSO_UNTTESTED {
            file.push(("untested", k, v.to_owned()));
        }
    }
    file
}

/// What `settings.ini` (`file`, its `[picture]` keys) and `menu_style.ini` (`menu`) of
/// the title's data take.
pub fn menu_choices(s: &Settings, layer: Option<&Layer>) -> (Values, Values) {
    let file: Values = settings_choices(s, layer).into_iter().filter(|(sec, _, _)| *sec == "picture").map(|(_, k, v)| (k, v)).collect();
    let mut menu: Values = Vec::new();
    if s.get("window_mode") != "fullscreen" {
        menu.push(("display_mode", s.get("window_mode").into()));
    }
    menu.push(("output", if s.on("hdr") { "1" } else { "0" }.into()));
    menu.push(("prompts", s.get("prompts").into()));
    menu.push(("controls", s.get("input").into()));
    menu.push(("ds_triggers", if s.on("ds_triggers") { "1" } else { "0" }.into()));
    menu.push(("perf_overlay", if s.on("perf_panel") { "1" } else { "0" }.into()));
    (file, menu)
}

/// `values` set in the ini file at `path`, every other line kept: the last line of a key
/// replaced (case ignored), a key with none appended. UTF-8 with no byte-order mark.
pub fn set_ini_values(path: &Path, values: &Values) -> std::io::Result<()> {
    let mut lines: Vec<String> = std::fs::read_to_string(path).map(|t| t.lines().map(str::to_owned).collect()).unwrap_or_default();
    for (k, v) in values {
        let line = format!("{k} = {v}");
        let at = lines.iter().rposition(|l| {
            let t = l.trim_start();
            t.len() >= k.len() && t[..k.len()].eq_ignore_ascii_case(k) && t[k.len()..].trim_start().starts_with('=')
        });
        match at {
            Some(i) => lines[i] = line,
            None => lines.push(line),
        }
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut text = lines.join("\r\n");
    text.push_str("\r\n");
    std::fs::write(path, text)
}

fn section_at(lines: &[String], section: &str) -> Option<usize> {
    lines.iter().position(|l| l.trim().eq_ignore_ascii_case(&format!("[{section}]")))
}

/// The line after the last content line of the section starting at `at` (before the next
/// `[section]` line, trailing blank lines of the section left below the insertion).
fn section_end(lines: &[String], at: usize) -> usize {
    let mut end = at + 1;
    while end < lines.len() && !lines[end].trim().starts_with('[') {
        end += 1;
    }
    while end > at + 1 && lines[end - 1].trim().is_empty() {
        end -= 1;
    }
    end
}

/// The last line of `key` inside the section spanning `start..end`; `None` when the key
/// is not there (a key before any section, or in another section, does not count).
fn key_in_section(lines: &[String], start: usize, end: usize, key: &str) -> Option<usize> {
    (start..end).rev().find(|&i| {
        let t = lines[i].trim();
        match t.split_once('=') {
            Some((k, _)) => k.trim().eq_ignore_ascii_case(key),
            None => false,
        }
    })
}

/// `entries` (section, key, value) set in the ini file at `path`, section-aware as
/// JayLu's `LaunchBuilder.Put` does: each key is replaced at its last occurrence inside
/// its section, or inserted at the end of that section (the section created at the end
/// of the file when missing); every other line is kept. A file that does not exist is
/// created with a minimal `[picture]` (and an `[untested]` seed line). UTF-8, no BOM.
pub fn set_ini_sectioned(path: &Path, entries: &Sectioned) -> std::io::Result<()> {
    let exists = path.is_file();
    let mut lines: Vec<String> = if exists {
        std::fs::read_to_string(path).map(|t| t.lines().map(str::to_owned).collect()).unwrap_or_default()
    } else {
        [
            "; Ajustes do programa para este jogo.",
            "[picture]",
            "resolution = 1280x720",
            "upscaler = off",
            "",
            "[untested]",
            "water_quality = default",
            "",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect()
    };
    for (section, key, value) in entries {
        let line = format!("{key} = {value}");
        let at = section_at(&lines, section);
        let replaced = at.and_then(|start| {
            let end = section_end(&lines, start);
            key_in_section(&lines, start + 1, end, key)
        });
        match replaced {
            Some(i) => lines[i] = line,
            None => {
                let start = match at {
                    Some(s) => s,
                    None => {
                        lines.push(format!("[{section}]"));
                        lines.len() - 1
                    }
                };
                let end = section_end(&lines, start);
                lines.insert(end, line);
            }
        }
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut text = lines.join("\r\n");
    text.push_str("\r\n");
    std::fs::write(path, text)
}

/// The environment the engine starts with, in order (a later name replaces an earlier
/// one, the case of names ignored): the `LARP_*` set our builds read.
pub fn environment(s: &Settings, layer: &Layer) -> Vec<(String, String)> {
    let mut e: Vec<(String, String)> = Vec::new();
    let set = |e: &mut Vec<(String, String)>, k: &str, v: String| {
        e.retain(|(n, _)| !n.eq_ignore_ascii_case(k));
        e.push((k.to_owned(), v));
    };
    let bin = &layer.bin;
    set(&mut e, "LARP_GAME_DIR", s.get("game_dir").trim().to_owned());
    set(&mut e, "LARP_DATA_DIR", layer.home.join("data").display().to_string());
    set(&mut e, "LARP_CACHE_DIR", layer.home.join("cache").display().to_string());
    if let Some(r) = &layer.replace {
        set(&mut e, "LARP_SHADER_REPLACE", r.display().to_string());
    } else if bin.join("shader-replace").is_dir() {
        set(&mut e, "LARP_SHADER_REPLACE", bin.join("shader-replace").display().to_string());
    }
    set(&mut e, "LARP_SDL_PATH", bin.display().to_string());
    set(&mut e, "LARP_DISPLAY_MODE", s.get("window_mode").trim().to_owned());
    set(&mut e, "LARP_CONTROLS", s.get("input").trim().to_owned());
    set(&mut e, "LARP_PROMPTS", s.get("prompts").trim().to_owned());
    set(&mut e, "LARP_CVV", "0".into());
    if bin.join("dlss").is_dir() {
        set(&mut e, "LARP_DLSS_PATH", bin.join("dlss").display().to_string());
    }
    if bin.join("fsr").is_dir() {
        set(&mut e, "LARP_FSR_PATH", bin.join("fsr").display().to_string());
    }
    if s.on("skip_intro") {
        set(&mut e, "LARP_SKIP_INTRO", "1".into());
    }
    // OptiScaler builds only: Streamline backend (mandatory on the <=1.3.0/1.2.3 engines
    // without fgtools; on rc2 the fgtools auto-detect would agree), and the MFG unlocker
    // when its winmm.dll is in the build's bin. Non-OptiScaler builds get neither here:
    // `start` strips every inherited LARP_*/CLANCY_*, so only an explicit `extra` entry
    // can bring them back (the UI warns when `extra` moves an OptiScaler build off
    // streamline, which kills its XeFG route).
    if layer.optiscaler {
        set(&mut e, "LARP_FG_BACKEND", "streamline".into());
        if bin.join("winmm.dll").is_file() {
            set(&mut e, "LARP_MFG_UNLOCKER", "1".into());
        }
    }
    set(&mut e, "LARP_LOG_FILE", layer.home.join("logs").join("play.log").display().to_string());
    for piece in s.get("extra").split(';') {
        let Some((name, value)) = piece.split_once('=') else { continue };
        let name = name.trim();
        let ok = name.len() > 5
            && name[..5].eq_ignore_ascii_case("LARP_")
            && name[5..].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
        if ok {
            set(&mut e, &name.to_ascii_uppercase(), value.trim().to_owned());
        }
    }
    e
}

/// The value the `extra` field gives `name` (the last LARP_-prefixed assignment), if any.
pub fn extra_value(s: &Settings, name: &str) -> Option<String> {
    let mut found = None;
    for piece in s.get("extra").split(';') {
        let Some((n, v)) = piece.split_once('=') else { continue };
        if n.trim().eq_ignore_ascii_case(name) {
            found = Some(v.trim().to_owned());
        }
    }
    found
}

/// Whether `extra` moves the FG backend off streamline (on an OptiScaler build that
/// disables the XeFG route; the UI warns about it).
pub fn extra_fg_backend_off_streamline(s: &Settings) -> bool {
    extra_value(s, "LARP_FG_BACKEND").is_some_and(|v| !v.eq_ignore_ascii_case("streamline"))
}

/// A budget setting as the engine takes it (MB): a number above zero; empty, `0`,
/// `default` or anything unparsable means "let the engine size it" (no argument).
fn budget_mb(value: &str) -> Option<String> {
    let v = value.trim();
    match v.parse::<u64>() {
        Ok(n) if n > 0 => Some(n.to_string()),
        _ => None,
    }
}

/// The game's command line after the engine executable.
pub fn arguments(s: &Settings) -> Vec<String> {
    let mut a = vec![
        "run".to_owned(),
        Path::new(s.get("game_dir").trim()).join(GAME_EXE).display().to_string(),
        "--execute".to_owned(),
        "--console".to_owned(),
        s.get("console").to_owned(),
    ];
    if let Some(n) = budget_mb(s.get("stream_budget")) {
        a.push("--stream-budget".to_owned());
        a.push(n);
    }
    if let Some(n) = budget_mb(s.get("card_budget")) {
        a.push("--card-budget".to_owned());
        a.push(n);
    }
    a
}

/// The title id our builds use when the game folder does not carry one (JayLu's constant).
pub const FALLBACK_TITLE_ID: &str = "7952987A";

/// Writes the game's files (`settings.ini` section-aware, `menu_style.ini` flat, under
/// the title id the game folder names, or [`FALLBACK_TITLE_ID`]) and starts the engine
/// with the environment, its output into `logs\play.log` and `logs\play-out.log`, no
/// console window.
pub fn start(s: &Settings, layer: &Layer) -> anyhow::Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    for d in ["data", "cache", "logs"] {
        std::fs::create_dir_all(layer.home.join(d))?;
    }
    let id = crate::paths::title_id(s.get("game_dir")).unwrap_or_else(|| FALLBACK_TITLE_ID.to_owned());
    let (_, menu) = menu_choices(s, Some(layer));
    let data = layer.home.join("data").join(&id);
    set_ini_sectioned(&data.join("settings.ini"), &settings_choices(s, Some(layer)))?;
    set_ini_values(&data.join("menu_style.ini"), &menu)?;
    let env = environment(s, layer);
    let logs = layer.home.join("logs");
    let err = std::fs::File::create(logs.join("play.log"))?;
    let out = std::fs::File::create(logs.join("play-out.log"))?;
    let mut cmd = std::process::Command::new(&layer.exe);
    cmd.args(arguments(s)).current_dir(&layer.home).stdout(out).stderr(err).creation_flags(CREATE_NO_WINDOW);
    // Nothing inherited leaks in: every inherited LARP_* and CLANCY_* is removed, then
    // only what this launcher sets is applied (reproducible launches).
    for (k, _) in std::env::vars_os() {
        let upper = k.to_string_lossy().to_ascii_uppercase();
        if upper.starts_with("LARP_") || upper.starts_with("CLANCY_") {
            cmd.env_remove(&k);
        }
    }
    for (k, v) in &env {
        cmd.env(k, v);
    }
    cmd.spawn()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn layer_in(dir: &Path, fsr: bool, dlss: bool) -> Layer {
        let bin = dir.join("bin");
        if fsr {
            std::fs::create_dir_all(bin.join("fsr")).unwrap();
            std::fs::write(bin.join("fsr").join("amd_fidelityfx_loader_dx12.dll"), b"x").unwrap();
        }
        if dlss {
            std::fs::create_dir_all(bin.join("dlss")).unwrap();
            std::fs::write(bin.join("dlss").join("nvngx_dlss.dll"), b"x").unwrap();
        }
        Layer { exe: bin.join("clancy.exe"), bin, replace: None, home: dir.to_path_buf(), optiscaler: false }
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("clancy-play-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn exposure_goes_to_the_nearest_menu_step() {
        assert_eq!(exposure("0"), "default");
        assert_eq!(exposure("0.1"), "default");
        assert_eq!(exposure("0.3"), "+0.25");
        assert_eq!(exposure("1.2"), "+1.0");
        assert_eq!(exposure("-2.0"), "-2.0");
        assert_eq!(exposure("0.6"), "+0.5");
    }

    #[test]
    fn dlss_without_its_dll_is_the_same_fsr_mode_and_no_fsr_is_off() {
        let d = scratch("dlss");
        let mut s = Settings::default();
        s.set("upscaler", "dlss quality");
        s.set("frame_generation", "mvfg 3x");
        let (file, _) = menu_choices(&s, Some(&layer_in(&d, true, false)));
        let get = |k: &str| file.iter().find(|(n, _)| *n == k).map(|(_, v)| v.as_str());
        assert_eq!(get("upscaler"), Some("fsr"));
        assert_eq!(get("upscaler_mode"), Some("quality"));
        assert_eq!(get("frame_generator"), Some("mvfg"));
        assert_eq!(get("frame_generation"), Some("3x"));
        let d2 = scratch("nofsr");
        let (file, menu) = menu_choices(&s, Some(&layer_in(&d2, false, false)));
        assert!(file.contains(&("upscaler", "off".into())));
        assert!(file.contains(&("frame_generation", "off".into())));
        assert!(menu.contains(&("display_mode", "borderless".into())));
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&d2);
    }

    #[test]
    fn ini_values_replace_the_last_line_of_a_key_and_keep_the_rest() {
        let d = scratch("ini");
        let p = d.join("x").join("settings.ini");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, "keep = 1\nResolution = a\nresolution = b\n").unwrap();
        set_ini_values(&p, &vec![("resolution", "2560x1440".into()), ("hdr", "1".into())]).unwrap();
        let t = std::fs::read_to_string(&p).unwrap();
        assert_eq!(t, "keep = 1\r\nResolution = a\r\nresolution = 2560x1440\r\nhdr = 1\r\n");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn dlss_frame_generation_factors() {
        for (choice, factor) in [("dlss 2x", "2x"), ("dlss 3x", "3x"), ("dlss 4x", "4x")] {
            let mut file = Values::new();
            frame_generation(&mut file, choice);
            assert_eq!(file, vec![("frame_generator", "dlss".to_owned()), ("frame_generation", factor.to_owned())], "{choice}");
        }
        let mut file = Values::new();
        frame_generation(&mut file, "xess 3x");
        assert_eq!(file, vec![("frame_generation", "off".to_owned())]);
    }

    #[test]
    fn the_nosso_untested_keys_come_only_with_the_preset() {
        let d = scratch("untested");
        let layer = layer_in(&d, true, true);
        let mut s = Settings::default();
        s.apply_nosso_preset();
        let entries = settings_choices(&s, Some(&layer));
        let unt: Vec<(&str, &str)> = entries.iter().filter(|(sec, _, _)| *sec == "untested").map(|(_, k, v)| (*k, v.as_str())).collect();
        assert_eq!(unt.len(), 15);
        assert_eq!(unt[0], ("shadow_soft_shadows", "low"));
        assert_eq!(unt[14], ("volumetrics_lighting_quality", "default"));
        assert!(entries.iter().all(|(_, k, _)| *k != "darner_mouse"));
        let pic: Vec<(&str, &str)> = entries.iter().filter(|(sec, _, _)| *sec == "picture").map(|(_, k, v)| (*k, v.as_str())).collect();
        assert!(pic.contains(&("resolution", "1664x936")));
        assert!(pic.contains(&("upscaler", "dlss")));
        assert!(pic.contains(&("frame_generation", "3x")));
        // Without the preset: no [untested] at all.
        s.set("preset", "");
        assert!(!settings_choices(&s, Some(&layer)).iter().any(|(sec, _, _)| *sec == "untested"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn optiscaler_builds_force_streamline_dlss2x_and_the_unlocker_with_winmm() {
        let d = scratch("opti");
        let mut layer = layer_in(&d, true, true);
        layer.optiscaler = true;
        std::fs::write(layer.bin.join("winmm.dll"), b"x").unwrap();
        let mut s = Settings::default();
        s.set("frame_generation", "dlss 3x");
        let e = environment(&s, &layer);
        fn env_get<'a>(e: &'a [(String, String)], k: &str) -> Option<&'a str> {
            e.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
        }
        assert_eq!(env_get(&e, "LARP_FG_BACKEND"), Some("streamline"));
        assert_eq!(env_get(&e, "LARP_MFG_UNLOCKER"), Some("1"));
        // settings.ini asks DLSS-G 2x via Streamline whatever the picker says.
        let entries = settings_choices(&s, Some(&layer));
        let pic = |k: &str| entries.iter().find(|(sec, n, _)| *sec == "picture" && *n == k).map(|(_, _, v)| v.as_str());
        assert_eq!(pic("frame_generator"), Some("dlss"));
        assert_eq!(pic("frame_generation"), Some("2x"));
        // An explicit extra replaces the backend (the UI warns); without winmm.dll there
        // is no unlocker; a non-OptiScaler layer gets neither variable.
        s.set("extra", "LARP_FG_BACKEND=ngx");
        let e = environment(&s, &layer);
        assert_eq!(env_get(&e, "LARP_FG_BACKEND"), Some("ngx"));
        assert!(extra_fg_backend_off_streamline(&s));
        let mut plain = layer_in(&d, true, true);
        plain.optiscaler = false;
        let e = environment(&Settings::default(), &plain);
        assert!(!e.iter().any(|(n, _)| n == "LARP_FG_BACKEND" || n == "LARP_MFG_UNLOCKER"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn sectioned_ini_replaces_the_last_key_of_its_section_and_inserts_at_its_end() {
        let d = scratch("sectioned");
        let p = d.join("data").join("settings.ini");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, "[picture]\nresolution = a\nResolution = b\n\n[other]\nresolution = z\n").unwrap();
        let entries: Sectioned = vec![
            ("picture", "resolution", "1664x936".into()),
            ("picture", "frame_rate", "60".into()),
            ("untested", "vrs_enabled", "off".into()),
        ];
        set_ini_sectioned(&p, &entries).unwrap();
        let t = std::fs::read_to_string(&p).unwrap().replace("\r\n", "\n");
        assert_eq!(t, "[picture]\nresolution = a\nresolution = 1664x936\nframe_rate = 60\n\n[other]\nresolution = z\n[untested]\nvrs_enabled = off\n");
        // A missing file is created with the [picture] minimum, then filled.
        let p2 = d.join("new").join("settings.ini");
        set_ini_sectioned(&p2, &vec![("picture", "upscaler", "dlss".into())]).unwrap();
        let t2 = std::fs::read_to_string(&p2).unwrap().replace("\r\n", "\n");
        assert!(t2.starts_with("; Ajustes do programa para este jogo.\n[picture]\nresolution = 1280x720\nupscaler = dlss\n"));
        assert!(t2.contains("[untested]\nwater_quality = default\n"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn environment_is_the_larp_set_and_extra_larp_variables_win() {
        let d = scratch("env");
        let layer = layer_in(&d, true, true);
        std::fs::create_dir_all(layer.bin.join("shader-replace")).unwrap();
        let mut s = Settings::default();
        s.set("game_dir", "D:\\G");
        s.set("skip_intro", "on");
        s.set("extra", "larp_cvv=1; LARP_X = y ;bad=1; LARP_=z; CLANCY_X=w");
        let e = environment(&s, &layer);
        let get = |k: &str| e.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
        assert_eq!(get("LARP_GAME_DIR"), Some("D:\\G"));
        assert_eq!(get("LARP_DATA_DIR"), Some(layer.home.join("data").display().to_string().as_str()));
        assert_eq!(get("LARP_CACHE_DIR"), Some(layer.home.join("cache").display().to_string().as_str()));
        assert_eq!(get("LARP_SDL_PATH"), Some(layer.bin.display().to_string().as_str()));
        assert_eq!(get("LARP_SHADER_REPLACE"), Some(layer.bin.join("shader-replace").display().to_string().as_str()));
        assert_eq!(get("LARP_DLSS_PATH"), Some(layer.bin.join("dlss").display().to_string().as_str()));
        assert_eq!(get("LARP_FSR_PATH"), Some(layer.bin.join("fsr").display().to_string().as_str()));
        assert_eq!(get("LARP_SKIP_INTRO"), Some("1"));
        assert_eq!(get("LARP_CVV"), Some("1"), "extra wins over the default 0");
        assert_eq!(get("LARP_X"), Some("y"));
        assert_eq!(get("LARP_LOG_FILE"), Some(layer.home.join("logs").join("play.log").display().to_string().as_str()));
        assert!(!e.iter().any(|(n, _)| n.starts_with("CLANCY_")), "no CLANCY_* is emitted");
        assert!(get("BAD").is_none() && get("LARP_").is_none());
        assert_eq!(e.iter().filter(|(n, _)| n.eq_ignore_ascii_case("LARP_CVV")).count(), 1);
        let a = arguments(&s);
        assert_eq!(a[0], "run");
        assert!(a[1].ends_with("game_scarlett_master.exe"));
        assert_eq!(a[2..4], ["--execute".to_owned(), "--console".to_owned()]);
        assert_eq!(a[4], "series-s");
        assert_eq!(a[5..9], ["--stream-budget".to_owned(), "4000".to_owned(), "--card-budget".to_owned(), "4000".to_owned()]);
        // Empty/0/default budgets are omitted entirely.
        s.set("stream_budget", "default");
        s.set("card_budget", "0");
        let a = arguments(&s);
        assert!(!a.iter().any(|x| x.starts_with("--") && x.contains("budget")), "{a:?}");
        s.set("stream_budget", "");
        s.set("card_budget", "2500");
        let a = arguments(&s);
        assert_eq!(a[5..7], ["--card-budget".to_owned(), "2500".to_owned()]);
        let _ = std::fs::remove_dir_all(&d);
    }
}
