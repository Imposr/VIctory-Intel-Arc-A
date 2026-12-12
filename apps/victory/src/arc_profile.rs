//! The Arc launcher's settings, applied by `victory.exe` itself.
//!
//! `launch_arc_a580.cmd` (and `PLAY.cmd` through it) sets about 140
//! `VICTORY_*`/`KLBF_*` variables and picks the 8 GB texture profile from the
//! card's VRAM and the PC's RAM. A front end that starts `victory.exe`
//! directly (AmericasLauncher's runner, for one) set none of them: on an A770
//! with 24 GB of RAM that run filled 12.5 GB of VRAM plus 4 GB of shared
//! memory with full-size textures and fell to 0.1-1.7 fps in the world,
//! where the same build through the launcher held 4-6 fps.
//!
//! So at startup, on an Intel card, every setting the launcher would make is
//! made here too, read from the launcher file itself (compiled in) so the two
//! cannot drift apart. A variable already set, by the launcher or by hand,
//! is left alone. `VICTORY_ARC_PROFILE=0` turns this off.

use std::path::{Path, PathBuf};

/// The launcher, as compiled in.
const LAUNCHER: &str = include_str!("../../../launch_arc_a580.cmd");

/// The launcher's file name, to find the checkout it lives in at run time.
const LAUNCHER_NAME: &str = "launch_arc_a580.cmd";

/// The VRAM line the launcher draws: cards up to 8.5 GiB are the 8 GB class
/// (the same line as `residency::is_8gb_class`).
const EIGHT_GB_CLASS_MAX_MIB: u64 = 8704;

/// Larger cards keep full-size textures only with this much RAM: those
/// defaults stage full-resolution textures in system memory.
const LARGE_CLASS_MIN_RAM_MIB: u64 = 30720;

/// Variables the launcher sets for itself, about the run rather than as
/// settings, or that `victory.exe` must not take from it.
const NOT_SETTINGS: &[&str] = &[
    "VICTORY_EXE",
    "VICTORY_GAME_DIR",
    "VICTORY_GAME_EXE",
    "VICTORY_LOG_DIR",
    "VICTORY_VRAM_CLASS",
    "VICTORY_VRAM_CLASS_WHY",
    "VICTORY_CARD_NAME",
    "VICTORY_CARD_VRAM_MB",
    "VICTORY_CARD_RAM_MB",
    "VICTORY_NO_PAUSE",
];

/// One `set` of the launcher.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Setting {
    pub(crate) name: String,
    pub(crate) value: String,
    /// Made only while none of these is set (the `if not defined` chain;
    /// the name itself is always among them).
    pub(crate) unless: Vec<String>,
}

/// The launcher's settings: for every card, and for the 8 GB class only.
#[derive(Debug, Default)]
pub(crate) struct Profile {
    pub(crate) always: Vec<Setting>,
    pub(crate) eight_gb: Vec<Setting>,
}

/// Reads the settings out of the launcher's text.
///
/// Taken: top-level `set "NAME=VALUE"` lines, alone or after a chain of
/// `if not defined X`, and those in the `"%VICTORY_VRAM_CLASS%"=="8gb"`
/// block. Not taken: anything in another `( .. )` block (arguments, the
/// class decision, checks), the prebuild part, names in [`NOT_SETTINGS`],
/// names other than `VICTORY_*`/`KLBF_*`, and values naming another variable
/// than `%ROOT%`, which becomes `root` (skipped when `root` is `None`).
pub(crate) fn parse(text: &str, root: Option<&Path>) -> Profile {
    let mut profile = Profile::default();
    let mut depth = 0usize;
    let mut in_eight_gb = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with(":do_prebuild") {
            break;
        }
        if line.starts_with("::") || line.starts_with("rem ") || line.is_empty() {
            continue;
        }
        if line == ")" || line.starts_with(") ") {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                in_eight_gb = false;
            }
            if line.ends_with('(') {
                depth += 1;
            }
            continue;
        }
        if line.ends_with('(') {
            if depth == 0 && line.eq_ignore_ascii_case(r#"if /i "%VICTORY_VRAM_CLASS%"=="8gb" ("#) {
                in_eight_gb = true;
            }
            depth += 1;
            continue;
        }
        let wanted = depth == 0 || (depth == 1 && in_eight_gb);
        if !wanted {
            continue;
        }
        let Some(setting) = parse_set(line, root) else {
            continue;
        };
        if in_eight_gb {
            profile.eight_gb.push(setting);
        } else {
            profile.always.push(setting);
        }
    }
    profile
}

