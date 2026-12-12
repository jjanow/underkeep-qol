//! `blood-lance`: balance options for the Blood Mage's Blood Lance (PLAN
//! section 9, backlog.md), each off by default.
//!
//! Blood Lance (`skill_blood_lance`) is a `damage` skill: its `on_cast`
//! script only queues the projectile visual; the damage is dealt inside the
//! cast (`Hero::UseSkill`), to the target `Hero::FindTarget` returns (the
//! combat target, on the party's row or column, at most 4 tiles away for a
//! ranged skill), each hit through `Hero::SkillDamageTarget`.
//!
//! - `area_damage`: a data patch, `damage_area = 1`. In the cast that makes
//!   the hit go to every live monster on the target's tile (the target
//!   first) and to the breakable objects on that tile, each with its own
//!   damage and status roll, as for Bloodfall. Only that tile, not its
//!   neighbours. The projectile visual is unchanged.
//! - `pierce`: code. A detour of the cast notes Blood Lance's target tile
//!   before the game's cast runs (FindTarget only reads), then, after it,
//!   walks on from that tile, away from the party, up to the skill's reach
//!   (4 tiles from the party, or 1 for a melee skill), stopping at a tile
//!   with no map cell or one that blocks sight (the game's own per-tile
//!   check from the monsters' line of sight: walls, closed doors,
//!   view-blocking objects). On each tile it hits the first live monster
//!   (all of them with `damage_area` on, matching how the target's tile is
//!   hit), with the game's SkillDamageTarget and the cast's own skill
//!   instance, def and Zeal value, as the cast does. All targets are
//!   collected before any is hit, as the game does for an area. Breakable
//!   objects on pierced tiles are not hit.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use uk_qol_runtime::guard;
use uk_qol_runtime::host::{LoadCtx, Mod};
use uk_qol_runtime::patchtext::PatchText;

const ID: &str = "blood-lance";
const AREA: &str = "area_damage";
const PIERCE: &str = "pierce";
const SKILL: &str = "skill_blood_lance";

// Hero (1.0.7).
const HERO_ZEAL: usize = 0x108; // i32, the cast's last SkillDamageTarget argument
const HERO_EQUIP: usize = 0x210; // 11 Item*
const EQUIP_SLOTS: i32 = 11;
const HERO_SKILL_COUNT: usize = 0x278; // i32
const HERO_SKILLS: usize = 0x280; // entries of 0x18 bytes, SkillDef* first
const SKILL_ENTRY_SIZE: usize = 0x18;
const HERO_CAST_SKILL: usize = 0x288; // u64 skill ref of the skill being cast
// Item with a skill: its instance at +0xd8, "has a skill" at +0x5a0.
const ITEM_SKILL: usize = 0xd8;
const ITEM_HAS_SKILL: usize = 0x5a0;

// SkillDef.
const DEF_NAME: usize = 0x08; // char*
const DEF_NAME_LEN: usize = 0x10; // i32
const DEF_TYPE: usize = 0x20; // i32, 4 = damage
const DEF_TYPE_DAMAGE: i32 = 4;
const DEF_AREA: usize = 0x68; // u8 damage_area
const DEF_RANGED: usize = 0x5b1; // u8 is_ranged

// Monster pool (World+0x140 page count, +0x148 page pointers).
const WORLD_PAGES_COUNT: usize = 0x140;
const WORLD_PAGES: usize = 0x148;
const PAGE_SLOTS: usize = 32;
const PAGE_FIRST: usize = 0x20;
const MONSTER_SIZE: usize = 0x3c0;
const PAGE_LIVE: usize = 0x7820; // i32
// Monster fields, as the game's group lookup (0x140186e90) checks them.
const MON_ENTITY: usize = 0x08; // Entity*: +0x30 u8 gone, +0x34 x, +0x38 y
const MON_FLAG_18: usize = 0x18; // u8, must be 0
const MON_HP: usize = 0xd0; // i32 > 0
const MON_STATE_D8: usize = 0xd8; // i32 != 2
const MON_STATE_F4: usize = 0xf4; // i32 != 1
const ENT_GONE: usize = 0x30;
const ENT_X: usize = 0x34;
const ENT_Y: usize = 0x38;

/// The `area_damage` data patch: Blood Lance's `damage_area` 0 -> 1.
fn area_patch() -> PatchText {
    let path = format!("skills[name={SKILL}].damage_area");
    let mut p = PatchText::new("def/def_skill.txt");
    p.expect(&path, 0).set(&path, 1);
    p
}

