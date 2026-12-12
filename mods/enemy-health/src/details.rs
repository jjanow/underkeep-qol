//! The details line under an enemy's bar: its defenses and the selected
//! hero's real chance to hit it (game 1.0.7; code addresses are 1.0.7 VAs).
//!
//! # Defenses (Monster Init 0x1401df400 fills them from `def_enemy`)
//! - armor `Monster+0x12c`; what a hit meets is `Monster::EffectiveArmor`
//!   (0x1401e3db0, pattern `monster_armor`): the armor minus the power of
//!   status 0x1000019 plus a party-wide add, at least 0. It comes off a
//!   hero's hit point for point (after the percent bonuses), less the hero's
//!   armor pierce.
//! - evasion `+0x130`, melee evasion `+0x134`, ranged evasion `+0x138`.
//! - resistances in percent of the damage (TakeDamage 0x1401e5ee0, capped at
//!   100): physical melee `+0x154`, physical ranged `+0x158`; fire `+0x13c`,
//!   ice `+0x140`, lightning `+0x144`, blood `+0x148`, poison `+0x14c`, void
//!   `+0x150`. The six elements also get the monster's status modifiers
//!   (0x1401e3e30), mirrored in [`status_mods`].
//!
//! # The hit chance (the round action 0x1401c7580 picks the attack)
//! The attack button uses the hero's weapon in equipment slot 4
//! (`Hero+0x230`): a ranged attack if it is a ranged weapon (`Item+0x120`
//! == 5), else melee (also unarmed). A hit is `rand(1..=100) <= chance`:
//! - melee (0x140130e10): `100 + Hero+0x164 - evasion - melee evasion`, 50
//!   instead of 100 while the hero is blind (status 0x1000007). With the
//!   `melee-accuracy` mod loaded its formula replaces the 100. A back-row
//!   hero (position `Hero+4` 2 or 3) can't reach while the hero in front
//!   (hero struct 0 or 1) lives, unless the weapon has reach (`Item+0x439`).
//! - ranged (0x140134690): `Hero+0x168 - evasion - ranged evasion`, -50
//!   blind; a miss is rolled again if the hero wears a usable item with
//!   feature 0x11 (0x1401804b0), so `1 - (1 - p)^2`.

use uk_qol_runtime::game;
use uk_qol_runtime::savehook;

// Monster fields (1.0.7).
/// Raw armor (what [`defenses`] shows is the game's effective value).
#[cfg(test)]
const M_ARMOR: usize = 0x12c;
const M_EVASION: usize = 0x130;
const M_EVASION_MELEE: usize = 0x134;
const M_EVASION_RANGED: usize = 0x138;
const M_RES_FIRE: usize = 0x13c;
const M_RES_MELEE: usize = 0x154;
const M_RES_RANGED: usize = 0x158;
const M_STATUS_COUNT: usize = 0x2a8;
const M_STATUS_DATA: usize = 0x2b0;
/// A status entry (monsters and heroes alike).
const STATUS_SIZE: usize = 0x2d0;
const STATUS_LEVEL: usize = 0xc;
const STATUS_STACKS: usize = 0x10;
const STATUS_RES_BASE: usize = 0x290;
const STATUS_RES_STEP: usize = 0x2b0;

// Hero fields (1.0.7).
const H_VALID: usize = 0x00; // u8
const H_POSITION: usize = 0x04;
const H_RACE: usize = 0x90;
const H_CLASS: usize = 0x94;
const H_HP: usize = 0xfc;
const H_STR: usize = 0x10c;
const H_DEX: usize = 0x110;
const H_END: usize = 0x114;
const H_WIS: usize = 0x118;
const H_MELEE_HIT: usize = 0x164;
const H_RANGED_HIT: usize = 0x168;
const H_EQUIP: usize = 0x210;
const EQUIP_SLOTS: usize = 11;
const SLOT_WEAPON: usize = 4;
const H_STATUS_COUNT: usize = 0x2b0;
const H_STATUS_DATA: usize = 0x2b8;
const STATUS_BLIND: i32 = 0x1000007;

