//! `minimap-notes`: shows the flags of the player's own map notes on the
//! minimap (README, "Mod designs").
//!
//! The game's rules (1.0.7): the full map draws each of the current level's
//! notes as a flag sprite (`mtile_symbol_default`) with its text; the
//! minimap draws only its automatic icons. The minimap's contents are drawn
//! by one function (`minimap_contents_call` in `patterns.toml`) from a
//! 17 x 11 tile buffer centred on the party (column 8, row 5), which it
//! fills every frame: a tile's second flag word has bit 0x10 set when the
//! tile is hidden (not explored, or Automapping set to 2, "disabled"). It
//! draws the icons of visible tiles within 7 columns and 4 rows of the
//! party, at `rect centre + scroll - tile / 2 + offset * tile` (the scroll
//! offsets slide the map while the party walks), and last the party arrow,
//! inside the minimap's clip rect.
//!
//! The mod hooks two calls: the frame's call of the contents (to see the
//! minimap state and its rect), and the contents' call that draws the
//! arrow. Before the arrow, it draws the flag of every note in that window
//! whose tile the game shows, with the same draw call, transform, scale and
//! color as an icon, so the flags scroll, clip and hide in fog like the
//! icons, under the arrow and the minimap's frame. Notes on hidden tiles
//! are left out, as the minimap's own icons are (the full map shows notes
//! everywhere).
//!
//! Nothing is written to the game's state or to saves.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use uk_qol_runtime::game;
use uk_qol_runtime::guard;
use uk_qol_runtime::host::{LoadCtx, Mod};

const ID: &str = "minimap-notes";

// Game structures (1.0.7).
/// Minimap state: f32 x, y scroll offsets (GUI units).
const MAP_SCROLL: usize = 0x14;
/// Minimap state: the tile buffer's length (i32) and entries.
const MAP_TILE_COUNT: usize = 0x20;
const MAP_TILES: usize = 0x28;
const TILE_SIZE: usize = 0x28;
/// Tile: the flag word whose bit [`TILE_HIDDEN`] hides the tile's icon.
const TILE_FOG: usize = 0x04;
const TILE_HIDDEN: u32 = 0x10;
/// The buffer: 17 columns, 11 rows, the party at column 8, row 5.
const COLS: i32 = 17;
const ROWS: i32 = 11;
const PARTY_COL: i32 = 8;
const PARTY_ROW: i32 = 5;
/// The icons are drawn up to this many tiles from the party.
const REACH_X: i32 = 7;
const REACH_Y: i32 = 4;
/// The notes: i32 count, then the array's pointer 8 bytes on.
const NOTES_ARRAY: usize = 0x08;
const NOTE_SIZE: usize = 0x28;
/// More than any level could hold; a bigger count is garbage.
const NOTES_MAX: i32 = 100_000;
/// Sprite table: 0x28 bytes a sprite, +0 the loaded Sprite*.
const SPRITE_ENTRY: usize = 0x28;
const SPRITE_MAX: i32 = 20_000;

/// `(m, rect)` while the game draws the minimap's contents (0 otherwise).
static CUR_MAP: AtomicUsize = AtomicUsize::new(0);
static CUR_RECT: AtomicUsize = AtomicUsize::new(0);

static ORIG_CONTENTS: AtomicUsize = AtomicUsize::new(0);
static ORIG_ARROW: AtomicUsize = AtomicUsize::new(0);

/// Resolved addresses, set in `on_load` before the hooks are enabled.
static PARTY_TILE: AtomicUsize = AtomicUsize::new(0);
static TILE_SIZE_F: AtomicUsize = AtomicUsize::new(0);
static NOTES: AtomicUsize = AtomicUsize::new(0);
static SPRITES: AtomicUsize = AtomicUsize::new(0);
static NOTE_SPRITE_ID: AtomicUsize = AtomicUsize::new(0);