/// One line: `[if not defined X ]* set "NAME=VALUE"`.
fn parse_set(line: &str, root: Option<&Path>) -> Option<Setting> {
    let mut rest = line;
    let mut unless = Vec::new();
    loop {
        let lower = rest.get(..15).map(str::to_ascii_lowercase);
        if lower.as_deref() == Some("if not defined ") {
            let after = rest[15..].trim_start();
            let end = after.find(char::is_whitespace)?;
            unless.push(after[..end].to_string());
            rest = after[end..].trim_start();
        } else {
            break;
        }
    }
    let body = rest.strip_prefix("set \"")?.strip_suffix('"')?;
    let (name, value) = body.split_once('=')?;
    let wanted_name = (name.starts_with("VICTORY_") || name.starts_with("KLBF_"))
        && !NOT_SETTINGS.contains(&name)
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !wanted_name {
        return None;
    }
    let value = if value.contains("%ROOT%") {
        let root = root?;
        value.replace("%ROOT%", &root.display().to_string())
    } else {
        value.to_string()
    };
    if value.contains('%') {
        return None;
    }
    if !unless.iter().any(|n| n == name) {
        unless.push(name.to_string());
    }
    Some(Setting { name: name.to_string(), value, unless })
}

/// The launcher's VRAM class and why, from the card's VRAM and the RAM
/// (in MiB; `None` when unread), as `launch_arc_a580.cmd` decides it.
pub(crate) fn vram_class(vram_mib: Option<u64>, ram_mib: Option<u64>) -> (&'static str, &'static str) {
    match vram_mib {
        Some(v) if v > EIGHT_GB_CLASS_MAX_MIB => {
            if ram_mib.is_some_and(|r| r >= LARGE_CLASS_MIN_RAM_MIB) {
                ("large", "card over 8.5 GiB, 30+ GiB RAM")
            } else {
                ("8gb", "card over 8.5 GiB but under 30 GiB RAM")
            }
        }
        _ => ("8gb", "card up to 8.5 GiB or VRAM not detected"),
    }
}

/// The settings to make: the class's in order, those whose `unless` names
/// are all unset (by `is_set`, and not made earlier in the same plan).
pub(crate) fn plan(profile: &Profile, eight_gb: bool, is_set: impl Fn(&str) -> bool) -> (Vec<&Setting>, usize) {
    let mut made: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    let mut kept = 0;
    let all = profile.always.iter().chain(profile.eight_gb.iter().filter(|_| eight_gb));
    for setting in all {
        let blocked = setting.unless.iter().any(|n| is_set(n) || made.contains(&n.as_str()));
        if blocked {
            if is_set(&setting.name) {
                kept += 1;
            }
            continue;
        }
        made.push(&setting.name);
        out.push(setting);
    }
    (out, kept)
}

/// What [`apply`] did, for the log once logging is up.
#[derive(Debug, Default)]
pub(crate) struct Applied {
    pub(crate) card: Option<String>,
    pub(crate) vram_mib: Option<u64>,
    pub(crate) ram_mib: Option<u64>,
    pub(crate) class: &'static str,
    pub(crate) why: &'static str,
    pub(crate) made: usize,
    pub(crate) kept: usize,
    /// Why nothing was made, when nothing was.
    pub(crate) skipped: Option<&'static str>,
}

/// The checkout `victory.exe` was built in: the nearest folder above it
/// holding the launcher.
fn checkout_root() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.ancestors().skip(1).take(5).find(|dir| dir.join(LAUNCHER_NAME).is_file()).map(Path::to_path_buf)
}