// Item fields (1.0.7).
const I_TYPE: usize = 0x100;
const I_PARAMS: usize = 0x120;
const I_REACH: usize = 0x439; // u8
const I_FEATURES: usize = 0x444; // 3 x {i32 id, i32, i32 value}
const ITEM_TYPE_ARMOR: i32 = 5;
const WEAPON_RANGED: i32 = 5;
const FEATURE_REROLL: i32 = 0x11;

/// The elements in the game's order of resist fields, with the index of
/// each one's status modifier ([`status_mods`]).
pub const ELEMENTS: [(&str, usize); 6] = [
    ("fire", 2),
    ("ice", 3),
    ("lightning", 4),
    ("blood", 5),
    ("poison", 6),
    ("void", 7),
];

/// A monster's defenses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Defenses {
    /// What a hit meets, if the game's function was found.
    pub armor: Option<i32>,
    pub evasion: i32,
    pub evasion_melee: i32,
    pub evasion_ranged: i32,
    pub res_melee: i32,
    pub res_ranged: i32,
    /// [`ELEMENTS`]' resistances, status modifiers in.
    pub res_elements: [i32; 6],
}

/// How the selected hero would attack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attack {
    Melee,
    Ranged,
}

/// The selected hero's attack on the monster.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub hero: String,
    pub attack: Attack,
    /// Percent; `None`: a melee hero in the back row can't reach.
    pub chance: Option<i32>,
}

/// Reads an `i32`; `None` if unreadable.
///
/// # Safety
/// Off Windows the address must be valid memory.
unsafe fn r32(at: usize) -> Option<i32> {
    // SAFETY: forwarded; checked read.
    unsafe { game::read::<i32>(at) }
}

/// # Safety
/// As for [`r32`].
unsafe fn r8(at: usize) -> Option<u8> {
    // SAFETY: forwarded; checked read.
    unsafe { game::read::<u8>(at) }
}

/// # Safety
/// As for [`r32`].
unsafe fn rptr(at: usize) -> Option<usize> {
    // SAFETY: forwarded; checked read.
    unsafe { game::read::<usize>(at) }
}

/// The resistance modifiers of a status list (`count` entries at `data`),
/// as the game adds them up (0x1401e3e30): per entry, `base[i]` plus
/// `(max(0, level - 1) + stacks) x step[i]`.
///
/// # Safety
/// The list must be the game's (reads are checked).
pub unsafe fn status_mods(count: i32, data: usize) -> Option<[i32; 8]> {
    let mut out = [0i32; 8];
    if count <= 0 {
        return Some(out);
    }
    // SAFETY: checked reads within the list.
    unsafe {
        for e in 0..count.min(64) as usize {
            let at = data + e * STATUS_SIZE;
            let n = (r32(at + STATUS_LEVEL)? - 1).max(0) + r32(at + STATUS_STACKS)?;
            for (i, o) in out.iter_mut().enumerate() {
                let base = r32(at + STATUS_RES_BASE + 4 * i)?;
                let step = r32(at + STATUS_RES_STEP + 4 * i)?;
                *o = o.wrapping_add(base).wrapping_add(n.wrapping_mul(step));
            }
        }
    }
    Some(out)
}

