//! Which skill the wheel picks (no game memory; unit-tested).
//!
//! A hero's selected skill is a pair of ints at Hero+0x288: (skill state
//! index, -1) for a class skill, (-1, equipment slot) for an item's skill.
//! The game resolves a pair the same way everywhere (the HUD slot icon,
//! CanCastSkill, the skill picker): the first int if it is a valid state
//! index, else the equipment slot.

/// A selected-skill pair as stored at Hero+0x288.
pub fn pair(index: i32, equip_slot: i32) -> u64 {
    (index as u32 as u64) | ((equip_slot as u32 as u64) << 32)
}

/// The pair's two ints.
pub fn split(p: u64) -> (i32, i32) {
    (p as u32 as i32, (p >> 32) as u32 as i32)
}

/// The pair as the game reads it: (index, -1) if the index is one of the
/// hero's `states` skill states, else (-1, slot).
pub fn normalize(p: u64, states: i32) -> u64 {
    let (index, slot) = split(p);
    if (0..states).contains(&index) {
        pair(index, -1)
    } else {
        pair(-1, slot)
    }
}

/// The pair the wheel selects: `steps` places on from `current` in
/// `choices` (the skills the game's picker offers, in its order), wrapping
/// around; positive is forward. `None` if nothing changes (no choices, or
/// only the one already selected). A selection that isn't in the list
/// starts from the first choice (forward) or the last (backward).
pub fn next(choices: &[u64], current: u64, states: i32, steps: i32) -> Option<u64> {
    if choices.is_empty() || steps == 0 {
        return None;
    }
    let cur = normalize(current, states);
    let n = choices.len() as i64;
    let to = match choices.iter().position(|&c| c == cur) {
        Some(at) => (at as i64 + steps as i64).rem_euclid(n),
        None if steps > 0 => (steps as i64 - 1).rem_euclid(n),
        None => (steps as i64).rem_euclid(n),
    };
    let p = choices[to as usize];
    (p != cur).then_some(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_round_trip() {
        assert_eq!(pair(3, -1), 0xffff_ffff_0000_0003);
        assert_eq!(pair(-1, 4), 0x0000_0004_ffff_ffff);
        assert_eq!(split(pair(-1, 4)), (-1, 4));
    }

    #[test]
    fn normalizes_like_the_game() {
        // A valid index wins over the slot.
        assert_eq!(normalize(pair(1, 7), 3), pair(1, -1));
        // An index past the states falls back to the slot.
        assert_eq!(normalize(pair(5, 2), 3), pair(-1, 2));
        assert_eq!(normalize(u64::MAX, 3), u64::MAX);
    }

    #[test]
    fn cycles_and_wraps() {
        let c = [pair(0, -1), pair(2, -1), pair(-1, 4)];
        assert_eq!(next(&c, pair(0, -1), 3, 1), Some(pair(2, -1)));
        assert_eq!(next(&c, pair(2, -1), 3, 1), Some(pair(-1, 4)));
        assert_eq!(next(&c, pair(-1, 4), 3, 1), Some(pair(0, -1)));
        assert_eq!(next(&c, pair(0, -1), 3, -1), Some(pair(-1, 4)));
        assert_eq!(next(&c, pair(0, -1), 3, 2), Some(pair(-1, 4)));
        assert_eq!(next(&c, pair(0, -1), 3, 3), None);
        assert_eq!(next(&c, pair(0, -1), 3, 0), None);
    }

    #[test]
    fn one_skill_or_none() {
        let one = [pair(0, -1)];
        assert_eq!(next(&one, pair(0, -1), 1, 1), None);
        assert_eq!(next(&one, pair(0, -1), 1, -1), None);
        // Nothing selected yet: the one skill gets selected.
        assert_eq!(next(&one, u64::MAX, 1, 1), Some(pair(0, -1)));
        assert_eq!(next(&[], u64::MAX, 0, 1), None);
    }

    #[test]
    fn unknown_selection_starts_at_an_end() {
        let c = [pair(0, -1), pair(1, -1), pair(2, -1)];
        // A passive or unlearned skill (index 3 of 4 states, not offered).
        assert_eq!(next(&c, pair(3, -1), 4, 1), Some(pair(0, -1)));
        assert_eq!(next(&c, pair(3, -1), 4, -1), Some(pair(2, -1)));
        assert_eq!(next(&c, u64::MAX, 4, 2), Some(pair(1, -1)));
    }
}