/// Makes the launcher's settings in this process. Must run first in `main`,
/// before any other thread starts and before logging reads `VICTORY_LOG`.
#[cfg(windows)]
pub(crate) fn apply() -> Applied {
    let mut applied = Applied::default();
    if std::env::var("VICTORY_ARC_PROFILE").is_ok_and(|v| v.trim() == "0") {
        applied.skipped = Some("VICTORY_ARC_PROFILE=0");
        return applied;
    }
    let card = victory_gpu::hostcard::first_hardware_adapter();
    let ram_mib = victory_gpu::hostcard::host_ram_total().map(|b| b >> 20);
    applied.ram_mib = ram_mib;
    let Some(card) = card else {
        applied.skipped = Some("no hardware card found");
        return applied;
    };
    applied.card = Some(card.name.clone());
    applied.vram_mib = Some(card.dedicated_bytes >> 20);
    if card.vendor_id != victory_gpu::hostcard::INTEL {
        applied.skipped = Some("not an Intel card");
        return applied;
    }
    let (class, why) = match std::env::var("VICTORY_VRAM_CLASS") {
        Ok(v) if v.eq_ignore_ascii_case("large") => ("large", "set by VICTORY_VRAM_CLASS"),
        Ok(_) => ("8gb", "set by VICTORY_VRAM_CLASS"),
        Err(_) => vram_class(applied.vram_mib, ram_mib),
    };
    applied.class = class;
    applied.why = why;
    let root = checkout_root();
    let profile = parse(LAUNCHER, root.as_deref());
    let (made, kept) = plan(&profile, class == "8gb", |n| std::env::var_os(n).is_some());
    for setting in &made {
        // A path from the checkout that isn't there (no SETUP.cmd run in this
        // copy) is left to the built-in fallback rather than pointed at nothing.
        let from_root = root.as_deref().is_some_and(|r| setting.value.starts_with(&r.display().to_string()));
        if from_root && !Path::new(&setting.value).exists() {
            continue;
        }
        // SAFETY: called first in `main`, before any other thread exists.
        unsafe { std::env::set_var(&setting.name, &setting.value) };
        applied.made += 1;
    }
    // SAFETY: as above.
    unsafe {
        std::env::set_var("VICTORY_VRAM_CLASS", class);
    }
    applied.kept = kept;
    applied
}