/// Reads a monster's defenses; `armor` is the game's effective armor (or
/// `None` when the function wasn't found).
///
/// # Safety
/// `m` must be a live Monster (reads are checked).
pub unsafe fn defenses(m: usize, armor: Option<i32>) -> Option<Defenses> {
    // SAFETY: checked reads of the monster.
    unsafe {
        let mods = status_mods(r32(m + M_STATUS_COUNT)?, rptr(m + M_STATUS_DATA)?)?;
        let mut res_elements = [0; 6];
        for (i, (_, mi)) in ELEMENTS.iter().enumerate() {
            res_elements[i] = r32(m + M_RES_FIRE + 4 * i)?.wrapping_add(mods[*mi]);
        }
        let res_melee = r32(m + M_RES_MELEE)?;
        let res_ranged = r32(m + M_RES_RANGED)?;
        // With `ranged-balance` on, what a hero's shot really meets.
        let res_ranged = uk_qol_mod_ranged_balance::effective_ranged_resist(res_ranged, res_melee)
            .unwrap_or(res_ranged);
        Some(Defenses {
            armor,
            evasion: r32(m + M_EVASION)?,
            evasion_melee: r32(m + M_EVASION_MELEE)?,
            evasion_ranged: r32(m + M_EVASION_RANGED)?,
            res_melee,
            res_ranged,
            res_elements,
        })
    }
}

/// The game's raw armor field (tests).
#[cfg(test)]
///
/// # Safety
/// As for [`defenses`].
pub unsafe fn raw_armor(m: usize) -> Option<i32> {
    // SAFETY: forwarded.
    unsafe { r32(m + M_ARMOR) }
}

/// `Hero::CanUseItem` (0x14017cec0, no side effects): race 3 can't wear
/// armor; the item's class (0xffff any) and stat needs must be met (stats
/// below 0 count as 0).
///
/// # Safety
/// `h` a live Hero, `item` a live Item (reads are checked).
pub unsafe fn can_use(h: usize, item: usize) -> Option<bool> {
    // SAFETY: checked reads.
    unsafe {
        if r32(h + H_RACE)? == 3 && r32(item + I_TYPE)? == ITEM_TYPE_ARMOR {
            return Some(false);
        }
        let p = item + I_PARAMS;
        let class = r32(p + 8)?;
        if class != 0xffff && class != r32(h + H_CLASS)? {
            return Some(false);
        }
        for (req, stat) in [(0xc, H_STR), (0x10, H_DEX), (0x14, H_WIS), (0x18, H_END)] {
            if r32(p + req)? > r32(h + stat)?.max(0) {
                return Some(false);
            }
        }
        Some(true)
    }
}

/// Whether the hero has status `id`.
///
/// # Safety
/// `h` a live Hero.
unsafe fn has_status(h: usize, id: i32) -> Option<bool> {
    // SAFETY: checked reads of the hero's status list.
    unsafe {
        let n = r32(h + H_STATUS_COUNT)?;
        if n <= 0 {
            return Some(false);
        }
        let data = rptr(h + H_STATUS_DATA)?;
        for i in 0..n.min(64) as usize {
            if r32(data + i * STATUS_SIZE)? == id {
                return Some(true);
            }
        }
        Some(false)
    }
}

/// Whether the hero wears a usable item with feature `f` (0x1401804b0).
///
/// # Safety
/// `h` a live Hero.
unsafe fn has_feature(h: usize, f: i32) -> Option<bool> {
    // SAFETY: checked reads of the equipment.
    unsafe {
        for slot in 0..EQUIP_SLOTS {
            let item = rptr(h + H_EQUIP + slot * 8)?;
            if item == 0 {
                continue;
            }
            for k in 0..3 {
                if r32(item + I_FEATURES + k * 0xc)? == f {
                    if can_use(h, item)? {
                        return Some(true);
                    }
                    break;
                }
            }
        }
        Some(false)
    }
}

/// The chance in percent from the game's roll value `c` (hit when
/// `rand(1..=100) <= c`), rolled twice if `reroll`.
pub fn percent(c: i32, reroll: bool) -> i32 {
    let p = f64::from(c.clamp(0, 100)) / 100.0;
    let p = if reroll {
        1.0 - (1.0 - p) * (1.0 - p)
    } else {
        p
    };
    (p * 100.0).round() as i32
}

