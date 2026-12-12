//! `bloodmage-cost`: choose per Blood Mage how spells are paid (README,
//! "Mod designs").
//!
//! The game's rule: a Blood Mage spell takes one bone (any party-inventory
//! item of item type 16) and, with no bones, costs health instead. The check
//! lives in two functions, `Hero::CanCastSkill` (may the skill be used now:
//! HUD button state, round action) and `Hero::PaySkillCost` (when it's
//! cast). Both scan the party inventory for a bone and take their own "no
//! bones" path when there is none.
//!
//! For a Blood Mage in `health` mode the mod hooks both (through the
//! runtime's shared points [`shared::Point::PaySkillCost`] and
//! [`shared::Point::CanCastSkill`], so other mods can hook them too;
//! `Hero::LoseHP` is a plain detour) and, for the
//! duration of the original call only, sets the party inventory's item count
//! to 0, so the bone scan finds nothing and the game's own health path runs
//! (with its "red mask" cost reductions and its "not enough health" check).
//! The count is restored right after, and also at the start of
//! `Hero::LoseHP` (called only from `PaySkillCost`'s health path), so the
//! damage, death handling and anything they trigger see the real inventory.
//! Nothing else of the game runs in between: the game logic is
//! single-threaded, and neither function touches the inventory except
//! through that scan. Mods loaded after this one that also hook
//! `PaySkillCost` run inside that window (their callbacks are inside this
//! one's `next`), so they see the count at 0 for a Blood Mage paying with
//! health.
//!
//! Optional balance rule `bloodfall_bones` (1 = the game's rule, the
//! default): Bloodfall (`skill_bloodfall`) takes N bones per cast. With
//! fewer than N bones a Blood Mage in `bones` mode pays for Bloodfall with
//! health, keeping the bones, as the game does for any spell with no bones
//! (the same hiding as `health` mode, in both hooks; `CanCastSkill` then
//! applies the game's own "not enough health" check). With N or more, the
//! game's `PaySkillCost` takes its one bone and the mod takes the other
//! N - 1 with the game's stack remover, only when the game did take one
//! (so free casts and health payments are left alone).
//!
//! With `bloodfall_bones` above 1 the skill tooltip's cost line for
//! Bloodfall shows the number: the game builds it from one text shared by
//! every Blood Mage skill (`skill_stat_bloodmage_cost`, "Cost {bone}1
//! {blood}{skill_cost}" in all 7 languages), in the skill's cost-line
//! builder (0x140244400, a plain detour: `(String* out, SkillDef*,
//! SkillState*, a4) -> out`). After it, for Bloodfall, the mod turns the
//! `hud_symbol_bone}1` in the finished text into the setting's digit, in
//! place (same length), only when the text's buffer is the builder's own
//! (reference count 1).
//!
//! The mode is per hero, keyed `<hero_id>:<name>`, switched with a hotkey
//! for the selected hero or by clicking the badge the mod draws on each
//! Blood Mage's skill slot (a toast says the new mode), and kept in the
//! save's sidecar.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};

use uk_qol_runtime::egui;
use uk_qol_runtime::game;
use uk_qol_runtime::guard;
use uk_qol_runtime::host::{LoadCtx, Mod, ModSaveState};
use uk_qol_runtime::hotkey;
use uk_qol_runtime::hud;
use uk_qol_runtime::input::InputEvent;
use uk_qol_runtime::savehook::{self, PartyHero};
use uk_qol_runtime::shared::{self, Args, Next};
use uk_qol_runtime::toast;

const ID: &str = "bloodmage-cost";
const TOGGLE_KEY: &str = "toggle_key";
const HUD_BADGE: &str = "hud_badge";
const BLOODFALL_BONES: &str = "bloodfall_bones";
const BLOODFALL: &[u8] = b"skill_bloodfall";
/// The badge: a square of this many GUI units in the skill slot's top-right
/// corner (the slot is 29 units).
const BADGE: f32 = 11.0;

// Hero struct fields (1.0.7, unchanged since 1.0.5); the rest are in `savehook`.
const HERO_HP: usize = 0xfc; // i32
const CLASS_BLOODMAGE: i32 = 6;

// Party inventory: count (i32) at the resolved address, entries pointer 8
// bytes after it; entries are 0x18 bytes, the item pointer first.
const INV_ENTRIES: usize = 0x08;
const INV_ENTRY_SIZE: usize = 0x18;
const ITEM_COUNT: usize = 0xd0; // i32 stack size
const ITEM_TYPE: usize = 0x100; // i32
const ITEM_TYPE_BONE: i32 = 16;

// Hero skills (1.0.7): the hero's skill list (count i32 at +0x278, entries
// at +0x280, 0x18 bytes, the skill def first) and the equipment slots
// (+0x210, 11 item pointers; an item's own skill instance is at +0xd8, its
// "has a skill" flag at +0x5a0). A skill def's name: char* at +8, i32
// length at +0x10.
const HERO_SKILL_COUNT: usize = 0x278;
const HERO_SKILLS: usize = 0x280;
const SKILL_ENTRY_SIZE: usize = 0x18;
const HERO_EQUIP: usize = 0x210;
const EQUIP_SLOTS: i32 = 11;
const ITEM_SKILL: usize = 0xd8;
const ITEM_HAS_SKILL: usize = 0x5a0;
const DEF_NAME: usize = 0x08;
const DEF_NAME_LEN: usize = 0x10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PayMode {
    /// The game's rule: bones first, health when out of bones.
    Bones,
    /// Always health; bones are kept.
    Health,
}