/// Logs what [`apply`] did, in the launcher's `[Arc] Card:` form.
pub(crate) fn log(applied: &Applied) {
    let card = applied.card.as_deref().unwrap_or("no card found");
    let vram = applied.vram_mib.unwrap_or(0);
    let ram = applied.ram_mib.unwrap_or(0);
    match applied.skipped {
        Some(why) => tracing::info!("[Arc] Card: {card} ({vram} MiB, RAM {ram} MiB); launcher settings not applied: {why}"),
        None => tracing::info!(
            "[Arc] Card: {card} ({vram} MiB, RAM {ram} MiB, VRAM class {}: {}); launcher settings: {} made here, {} already set",
            applied.class,
            applied.why,
            applied.made,
            applied.kept,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find<'a>(list: &'a [Setting], name: &str) -> Option<&'a Setting> {
        list.iter().find(|s| s.name == name)
    }

    #[test]
    fn the_real_launcher_yields_its_settings_and_its_8gb_profile_apart() {
        let root = Path::new(r"C:\checkout");
        let p = parse(LAUNCHER, Some(root));
        assert!(p.always.len() > 100, "only {} settings read", p.always.len());
        assert_eq!(find(&p.always, "VICTORY_VIEW_LIMIT").map(|s| s.value.as_str()), Some("1000000"));
        assert_eq!(find(&p.always, "VICTORY_CONSOLE").map(|s| s.value.as_str()), Some("series-s"));
        assert_eq!(find(&p.always, "VICTORY_MESH_REST").map(|s| s.value.as_str()), Some("draw"));
        assert_eq!(
            find(&p.always, "VICTORY_D3D12_SDK_PATH").map(|s| s.value.as_str()),
            Some(r"C:\checkout\D3D12")
        );
        // Unconditional sets are read too.
        assert_eq!(find(&p.always, "VICTORY_DSTORAGE_IO").map(|s| s.value.as_str()), Some("handles"));
        // The 8 GB profile is apart, and only there.
        assert_eq!(find(&p.eight_gb, "VICTORY_TEXTURE_BUDGET_MB").map(|s| s.value.as_str()), Some("3200"));
        assert_eq!(find(&p.eight_gb, "VICTORY_TEXTURE_MAX_DIM").map(|s| s.value.as_str()), Some("1024"));
        assert!(find(&p.always, "VICTORY_TEXTURE_BUDGET_MB").is_none());
        // Nothing about the run itself, nothing from the prebuild part, no
        // unresolved variables.
        for name in NOT_SETTINGS.iter().chain(&["VICTORY_PREBUILD_SHARDS", "VICTORY_PREBUILD_TIMEOUT_S"]) {
            assert!(find(&p.always, name).is_none() && find(&p.eight_gb, name).is_none(), "{name} taken");
        }
        for s in p.always.iter().chain(&p.eight_gb) {
            assert!(!s.value.contains('%'), "{s:?}");
            assert!(s.unless.contains(&s.name), "{s:?}");
        }
    }

    #[test]
    fn root_paths_are_left_out_without_a_checkout() {
        let p = parse(LAUNCHER, None);
        assert!(find(&p.always, "VICTORY_D3D12_SDK_PATH").is_none());
        assert!(find(&p.always, "VICTORY_VIEW_LIMIT").is_some());
    }

    #[test]
    fn blocks_chains_and_names_are_read_as_the_launcher_means_them() {
        let text = r#"
if not defined VICTORY_A set "VICTORY_A=1"
set "VICTORY_B=two words, a=b"
if not defined VICTORY_LOG if not defined RUST_LOG set "VICTORY_LOG=info"
if /i "%~1"=="--x" (
    set "VICTORY_INSIDE_ARGS=1"
)
if /i "%VICTORY_VRAM_CLASS%"=="8gb" (
    if not defined VICTORY_SMALL set "VICTORY_SMALL=1"
)
if not defined VICTORY_EXE (
    if exist "x" (
        set "VICTORY_NESTED=1"
    ) else (
        set "VICTORY_NESTED=2"
    )
)
set "PREBUILD_MODE=0"
if not defined VICTORY_GAME_DIR set "VICTORY_GAME_DIR=C:\Somewhere"
if not defined VICTORY_P set "VICTORY_P=%OTHER%\x"
:: set "VICTORY_COMMENTED=1"
:do_prebuild
if not defined VICTORY_AFTER set "VICTORY_AFTER=1"
"#;
        let p = parse(text, None);
        let names: Vec<_> = p.always.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["VICTORY_A", "VICTORY_B", "VICTORY_LOG"]);
        assert_eq!(p.always[1].value, "two words, a=b");
        assert_eq!(p.always[2].unless, ["VICTORY_LOG", "RUST_LOG"]);
        assert_eq!(p.eight_gb.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["VICTORY_SMALL"]);
    }

    #[test]
    fn the_class_follows_the_launcher_lines() {
        assert_eq!(vram_class(Some(8192), Some(65536)).0, "8gb");
        assert_eq!(vram_class(Some(8704), Some(65536)).0, "8gb");
        assert_eq!(vram_class(Some(16258), Some(23722)).0, "8gb");
        assert_eq!(vram_class(Some(16258), Some(30720)).0, "large");
        assert_eq!(vram_class(Some(16258), None).0, "8gb");
        assert_eq!(vram_class(None, Some(65536)).0, "8gb");
    }

    #[test]
    fn the_plan_keeps_what_is_set_and_takes_the_class_profile_only_for_its_class() {
        let text = r#"
if not defined VICTORY_A set "VICTORY_A=1"
if not defined VICTORY_LOG if not defined RUST_LOG set "VICTORY_LOG=info"
set "VICTORY_C=3"
if /i "%VICTORY_VRAM_CLASS%"=="8gb" (
    if not defined VICTORY_SMALL set "VICTORY_SMALL=1"
)
"#;
        let p = parse(text, None);
        let set_already = |n: &str| n == "VICTORY_A" || n == "RUST_LOG";
        let (made, kept) = plan(&p, true, set_already);
        let names: Vec<_> = made.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["VICTORY_C", "VICTORY_SMALL"]);
        assert_eq!(kept, 1);
        let (made, _) = plan(&p, false, |_| false);
        let names: Vec<_> = made.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["VICTORY_A", "VICTORY_LOG", "VICTORY_C"]);
    }
}
