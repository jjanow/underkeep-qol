//! `ranger-hunting`: beasts drop a Ham, by default only when a Ranger kills
//! them (backlog.md section 10, research.md "ranger-hunting"; findings in
//! `docs/plan/lanes/combat-data.md`).
//!
//! Two modes (the setting `mode`):
//!
//! - `ranger` (default), code: a callback on the shared `AttackResult`
//!   point notes who last landed an attack on which monster (its
//!   `attacker_name` String is a copy of the hero's name, so its byte
//!   pointer is the hero's; melee, ranged and skill damage pass there with
//!   the hero's name, a thrown item with its own name, so thrown kills
//!   don't count). On `MonsterKilled`, if the last landed hit on that
//!   monster was a
//!   party Ranger's (class 3) and the monster is one of [`BEASTS`] (its
//!   entity's def name, with the game's `animal` flag `Monster+0x165`
//!   set), the mod calls the game's `SpawnLoot` 0x140147920 the way the
//!   enemy's own `drop_loot $loot` does, with `item_food_ham%<chance>` at
//!   the monster's tile, so the game rolls the chance and drops the Ham on
//!   the floor like any loot.
//! - `any_party`, data: `item_food_ham%<chance>` appended to the `loot` of
//!   each beast in `def/def_enemy.txt` (one patch file per beast, with an
//!   `expect` on the game's loot where it has one). Placed beasts whose
//!   level sets their own loot (all 12 mine worms, some burrowers,
//!   vultures, giant rats) keep it: the def isn't read for them.
//!
//! The drops are the game's own Ham, so saves stay vanilla.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};

use uk_qol_runtime::game;
use uk_qol_runtime::host::{LoadCtx, Mod};
use uk_qol_runtime::patchtext::PatchText;
use uk_qol_runtime::savehook;
use uk_qol_runtime::shared::{self, Args, Next};

const ID: &str = "ranger-hunting";
const MODE: &str = "mode";
const CHANCE: &str = "chance";
const DEFAULT_CHANCE: i64 = 30;
const FOOD: &str = "item_food_ham";
const CLASS_RANGER: i32 = 3;

/// The beasts that can drop meat, with the game's own `loot` where the def
/// sets one (1.0.7). `enemy_giant_spider_swamp` and other children inherit
/// their parent's loot, so only defs listed here are patched. Left out on
/// purpose although the game flags them `animal`: insects and critters
/// (bee, apple critter, vampire beetle), spiders, the mushroom and the swamp
/// tentacle, and demo, test and placeholder defs.
const BEASTS: [(&str, Option<&str>); 19] = [
    ("enemy_giant_rat", None),
    ("enemy_barlo_rat", None),
    ("enemy_angry_rat", None),
    ("enemy_giant_caverat", None),
    ("enemy_rat_queen", None),
    ("enemy_snake", Some("item_venom_sac%30")),
    ("enemy_wolf", Some("item_wolf_tooth%30")),
    ("enemy_caerlin_wolf", Some("item_wolf_tooth%30")),
    ("enemy_mine_worm", None),
    ("enemy_burrower", None),
    ("enemy_caerlin_burrower", None),
    ("enemy_vampire_burrower", None),
    ("enemy_giant_frog", None),
    ("enemy_giant_frog_normal", None),
    ("enemy_vulture", None),
    ("enemy_basilisk", None),
    ("enemy_basilisk_boss", None),
    ("enemy_wyvern", None),
    ("enemy_hypogryph", None),
];

// Monster and entity fields (1.0.7).
const MONSTER_ENTITY: usize = 0x08; // Entity*
const MONSTER_ANIMAL: usize = 0x165; // u8
const ENTITY_TILE: usize = 0x34; // int2 (8 bytes)
const ENTITY_A5: usize = 0x40; // i32, passed by drop_loot
const ENTITY_OFFSET: usize = 0x48; // float2
const ENTITY_DEF_NAME: usize = 0x78; // String
const HERO_NAME_DATA: usize = savehook::HERO_NAME + game::STRING_DATA;
const HERO_HP: usize = 0xfc;
const RESULT_OUTCOME: usize = 0x04; // i32: 0 landed, 1 missed, 2 out of reach

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Ranger,
    AnyParty,
}

fn mode(s: &toml::Table) -> Mode {
    match s.get(MODE).and_then(toml::Value::as_str) {
        Some("any_party") => Mode::AnyParty,
        _ => Mode::Ranger,
    }
}

fn chance(s: &toml::Table) -> i64 {
    s.get(CHANCE)
        .and_then(toml::Value::as_integer)
        .unwrap_or(DEFAULT_CHANCE)
        .clamp(1, 100)
}

/// The loot token for `chance` percent.
fn token(chance: i64) -> String {
    if chance >= 100 {
        FOOD.to_owned()
    } else {
        format!("{FOOD}%{chance}")
    }
}