fn flag(settings: &toml::Table, key: &str) -> bool {
    settings
        .get(key)
        .and_then(toml::Value::as_bool)
        .unwrap_or(false)
}

// ---------------------------------------------------------------------------
// Line and targets (plain helpers, tested on fake buffers)

/// The tiles behind `target` on the line from `party`, out to `reach`
/// tiles from the party, nearest first. Empty unless the two share a row or
/// column and differ.
fn line_behind(party: (i32, i32), target: (i32, i32), reach: i32) -> Vec<(i32, i32)> {
    let (dx, dy) = (target.0 - party.0, target.1 - party.1);
    if (dx != 0) == (dy != 0) {
        return Vec::new(); // same tile, or not on a straight line
    }
    let dist = dx.abs() + dy.abs();
    let step = (dx.signum(), dy.signum());
    (1..=reach - dist)
        .map(|k| (target.0 + step.0 * k, target.1 + step.1 * k))
        .collect()
}

/// # Safety
/// `p + off` must be readable.
unsafe fn rd<T: Copy>(p: usize, off: usize) -> T {
    // SAFETY: forwarded.
    unsafe { std::ptr::read_unaligned((p + off) as *const T) }
}

/// Whether skill def `def` is Blood Lance (by name).
///
/// # Safety
/// `def` must be 0 or point to a live skill def.
unsafe fn is_blood_lance(def: usize) -> bool {
    if def == 0 {
        return false;
    }
    // SAFETY: forwarded; the name is `len` bytes at `name`.
    unsafe {
        let name: usize = rd(def, DEF_NAME);
        let len: i32 = rd(def, DEF_NAME_LEN);
        name != 0
            && len as usize == SKILL.len()
            && std::slice::from_raw_parts(name as *const u8, SKILL.len()) == SKILL.as_bytes()
    }
}

/// The skill instance and def of the skill hero `h` is casting (its ref
/// at +0x288), resolved as the cast does.
///
/// # Safety
/// `h` must point to a live Hero.
unsafe fn cast_skill(h: usize) -> Option<(usize, usize)> {
    // SAFETY: forwarded; indexes are checked against the game's counts.
    unsafe {
        let r: u64 = rd(h, HERO_CAST_SKILL);
        let i = r as u32 as i32;
        let inst = if i >= 0 && i < rd::<i32>(h, HERO_SKILL_COUNT) {
            let list: usize = rd(h, HERO_SKILLS);
            if list == 0 {
                return None;
            }
            list + i as usize * SKILL_ENTRY_SIZE
        } else {
            let slot = (r >> 32) as u32 as i32;
            if !(0..EQUIP_SLOTS).contains(&slot) {
                return None;
            }
            let item: usize = rd(h, HERO_EQUIP + slot as usize * 8);
            if item == 0 || rd::<i32>(item, ITEM_HAS_SKILL) == 0 {
                return None;
            }
            item + ITEM_SKILL
        };
        let def: usize = rd(inst, 0);
        (def != 0).then_some((inst, def))
    }
}

/// A monster's tile.
///
/// # Safety
/// `m` must point to a live monster.
unsafe fn monster_tile(m: usize) -> Option<(i32, i32)> {
    // SAFETY: forwarded.
    unsafe {
        let e: usize = rd(m, MON_ENTITY);
        (e != 0).then(|| (rd(e, ENT_X), rd(e, ENT_Y)))
    }
}

/// Whether monster `m` can be hit, by the game's group-lookup checks.
///
/// # Safety
/// `m` must point to a live monster.
unsafe fn hittable(m: usize) -> bool {
    // SAFETY: forwarded.
    unsafe {
        let e: usize = rd(m, MON_ENTITY);
        e != 0
            && rd::<u8>(e, ENT_GONE) == 0
            && rd::<i32>(m, MON_HP) > 0
            && rd::<u8>(m, MON_FLAG_18) == 0
            && rd::<i32>(m, MON_STATE_D8) != 2
            && rd::<i32>(m, MON_STATE_F4) != 1
    }
}

