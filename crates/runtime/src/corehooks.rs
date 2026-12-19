//! The runtime's own hooks: save hooks ([`crate::savehook`]) and data
//! patches ([`crate::datapatch`]), the HUD's addresses ([`crate::hud`])
//! and the overlay's in-frame HUD hook (`overlay::layer`). Their patterns are `patterns/core.toml` (built in;
//! `uk_qol/patterns/core.toml` replaces it whole, like a mod's override),
//! resolved on the exe file's image ([`host::own_image`]), so hooks already
//! in the code (ours or another loader's) don't hide them. The hooks go in
//! when the game reaches the startup gate, before it lets the game's init
//! run, and stay in for the life of the process. Not installed in safe mode.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use crate::hook::HookSet;
use crate::host::{self, PatternFile, RESERVED_ID};
use crate::pattern::Image;

/// The built-in core patterns.
pub const PATTERNS: &str = include_str!("../patterns/core.toml");

/// Resolves the core patterns (override in `patterns_dir` first). Missing
/// ones are logged and left out of the map.
pub fn resolve(
    image: &Image,
    build: Option<&str>,
    patterns_dir: Option<&Path>,
) -> BTreeMap<String, u32> {
    let mut text = PATTERNS.to_owned();
    if let Some(dir) = patterns_dir {
        match host::read_override(dir, RESERVED_ID) {
            None => {}
            Some(Ok(t)) => {
                crate::log(&format!(
                    "core: using patterns from {}",
                    dir.join("core.toml").display()
                ));
                text = t;
            }
            Some(Err(e)) => crate::log(&format!(
                "core: can't read pattern override: {e}; using the built-in patterns"
            )),
        }
    }
    let file = match PatternFile::parse(&text) {
        Ok(f) => f,
        Err(e) if text != PATTERNS => {
            crate::log(&format!(
                "core: bad pattern override ({e}); using the built-in patterns"
            ));
            match PatternFile::parse(PATTERNS) {
                Ok(f) => f,
                Err(_) => return BTreeMap::new(),
            }
        }
        Err(e) => {
            crate::log(&format!("core: bad built-in patterns: {e}"));
            return BTreeMap::new();
        }
    };
    let mut out = BTreeMap::new();
    for def in &file.patterns {
        match host::resolve_pattern(image, def, build) {
            Ok(r) => {
                crate::log(&format!("core: pattern {} at rva {:#x}", def.name, r.rva));
                out.insert(def.name.clone(), r.rva);
            }
            Err(e) => crate::log(&format!("core: pattern {}: {e}", def.name)),
        }
    }
    out
}

/// The resolved core patterns and the exe's base, published at startup.
static CORE: OnceLock<(BTreeMap<String, u32>, usize)> = OnceLock::new();

/// Publishes the resolved core patterns before the mods load, so mods can
/// use the runtime's addresses ([`address`], [`crate::savehook::party`],
/// [`crate::savehook::party_inventory`]) in `on_load`. Only the first call
/// counts.
pub fn publish(patterns: &BTreeMap<String, u32>, base: usize) {
    let _ = CORE.set((patterns.clone(), base));
}

/// Address of the core pattern `name`; `None` before [`publish`], in safe
/// mode, or when the pattern missed.
pub fn address(name: &str) -> Option<usize> {
    let (patterns, base) = CORE.get()?;
    patterns.get(name).map(|&rva| base + rva as usize)
}

/// The core patterns as resolved at startup (empty before [`publish`]).
pub fn patterns() -> Option<&'static (BTreeMap<String, u32>, usize)> {
    CORE.get()
}

/// The core hook set; never dropped (dropping would take the hooks out).
static HOOKS: Mutex<Option<HookSet>> = Mutex::new(None);