/// The last counts logged: (notes, drawn, hidden, out of view).
static LAST_COUNTS: Mutex<(usize, usize, usize, usize)> = Mutex::new((0, 0, 0, 0));

type ContentsFn = unsafe extern "system" fn(usize, usize);
type DrawSpriteFn =
    unsafe extern "system" fn(usize, usize, *const f32, f32, *const f32, *const f32, f32);

/// Index in the tile buffer of the note at `note`, if it is within the
/// icons' reach of the party at `party`.
fn window_cell(note: (i32, i32), party: (i32, i32)) -> Option<usize> {
    let dx = note.0.checked_sub(party.0)?;
    let dy = note.1.checked_sub(party.1)?;
    if dx.abs() > REACH_X || dy.abs() > REACH_Y {
        return None;
    }
    Some(((dy + PARTY_ROW) * COLS + dx + PARTY_COL) as usize)
}

/// Where a minimap icon goes (its sprite's pivot) for the tile `d` tiles
/// from the party: the game's transform for its icons.
fn icon_pos(rect: [f32; 4], scroll: [f32; 2], tile: f32, d: (i32, i32)) -> [f32; 2] {
    [
        rect[2] * 0.5 + rect[0] + scroll[0] - tile * 0.5 + d.0 as f32 * tile,
        rect[3] * 0.5 + rect[1] + scroll[1] - tile * 0.5 + d.1 as f32 * tile,
    ]
}

/// The flag's Sprite*, if loaded.
///
/// # Safety
/// Game thread, with the resolved globals.
unsafe fn note_sprite() -> Option<usize> {
    // SAFETY: checked reads of the resolved globals.
    unsafe {
        let id = game::read::<i32>(NOTE_SPRITE_ID.load(Ordering::Relaxed))?;
        if !(0..SPRITE_MAX).contains(&id) {
            return None;
        }
        game::read::<usize>(SPRITES.load(Ordering::Relaxed) + id as usize * SPRITE_ENTRY)
            .filter(|&s| s != 0)
    }
}

/// Queues the flags of the notes the minimap shows on `batch`.
///
/// # Safety
/// Game thread, inside the minimap's contents (`m` and `rect` theirs).
unsafe fn draw_flags(batch: usize, m: usize, rect: usize, draw: DrawSpriteFn) {
    // SAFETY: checked reads of the game's globals and the minimap state.
    unsafe {
        let notes = NOTES.load(Ordering::Relaxed);
        let count = game::read::<i32>(notes).unwrap_or(0);
        if count <= 0 || count > NOTES_MAX {
            return;
        }
        let Some(array) = game::read::<usize>(notes + NOTES_ARRAY).filter(|&a| a != 0) else {
            return;
        };
        let Some(party) = game::read::<(i32, i32)>(PARTY_TILE.load(Ordering::Relaxed)) else {
            return;
        };
        let Some(tile) = game::read::<f32>(TILE_SIZE_F.load(Ordering::Relaxed)) else {
            return;
        };
        let Some(rect) = game::read::<[f32; 4]>(rect) else {
            return;
        };
        let Some(scroll) = game::read::<[f32; 2]>(m + MAP_SCROLL) else {
            return;
        };
        let tiles_len = game::read::<i32>(m + MAP_TILE_COUNT).unwrap_or(0);
        let Some(tiles) = game::read::<usize>(m + MAP_TILES).filter(|&t| t != 0) else {
            return;
        };
        if tiles_len < COLS * ROWS || batch == 0 || !tile.is_finite() {
            return;
        }
        let mut sprite = None;
        let (mut drawn, mut hidden, mut out) = (0, 0, 0);
        for i in 0..count as usize {
            let Some(pos) = game::read::<(i32, i32)>(array + i * NOTE_SIZE) else {
                break;
            };
            let Some(cell) = window_cell(pos, party) else {
                out += 1;
                continue;
            };
            let fog = game::read::<u32>(tiles + cell * TILE_SIZE + TILE_FOG).unwrap_or(TILE_HIDDEN);
            if fog & TILE_HIDDEN != 0 {
                hidden += 1;
                continue;
            }
            if sprite.is_none() {
                sprite = note_sprite();
            }
            let Some(s) = sprite else {
                break;
            };
            let p = icon_pos(rect, scroll, tile, (pos.0 - party.0, pos.1 - party.1));
            let scale = [1.0f32, 1.0];
            let rgba = [1.0f32, 1.0, 1.0, 1.0];
            draw(
                batch,
                s,
                p.as_ptr(),
                0.0,
                scale.as_ptr(),
                rgba.as_ptr(),
                0.0,
            );
            drawn += 1;
        }
        let counts = (count as usize, drawn, hidden, out);
        let mut last = LAST_COUNTS.lock().unwrap_or_else(|e| e.into_inner());
        if *last != counts {
            *last = counts;
            uk_qol_runtime::log(&format!(
                "{ID}: {} notes in the level: {drawn} on the minimap, {hidden} on hidden tiles, \
                 {out} out of its view{}",
                counts.0,
                if sprite.is_none() && drawn == 0 && hidden + out < counts.0 {
                    " (flag sprite not loaded)"
                } else {
                    ""
                }
            ));
        }
    }
}