/// The attack and chance of the hero at `h` on a monster with `d`;
/// `party` is the party struct (for the hero in front), `melee_base` the
/// base chance in place of the game's 100 (melee-accuracy), if any. `None`
/// if the hero can't attack (dead, or a weapon they can't use).
///
/// # Safety
/// `h` a live party Hero, `party` the party struct.
pub unsafe fn hit(
    h: usize,
    party: usize,
    d: &Defenses,
    melee_base: impl FnOnce(usize, usize) -> Option<i32>,
) -> Option<(Attack, Option<i32>)> {
    // SAFETY: checked reads of the hero, its weapon and the party.
    unsafe {
        if r32(h + H_HP)? <= 0 {
            return None;
        }
        let weapon = rptr(h + H_EQUIP + SLOT_WEAPON * 8)?;
        if weapon != 0 && !can_use(h, weapon)? {
            return None;
        }
        let blind = if has_status(h, STATUS_BLIND)? { 50 } else { 0 };
        if weapon != 0 && r32(weapon + I_PARAMS)? == WEAPON_RANGED {
            let c = r32(h + H_RANGED_HIT)? - d.evasion_ranged - d.evasion - blind;
            return Some((
                Attack::Ranged,
                Some(percent(c, has_feature(h, FEATURE_REROLL)?)),
            ));
        }
        let pos = r32(h + H_POSITION)?;
        if (2..=3).contains(&pos) {
            let front = party + savehook::PARTY_HEROES + (pos as usize - 2) * savehook::HERO_SIZE;
            let reach = weapon != 0 && r8(weapon + I_REACH)? != 0;
            if !reach && r8(front + H_VALID)? != 0 && r32(front + H_HP)? >= 1 {
                return Some((Attack::Melee, None));
            }
        }
        let base = melee_base(h, weapon).unwrap_or(100);
        let c = base + r32(h + H_MELEE_HIT)? - d.evasion_melee - d.evasion - blind;
        Some((Attack::Melee, Some(percent(c, false))))
    }
}