/// The `any_party` data patches: (file name, TOML text), one per beast.
fn patches(s: &toml::Table) -> Vec<(String, String)> {
    if mode(s) != Mode::AnyParty {
        return Vec::new();
    }
    let tok = token(chance(s));
    BEASTS
        .iter()
        .map(|(def, loot)| {
            let mut p = PatchText::new("def/def_enemy.txt");
            let path = format!("{def}.loot");
            match loot {
                Some(l) => {
                    p.expect(&path, *l).set(&path, format!("{l} {tok}"));
                }
                None => {
                    p.exists(&format!("{def}.animal")).add(&path, tok.clone());
                }
            }
            (format!("def_enemy_{def}.toml"), p.text())
        })
        .collect()
}

static RANGER_MODE: AtomicBool = AtomicBool::new(true);
static CHANCE_NOW: AtomicI32 = AtomicI32::new(DEFAULT_CHANCE as i32);
static SPAWN_LOOT: AtomicUsize = AtomicUsize::new(0);

/// Recent hits: (monster, the attacker name's byte pointer), newest last.
static HITS: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());
const HITS_KEPT: usize = 16;

fn hits() -> std::sync::MutexGuard<'static, Vec<(usize, usize)>> {
    HITS.lock().unwrap_or_else(|e| e.into_inner())
}

fn set_settings(s: &toml::Table) {
    RANGER_MODE.store(mode(s) == Mode::Ranger, Ordering::Relaxed);
    CHANCE_NOW.store(chance(s) as i32, Ordering::Relaxed);
}

/// Notes a hit on `monster` by the name bytes at `name`.
fn note_hit(list: &mut Vec<(usize, usize)>, monster: usize, name: usize) {
    list.retain(|&(m, _)| m != monster);
    list.push((monster, name));
    if list.len() > HITS_KEPT {
        list.remove(0);
    }
}

/// The last hitter's name pointer for `monster`, taken out of the list.
fn take_hit(list: &mut Vec<(usize, usize)>, monster: usize) -> Option<usize> {
    let i = list.iter().position(|&(m, _)| m == monster)?;
    Some(list.remove(i).1)
}

fn is_beast(def: &str) -> bool {
    BEASTS.iter().any(|(d, _)| *d == def)
}

/// `AttackResult(result, attacker_name, target)`.
fn attack_result(args: Args, next: Next) -> u64 {
    let [res, name, target, ..] = args;
    if RANGER_MODE.load(Ordering::Relaxed) && res != 0 && name != 0 && target != 0 {
        // SAFETY: the result struct and String the game passes; checked
        // reads. Only landed attacks count (outcome 0 at +4).
        let landed = unsafe { game::read::<i32>(res + RESULT_OUTCOME) } == Some(0);
        if landed && let Some(data) = unsafe { game::read::<usize>(name + game::STRING_DATA) } {
            note_hit(&mut hits(), target, data);
        }
    }
    next(args)
}

/// The party Ranger whose name bytes are at `name`, if any (alive).
fn ranger_by_name(name: usize) -> Option<savehook::PartyHero> {
    savehook::party_heroes().into_iter().find(|h| {
        // SAFETY: party hero structs; checked reads.
        let (data, hp) = unsafe {
            (
                game::read::<usize>(h.ptr + HERO_NAME_DATA),
                game::read::<i32>(h.ptr + HERO_HP),
            )
        };
        h.class == CLASS_RANGER && data == Some(name) && hp.is_some_and(|hp| hp > 0)
    })
}

/// The `SpawnLoot` wrapper's type.
type SpawnFn =
    unsafe extern "system" fn(*const GString, u64, u64, *const [f32; 2], i32, *const GString);

/// The game's literal `String`: no buffer, the bytes, their length.
#[repr(C)]
struct GString {
    buf: usize,
    data: *const u8,
    len: i32,
}

/// Drops the meat roll at the dead `monster`'s tile, as its `drop_loot`
/// would.
///
/// # Safety
/// `monster` must be the Monster the game just killed, on the game's thread.
unsafe fn drop_meat(monster: usize, chance: i64, who: &str, def: &str) {
    let f = SPAWN_LOOT.load(Ordering::Relaxed);
    // SAFETY: checked reads of the monster's entity.
    let Some(entity) = (unsafe { game::read::<usize>(monster + MONSTER_ENTITY) }) else {
        return;
    };
    let (Some(tile), Some(a5), Some(offset)) = (unsafe {
        (
            game::read::<u64>(entity + ENTITY_TILE),
            game::read::<i32>(entity + ENTITY_A5),
            game::read::<[f32; 2]>(entity + ENTITY_OFFSET),
        )
    }) else {
        return;
    };
    if f == 0 {
        return;
    }
    let loot = token(chance);
    let s = GString {
        buf: 0,
        data: loot.as_ptr(),
        len: loot.len() as i32,
    };
    let empty = GString {
        buf: 0,
        data: c"".as_ptr().cast(),
        len: 0,
    };
    uk_qol_runtime::log(&format!(
        "{ID}: {who} (Ranger) killed {def} at tile {:?}: rolling `{loot}`",
        (tile as u32 as i32, (tile >> 32) as u32 as i32)
    ));
    // SAFETY: the game's SpawnLoot with the arguments drop_loot passes it:
    // literal Strings that live through the call, the entity's own fields.
    unsafe {
        let f: SpawnFn = std::mem::transmute(f);
        f(&s, tile, tile, &offset, a5, &empty);
    }
}

