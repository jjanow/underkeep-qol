# Lane `ranged` (night run 2026-12-12)

Items: `ranged-balance` (backlog.md section 9, Ranged, second part) with `melee-accuracy`'s `ranged_mirror`;
follow-ups (a) CanCastSkill as a shared point for `feel-the-flow`'s `spell_cost`, (b) Bloodfall's tooltip with
`bloodmage-cost`'s `bloodfall_bones`. Game 1.0.7 (exe sha256 97d0124c...), addresses are 1.0.7 VAs.

## Runtime: `Point::CanCastSkill` (new shared point)

- `Hero::CanCastSkill(Hero*, u64 skill_ref) -> int` 0x140182300, core pattern `can_cast_skill` (moved from
  `bloodmage-cost`'s patterns.toml to `crates/runtime/patterns/core.toml`; same bytes). Appended at the end of
  `Point::ALL` (index 6, `detour_6`); `corehooks` name list and address test (0x182300) updated. Additive: no
  existing point changed.
- What it does (decompiled): resolves the skill ref (low dword = index into the hero's skill list `+0x280`,
  0x18-byte states; out of range: high dword = equipment slot `+0x210 + 8 * slot`, the item's skill state at
  `Item+0xd8` when `Item+0x5a0` != 0), then returns 2 (no skill), 3 (silenced: status 0x18, or def+0x5b4),
  4 (level < 1), 5 (hero level < def+0x34), 7 (item not usable), 0x0c-0x15 (wrong weapon kind, def+0x30),
  6 (cooldown), then the cost by class: cost = `def+0x40 + def+0x44 * (level - 1)` (when > 0); Blood Mage:
  any bone -> 0, else `hp <= cost` -> 8; Zeal (class 1) -> 9; stamina classes (0, 2, 3) -> 10; mana classes
  (4, 5): +1 under status 0xa0, minus the equipped items' feature 9 values, raised to 1 if below 0, `mana
  (+0x104) < cost` -> 11. The cost is computed inside, not passed.
- PaySkillCost (0x140185c80) applies the same +1 / feature 9 / floor 1 to the cost it is given, so
  `feel-the-flow`'s cut of the base cost is consistent between the two.
- `bloodmage-cost` now subscribes to the point instead of its own plain detour (the runtime refuses two hooks on
  one address). Behaviour unchanged: it hides the bones around `next` for a Blood Mage paying with health or for
  a Bloodfall it can't pay in bones. **Display lane, merge note:** this touches `bloodmage-cost`'s
  `can_cast_skill` function and `on_load` (and its patterns.toml loses `can_cast_skill`); the bone scan itself
  (`bones()`, `hide_bones`) is untouched.

## (a) `feel-the-flow` `spell_cost`: start a cast at the reduced mana

- New callback on `Point::CanCastSkill`: in `spell_cost` mode, for a party hero of a mana class with the skill, it
  computes the skill's base cost as the game does (`base_cost`: def+0x40 + def+0x44 * (level - 1), the skill
  ref resolved like the game) and raises `Hero+0x104` (mana) by `base - cut_cost(base, cut)` for the length of
  the call, then puts it back (only if it still holds the raised value). So `mana >= cost - cut`, exactly the
  check of the cost PaySkillCost will take. The party check is pointer arithmetic on `g_party` (no reads): the
  HUD calls CanCastSkill every frame. No log line per call.
- Tooltip: the skill tooltip still shows the full cost (left as is; would need the cost-line builder below and a
  number written into a fresh String).
- Manifest and module doc no longer say "still needs the full cost".

## (b) Bloodfall's tooltip shows `bloodfall_bones`

- The "1 bone" is not Bloodfall's own text: the cost line comes from `skill_stat_bloodmage_cost` in
  `text/text_common_<lang>.txt`, shared by every Blood Mage skill, `{color_hp}Cost{a:right}{color_value}
  {sprite:hud_symbol_bone}1 {color_hp} {sprite:hud_symbol_blood_magic}{skill_cost}` (the `1` is literal, in all
  7 languages, Czech included). A text patch would change every Blood Mage skill.
- The builder: 0x140244400 `(String* out, SkillDef* def, SkillState* state, a4) -> out` (two callers, both in the
  skill tooltip 0x140247300): picks the cost text by `def+0x24` (1 Zeal, 6 Blood Mage: `skill_stat_bloodmage_cost`
  or, for `skill_crimson_renewal`, `skill_stat_bloodmage_hp_cost`; stamina; mana), substitutes `{skill_cost}`
  (0x140126630), then the cooldown line and the stat lines.
- `bloodmage-cost` got a plain detour on it (pattern `skill_cost_lines`, its prologue; checked unique, rva
  0x244400 in a test): after the game's, for Bloodfall with `bloodfall_bones` 2-5, it writes the digit over the
  `1` of `hud_symbol_bone}1` in the finished String, in place, only when the String's buffer is its own
  (refcount 1 at `buf+0`, data at `buf+8`). Otherwise it leaves the game's text and logs once. No game allocator
  needed (same length). This is the only change to `bloodmage-cost`'s Bloodfall part; kept small.

## `ranged-balance` (new mod, off by default)

Built as planned in research.md with one change: the enemy resist is set **around each ranged shot** (shared
point `RangedAttack`), not at Monster Init.

- Hero side, a `RecalcStats` subscriber (the game's fields are rebuilt from zero each call, so no stacking):
  - `hit_formula = vanilla | dex_x10 | custom` (`hit_custom`, vars DEX STR END WIS LEVEL): `Hero+0x168 +=
    f - DEX * 9`.
  - `level_bonus` (0-5, game 1): `Hero+0x150 += (level - 1) * (n - 1)` (level `Hero+0x98`). Melee/unarmed keep
    the game's.
  - `ranged_damage_pct` (-90..300, game 0): `Hero+0x174 += pct`.
  - `aura_of_blades_ranged` (bool): the game's Aura of Blades value recomputed and added to `Hero+0x150`. From
    RecalcStats: over the four party heroes (`g_party+0x10`, 0x2d0 each) that are not in use or alive and whose
    `Hero+0x294 == 0x13`, the first skill state of type 0x13 gives `level < 1 ? 0 : def+0x55c + def+0x560 *
    (level - 1)`; the max over heroes (at least 0) goes to `+0x14c` at 0x14017c4bd (`add [rbx+0x14c], r8d`).
  - Guards (patterns.toml, not hooked, checked at their offset from RecalcStats): `dex_block` (+0x693, the DEX
    block with `lea eax,[rcx+rcx*8]; add [rbx+0x168],eax`), `level_bonus` (+0x1f4, `cmp ecx,1; jle; lea
    eax,[rcx-1]` added to 0x148/0x14c/0x150), `aura_melee_add` (+0x59d; a miss turns off only the aura knob).
  - Logged per hero when the numbers change: `ranged-balance: <hero>: ranged hit H, ranged flat damage F, ranged
    damage P%`.
  - Character sheet: the game's `stats_dex_desc` (7 languages) says "Ranged Hit Chance = Dexterity x 9 - enemy
    evasion" (Czech `×`); a text patch built from the setting (next game start) changes it to `x 10` or the custom
    formula. Checked against the install in a test.
- Enemy side: `enemy_resist = vanilla | minus | scale | custom` (`resist_minus` 0-100 default 20, floored at 0;
  `resist_scale` 0-200 %; `resist_custom` vars R (ranged resist) and MR (melee resist)); result kept in 0..100.
  Around each hero ranged shot the target's `Monster+0x158` holds the mod's value and the game's is put back
  after (only if unchanged meanwhile). TakeDamage (0x1401e5ee0) reads +0x158 only for element 0 with
  `is_ranged = 1`, which the shot passes for its target; ricochets and second shots are separate calls.
  - Why not Monster Init: an Init-time write sticks to every monster already loaded (a settings change or turning
    the mod off would only apply after a reload), and Init (0x1401df400, only caller InitEntityClass
    0x1401f8f90 case 8) would be a new runtime point for one mod. The per-shot swap applies from the next shot
    and is the game's own when off. Cost: the enemy's resist field is the game's between shots, so a display of
    it (the display lane's enemy bars) shows the game's value, not the effective one. If the display lane wants
    the effective value, `uk_qol_mod_ranged_balance::ResistRule::apply` (and `rules()`) are public; a small
    `pub fn effective_resist(r, mr)` could be added at merge.
  - Not changed: thrown items (0x140133760) and spells.
  - Every shot logs `ranged-balance: <hero> shot at <monster>: hit chance C, ranged resist G -> M: <outcome>,
    damage D` (C = `Hero+0x168 - Monster+0x138 - Monster+0x130`, before the blind -50).
- Defaults: turned on, the mod undoes both nerfs (`dex_x10`, `minus 20`); everything else at the game's rule.
  (Research suggested every knob vanilla by default; a mod that does nothing when switched on seemed wrong, and
  the backlog asks for the author's values as defaults.)
- Left out: equipment ranged bonuses and early ranged weapon damage (data patches on `def/def_item_weapon.txt`
  would work, research.md "Weapons and gear"; not built: no rule was nerfed there, and picking numbers is a
  balance call for the user). No pre-1.0.7 resist table (the user's decision).

## `melee-accuracy`'s `ranged_mirror` (decided: it follows `ranged-balance`)

- The mirror's point is "melee hit like ranged hit", so when the ranged rule changes the mirror follows it:
  while `ranged-balance` is loaded (and not failed), `ranged_mirror` = ranged-balance's hit rule with DEX
  replaced by `S = (STR + DEX + 5) / 2` (other stats the hero's own, LEVEL from `Hero+0x98`), plus the
  Righteous Strike bonus. With `ranged-balance` off it is the old `(STR + DEX + 5) / 2 * 9 + RS * k`.
- How: `melee-accuracy` depends on the `uk-qol-mod-ranged-balance` crate and calls
  `ranged_hit_part(dex, [str, end, wis, level])`, which returns `None` unless that mod is loaded. Its log line
  says `ranged_mirror (ranged-balance's rule)` when it follows.

## Settings and shared-file changes

- New crate `mods/ranged-balance` added to the workspace members and dependencies, `crates/proxy/Cargo.toml`,
  `BUILTIN` (last), and the Windows clippy line in `.github/workflows/build.yml` (`-p uk-qol-mod-ranged-balance`;
  checked locally only, nothing run in CI).
- `melee-accuracy/Cargo.toml` gains `uk-qol-mod-ranged-balance.workspace = true`.

## In-game tests

Proton, 2026-12-12 (~03:35-03:50), branch at 4696315 plus a temporary debug log in `feel-the-flow` (removed, not
committed); one game turn, three launches (a test patch fix and two debug builds). Config edits in
`uk_qol/config.toml` were picked up live ("config.toml changed; applying it"). Saves, config, DLL restored after;
test patch removed. No pattern miss, no panic in `uk_qol.log`.

- Setup: Fangroot Forest quicksave (party Flandall paladin, Slimethor voidcaller, Raven and Creaux archers),
  vultures 1619/1620 moved to (-19,-48) and enabled (`state.disabled = 0`) by save edit; test-only data patch:
  `enemy_vulture.health = 400`, `evasion = 0` (the vulture's own `ranged_physical_resist` is 30 in 1.0.7; shown
  in game as "Duskwither", 420 hp on hard).
- `ranged-balance`, all three shared points installed; log on load: `hit chance from DEX x 10; enemy ranged
  resistance minus 20; ...`. Stats: `2:Raven: ranged hit 135` (DEX 12 x 10 + 15 gear), `3:Creaux: ranged hit
  155`; after switching to `vanilla` + `ranged_damage_pct = 50` + `level_bonus = 0`: `Raven: ranged hit 123,
  ranged flat damage 1, ranged damage 50%` (123 = 12 x 9 + 15; flat 4 -> 1 = the level-4 bonus of 3 removed).
- Shots, one round per resist mode (the combat log showed the same damage):
  - minus 20: `2:Raven shot at 0x24b573e0: hit chance 135, ranged resist 30 -> 10: hit, damage 14`; Creaux `-> 10:
    hit, damage 12`.
  - scale 50: `ranged resist 30 -> 15: hit, damage 10` / `damage 11`.
  - custom `R - 25`: `ranged resist 30 -> 5: hit, damage 11`; Creaux `critical hit, damage 23` (log: "Creaux
    critically hits Duskwither for 23 damage!").
  - vanilla (+50% damage): `ranged resist 30 (game's): hit, damage 11` both.
- `melee-accuracy` `ranged_mirror` with `ranged-balance` at `dex_x10`: `0:Flandall melee attack (ranged_mirror
  (ranged-balance's rule)): STR 11 DEX 3 ... -> base 95 instead of 100` ((11 + 3 + 5) / 2 x 10 = 95; the old
  rule gives 86).
- `feel-the-flow` `spell_cost`: first tried by giving the voidcaller the wizard's Feel the Flow in the save; the
  game drops a skill of another class on load (debug: `flow 0`), so Creaux was made a wizard by save edit (class
  `wizard`, the wizard's 11 skill states, Fire Spark 1, Feel the Flow 5, mana 6/100). Fire Spark costs 8, cut 3:
  with 6 mana the cast started (debug line: `base Some(8) flow 5 raise 3`), `feel-the-flow: hero 0x140441fa8
  skill cost 8 -> 5 (level 5)`, mana 6 -> 1 on screen, the tooltip still says 8. Before the change it said "Not
  enough mana!" for the same situation (seen with the voidcaller, whose Void Mend 7 > mana 5 and no skill).
- Bloodfall tooltip (`bloodfall_bones = 2`, save 001, Brazkin Blood Mage, Bloodfall level 1 by save edit, skill
  panel by right-click on her skill slot): Bloodfall shows "Cost [bone] 2 [blood] 12"; Blood Lance beside it still
  "Cost [bone] 1 [blood] 6". No "bone count not found" log line.
- Not seen in game: `aura_of_blades_ranged` (on during the minus/scale/custom rounds, it added nothing: Raven's
  flat was 4 = level bonus 3 + gear 1, so in that save no hero met the game's aura condition, `Hero+0x294 ==
  0x13`, which looks like "aura active"; I didn't find how to switch an aura on). Unit-tested only.
  `ranged_damage_pct` was seen in the stats (`ranged damage 50%`), not compared shot by shot (damage rolls vary).
  Monster resist display: not applicable (per-shot swap).

## README paragraphs (ready to paste)

```
**Ranged balance** (`ranged-balance`, off by default). Lets you control the last two updates' ranged nerfs.
Turned on, it undoes both: the ranged hit chance from Dexterity goes back to Dexterity x 10 (the game's is x 9
since 1.0.6), and every enemy's ranged resistance (raised for most enemies in 1.0.7) loses 20 points, never
below 0. Settings: `hit_formula` (`dex_x10`, `vanilla` or `custom` with your own formula in `hit_custom`,
variables DEX, STR, END, WIS, LEVEL), `enemy_resist` (`minus` by `resist_minus`, `scale` by `resist_scale`
percent, `custom` with `resist_custom`, variables R and MR, or `vanilla`), `ranged_damage_pct` (extra ranged
damage %, default 0), `level_bonus` (the hidden flat ranged damage per level above 1, game 1) and
`aura_of_blades_ranged` (Aura of Blades also adds to ranged damage, as before 1.0.7; default off). The
resistance change applies to the party's ranged weapon shots from the next shot on (not thrown items or
spells); the hit chance changes at a hero's next stat update, and the character sheet's Dexterity description
shows the new rule from the next game start.
```

Changes to existing README entries:

```
melee-accuracy, ranged_mirror: "(STR + DEX + 5) / 2 x 9 ... while Ranged balance is on, it follows that mod's
hit rule instead (x 10 or your formula, with the average of Strength and Dexterity in place of Dexterity)."
feel-the-flow, spell_cost: drop "the wizard still needs the full cost in mana to start casting"; the cast can
start with the reduced cost (the tooltip still shows the full cost).
bloodmage-cost, bloodfall_bones: "Bloodfall's tooltip shows the number of bones."
```