impl PayMode {
    fn parse(s: &str) -> Option<PayMode> {
        match s {
            "bones" => Some(PayMode::Bones),
            "health" => Some(PayMode::Health),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            PayMode::Bones => "bones",
            PayMode::Health => "health",
        }
    }

    fn flip(self) -> PayMode {
        match self {
            PayMode::Bones => PayMode::Health,
            PayMode::Health => PayMode::Bones,
        }
    }
}

/// Per-hero choices and the default for heroes without one.
#[derive(Debug, Default)]
struct Modes {
    by_hero: BTreeMap<String, PayMode>,
    default: Option<PayMode>,
}

impl Modes {
    fn get(&self, key: &str) -> PayMode {
        self.by_hero
            .get(key)
            .copied()
            .unwrap_or(self.default.unwrap_or(PayMode::Bones))
    }

    /// Switches `key` and returns its new mode.
    fn toggle(&mut self, key: &str) -> PayMode {
        let m = self.get(key).flip();
        self.by_hero.insert(key.to_owned(), m);
        m
    }

    fn save(&self, state: &mut ModSaveState) {
        state.heroes.clear();
        for (k, m) in &self.by_hero {
            let mut t = toml::Table::new();
            t.insert("mode".into(), toml::Value::String(m.name().into()));
            state.heroes.insert(k.clone(), t);
        }
    }

    fn load(&mut self, state: &ModSaveState) {
        self.by_hero = state
            .heroes
            .iter()
            .filter_map(|(k, t)| {
                let m = PayMode::parse(t.get("mode")?.as_str()?)?;
                Some((k.clone(), m))
            })
            .collect();
    }
}

static MODES: Mutex<Modes> = Mutex::new(Modes {
    by_hero: BTreeMap::new(),
    default: None,
});

fn modes() -> std::sync::MutexGuard<'static, Modes> {
    MODES.lock().unwrap_or_else(|e| e.into_inner())
}

fn hud_badge(settings: &toml::Table) -> bool {
    settings
        .get(HUD_BADGE)
        .and_then(toml::Value::as_bool)
        .unwrap_or(true)
}

/// Switches Blood Mage `h` and says so (toast and log).
fn toggle(h: &PartyHero) -> PayMode {
    let m = modes().toggle(&h.key);
    let name = h.key.split_once(':').map_or(h.key.as_str(), |(_, n)| n);
    toast::show(match m {
        PayMode::Bones => format!("{name} pays with bones (health when out of bones)"),
        PayMode::Health => format!("{name} pays with health, keeping the bones"),
    });
    uk_qol_runtime::log(&format!(
        "{ID}: hero {} ({}) now pays with {}; bones {}",
        h.index,
        h.key,
        m.name(),
        bones()
    ));
    m
}

/// The badge's text, colour and tooltip for a mode.
fn badge(m: PayMode) -> (&'static str, egui::Color32, &'static str) {
    match m {
        PayMode::Bones => (
            "B",
            egui::Color32::from_rgb(150, 140, 110),
            "Pays with bones (health when out of bones). Click: pay with health.",
        ),
        PayMode::Health => (
            "HP",
            egui::Color32::from_rgb(170, 30, 30),
            "Pays with health, keeping the bones. Click: pay with bones.",
        ),
    }
}

/// The badge's rect in GUI space for a skill slot rect.
fn badge_rect(slot: egui::Rect) -> egui::Rect {
    egui::Rect::from_min_size(
        egui::pos2(slot.max.x - BADGE, slot.min.y),
        egui::vec2(BADGE, BADGE),
    )
}

/// The `bloodfall_bones` setting, 1 (the game's rule) when missing.
fn bloodfall_bones(settings: &toml::Table) -> i32 {
    settings
        .get(BLOODFALL_BONES)
        .and_then(toml::Value::as_integer)
        .map_or(1, |n| n.clamp(1, 5) as i32)
}

/// What a `bones`-mode Blood Mage's Bloodfall cast does under the
/// `bloodfall_bones` rule, given the bones in the inventory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BloodfallPay {
    /// The game's own payment (rule off: one bone, or health with none).
    Game,
    /// Too few bones: health, keeping the bones (they're hidden for the call).
    Health,
    /// The game takes one bone, the mod this many more.
    Extra(i32),
}

fn bloodfall_pay(need: i32, bones: i32) -> BloodfallPay {
    if need <= 1 {
        BloodfallPay::Game
    } else if bones < need {
        BloodfallPay::Health
    } else {
        BloodfallPay::Extra(need - 1)
    }
}

fn default_mode(settings: &toml::Table) -> PayMode {
    settings
        .get("default_mode")
        .and_then(toml::Value::as_str)
        .and_then(PayMode::parse)
        .unwrap_or(PayMode::Bones)
}