/// Every monster in the level's pool, in pool order.
///
/// # Safety
/// `world` must be 0 or point to the live World.
unsafe fn monsters(world: usize) -> Vec<usize> {
    let mut out = Vec::new();
    if world == 0 {
        return out;
    }
    // SAFETY: forwarded; the page count bounds the page array.
    unsafe {
        let n: i32 = rd(world, WORLD_PAGES_COUNT);
        let pages: usize = rd(world, WORLD_PAGES);
        if pages == 0 {
            return out;
        }
        for p in 0..n.max(0) as usize {
            let page: usize = rd(pages, p * 8);
            if page == 0 || rd::<i32>(page, PAGE_LIVE) == 0 {
                continue;
            }
            for s in 0..PAGE_SLOTS {
                if rd::<u8>(page, s) != 0 {
                    out.push(page + PAGE_FIRST + s * MONSTER_SIZE);
                }
            }
        }
    }
    out
}

/// The monsters to pierce: on each tile of `tiles` in order, until
/// `open` says a tile stops the lance, the first hittable monster, or all
/// of them with `area`.
///
/// # Safety
/// Every pointer in `pool` must point to a live monster.
unsafe fn pierce_targets(
    pool: &[usize],
    tiles: &[(i32, i32)],
    area: bool,
    mut open: impl FnMut((i32, i32)) -> bool,
) -> Vec<usize> {
    let mut out = Vec::new();
    for &t in tiles {
        if !open(t) {
            break;
        }
        // SAFETY: forwarded.
        let on_tile = pool
            .iter()
            .copied()
            .filter(|&m| unsafe { monster_tile(m) == Some(t) && hittable(m) });
        if area {
            out.extend(on_tile);
        } else {
            out.extend(on_tile.take(1));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Game hooks

type UseSkillFn = unsafe extern "system" fn(usize, i32, usize);
type FindTargetFn = unsafe extern "system" fn(usize, i32) -> usize;
type DamageFn = unsafe extern "system" fn(usize, usize, usize, usize, usize, usize, i32) -> usize;
type CellFn = unsafe extern "system" fn(u64) -> usize;
type BlocksFn = unsafe extern "system" fn(u64) -> u64;

static ON: AtomicBool = AtomicBool::new(false);
static ORIG_USE: AtomicUsize = AtomicUsize::new(0);
static FIND: AtomicUsize = AtomicUsize::new(0);
static DAMAGE: AtomicUsize = AtomicUsize::new(0);
static CELL: AtomicUsize = AtomicUsize::new(0);
static BLOCKS: AtomicUsize = AtomicUsize::new(0);
static WORLD: AtomicUsize = AtomicUsize::new(0);
static PARTY: AtomicUsize = AtomicUsize::new(0);

fn xy(t: (i32, i32)) -> u64 {
    u64::from(t.0 as u32) | (u64::from(t.1 as u32) << 32)
}

/// What a Blood Lance cast needs for the pierce, read before the cast.
#[derive(Debug, Clone, Copy)]
struct Cast {
    inst: usize,
    def: usize,
    zeal: i32,
    target: (i32, i32),
    reach: i32,
}

/// The [`Cast`] of hero `h`, if it is casting Blood Lance at a target.
///
/// # Safety
/// `h` must point to a live Hero; the statics must be resolved.
unsafe fn before_cast(h: usize) -> Option<Cast> {
    // SAFETY: forwarded.
    unsafe {
        let (inst, def) = cast_skill(h)?;
        if !is_blood_lance(def) || rd::<i32>(def, DEF_TYPE) != DEF_TYPE_DAMAGE {
            return None;
        }
        let reach = if rd::<u8>(def, DEF_RANGED) != 0 { 4 } else { 1 };
        let find: FindTargetFn = std::mem::transmute(FIND.load(Ordering::Relaxed));
        let target = find(h, reach);
        if target == 0 {
            return None;
        }
        Some(Cast {
            inst,
            def,
            zeal: rd(h, HERO_ZEAL),
            target: monster_tile(target)?,
            reach,
        })
    }
}

/// After the cast: hits the monsters behind the target.
///
/// # Safety
/// As [`before_cast`], with its result.
unsafe fn pierce(h: usize, c: Cast) {
    let Cast {
        inst,
        def,
        zeal,
        target,
        reach,
    } = c;
    // SAFETY: the resolved game functions and statics; pointers from the
    // game's own pool.
    unsafe {
        let party = PARTY.load(Ordering::Relaxed);
        let tiles = line_behind((rd(party, 0), rd(party, 4)), target, reach);
        if tiles.is_empty() {
            return;
        }
        let cell: CellFn = std::mem::transmute(CELL.load(Ordering::Relaxed));
        let blocks: BlocksFn = std::mem::transmute(BLOCKS.load(Ordering::Relaxed));
        let world: usize = rd(WORLD.load(Ordering::Relaxed), 0);
        let pool = monsters(world);
        let area = rd::<u8>(def, DEF_AREA) != 0;
        let hits = pierce_targets(&pool, &tiles, area, |t| {
            cell(xy(t)) != 0 && blocks(xy(t)) as u8 == 0
        });
        let damage: DamageFn = std::mem::transmute(DAMAGE.load(Ordering::Relaxed));
        for &m in &hits {
            // An earlier hit (a death effect) may have finished it.
            if hittable(m) {
                damage(h, m, 0, 0, inst, def, zeal);
            }
        }
        if !hits.is_empty() {
            uk_qol_runtime::log(&format!(
                "{ID}: pierced {} more enemies behind {target:?}",
                hits.len()
            ));
        }
    }
}

/// `Hero::UseSkill(Hero*, int, ctx*)`.
unsafe extern "system" fn use_skill(h: usize, index: i32, ctx: usize) {
    // SAFETY: set before the hook was enabled.
    let orig: UseSkillFn = unsafe { std::mem::transmute(ORIG_USE.load(Ordering::Relaxed)) };
    let plan = if ON.load(Ordering::Relaxed) {
        // SAFETY: the game passes a live Hero.
        guard::call(ID, || unsafe { before_cast(h) }).flatten()
    } else {
        None
    };
    // SAFETY: the original with the game's arguments.
    unsafe { orig(h, index, ctx) };
    if let Some(c) = plan {
        // SAFETY: the same hero and skill, right after its cast.
        let _ = guard::call(ID, || unsafe { pierce(h, c) });
    }
}

// ---------------------------------------------------------------------------
// The mod

pub struct BloodLance;

impl Mod for BloodLance {
    fn id(&self) -> &'static str {
        ID
    }

    fn manifest(&self) -> &'static str {
        include_str!("../mod.toml")
    }

    fn patterns(&self) -> &'static str {
        include_str!("../patterns.toml")
    }

    fn settings_patches(&self, settings: &toml::Table) -> Vec<(String, String)> {
        if flag(settings, AREA) {
            vec![("blood_lance_area.toml".into(), area_patch().text())]
        } else {
            Vec::new()
        }
    }

    fn on_load(&mut self, cx: &mut LoadCtx) -> Result<(), String> {
        let at = |name: &str| {
            cx.patterns
                .get(name)
                .map(|&rva| cx.base + rva as usize)
                .ok_or_else(|| format!("pattern {name} not resolved"))
        };
        let use_skill_at = at("use_skill")?;
        FIND.store(at("find_target")?, Ordering::Relaxed);
        DAMAGE.store(at("skill_damage_target")?, Ordering::Relaxed);
        CELL.store(at("map_cell")?, Ordering::Relaxed);
        BLOCKS.store(at("tile_blocks_sight")?, Ordering::Relaxed);
        WORLD.store(at("g_world")?, Ordering::Relaxed);
        PARTY.store(at("party_pos")?, Ordering::Relaxed);
        ON.store(flag(cx.settings, PIERCE), Ordering::Relaxed);
        // SAFETY: the target is the start of Hero::UseSkill (verified
        // pattern); the detour has its signature and ABI. The trampoline is
        // stored before the host enables the hook.
        unsafe {
            ORIG_USE.store(
                cx.hooks
                    .detour(use_skill_at, use_skill as UseSkillFn as usize)
                    .map_err(|e| e.to_string())?,
                Ordering::Relaxed,
            );
        }
        Ok(())
    }

    fn on_settings(&mut self, settings: &toml::Table) {
        ON.store(flag(settings, PIERCE), Ordering::Relaxed);
    }
}