/// The details' text lines (top to bottom). `hit` is shown first.
pub fn lines(d: &Defenses, hit: Option<&Hit>) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(h) = hit {
        let kind = match h.attack {
            Attack::Melee => "melee",
            Attack::Ranged => "ranged",
        };
        out.push(match h.chance {
            Some(c) => format!("{}: {c}% to hit ({kind})", h.hero),
            None => format!("{}: can't reach ({kind})", h.hero),
        });
    }
    let mut def = Vec::new();
    if let Some(a) = d.armor {
        def.push(format!("Armor {a}"));
    }
    let mut ev = format!("Evasion {}", d.evasion);
    let extra: Vec<String> = [("melee", d.evasion_melee), ("ranged", d.evasion_ranged)]
        .iter()
        .filter(|(_, v)| *v != 0)
        .map(|(k, v)| format!("{v:+} {k}"))
        .collect();
    if !extra.is_empty() {
        ev.push_str(&format!(" ({})", extra.join(", ")));
    }
    def.push(ev);
    out.push(def.join("  "));
    let res: Vec<String> = [("melee", d.res_melee), ("ranged", d.res_ranged)]
        .into_iter()
        .chain(ELEMENTS.iter().map(|(k, _)| *k).zip(d.res_elements))
        .filter(|(_, v)| *v != 0)
        .map(|(k, v)| format!("{k} {v}%"))
        .collect();
    out.push(if res.is_empty() {
        "Resists nothing".into()
    } else {
        format!("Resists {}", res.join(", "))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(b: &mut [u8], off: usize, v: i32) {
        b[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }

    fn put_ptr(b: &mut [u8], off: usize, v: usize) {
        b[off..off + 8].copy_from_slice(&v.to_le_bytes());
    }

    fn defs() -> Defenses {
        Defenses {
            armor: Some(4),
            evasion: 10,
            evasion_melee: 5,
            evasion_ranged: 20,
            res_melee: 0,
            res_ranged: 20,
            res_elements: [50, 0, 0, 0, -25, 0],
        }
    }

    #[test]
    fn reads_a_monster_with_a_status() {
        let mut status = vec![0u8; STATUS_SIZE];
        put(&mut status, STATUS_LEVEL, 2);
        put(&mut status, STATUS_STACKS, 1);
        // fire: base -10, step -5 -> -10 + 2 x -5 = -20.
        put(&mut status, STATUS_RES_BASE + 8, -10);
        put(&mut status, STATUS_RES_STEP + 8, -5);
        let mut m = vec![0u8; 0x300];
        put(&mut m, M_ARMOR, 3);
        put(&mut m, M_EVASION, 10);
        put(&mut m, M_EVASION_MELEE, 5);
        put(&mut m, M_EVASION_RANGED, 20);
        put(&mut m, M_RES_FIRE, 50);
        put(&mut m, M_RES_FIRE + 4 * 4, -25); // poison
        put(&mut m, M_RES_RANGED, 20);
        put(&mut m, M_STATUS_COUNT, 1);
        put_ptr(&mut m, M_STATUS_DATA, status.as_ptr() as usize);
        // SAFETY: local buffers.
        let d = unsafe { defenses(m.as_ptr() as usize, Some(4)) }.unwrap();
        assert_eq!(
            d,
            Defenses {
                res_elements: [30, 0, 0, 0, -25, 0],
                ..defs()
            }
        );
        assert_eq!(unsafe { raw_armor(m.as_ptr() as usize) }, Some(3));
    }

    #[test]
    fn percents() {
        assert_eq!(percent(63, false), 63);
        assert_eq!(percent(130, false), 100);
        assert_eq!(percent(-5, false), 0);
        assert_eq!(percent(50, true), 75);
        assert_eq!(percent(63, true), 86);
    }

    /// A party of two heroes (front 0, back 1 at position 2... laid out as
    /// the game's party struct) for the hit tests.
    struct Party {
        buf: Vec<u8>,
    }

    impl Party {
        fn new() -> Party {
            Party {
                buf: vec![0u8; savehook::PARTY_HEROES + 4 * savehook::HERO_SIZE],
            }
        }
        fn hero(&mut self, i: usize) -> &mut [u8] {
            let o = savehook::PARTY_HEROES + i * savehook::HERO_SIZE;
            &mut self.buf[o..o + savehook::HERO_SIZE]
        }
        fn at(&self, i: usize) -> usize {
            self.buf.as_ptr() as usize + savehook::PARTY_HEROES + i * savehook::HERO_SIZE
        }
    }

    fn weapon(ranged: bool, reach: bool, feature: i32) -> Vec<u8> {
        let mut w = vec![0u8; 0x470];
        put(&mut w, I_PARAMS, if ranged { WEAPON_RANGED } else { 1 });
        put(&mut w, I_PARAMS + 8, 0xffff);
        w[I_REACH] = reach as u8;
        put(&mut w, I_FEATURES, feature);
        w
    }

    #[test]
    fn hit_chances() {
        let d = defs();
        let mut party = Party::new();
        let bow = weapon(true, false, 0);
        let sword = weapon(false, false, 0);
        let spear = weapon(false, true, 0);
        let farsight = weapon(false, false, FEATURE_REROLL);
        let no_base = |_, _| None;
        // Hero 0, front, alive, a sword: 100 + 10 - 5 - 10.
        {
            let h = party.hero(0);
            h[H_VALID] = 1;
            put(h, H_HP, 20);
            put(h, H_MELEE_HIT, 10);
            put(h, H_RANGED_HIT, 63);
            put_ptr(h, H_EQUIP + SLOT_WEAPON * 8, sword.as_ptr() as usize);
        }
        let p = party.buf.as_ptr() as usize;
        // SAFETY: local buffers laid out like the game's.
        unsafe {
            assert_eq!(
                hit(party.at(0), p, &d, no_base),
                Some((Attack::Melee, Some(95)))
            );
            // melee-accuracy's base instead of 100.
            assert_eq!(
                hit(party.at(0), p, &d, |_, _| Some(80)),
                Some((Attack::Melee, Some(75)))
            );
        }
        // A bow: 63 - 20 - 10.
        put_ptr(
            party.hero(0),
            H_EQUIP + SLOT_WEAPON * 8,
            bow.as_ptr() as usize,
        );
        unsafe {
            assert_eq!(
                hit(party.at(0), p, &d, no_base),
                Some((Attack::Ranged, Some(33)))
            );
        }
        // Lucky Farsight (feature 0x11) worn: rolled twice.
        put_ptr(party.hero(0), H_EQUIP, farsight.as_ptr() as usize);
        unsafe {
            assert_eq!(
                hit(party.at(0), p, &d, no_base),
                Some((Attack::Ranged, Some(55)))
            );
        }
        // Hero 2 in the back row (position 2) behind the living hero 0.
        {
            let h = party.hero(2);
            h[H_VALID] = 1;
            put(h, H_POSITION, 2);
            put(h, H_HP, 5);
            put_ptr(h, H_EQUIP + SLOT_WEAPON * 8, sword.as_ptr() as usize);
        }
        unsafe {
            assert_eq!(
                hit(party.at(2), p, &d, no_base),
                Some((Attack::Melee, None))
            );
        }
        put_ptr(
            party.hero(2),
            H_EQUIP + SLOT_WEAPON * 8,
            spear.as_ptr() as usize,
        );
        unsafe {
            assert_eq!(
                hit(party.at(2), p, &d, no_base),
                Some((Attack::Melee, Some(85)))
            );
        }
        // Unarmed in the back row with hero 0 dead: reaches.
        put_ptr(party.hero(2), H_EQUIP + SLOT_WEAPON * 8, 0);
        put(party.hero(0), H_HP, 0);
        unsafe {
            assert_eq!(
                hit(party.at(2), p, &d, no_base),
                Some((Attack::Melee, Some(85)))
            );
            // A dead hero: nothing.
            assert_eq!(hit(party.at(0), p, &d, no_base), None);
        }
        // Blind: 50 off.
        let mut blind = vec![0u8; STATUS_SIZE];
        put(&mut blind, 0, STATUS_BLIND);
        put(party.hero(2), H_STATUS_COUNT, 1);
        put_ptr(party.hero(2), H_STATUS_DATA, blind.as_ptr() as usize);
        unsafe {
            assert_eq!(
                hit(party.at(2), p, &d, no_base),
                Some((Attack::Melee, Some(35)))
            );
        }
        // A weapon the hero can't use (class 3 only, hero class 0): no line.
        let mut wrong = weapon(false, false, 0);
        put(&mut wrong, I_PARAMS + 8, 3);
        put_ptr(
            party.hero(2),
            H_EQUIP + SLOT_WEAPON * 8,
            wrong.as_ptr() as usize,
        );
        unsafe {
            assert_eq!(hit(party.at(2), p, &d, no_base), None);
        }
    }

    #[test]
    fn text_lines() {
        let d = defs();
        let h = Hit {
            hero: "Raven".into(),
            attack: Attack::Ranged,
            chance: Some(33),
        };
        assert_eq!(
            lines(&d, Some(&h)),
            vec![
                "Raven: 33% to hit (ranged)".to_string(),
                "Armor 4  Evasion 10 (+5 melee, +20 ranged)".into(),
                "Resists ranged 20%, fire 50%, poison -25%".into(),
            ]
        );
        let none = Defenses {
            armor: None,
            ..Defenses::default()
        };
        let reach = Hit {
            hero: "Flandall".into(),
            attack: Attack::Melee,
            chance: None,
        };
        assert_eq!(
            lines(&none, Some(&reach)),
            vec![
                "Flandall: can't reach (melee)".to_string(),
                "Evasion 0".into(),
                "Resists nothing".into(),
            ]
        );
    }
}