/// The frame's call of the minimap's contents (see `patterns.toml`).
unsafe extern "system" fn minimap_contents(m: usize, rect: usize) {
    CUR_MAP.store(m, Ordering::Relaxed);
    CUR_RECT.store(rect, Ordering::Relaxed);
    // SAFETY: set before the hook was enabled; the game's arguments.
    unsafe {
        let orig: ContentsFn = std::mem::transmute(ORIG_CONTENTS.load(Ordering::Relaxed));
        orig(m, rect);
    }
    CUR_MAP.store(0, Ordering::Relaxed);
    CUR_RECT.store(0, Ordering::Relaxed);
}

/// The contents' call that draws the party arrow (see `patterns.toml`).
unsafe extern "system" fn minimap_arrow(
    batch: usize,
    sprite: usize,
    pos: *const f32,
    rotation: f32,
    scale: *const f32,
    rgba: *const f32,
    depth: f32,
) {
    // SAFETY: set before the hook was enabled.
    let draw: DrawSpriteFn = unsafe { std::mem::transmute(ORIG_ARROW.load(Ordering::Relaxed)) };
    let (m, rect) = (
        CUR_MAP.load(Ordering::Relaxed),
        CUR_RECT.load(Ordering::Relaxed),
    );
    if m != 0 && rect != 0 {
        // SAFETY: the game is drawing the minimap's contents, on its thread.
        guard::call(ID, || unsafe { draw_flags(batch, m, rect, draw) });
    }
    // SAFETY: the original call with the game's arguments.
    unsafe { draw(batch, sprite, pos, rotation, scale, rgba, depth) };
}

/// Target of the `call rel32` at `rva` in `bytes` (the mapped image).
fn call_target(bytes: &[u8], rva: u32) -> Option<u32> {
    let at = rva as usize;
    if bytes.get(at) != Some(&0xE8) {
        return None;
    }
    let rel = i32::from_le_bytes(bytes.get(at + 1..at + 5)?.try_into().ok()?);
    Some((rva as i64 + 5 + rel as i64) as u32)
}