/// Constructor passed to `uk_qol_runtime::start`.
pub fn new() -> Box<dyn Mod> {
    Box::new(BloodLance)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uk_qol_runtime::host::{Manifest, PatternFile};
    use uk_qol_runtime::patchtext;

    #[test]
    fn manifest_off_by_default() {
        let m = new();
        let manifest = Manifest::parse(m.manifest()).unwrap();
        assert_eq!(manifest.id, m.id());
        assert!(!manifest.enabled, "a balance change stays off by default");
        let d = manifest.defaults();
        assert_eq!(manifest.settings.len(), 2);
        assert!(!flag(&d, AREA) && !flag(&d, PIERCE));
        assert!(m.settings_patches(&d).is_empty());
        let pats = PatternFile::parse(m.patterns()).unwrap();
        assert_eq!(pats.patterns.len(), 7);
    }

    #[test]
    fn area_patch_applies_to_the_install() {
        let mut s = toml::Table::new();
        s.insert(AREA.into(), toml::Value::Boolean(true));
        let patches = new().settings_patches(&s);
        assert_eq!(patches.len(), 1);
        let Some(docs) = patchtext::on_install(&patches) else {
            return; // UNDERKEEP_DIR not set
        };
        let (_, doc) = &docs[0];
        let path = format!("skills[name={SKILL}].damage_area");
        patchtext::assert_value(doc, &path, Some(1.into()));
        // The rest of the skill is the game's.
        patchtext::assert_value(
            doc,
            &format!("skills[name={SKILL}].is_ranged"),
            Some(1.into()),
        );
    }

    #[test]
    fn the_line_behind_the_target() {
        // Target 1 east of the party, reach 4: three tiles east of it.
        assert_eq!(line_behind((5, 5), (6, 5), 4), [(7, 5), (8, 5), (9, 5)]);
        // North (y down), 2 away: two more.
        assert_eq!(line_behind((5, 5), (5, 3), 4), [(5, 2), (5, 1)]);
        // At the end of the reach, or beyond it: nothing.
        assert!(line_behind((5, 5), (1, 5), 4).is_empty());
        assert!(line_behind((5, 5), (5, 6), 1).is_empty());
        // Same tile or a diagonal: nothing.
        assert!(line_behind((5, 5), (5, 5), 4).is_empty());
        assert!(line_behind((5, 5), (6, 6), 4).is_empty());
        assert_eq!(xy((-1, 2)), 0x0000_0002_ffff_ffff);
    }

    /// A fake level with one monster page.
    struct Level {
        world: Vec<u8>,
        pages: [usize; 1],
        page: Vec<u8>,
        ents: Vec<[u8; 0x40]>,
    }

    impl Level {
        fn new() -> Box<Level> {
            let mut l = Box::new(Level {
                world: vec![0; 0x150],
                pages: [0],
                page: vec![0; PAGE_LIVE + 4],
                ents: vec![[0; 0x40]; PAGE_SLOTS],
            });
            l.pages[0] = l.page.as_ptr() as usize;
            let pages = l.pages.as_ptr() as usize;
            l.world[WORLD_PAGES_COUNT..WORLD_PAGES_COUNT + 4].copy_from_slice(&1i32.to_le_bytes());
            l.world[WORLD_PAGES..WORLD_PAGES + 8].copy_from_slice(&pages.to_le_bytes());
            l
        }

        /// Puts a live monster in slot `s` at tile `t`; returns its address.
        fn add(&mut self, s: usize, t: (i32, i32)) -> usize {
            self.page[s] = 1;
            let live = i32::from_le_bytes(self.page[PAGE_LIVE..PAGE_LIVE + 4].try_into().unwrap());
            self.page[PAGE_LIVE..PAGE_LIVE + 4].copy_from_slice(&(live + 1).to_le_bytes());
            let e = &mut self.ents[s];
            e[ENT_X..ENT_X + 4].copy_from_slice(&t.0.to_le_bytes());
            e[ENT_Y..ENT_Y + 4].copy_from_slice(&t.1.to_le_bytes());
            let ent = e.as_ptr() as usize;
            let m = PAGE_FIRST + s * MONSTER_SIZE;
            self.page[m + MON_ENTITY..m + MON_ENTITY + 8].copy_from_slice(&ent.to_le_bytes());
            self.page[m + MON_HP..m + MON_HP + 4].copy_from_slice(&10i32.to_le_bytes());
            self.page.as_ptr() as usize + m
        }

        fn set_i32(&mut self, m: usize, off: usize, v: i32) {
            let o = m - self.page.as_ptr() as usize + off;
            self.page[o..o + 4].copy_from_slice(&v.to_le_bytes());
        }
    }

    #[test]
    fn pierce_picks_monsters_on_open_tiles() {
        let mut l = Level::new();
        let target = l.add(0, (6, 5));
        let a1 = l.add(1, (7, 5));
        let a2 = l.add(2, (7, 5));
        let dead = l.add(3, (8, 5));
        l.set_i32(dead, MON_HP, 0);
        let b = l.add(4, (8, 5));
        let gone = l.add(5, (9, 5));
        l.set_i32(gone, MON_STATE_D8, 2);
        let aside = l.add(6, (7, 6));
        // SAFETY: the fake level.
        unsafe {
            let pool = monsters(l.world.as_ptr() as usize);
            assert_eq!(pool, [target, a1, a2, dead, b, gone, aside]);
            assert!(hittable(a1) && !hittable(dead) && !hittable(gone));
            assert_eq!(monster_tile(b), Some((8, 5)));
            let tiles = line_behind((5, 5), (6, 5), 4);
            // One per tile; the dead and the not-hittable are skipped.
            assert_eq!(pierce_targets(&pool, &tiles, false, |_| true), [a1, b]);
            // All on each tile with area damage.
            assert_eq!(pierce_targets(&pool, &tiles, true, |_| true), [a1, a2, b]);
            // A wall on (8, 5) stops it there.
            let open = |t: (i32, i32)| t != (8, 5);
            assert_eq!(pierce_targets(&pool, &tiles, true, open), [a1, a2]);
            assert!(monsters(0).is_empty());
        }
    }

    #[test]
    fn finds_the_cast_skill() {
        let name = SKILL.as_bytes();
        let mut def = [0u8; DEF_RANGED + 1];
        def[DEF_NAME..DEF_NAME + 8].copy_from_slice(&(name.as_ptr() as usize).to_le_bytes());
        def[DEF_NAME_LEN..DEF_NAME_LEN + 4].copy_from_slice(&(name.len() as i32).to_le_bytes());
        let other = b"skill_bloodfall";
        let mut def2 = def;
        def2[DEF_NAME..DEF_NAME + 8].copy_from_slice(&(other.as_ptr() as usize).to_le_bytes());
        def2[DEF_NAME_LEN..DEF_NAME_LEN + 4].copy_from_slice(&(other.len() as i32).to_le_bytes());
        let mut list = [0u8; 2 * SKILL_ENTRY_SIZE];
        list[0..8].copy_from_slice(&(def2.as_ptr() as usize).to_le_bytes());
        list[SKILL_ENTRY_SIZE..SKILL_ENTRY_SIZE + 8]
            .copy_from_slice(&(def.as_ptr() as usize).to_le_bytes());
        let mut hero = [0u8; 0x300];
        hero[HERO_SKILL_COUNT..HERO_SKILL_COUNT + 4].copy_from_slice(&2i32.to_le_bytes());
        hero[HERO_SKILLS..HERO_SKILLS + 8].copy_from_slice(&(list.as_ptr() as usize).to_le_bytes());
        hero[HERO_CAST_SKILL..HERO_CAST_SKILL + 8].copy_from_slice(&1u64.to_le_bytes());
        let h = hero.as_ptr() as usize;
        // SAFETY: fake buffers big enough for every read.
        unsafe {
            let (inst, d) = cast_skill(h).unwrap();
            assert_eq!(inst, list.as_ptr() as usize + SKILL_ENTRY_SIZE);
            assert_eq!(d, def.as_ptr() as usize);
            assert!(is_blood_lance(d));
            assert!(!is_blood_lance(def2.as_ptr() as usize));
            assert!(!is_blood_lance(0));
        }
        // No skill: index out of range and slot -1.
        hero[HERO_CAST_SKILL..HERO_CAST_SKILL + 8].copy_from_slice(&u64::MAX.to_le_bytes());
        // SAFETY: as above.
        assert_eq!(unsafe { cast_skill(hero.as_ptr() as usize) }, None);
    }

    /// Resolves every pattern against the installed 1.0.7 exe (skipped when
    /// it isn't there) and checks the addresses.
    #[test]
    fn patterns_resolve_on_installed_game() {
        use std::collections::BTreeMap;
        use uk_qol_runtime::host::resolve_pattern;
        use uk_qol_runtime::pattern::Image;
        let Some(home) = std::env::var_os("HOME") else {
            return;
        };
        let exe = std::path::PathBuf::from(home)
            .join(".local/share/Steam/steamapps/common/Underkeep/underkeep.exe");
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
        let expected: BTreeMap<&str, u32> = [
            ("use_skill", 0x184e10),
            ("find_target", 0x186c80),
            ("skill_damage_target", 0x186220),
            ("map_cell", 0x1a6a60),
            ("tile_blocks_sight", 0x1255f0),
            ("g_world", 0x440690),
            ("party_pos", 0x441728),
        ]
        .into_iter()
        .collect();
        let pats = PatternFile::parse(include_str!("../patterns.toml")).unwrap();
        for p in &pats.patterns {
            let r = resolve_pattern(&img, p, Some(&build))
                .unwrap_or_else(|e| panic!("{}: {e}", p.name));
            assert_eq!(Some(&r.rva), expected.get(p.name.as_str()), "{}", p.name);
        }
    }
}
