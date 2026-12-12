# Lane `display` (night run 2026-12-12)

Items: ranged QoL display (`enemy-health` details, `hidden-stats` ranged text), protection text (Armor-worth line,
tooltip rename in 7 languages), `bone-count` (with the party-inventory helper in the runtime), `hidden-stats` Spell
Mana Cost on a Wizard. Game 1.0.7 (exe sha256 97d0124c...), Ghidra copy `~/snap/ghidra/common/uk5-night-display`.
Addresses are 1.0.7 VAs.

## RE findings (1.0.7, verified in code)

- **Party and heroes.** `g_party` = 0x140441728 (core pattern), hero 0 at 0x140441738, 0x2d0 per hero.
  `Hero+4` is the hero's position (0, 1 front; 2, 3 back). The weapon the attack button uses is **equipment slot 4**
  (`Hero+0x230`; the round action 0x1401c7580 reads `0x140441968 + i x 0x2d0`).
- **Melee or ranged.** The round action calls the ranged driver 0x140133ce0 when that weapon exists and
  `Item+0x120 == 5` (ItemParams' first field), else the melee driver 0x1401328d0 (also unarmed).
- **Melee hit** (0x140130e10, at 0x140130f45): `chance = 100 + Hero+0x164 - Monster+0x134 - Monster+0x130`
  (-50 instead of the 100 bonus while the hero has status 0x1000007, blind); hit if `rand(1..100) <= chance`.
  A back-row hero (position 2 or 3) whose front hero (hero struct 0 or 1) is valid (`+0`) with HP > 0 can't melee
  unless the weapon has reach (`Item+0x439`): "tutorial_out_of_reach".
- **Ranged hit** (0x140134690): `chance = Hero+0x168 - Monster+0x138 - Monster+0x130`, -50 blind; a miss is rolled
  again once if the hero has an equipped, usable item whose features (`Item+0x444`, 3 x 0xc) include 0x11
  (0x1401804b0: slots 0..10, CanUseItem 0x14017cec0). So the chance is `1 - (1 - p)^2` with that item.
- **Monster fields** (Monster Init 0x1401df400): armor `+0x12c`, evasion `+0x130`, melee evasion `+0x134`, ranged
  evasion `+0x138`, resists fire `+0x13c`, ice `+0x140`, lightning `+0x144`, blood `+0x148`, poison `+0x14c`, void
  `+0x150`, melee physical `+0x154`, ranged physical `+0x158`; immunities bytes from `+0x15c` (critical) on.
- **Damage to a monster** (TakeDamage 0x1401e5ee0): physical melee/ranged `dmg x (100 - min(100, res)) / 100`
  (rounded); elements 1 fire, 2 ice, 3 poison (at least 1 damage), 4 lightning, 5 blood, 6 void use the resist
  **plus** the monster's status modifiers (0x1401e3e30: per status entry, stride 0x2d0, list count `Monster+0x2a8`,
  data `+0x2b0`: `base[i]` at entry `+0x290 + 4i` plus `(max(0, entry+0xc - 1) + entry+0x10) x inc[i]` at
  `+0x2b0 + 4i`; i = 2 fire, 3 ice, 4 lightning, 5 blood, 6 poison, 7 void).
- **Monster armor** comes off a hero's hit **1:1** (after the % bonuses), minus the hero's armor pierce (weapon
  `Item+0x14c` + skill + `Hero+0x178` melee / `+0x17c` ranged), floored at 0. Its effective value is
  `Monster::EffectiveArmor` 0x1401e3db0: `max(0, +0x12c - power of status 0x1000019 + [0x140442334])` (a pure
  leaf function; `0x140442334` = `g_party + 0xc0c`, has no direct writer in the code).
- **Armor worth (heroes)**: the enemy hit 0x14012f700 takes `ceil(armor x hero_armor_damage_reduction / 100)` off
  the hit; `global_params.hero_armor_damage_reduction = 60` in 1.0.7's `def/def.txt` (code default 60). So a
  point of a hero's Armor is worth 0.6 damage (rounded up over the total). Monsters' armor is not scaled.
- **Tooltip lines** (`text_common_<lang>`): `item_info_part_blunt_protection` / `item_info_part_ranged_protection`.