// ---------------------------------------------------------------------------
// Game memory

/// Addresses resolved in `on_load` (0 = not loaded).
static INV_COUNT: AtomicUsize = AtomicUsize::new(0);
static SELECTED: AtomicUsize = AtomicUsize::new(0);
static ORIG_LOSE: AtomicUsize = AtomicUsize::new(0);
static ORIG_COST_LINES: AtomicUsize = AtomicUsize::new(0);
static REMOVE: AtomicUsize = AtomicUsize::new(0);
/// The `bloodfall_bones` setting.
static NEED: AtomicI32 = AtomicI32::new(1);

/// # Safety
/// `p + off` must be readable.
unsafe fn rd<T: Copy>(p: usize, off: usize) -> T {
    // SAFETY: forwarded.
    unsafe { std::ptr::read_unaligned((p + off) as *const T) }
}

/// # Safety
/// `h` must point to a live Hero.
unsafe fn is_bloodmage(h: usize) -> bool {
    // SAFETY: forwarded.
    unsafe { rd::<i32>(h, savehook::HERO_CLASS) == CLASS_BLOODMAGE }
}

/// Hero `h`'s mode if it's a Blood Mage.
///
/// # Safety
/// `h` must point to a live Hero.
unsafe fn blood_mode(h: usize) -> Option<PayMode> {
    // SAFETY: forwarded.
    unsafe {
        if h == 0 || !is_bloodmage(h) {
            return None;
        }
        savehook::hero_key(h).map(|k| modes().get(&k))
    }
}

/// Total bones in the party inventory.
fn bones() -> i32 {
    let at = INV_COUNT.load(Ordering::Relaxed);
    if at == 0 {
        return 0;
    }
    // SAFETY: the party inventory is a static of the exe; the entries
    // pointer is valid for `count` entries, each item pointer is live.
    unsafe {
        let n: i32 = rd(at, 0);
        let entries: usize = rd(at, INV_ENTRIES);
        if entries == 0 {
            return 0;
        }
        (0..n.max(0) as usize)
            .map(|i| rd::<usize>(entries, i * INV_ENTRY_SIZE))
            .filter(|&it| it != 0 && rd::<i32>(it, ITEM_TYPE) == ITEM_TYPE_BONE)
            .map(|it| rd::<i32>(it, ITEM_COUNT).max(0))
            .sum()
    }
}

/// Whether skill def `def` is Bloodfall (by its name).
///
/// # Safety
/// `def` must be 0 or point to a live skill def.
unsafe fn is_bloodfall(def: usize) -> bool {
    if def == 0 {
        return false;
    }
    // SAFETY: forwarded; the name is `len` bytes at `name`.
    unsafe {
        let name: usize = rd(def, DEF_NAME);
        let len: i32 = rd(def, DEF_NAME_LEN);
        name != 0
            && len as usize == BLOODFALL.len()
            && std::slice::from_raw_parts(name as *const u8, BLOODFALL.len()) == BLOODFALL
    }
}

/// The skill def `CanCastSkill`'s skill ref names, resolved as the game
/// does: the low dword indexes the hero's skill list; otherwise the high
/// dword is an equipment slot whose item has a skill.
///
/// # Safety
/// `h` must point to a live Hero.
unsafe fn skill_def(h: usize, skill: u64) -> Option<usize> {
    // SAFETY: forwarded; indexes are checked against the game's counts.
    unsafe {
        let i = skill as u32 as i32;
        let def = if i >= 0 && i < rd::<i32>(h, HERO_SKILL_COUNT) {
            let list: usize = rd(h, HERO_SKILLS);
            if list == 0 {
                return None;
            }
            rd::<usize>(list, i as usize * SKILL_ENTRY_SIZE)
        } else {
            let slot = (skill >> 32) as u32 as i32;
            if !(0..EQUIP_SLOTS).contains(&slot) {
                return None;
            }
            let item: usize = rd(h, HERO_EQUIP + slot as usize * 8);
            if item == 0 || rd::<i32>(item, ITEM_HAS_SKILL) == 0 {
                return None;
            }
            rd::<usize>(item, ITEM_SKILL)
        };
        (def != 0).then_some(def)
    }
}

/// The first bone stack with bones in the party inventory and its count.
fn first_bone_stack() -> Option<(usize, i32)> {
    let at = INV_COUNT.load(Ordering::Relaxed);
    if at == 0 {
        return None;
    }
    // SAFETY: as in `bones`.
    unsafe {
        let n: i32 = rd(at, 0);
        let entries: usize = rd(at, INV_ENTRIES);
        if entries == 0 {
            return None;
        }
        (0..n.max(0) as usize)
            .map(|i| rd::<usize>(entries, i * INV_ENTRY_SIZE))
            .filter(|&it| it != 0 && rd::<i32>(it, ITEM_TYPE) == ITEM_TYPE_BONE)
            .map(|it| (it, rd::<i32>(it, ITEM_COUNT)))
            .find(|&(_, c)| c > 0)
    }
}