/// `OnMonsterKilled(monster)`.
fn monster_killed(args: Args, next: Next) -> u64 {
    let r = next(args);
    let monster = args[0];
    if !RANGER_MODE.load(Ordering::Relaxed) || monster == 0 {
        return r;
    }
    let Some(name) = take_hit(&mut hits(), monster) else {
        return r;
    };
    // SAFETY: the monster the game just killed; checked reads.
    let animal = unsafe { game::read::<u8>(monster + MONSTER_ANIMAL) }.unwrap_or(0) != 0;
    if !animal {
        return r;
    }
    let def = unsafe { game::read::<usize>(monster + MONSTER_ENTITY) }
        .and_then(|e| unsafe { game::read_string(e + ENTITY_DEF_NAME) })
        .unwrap_or_default();
    if !is_beast(&def) {
        return r;
    }
    if let Some(h) = ranger_by_name(name) {
        // SAFETY: as drop_meat requires; inside the game's kill handling.
        unsafe {
            drop_meat(
                monster,
                CHANCE_NOW.load(Ordering::Relaxed).into(),
                &h.key,
                &def,
            )
        };
    }
    r
}

pub struct RangerHunting;

impl Mod for RangerHunting {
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
        patches(settings)
    }

    fn on_load(&mut self, cx: &mut LoadCtx) -> Result<(), String> {
        let spawn = cx
            .patterns
            .get("spawn_loot")
            .map(|&rva| cx.base + rva as usize)
            .ok_or("pattern spawn_loot not resolved")?;
        SPAWN_LOOT.store(spawn, Ordering::Relaxed);
        set_settings(cx.settings);
        hits().clear();
        // Both points whatever the mode, so the mode can change in play;
        // the callbacks pass straight through in the any_party mode.
        for (point, cb) in [
            (shared::Point::AttackResult, attack_result as shared::Around),
            (shared::Point::MonsterKilled, monster_killed),
        ] {
            cx.hooks.shared(point, cb).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn on_settings(&mut self, settings: &toml::Table) {
        set_settings(settings);
    }

    fn on_load_save(&mut self, _state: &uk_qol_runtime::host::ModSaveState) {
        hits().clear();
    }
}

/// Constructor passed to `uk_qol_runtime::start`.
pub fn new() -> Box<dyn Mod> {
    Box::new(RangerHunting)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uk_qol_runtime::host::Manifest;
    use uk_qol_runtime::patchtext::{assert_value, on_install};

    fn defaults() -> toml::Table {
        Manifest::parse(new().manifest()).unwrap().defaults()
    }

    fn any_party(chance: i64) -> toml::Table {
        let mut s = defaults();
        s.insert(MODE.into(), "any_party".into());
        s.insert(CHANCE.into(), chance.into());
        s
    }

    #[test]
    fn manifest_parses_and_is_off() {
        let m = new();
        let manifest = Manifest::parse(m.manifest()).unwrap();
        assert_eq!(manifest.id, m.id());
        assert!(!manifest.enabled, "a balance change: off by default");
        assert_eq!(mode(&defaults()), Mode::Ranger);
        assert!(patches(&defaults()).is_empty(), "ranger mode is code only");
        for (name, text) in patches(&any_party(30)) {
            dft::patch::Patch::parse(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }

    #[test]
    fn tokens() {
        assert_eq!(token(30), "item_food_ham%30");
        assert_eq!(token(100), "item_food_ham");
    }

    #[test]
    fn hit_list() {
        let mut l = Vec::new();
        note_hit(&mut l, 1, 10);
        note_hit(&mut l, 2, 20);
        note_hit(&mut l, 1, 30);
        assert_eq!(take_hit(&mut l, 1), Some(30));
        assert_eq!(take_hit(&mut l, 1), None);
        for m in 0..40 {
            note_hit(&mut l, 100 + m, m);
        }
        assert_eq!(l.len(), HITS_KEPT);
        assert_eq!(take_hit(&mut l, 2), None, "old hits age out");
    }

    #[test]
    fn beasts() {
        assert!(is_beast("enemy_wolf"));
        assert!(!is_beast("enemy_bee"));
        assert!(!is_beast("enemy_giant_spider_swamp"));
    }

    #[test]
    fn applies_to_the_install() {
        let Some(docs) = on_install(&patches(&any_party(30))) else {
            return;
        };
        let d = &docs
            .iter()
            .find(|(f, _)| f == "def/def_enemy.txt")
            .unwrap()
            .1;
        assert_value(
            d,
            "enemy_wolf.loot",
            Some("item_wolf_tooth%30 item_food_ham%30".into()),
        );
        assert_value(d, "enemy_giant_rat.loot", Some("item_food_ham%30".into()));
        for (def, _) in BEASTS {
            assert_value(d, &format!("{def}.animal"), Some(1.into()));
        }
    }
}