/// Registers the save and data-patch hooks and enables them.
pub fn install(
    patterns: &BTreeMap<String, u32>,
    base: usize,
    patches: crate::datapatch::PatchSet,
    log_defs: bool,
) {
    let mut hooks = HookSet::new("core");
    crate::savehook::install(&mut hooks, patterns, base);
    crate::datapatch::install(&mut hooks, patterns, base, patches, log_defs);
    crate::itemmap::install(&mut hooks, patterns, base);
    crate::hud::install(patterns, base);
    crate::overlay::layer::install(&mut hooks, patterns, base);
    match hooks.enable() {
        Ok(()) => crate::log("core hooks installed"),
        Err(e) => crate::log(&format!(
            "core hooks: enabling failed: {e}; saves and data patches are off"
        )),
    }
    *HOOKS.lock().unwrap_or_else(|e| e.into_inner()) = Some(hooks);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_patterns_parse() {
        let f = PatternFile::parse(PATTERNS).unwrap();
        let names: Vec<&str> = f.patterns.iter().map(|p| p.name.as_str()).collect();
        for n in [
            "savegame_write",
            "game_load_from_slot",
            "game_load_call_1",
            "game_load_call_2",
            "save_delete_file",
            "party_init_from_setup",
            "g_party",
            "g_party_inventory",
            "hero_recalc_stats",
            "on_monster_killed",
            "pay_skill_cost",
            "melee_attack",
            "ranged_attack",
            "attack_result",
            "can_cast_skill",
            "deftable_parse",
            "get_def",
            "g_gui_layout",
            "g_game_state",
            "g_hud_mode",
            "g_menu_state",
            "g_interaction_mode",
            "ui_layers_draw",
            "g_cursor_cvar",
            "g_cvars",
        ] {
            assert!(names.contains(&n), "{n} missing");
        }
        assert!(f.patterns.iter().all(|p| !p.optional));
    }

    /// With `UNDERKEEP_DIR` set, every core pattern resolves on the local exe.
    #[test]
    fn resolves_on_local_exe() {
        let Ok(dir) = std::env::var("UNDERKEEP_DIR") else {
            eprintln!("UNDERKEEP_DIR not set; skipped");
            return;
        };
        let bytes = std::fs::read(Path::new(&dir).join("underkeep.exe")).unwrap();
        let mapped = crate::pe::map_file(&bytes).unwrap();
        let image = Image::new(&mapped).unwrap();
        let f = PatternFile::parse(PATTERNS).unwrap();
        let is_108 = crate::build::detect_from_file(&Path::new(&dir).join("underkeep.exe"))
            .is_ok_and(|b| {
                b.sha256_hex() == "9b60a3480240d3a99e70be737717e77f42c87aeb588dbd1ccf33d948aa8b836d"
            });
        for def in &f.patterns {
            let r = host::resolve_pattern(&image, def, None)
                .unwrap_or_else(|e| panic!("{}: {e}", def.name));
            // Addresses on 1.0.8 (from tools/pattern-diff.py; RecalcStats checked in Ghidra).
            let want = match def.name.as_str() {
                "g_party_inventory" => Some(0x443450),
                "hero_recalc_stats" => Some(0x17c710),
                "on_monster_killed" => Some(0x138350),
                "pay_skill_cost" => Some(0x186550),
                "melee_attack" => Some(0x130e30),
                "ranged_attack" => Some(0x1346b0),
                "attack_result" => Some(0x1293c0),
                "get_def" => Some(0x104170),
                "can_cast_skill" => Some(0x182bd0),
                "game_load_from_slot" => Some(0x1613a0),
                "game_load_call_1" => Some(0xd8b56),
                "game_load_call_2" => Some(0xd8b14),
                _ => None,
            };
            if let (true, Some(w)) = (is_108, want) {
                assert_eq!(r.rva, w, "{}", def.name);
            }
        }
    }

    /// With game_load_from_slot's first bytes overwritten by another mod's
    /// jump, it and its two calls still resolve (through a call).
    #[test]
    fn load_resolves_with_a_hooked_head() {
        let Ok(dir) = std::env::var("UNDERKEEP_DIR") else {
            eprintln!("UNDERKEEP_DIR not set; skipped");
            return;
        };
        let bytes = std::fs::read(Path::new(&dir).join("underkeep.exe")).unwrap();
        let mut mapped = crate::pe::map_file(&bytes).unwrap();
        let f = PatternFile::parse(PATTERNS).unwrap();
        let def = |n: &str| f.patterns.iter().find(|p| p.name == n).unwrap();
        let head = {
            let image = Image::new(&mapped).unwrap();
            host::resolve_pattern(&image, def("game_load_from_slot"), None)
                .unwrap()
                .rva as usize
        };
        mapped[head..head + 5].copy_from_slice(&[0xE9, 0x11, 0x22, 0x33, 0x04]);
        let image = Image::new(&mapped).unwrap();
        let r = host::resolve_pattern(&image, def("game_load_from_slot"), None).unwrap();
        assert_eq!(r.rva as usize, head);
        assert_eq!(r.candidate, 1);
        for n in ["game_load_call_1", "game_load_call_2"] {
            host::resolve_pattern(&image, def(n), None).unwrap();
        }
    }
}