/// Takes `n` bones from the party inventory with the game's stack
/// remover, stack by stack (the inventory is scanned again after each call,
/// since emptying a stack compacts the entry array). Returns how many were
/// taken.
fn take_bones(n: i32) -> i32 {
    let f = REMOVE.load(Ordering::Relaxed);
    if f == 0 {
        return 0;
    }
    // SAFETY: the resolved `Item::RemoveFromStack`, same ABI.
    let remove: RemoveFn = unsafe { std::mem::transmute(f) };
    let mut taken = 0;
    while taken < n {
        let Some((item, count)) = first_bone_stack() else {
            break;
        };
        let k = count.min(n - taken);
        // SAFETY: a live inventory item; `k` is at most its count.
        unsafe { remove(item, 0, k) };
        taken += k;
    }
    taken
}

/// The selected hero, if it's one of the party's.
fn selected_hero(party: &[PartyHero]) -> Option<&PartyHero> {
    let sel = SELECTED.load(Ordering::Relaxed);
    if sel == 0 {
        return None;
    }
    // SAFETY: a dword static of the exe.
    let i: i32 = unsafe { rd(sel, 0) };
    let i = usize::try_from(i).ok()?;
    party.iter().find(|h| h.index == i)
}

// ---------------------------------------------------------------------------
// Hiding the bones for one call

/// Whether the inventory count is zeroed right now, and its real value.
static HIDDEN: AtomicBool = AtomicBool::new(false);
static SAVED_COUNT: AtomicI32 = AtomicI32::new(0);

/// Sets the party inventory count to 0, remembering it. Returns false (and
/// changes nothing) if it is already hidden or not resolved.
fn hide_bones() -> bool {
    let at = INV_COUNT.load(Ordering::Relaxed);
    if at == 0 || HIDDEN.load(Ordering::Relaxed) {
        return false;
    }
    let p = at as *mut i32;
    // SAFETY: the count is a dword static of the exe, written on the game
    // thread (the only one running game logic).
    unsafe {
        SAVED_COUNT.store(p.read_volatile(), Ordering::Relaxed);
        p.write_volatile(0);
    }
    HIDDEN.store(true, Ordering::Relaxed);
    true
}

/// Puts the count back if [`hide_bones`] hid it.
fn restore_bones() {
    if !HIDDEN.swap(false, Ordering::Relaxed) {
        return;
    }
    let p = INV_COUNT.load(Ordering::Relaxed) as *mut i32;
    let saved = SAVED_COUNT.load(Ordering::Relaxed);
    // SAFETY: as in `hide_bones`.
    unsafe {
        let now = p.read_volatile();
        if now != 0 {
            uk_qol_runtime::log(&format!(
                "{ID}: party inventory count changed while hidden ({now}); restoring {saved}"
            ));
        }
        p.write_volatile(saved);
    }
}

type LoseFn = unsafe extern "system" fn(usize, i32) -> usize;
type CostLinesFn = unsafe extern "system" fn(usize, usize, usize, usize) -> usize;
type RemoveFn = unsafe extern "system" fn(usize, u8, i32) -> u64;

/// `Hero::PaySkillCost(Hero*, SkillInstance*, int cost)`, a callback on
/// the shared point: `next` runs the mods loaded after this one, then the
/// game's function, with the game's arguments.
fn pay_skill_cost(args: Args, next: Next) -> u64 {
    let (h, cost) = (args[0], args[2] as i32);
    // Only the decision runs in its own guard: if it panics, the game pays
    // as usual. `next` is outside it, so it never runs twice.
    // SAFETY: the game passes a live Hero.
    let mode = guard::call(ID, || unsafe { blood_mode(h) }).flatten();
    let Some(mode) = mode else {
        return next(args);
    };
    // The `bloodfall_bones` rule, for a Blood Mage paying with bones.
    let need = NEED.load(Ordering::Relaxed);
    let pay = if mode == PayMode::Bones && need > 1 {
        // SAFETY: the game passes a live SkillInstance; its def comes first.
        let bf = guard::call(ID, || unsafe {
            let inst = args[1];
            inst != 0 && is_bloodfall(rd::<usize>(inst, 0))
        });
        if bf == Some(true) {
            bloodfall_pay(need, bones())
        } else {
            BloodfallPay::Game
        }
    } else {
        BloodfallPay::Game
    };
    // SAFETY: as above.
    let hp_before: i32 = unsafe { rd(h, HERO_HP) };
    let bones_before = bones();
    let hide = mode == PayMode::Health || pay == BloodfallPay::Health;
    let hidden = hide && hide_bones();
    let r = next(args);
    if hidden {
        restore_bones();
    }
    if let BloodfallPay::Extra(n) = pay {
        // Only when the game took its one bone (not a free cast).
        if bones_before - bones() == 1 {
            let taken = take_bones(n);
            uk_qol_runtime::log(&format!("{ID}: Bloodfall took {taken} more bone(s)"));
        }
    }
    // SAFETY: as above.
    let hp_after: i32 = unsafe { rd(h, HERO_HP) };
    let bones_after = bones();
    let _ = guard::call(ID, || {
        // SAFETY: as above.
        let key = unsafe { savehook::hero_key(h) }.unwrap_or_default();
        uk_qol_runtime::log(&format!(
            "{ID}: {key} cast ({} mode, cost {cost}): hp {hp_before} -> {hp_after}, \
             bones {bones_before} -> {bones_after}",
            mode.name()
        ));
    });
    r
}

