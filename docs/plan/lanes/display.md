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

## What was built (code, unit tests; in-game evidence below)

### Runtime (additive; this lane owns the party-inventory piece)
- The party-inventory **lookup** was already in the runtime (done.md section 9 groundwork (3), 2026-12-11:
  core pattern `g_party_inventory`, `savehook::party_inventory()`, `inventory_items`), and the four mods already
  used it. What was missing was the typed scan, now in `savehook`: `ITEM_STACK_COUNT` (0xd0), `ITEM_TYPE` (0x100),
  `ITEM_TYPE_BONE` (16), `inventory_stacks_of_type(inv, ty)`, `inventory_count_of_type(inv, ty)` and
  `party_bones()`. `bloodmage-cost` (`bones()`, `first_bone_stack()`) uses them; same behaviour (negative stacks
  count 0; its tests unchanged in substance). `inventory-sort`, `weapon-swap` and `item-cooldowns` only test
  membership or need their own error paths, so they were left alone (not this lane's mods).
- `hud`: `bar_geometry()` (the `hud_hero_hpbar` sprite), `bar_centre()`, `hero_bar_centre(i, n)` and
  `outlined_text()`, moved out of `party-numbers` (which now calls them) for `bone-count`.

### `melee-accuracy` (one additive function, not otherwise touched)
- `pub unsafe fn base_hit_chance(hero, weapon) -> Option<i32>`: its formula's base for a plain melee attack while
  the mod is loaded (an `ACTIVE` flag set in `on_load`, cleared in a new `on_unload`). `enemy-health` depends on the
  crate for its hit line. Merge note: if another lane edits melee-accuracy, keep both.

### `bone-count` (new, QoL, on by default)
- Display only, no patterns of its own. For each living Blood Mage (class 6): the party's bones (`party_bones()`)
  centred on the empty second bar (`hud::hero_bar_centre(i, 1)`); `N bones` / `1 bone`, red at 0. With max mana
  > 0 (gear), `with_mana = beside` (default) puts it just right of the bar, `hide` skips that hero.
- Settings: `shown`, `toggle_key`, `toggle_pad`, `with_mana` (beside | hide), `text_size` (6).

### `hidden-stats`
- Armor-worth line in the Armor vs Melee / Ranged / Animals descriptions: "Each point of armor takes 0.6 damage
  off a hit: the hit loses 60% of this armor, rounded up over the total (8 armor: 5 less damage)." (60 verified:
  `global_params.hero_armor_damage_reduction = 60` in 1.0.7, code default 60.)
- Ranged text: Ranged Hit Chance's description says the target's ranged resistance cuts a ranged hit's physical
  damage (most enemies have some since 1.0.7), that the game's Physical Damage row leaves it out, and that
  `enemy-health` shows it per enemy. Ranged Damage and Ranged Damage Bonus say armor and ranged resistance come
  off afterwards. No number is hard-coded (ranged-balance may change the resists).
- Tooltip rename (setting `armor_tooltips`, default on, next launch): `item_info_part_blunt_protection` and
  `item_info_part_ranged_protection` in all 7 languages, one patch per language (`armor_tooltips_<lang>.toml`,
  built by `settings_patches`), each an `expect` of the game's current line then a `set`, separate from the rows'
  text patches. New names use each language's own word for the stats page's Armor (`stats_armor`):

  | lang | melee (game -> ours) | ranged (game -> ours) |
  | --- | --- | --- |
  | en | Melee protection -> Armor vs melee | Ranged protection -> Armor vs ranged |
  | de | Nahkampf-Schadensreduktion -> Rüstung gegen Nahkampf | Fernkampf-Schadensreduktion -> Rüstung gegen Fernkampf |
  | fr | Protection contre les dégâts de mêlée -> Armure en mêlée | Protection à distance -> Armure à distance |
  | es | Protección cuerpo a cuerpo -> Armadura cuerpo a cuerpo | Protección a distancia -> Armadura a distancia |
  | pl | Ochrona przed bronią białą -> Obrona przed bronią białą | Ochrona przed atakami dystansowymi -> Obrona przed atakami dystansowymi |
  | cs | Ochrana proti útokům zblízka -> Zbroj proti útokům zblízka | Ochrana proti útokům na dálku -> Zbroj proti útokům na dálku |
  | ru | Защита в ближнем бою -> Броня в ближнем бою | Защита от дальних атак -> Броня от дальних атак |

  All 7 are kept (no language fell back): each swaps the game's own protection word for its own Armor word and
  keeps the rest of the game's phrase. A test applies the patches to the installed 1.0.7 text tables
  (`UNDERKEEP_DIR`).
- Stale comment fixed (enemy hit 1.0.7 0x14012f700).

### `enemy-health` details
- In the status-row detour (game thread) it reads, per bar: armor through the game's `Monster::EffectiveArmor`
  (new optional pattern `monster_armor`, 0x1401e3db0, called by address; a leaf that only reads), evasion and
  melee/ranged evasion, resists (physical melee/ranged; fire, ice, lightning, blood, poison, void with the status
  modifiers mirrored from 0x1401e3e30), and the selected hero's hit (new optional pattern `selected_hero`,
  0x140442284, same as bloodmage-cost's). The hit mirrors the game: weapon in slot 4, ranged if
  `Item+0x120 == 5`; melee `base + Hero+0x164 - ev - melee ev` with base 100 or melee-accuracy's formula; ranged
  `Hero+0x168 - ev - ranged ev`; -50 blind; Lucky Farsight reroll `1-(1-p)^2`; clamp 0..100; "can't reach" for a
  back-row melee hero behind a living front hero without a reach weapon; no line for a weapon the hero can't use.