/// Checks that both sites are calls and that the arrow's call lies in the
/// contents function the frame calls (within its first `CONTENTS_LEN`
/// bytes; it is 0x16dc long on 1.0.7).
fn check_sites(bytes: &[u8], contents_call: u32, arrow_call: u32) -> Result<(), String> {
    const CONTENTS_LEN: u32 = 0x2000;
    let contents = call_target(bytes, contents_call).ok_or_else(|| {
        format!("no call at the minimap's contents call (rva {contents_call:#x})")
    })?;
    call_target(bytes, arrow_call)
        .ok_or_else(|| format!("no call at the minimap's arrow (rva {arrow_call:#x})"))?;
    if !(contents < arrow_call && arrow_call < contents + CONTENTS_LEN) {
        return Err(format!(
            "the arrow's call (rva {arrow_call:#x}) isn't in the minimap's contents \
             (rva {contents:#x})"
        ));
    }
    Ok(())
}

// --- Mod --------------------------------------------------------------------

pub struct MinimapNotes;

impl Mod for MinimapNotes {
    fn id(&self) -> &'static str {
        ID
    }

    fn manifest(&self) -> &'static str {
        include_str!("../mod.toml")
    }

    fn patterns(&self) -> &'static str {
        include_str!("../patterns.toml")
    }

    fn on_load(&mut self, cx: &mut LoadCtx) -> Result<(), String> {
        let rva = |name: &str| {
            cx.patterns
                .get(name)
                .copied()
                .ok_or_else(|| format!("pattern {name} not resolved"))
        };
        let contents_call = rva("minimap_contents_call")?;
        let arrow_call = rva("minimap_arrow_call")?;
        check_sites(cx.image.bytes, contents_call, arrow_call)?;
        for (slot, name) in [
            (&PARTY_TILE, "party_tile"),
            (&TILE_SIZE_F, "tile_size"),
            (&NOTES, "map_notes"),
            (&SPRITES, "sprite_table"),
            (&NOTE_SPRITE_ID, "note_sprite_id"),
        ] {
            slot.store(cx.base + rva(name)? as usize, Ordering::Relaxed);
        }
        CUR_MAP.store(0, Ordering::Relaxed);
        CUR_RECT.store(0, Ordering::Relaxed);
        *LAST_COUNTS.lock().unwrap_or_else(|e| e.into_inner()) = (0, 0, 0, 0);
        // SAFETY: both sites are `call rel32` (checked above); the detours
        // have the callees' signatures and ABI. The original targets are
        // stored before the host enables the hooks.
        unsafe {
            ORIG_CONTENTS.store(
                cx.hooks
                    .call_site(
                        cx.base + contents_call as usize,
                        minimap_contents as ContentsFn as usize,
                    )
                    .map_err(|e| e.to_string())?,
                Ordering::Relaxed,
            );
            ORIG_ARROW.store(
                cx.hooks
                    .call_site(
                        cx.base + arrow_call as usize,
                        minimap_arrow as DrawSpriteFn as usize,
                    )
                    .map_err(|e| e.to_string())?,
                Ordering::Relaxed,
            );
        }
        Ok(())
    }
}