/// `Hero::CanCastSkill(Hero*, u64 skill ref) -> int` (0 = can cast), a
/// callback on the shared point: `next` runs the mods loaded after this
/// one, then the game's function, with the game's arguments.
fn can_cast_skill(args: Args, next: Next) -> u64 {
    let (h, skill) = (args[0], args[1] as u64);
    // SAFETY: the game passes a live Hero.
    let health = guard::call(ID, || unsafe {
        match blood_mode(h) {
            Some(PayMode::Health) => true,
            Some(PayMode::Bones) => {
                let need = NEED.load(Ordering::Relaxed);
                need > 1
                    && skill_def(h, skill).is_some_and(|d| is_bloodfall(d))
                    && bloodfall_pay(need, bones()) == BloodfallPay::Health
            }
            None => false,
        }
    })
    .unwrap_or(false);
    if !health {
        return next(args);
    }
    let hidden = hide_bones();
    let r = next(args);
    if hidden {
        restore_bones();
    }
    r
}

/// `Hero::LoseHP(Hero*, int)`: puts the bones back before the damage, so
/// death handling and whatever it triggers see the real inventory.
unsafe extern "system" fn lose_hp(h: usize, amount: i32) -> usize {
    restore_bones();
    // SAFETY: set before the hook was enabled; the game's arguments.
    unsafe {
        let orig: LoseFn = std::mem::transmute(ORIG_LOSE.load(Ordering::Relaxed));
        orig(h, amount)
    }
}

/// The bone count in the Blood Mage cost line, as the game writes it.
const BONE_ONE: &[u8] = b"hud_symbol_bone}1";

/// Puts digit `need` (2..9) in place of the `1` after the bone sprite in
/// the game String at `s`, if its buffer is its own (reference count 1,
/// data right after the 8-byte header). Returns whether it did.
///
/// # Safety
/// `s` must point at a game String (checked reads).
unsafe fn show_bones(s: usize, need: i32) -> bool {
    if !(2..=9).contains(&need) {
        return false;
    }
    // SAFETY: checked reads; the write is inside the String's own data.
    unsafe {
        let (Some(buf), Some(data), Some(len)) = (
            game::read::<usize>(s),
            game::read::<usize>(s + game::STRING_DATA),
            game::read::<i32>(s + game::STRING_LEN),
        ) else {
            return false;
        };
        if buf == 0 || data != buf + 8 || game::read::<i32>(buf) != Some(1) {
            return false;
        }
        let Some(bytes) = usize::try_from(len)
            .ok()
            .filter(|&l| l <= game::STRING_MAX)
            .and_then(|l| game::read_bytes(data, l))
        else {
            return false;
        };
        let Some(i) = bytes.windows(BONE_ONE.len()).position(|w| w == BONE_ONE) else {
            return false;
        };
        let digit = (data + i + BONE_ONE.len() - 1) as *mut u8;
        digit.write(b'0' + need as u8);
        true
    }
}

/// The skill tooltip's cost-line builder `(String* out, SkillDef* def,
/// SkillState*, a4) -> out`: the game's, then the Bloodfall bone count.
unsafe extern "system" fn skill_cost_lines(
    out: usize,
    def: usize,
    state: usize,
    a4: usize,
) -> usize {
    // SAFETY: set before the hook was enabled; the game's arguments.
    let r = unsafe {
        let orig: CostLinesFn = std::mem::transmute(ORIG_COST_LINES.load(Ordering::Relaxed));
        orig(out, def, state, a4)
    };
    let need = NEED.load(Ordering::Relaxed);
    if need > 1 && out != 0 {
        let _ = guard::call(ID, || {
            // SAFETY: the game passes a live SkillDef and its finished String.
            unsafe {
                if is_bloodfall(def)
                    && !show_bones(out, need)
                    && !COST_WARNED.swap(true, Ordering::Relaxed)
                {
                    uk_qol_runtime::log(&format!(
                        "{ID}: Bloodfall tooltip: bone count not found or text shared; it shows the game's 1"
                    ));
                }
            }
        });
    }
    r
}

/// Whether a tooltip the mod couldn't change was logged.
static COST_WARNED: AtomicBool = AtomicBool::new(false);

// ---------------------------------------------------------------------------
// The mod

pub struct BloodmageCost {
    /// The `hud_badge` setting.
    badge: bool,
}