- Drawn as up to three lines under the status-icon row (`bar.max.y + bar.h + 1`): `Raven: 33% to hit (ranged)`,
  `Armor 4  Evasion 10 (+5 melee, +20 ranged)`, `Resists ranged 20%, fire 50%, poison -25%` (only non-zero).
- Settings: `details` (on), `hit_chance` (on), `details_size` (5). The mod itself stays off by default. A missing
  optional pattern drops only the armor or the hit line.

## Ready-to-paste README text

Mod table rows:

```
| `bone-count` | A Blood Mage's spells cost bones: the party's bone count under each Blood Mage's portrait. |
```

`bone-count` section:

```
### `bone-count`

A Blood Mage's spells cost one bone each (any bone in the party inventory; with none left they cost health), but
the game only shows bones as an inventory item. This mod writes the party's bone count under each Blood Mage's
portrait, in the bar below the health bar that a Blood Mage leaves empty ("12 bones", red at 0). On by default.

Settings: `shown` (the toggle key flips it), `toggle_key` / `toggle_pad` (unbound), `with_mana` (`beside`: if gear
gives the Blood Mage mana, the count goes just right of the mana bar; `hide`: no count then), `text_size` (6).
```

Addition to the `enemy-health` section:

```
With `details` on (default), three small lines go under each enemy's bar, below its status icons:
the selected hero's real chance to hit that enemy with the attack button ("Raven: 63% to hit (ranged)", or
"can't reach" for a melee hero in the back row), the enemy's armor and evasion ("Armor 4  Evasion 10 (+20
ranged)"), and the resistances it has ("Resists ranged 20%, fire 50%"). The hit chance is the game's own roll:
evasion, blindness and Lucky Farsight's second roll included, and melee-accuracy's formula when that mod is on.
Armor comes off each of your hits point for point (less your armor pierce); a resistance takes that percent of
the damage. Since game 1.0.7 most enemies resist part of ranged damage, which the character screen doesn't show.
Settings: `details`, `hit_chance`, `details_size` (5).
```

Addition to the `hidden-stats` section:

```
The Armor rows say what a point of armor is worth (it takes 0.6 damage off a hit, rounded up over the total), and
the ranged rows say that the target's ranged resistance comes off a ranged hit too (the enemy-health mod shows each
enemy's). Setting `armor_tooltips` (on): item tooltips call melee and ranged protection "Armor vs melee" and "Armor
vs ranged", in all of the game's languages, since that is what they are (next launch).
```

## In-game evidence (Proton, 2026-12-12 02:55-03:05, branch at 182c54b, one launch)

Setup: save_quick (Fangroot Forest) patched before launch: Slimethor -> Wizard (level 10, WIS 10, Archmage Hat in
slot 0, the wizard skill list), Raven -> Blood Mage (level 10, dagger in slot 4, the blood mage list with Blood Lance
1, mana 0), +10 `item_bones01`. Config as found (enemy-health and melee-accuracy on). Save, config and DLL restored
after; language set back to English. Log: every pattern resolved (incl. the new optional `monster_armor` 0x1e3db0
and `selected_hero` 0x442284), all mods active, no pattern miss, no panic, "clean exit"; data patches "applied 4
of 4" for each of the 7 `text_common_<lang>` tables.

- **bone-count**: "132 bones" centred on Raven's empty second bar (122 in the save + 10), legible at 3440x1440.
  Blood Lance cast: bloodmage-cost logged `2:Raven cast (bones mode, cost 6): hp 20 -> 20, bones 132 -> 131`, the
  HUD showed "131 bones"; a second cast `131 -> 130`, HUD "130 bones". Not tried: 0 bones (red), `with_mana`.
- **bloodmage-cost** on the runtime scan: bones counted and taken as before (log lines above).
- **party-numbers** on the moved hud helpers: numbers on all four portraits' bars as before.
- **hidden-stats Spell Mana Cost on a Wizard** (backlog section 6 open line): Slimethor, Wizard with the Archmage
  Hat: "Spell Mana Cost -2". Done.
- **hidden-stats texts**: Armor vs Melee's description shows the Armor-worth sentence; Ranged Hit Chance's shows
  the ranged-resistance paragraph.
- **Tooltip rename**: English: Gravemantle Cloak "Armor vs melee +2", Buckler "Armor vs ranged +1". Language
  switched live in Game Settings (no restart needed): German "Rüstung gegen Nahkampf +2" / "Rüstung gegen Fernkampf
  +1"; French "Armure en mêlée +2" / "Armure à distance +1"; no overflow. Not looked at: es, pl, cs, ru (patches
  applied per the log; the install test checks their text).
- **enemy-health details** on a Burrower (def: armor 2, evasion 15, ranged 30, fire/ice/lightning/blood 10, poison
  30): under the bar and its one status icon: "Armor 2  Evasion 15", "Resists ranged 30%, fire 10%, ice 10%,
  lightning 10%, blood 10%, poison 30%" (matches the def). Hit line by selected hero (right stick):
  Flandall "100% to hit (melee)" (melee-accuracy base 122 - 15, clamped), Slimethor "93% to hit (melee)"
  (melee-accuracy logged base 108 for his attack: 108 - 15 = 93), Raven "can't reach (melee)" (dagger in the back
  row; clicking her weapon gave the game's "Out of Reach"), Creaux "100% to hit (ranged)" (DEX 12, Lucky Farsight).
  Not tried: an enemy with several status icons (bleed did not land), two enemies side by side, blindness.