/// Constructor passed to `uk_qol_runtime::start`.
pub fn new() -> Box<dyn Mod> {
    Box::new(MinimapNotes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uk_qol_runtime::host::{Manifest, PatternFile};

    #[test]
    fn manifest_and_patterns_parse() {
        let m = new();
        let manifest = Manifest::parse(m.manifest()).unwrap();
        assert_eq!(manifest.id, m.id());
        assert!(manifest.enabled, "display only: on by default");
        assert!(manifest.settings.is_empty());
        let pats = PatternFile::parse(m.patterns()).unwrap();
        assert_eq!(pats.patterns.len(), 7);
        assert!(pats.patterns.iter().all(|p| !p.optional));
    }

    #[test]
    fn window_follows_the_icons_reach() {
        let party = (10, -20);
        // The party's own tile: column 8, row 5.
        assert_eq!(window_cell(party, party), Some(5 * 17 + 8));
        // The corners the icons reach.
        assert_eq!(window_cell((3, -24), party), Some(17 + 1));
        assert_eq!(window_cell((17, -16), party), Some(9 * 17 + 15));
        // One past them: not drawn, like the icons.
        assert_eq!(window_cell((2, -20), party), None);
        assert_eq!(window_cell((18, -20), party), None);
        assert_eq!(window_cell((10, -25), party), None);
        assert_eq!(window_cell((10, -15), party), None);
        // No overflow far away.
        assert_eq!(window_cell((i32::MIN, 0), (i32::MAX, 0)), None);
    }

    #[test]
    fn position_is_the_icons_transform() {
        let rect = [500.0, 10.0, 120.0, 80.0];
        let tile = 8.0;
        // The party's tile: the rect's centre, half a tile up and left.
        assert_eq!(icon_pos(rect, [0.0, 0.0], tile, (0, 0)), [556.0, 46.0]);
        // Two right, one up, scrolled by (3, -2).
        assert_eq!(icon_pos(rect, [3.0, -2.0], tile, (2, -1)), [575.0, 36.0]);
    }

    #[test]
    fn call_targets_and_site_check() {
        let mut img = vec![0u8; 0x100];
        // contents call at 0x10 -> 0x40; arrow call at 0x60 -> 0x90.
        img[0x10] = 0xE8;
        img[0x11..0x15].copy_from_slice(&(0x40i32 - 0x15).to_le_bytes());
        img[0x60] = 0xE8;
        img[0x61..0x65].copy_from_slice(&(0x90i32 - 0x65).to_le_bytes());
        assert_eq!(call_target(&img, 0x10), Some(0x40));
        assert_eq!(call_target(&img, 0x11), None);
        assert!(check_sites(&img, 0x10, 0x60).is_ok());
        // An arrow call before the contents function: refused.
        assert!(check_sites(&img, 0x60, 0x10).is_err());
        assert!(check_sites(&img, 0x10, 0x20).is_err());
    }

    /// With `UNDERKEEP_DIR` set (1.0.7): every pattern resolves to the
    /// addresses checked in Ghidra, and the two sites pass the load check.
    #[test]
    fn patterns_resolve_on_install() {
        use uk_qol_runtime::host::resolve_pattern;
        use uk_qol_runtime::pattern::Image;
        let Some(dir) = std::env::var_os("UNDERKEEP_DIR") else {
            return;
        };
        let exe = std::path::PathBuf::from(dir).join("underkeep.exe");
        let Ok(file) = std::fs::read(&exe) else {
            return;
        };
        let build = uk_qol_runtime::build::detect_from_file(&exe)
            .unwrap()
            .sha256_hex();
        if build != "97d0124cdc079fc206d439935941a959c75ae29fcad4482abe759ca7f1ddbc15" {
            return; // another game version
        }
        let mapped = uk_qol_runtime::pe::map_file(&file).unwrap();
        let img = Image::new(&mapped).unwrap();
        let pats = PatternFile::parse(new().patterns()).unwrap();
        let r: std::collections::BTreeMap<String, u32> = pats
            .patterns
            .iter()
            .map(|p| {
                let r = resolve_pattern(&img, p, Some(&build))
                    .unwrap_or_else(|e| panic!("{}: {e}", p.name));
                (p.name.clone(), r.rva)
            })
            .collect();
        for (name, want) in [
            ("minimap_contents_call", 0x214282),
            ("minimap_arrow_call", 0x213eb8),
            ("sprite_table", 0x37b540),
            ("party_tile", 0x441728),
            ("tile_size", 0x43ec78),
            ("map_notes", 0x441708),
            ("note_sprite_id", 0x37a1e0),
        ] {
            assert_eq!(r[name], want, "{name}");
        }
        assert_eq!(
            call_target(img.bytes, r["minimap_contents_call"]),
            Some(0x212830)
        );
        assert_eq!(
            call_target(img.bytes, r["minimap_arrow_call"]),
            Some(0x73a80)
        );
        check_sites(
            img.bytes,
            r["minimap_contents_call"],
            r["minimap_arrow_call"],
        )
        .unwrap();
    }
}