impl Mod for BloodmageCost {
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
        let at = |name: &str| {
            cx.patterns
                .get(name)
                .map(|&rva| cx.base + rva as usize)
                .ok_or_else(|| format!("pattern {name} not resolved"))
        };
        let lose = at("lose_hp")?;
        let cost_lines = at("skill_cost_lines")?;
        let inventory = uk_qol_runtime::savehook::party_inventory()
            .ok_or("the party inventory was not found (core pattern g_party_inventory)")?;
        INV_COUNT.store(
            inventory + uk_qol_runtime::savehook::INVENTORY_COUNT,
            Ordering::Relaxed,
        );
        SELECTED.store(at("selected_hero")?, Ordering::Relaxed);
        REMOVE.store(at("remove_from_stack")?, Ordering::Relaxed);
        NEED.store(bloodfall_bones(cx.settings), Ordering::Relaxed);
        modes().default = Some(default_mode(cx.settings));
        self.badge = hud_badge(cx.settings);
        let e = |e: uk_qol_runtime::hook::HookError| e.to_string();
        cx.hooks
            .shared(shared::Point::PaySkillCost, pay_skill_cost)
            .map_err(e)?;
        cx.hooks
            .shared(shared::Point::CanCastSkill, can_cast_skill)
            .map_err(e)?;
        // SAFETY: each target is the start of the named function (verified
        // patterns); each detour has the same signature and ABI. The
        // trampolines are stored before the host enables the hooks.
        unsafe {
            ORIG_LOSE.store(
                cx.hooks
                    .detour(lose, lose_hp as LoseFn as usize)
                    .map_err(e)?,
                Ordering::Relaxed,
            );
            ORIG_COST_LINES.store(
                cx.hooks
                    .detour(cost_lines, skill_cost_lines as CostLinesFn as usize)
                    .map_err(e)?,
                Ordering::Relaxed,
            );
        }
        Ok(())
    }

    fn on_settings(&mut self, settings: &toml::Table) {
        NEED.store(bloodfall_bones(settings), Ordering::Relaxed);
        modes().default = Some(default_mode(settings));
        self.badge = hud_badge(settings);
    }

    fn on_input(&mut self, ev: &InputEvent) -> bool {
        if !hotkey::pressed(ID, TOGGLE_KEY, ev) {
            return false;
        }
        let party = savehook::party_heroes();
        let Some(h) = selected_hero(&party) else {
            return false;
        };
        if h.class != CLASS_BLOODMAGE {
            if party.iter().any(|h| h.class == CLASS_BLOODMAGE) {
                toast::show("Select a Blood Mage to switch how they pay");
            }
            return false;
        }
        toggle(h);
        true
    }

    fn has_hud(&self) -> bool {
        self.badge
    }

    fn hud(&mut self, ui: &mut egui::Ui) {
        let Some(t) = hud::transform() else { return };
        for h in savehook::party_heroes() {
            if h.class != CLASS_BLOODMAGE {
                continue;
            }
            let Some(slot) = hud::gui_rect(&hud::skill_slot_name(h.index)) else {
                continue;
            };
            let (text, fill, tip) = badge(modes().get(&h.key));
            let r = hud::button(ui, t.rect_to_points(badge_rect(slot)), text, fill);
            if r.on_hover_text(tip).clicked() {
                toggle(&h);
            }
        }
    }

    fn on_save(&mut self, state: &mut ModSaveState) {
        modes().save(state);
    }

    fn on_load_save(&mut self, state: &ModSaveState) {
        modes().load(state);
    }
}

/// Constructor passed to `uk_qol_runtime::start`.
pub fn new() -> Box<dyn Mod> {
    Box::new(BloodmageCost { badge: true })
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
        assert_eq!(manifest.settings.len(), 4);
        assert_eq!(default_mode(&manifest.defaults()), PayMode::Bones);
        assert!(hud_badge(&manifest.defaults()));
        // The balance rule defaults to the game's (one bone per spell).
        assert_eq!(bloodfall_bones(&manifest.defaults()), 1);
        let pats = PatternFile::parse(m.patterns()).unwrap();
        assert_eq!(pats.patterns.len(), 4);
    }

    /// Tests that use the inventory statics run one at a time.
    static INV_LOCK: Mutex<()> = Mutex::new(());

    /// A game String with its own buffer: (header + text, String struct).
    fn own_string(text: &[u8], refs: i32) -> (Vec<u8>, Vec<u8>) {
        let mut buf = vec![0u8; 8 + text.len() + 1];
        buf[0..4].copy_from_slice(&refs.to_le_bytes());
        buf[4..8].copy_from_slice(&(text.len() as i32).to_le_bytes());
        buf[8..8 + text.len()].copy_from_slice(text);
        let mut s = vec![0u8; 0x18];
        let b = buf.as_ptr() as usize;
        s[0..8].copy_from_slice(&b.to_le_bytes());
        s[8..16].copy_from_slice(&(b + 8).to_le_bytes());
        s[16..20].copy_from_slice(&(text.len() as i32).to_le_bytes());
        (buf, s)
    }

    /// With `UNDERKEEP_DIR` set (game 1.0.7), every pattern resolves, the
    /// tooltip builder at its known address.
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
            return;
        }
        let mapped = uk_qol_runtime::pe::map_file(&file).unwrap();
        let img = Image::new(&mapped).unwrap();
        for p in PatternFile::parse(new().patterns()).unwrap().patterns {
            let r = resolve_pattern(&img, &p, Some(&build))
                .unwrap_or_else(|e| panic!("{}: {e}", p.name));
            if p.name == "skill_cost_lines" {
                assert_eq!(r.rva, 0x244400);
            }
        }
    }

    #[test]
    fn bloodfall_tooltip_bones() {
        let line = b"{color_hp}Cost{a:right}{color_value} {sprite:hud_symbol_bone}1 {color_hp} {sprite:hud_symbol_blood_magic}4";
        let (buf, s) = own_string(line, 1);
        // SAFETY: local buffers laid out as a game String.
        unsafe {
            assert!(show_bones(s.as_ptr() as usize, 3));
        }
        let text = String::from_utf8_lossy(&buf[8..8 + line.len()]).into_owned();
        assert!(text.contains("hud_symbol_bone}3 "), "{text}");
        // Shared text, the game's rule, or no bone line: untouched.
        let (buf, s) = own_string(line, 2);
        // SAFETY: as above.
        unsafe {
            assert!(!show_bones(s.as_ptr() as usize, 3));
            assert!(!show_bones(s.as_ptr() as usize, 1));
        }
        assert_eq!(&buf[8..8 + line.len()], line);
        let (_b, s) = own_string(b"{color_mana}Mana cost 4", 1);
        // SAFETY: as above.
        unsafe { assert!(!show_bones(s.as_ptr() as usize, 3)) };
    }

    #[test]
    fn bloodfall_rule() {
        let mut t = toml::Table::new();
        assert_eq!(bloodfall_bones(&t), 1);
        t.insert(BLOODFALL_BONES.into(), toml::Value::Integer(3));
        assert_eq!(bloodfall_bones(&t), 3);
        t.insert(BLOODFALL_BONES.into(), toml::Value::Integer(99));
        assert_eq!(bloodfall_bones(&t), 5);
        // Rule off: the game pays, whatever the bones.
        for b in [0, 1, 7] {
            assert_eq!(bloodfall_pay(1, b), BloodfallPay::Game);
        }
        // N = 3: health below 3 bones (bones kept), else 1 + 2 bones.
        assert_eq!(bloodfall_pay(3, 0), BloodfallPay::Health);
        assert_eq!(bloodfall_pay(3, 2), BloodfallPay::Health);
        assert_eq!(bloodfall_pay(3, 3), BloodfallPay::Extra(2));
        assert_eq!(bloodfall_pay(3, 10), BloodfallPay::Extra(2));
    }

    /// A fake skill def with `name` at +8 / +0x10.
    fn fake_def(name: &'static [u8]) -> Vec<u8> {
        let mut def = vec![0u8; 0x20];
        def[DEF_NAME..DEF_NAME + 8].copy_from_slice(&(name.as_ptr() as usize).to_le_bytes());
        def[DEF_NAME_LEN..DEF_NAME_LEN + 4].copy_from_slice(&(name.len() as i32).to_le_bytes());
        def
    }

    #[test]
    fn finds_bloodfall_by_skill_ref() {
        let bf = fake_def(b"skill_bloodfall");
        let lance = fake_def(b"skill_blood_lance");
        let longer = fake_def(b"skill_bloodfall_x");
        // SAFETY: fake defs, or 0.
        unsafe {
            assert!(is_bloodfall(bf.as_ptr() as usize));
            assert!(!is_bloodfall(lance.as_ptr() as usize));
            assert!(!is_bloodfall(longer.as_ptr() as usize));
            assert!(!is_bloodfall(0));
        }
        // A hero with two skills (lance, bloodfall) and an item with a
        // skill (bloodfall) in equipment slot 3.
        let mut list = [0u8; 2 * SKILL_ENTRY_SIZE];
        list[0..8].copy_from_slice(&(lance.as_ptr() as usize).to_le_bytes());
        list[SKILL_ENTRY_SIZE..SKILL_ENTRY_SIZE + 8]
            .copy_from_slice(&(bf.as_ptr() as usize).to_le_bytes());
        let mut item = vec![0u8; ITEM_HAS_SKILL + 4];
        item[ITEM_SKILL..ITEM_SKILL + 8].copy_from_slice(&(bf.as_ptr() as usize).to_le_bytes());
        item[ITEM_HAS_SKILL..ITEM_HAS_SKILL + 4].copy_from_slice(&1i32.to_le_bytes());
        let mut hero = vec![0u8; 0x300];
        hero[HERO_SKILL_COUNT..HERO_SKILL_COUNT + 4].copy_from_slice(&2i32.to_le_bytes());
        hero[HERO_SKILLS..HERO_SKILLS + 8].copy_from_slice(&(list.as_ptr() as usize).to_le_bytes());
        let slot3 = HERO_EQUIP + 3 * 8;
        hero[slot3..slot3 + 8].copy_from_slice(&(item.as_ptr() as usize).to_le_bytes());
        let h = hero.as_ptr() as usize;
        // SAFETY: fake buffers big enough for every read.
        unsafe {
            assert_eq!(skill_def(h, 0), Some(lance.as_ptr() as usize));
            assert_eq!(skill_def(h, 1), Some(bf.as_ptr() as usize));
            let by_slot = |s: u32| (u64::from(s) << 32) | 0xffff_ffff;
            assert_eq!(skill_def(h, by_slot(3)), Some(bf.as_ptr() as usize));
            assert_eq!(skill_def(h, by_slot(2)), None, "empty slot");
            assert_eq!(skill_def(h, by_slot(11)), None, "no such slot");
            assert_eq!(skill_def(h, u64::MAX), None, "no skill");
        }
    }

    /// A fake inventory item: type at +0x100, count at +0xd0.
    fn fake_item(ty: i32, count: i32) -> Vec<u8> {
        let mut it = vec![0u8; ITEM_TYPE + 4];
        it[ITEM_TYPE..ITEM_TYPE + 4].copy_from_slice(&ty.to_le_bytes());
        it[ITEM_COUNT..ITEM_COUNT + 4].copy_from_slice(&count.to_le_bytes());
        it
    }

    /// Stands in for the game's stack remover: subtracts from the count.
    unsafe extern "system" fn fake_remove(item: usize, _all: u8, n: i32) -> u64 {
        // SAFETY: a fake item.
        unsafe {
            let p = (item + ITEM_COUNT) as *mut i32;
            p.write_unaligned(p.read_unaligned() - n);
        }
        1
    }

    #[test]
    fn takes_extra_bones_stack_by_stack() {
        let _l = INV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let potion = fake_item(3, 5);
        let a = fake_item(ITEM_TYPE_BONE, 1);
        let b = fake_item(ITEM_TYPE_BONE, 4);
        let mut entries = [0u8; 3 * INV_ENTRY_SIZE];
        for (i, it) in [&potion, &a, &b].into_iter().enumerate() {
            let o = i * INV_ENTRY_SIZE;
            entries[o..o + 8].copy_from_slice(&(it.as_ptr() as usize).to_le_bytes());
        }
        let mut inv = [0u8; 0x10];
        inv[0..4].copy_from_slice(&3i32.to_le_bytes());
        inv[INV_ENTRIES..INV_ENTRIES + 8]
            .copy_from_slice(&(entries.as_ptr() as usize).to_le_bytes());
        INV_COUNT.store(inv.as_ptr() as usize, Ordering::Relaxed);
        REMOVE.store(fake_remove as RemoveFn as usize, Ordering::Relaxed);
        assert_eq!(bones(), 5);
        assert_eq!(first_bone_stack(), Some((a.as_ptr() as usize, 1)));
        assert_eq!(take_bones(2), 2);
        assert_eq!(bones(), 3);
        assert_eq!(take_bones(9), 3, "stops when out of bones");
        assert_eq!(bones(), 0);
        assert_eq!(take_bones(1), 0);
        INV_COUNT.store(0, Ordering::Relaxed);
        REMOVE.store(0, Ordering::Relaxed);
    }

    #[test]
    fn modes_default_toggle_and_sidecar() {
        let mut m = Modes {
            default: Some(PayMode::Health),
            ..Modes::default()
        };
        assert_eq!(m.get("2:Brazkin"), PayMode::Health);
        assert_eq!(m.toggle("2:Brazkin"), PayMode::Bones);
        assert_eq!(m.toggle("3:Other"), PayMode::Bones);
        assert_eq!(m.toggle("3:Other"), PayMode::Health);
        let mut st = ModSaveState::default();
        m.save(&mut st);
        assert_eq!(st.heroes.len(), 2);
        assert_eq!(st.heroes["2:Brazkin"]["mode"].as_str(), Some("bones"));

        // Loading replaces every choice; unknown values are dropped.
        let mut other = Modes::default();
        other.by_hero.insert("1:Gone".into(), PayMode::Health);
        let mut bad = toml::Table::new();
        bad.insert("mode".into(), toml::Value::String("blood".into()));
        st.heroes.insert("0:Bad".into(), bad);
        other.load(&st);
        assert_eq!(other.by_hero.len(), 2);
        assert_eq!(other.get("2:Brazkin"), PayMode::Bones);
        assert_eq!(other.get("3:Other"), PayMode::Health);
        assert_eq!(other.get("1:Gone"), PayMode::Bones);
    }

    #[test]
    fn badge_in_the_slot_corner() {
        let slot = egui::Rect::from_min_size(egui::pos2(525.0, 92.0), egui::vec2(29.0, 29.0));
        let b = badge_rect(slot);
        assert_eq!(b.max.x, slot.max.x);
        assert_eq!(b.min.y, slot.min.y);
        assert!(slot.contains_rect(b));
        assert_ne!(badge(PayMode::Bones).0, badge(PayMode::Health).0);
    }

    #[test]
    fn hide_and_restore_are_exact() {
        let _l = INV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut count: i32 = 7;
        INV_COUNT.store(&raw mut count as usize, Ordering::Relaxed);
        assert!(hide_bones());
        // SAFETY: a local.
        assert_eq!(unsafe { (&raw const count).read_volatile() }, 0);
        assert!(!hide_bones(), "no nested hiding");
        restore_bones();
        assert_eq!(unsafe { (&raw const count).read_volatile() }, 7);
        restore_bones(); // no-op
        assert_eq!(unsafe { (&raw const count).read_volatile() }, 7);
        INV_COUNT.store(0, Ordering::Relaxed);
    }
}
