# Research: sections 9 and 10 checked against game 1.0.7 (2026-12-11)

Static analysis of game 1.0.7 (code in Ghidra, def and level data through the `dft` crate, copies of saves),
done for every open sections 9 and 10 item before deciding what to build. Nothing here was tested in game: each item
lists the in-game checks it still needs. "Verified" = read in code or data; "inferred" = reasoned from it.
Addresses are 1.0.7 (image base 0x140000000). The backlog items (backlog.md sections 9, 10) carry a one-line verdict
and point here; grep this file by item name.

Cross-cutting findings (they affect several items; the first three are handled by the section 9 groundwork, done.md section 9,
2026-12-11):
- **One detour per address.** The runtime refuses a second hook on an address another mod has hooked
  (`HookError::Busy`). Clashes found: Hero::RecalcStats (`ranged-balance`, `dex-crit`), melee attack
  0x140130e10 (`melee-accuracy` vs. a mana-on-hit `feel-the-flow`), PaySkillCost (`bloodmage-cost` vs.
  Bloodfall bone cost, lower spell cost), the skill-slot right-click (`extra-skill-slots` vs. `skill-cycle`),
  the inventory sort comparator (`shop-sort` area). Plan: shared callbacks in the runtime core (e.g. "after
  RecalcStats(hero)") instead of one mod owning a hook. **Resolved 2026-12-11:** RecalcStats, MonsterKilled,
  PaySkillCost and the melee attack are shared points; the skill slot and the sort comparator turned out not to
  clash (`skill-cycle` uses the wheel without a hook; only pinned items would detour the comparator), see
  "Groundwork RE" under those two items below.
- **Skill patches select by position.** Data patches address skills as `skills[N]`; a game update that
  reorders skills would silently patch the wrong one. Add a select-by-name (or check-name) op to the patch
  format before the first skill mod.
- **Party inventory lookup** is resolved separately by four mods; move it into the runtime (bone count, pinned
  items and `bloodmage-cost` all need it).
- **Saves refer to everything by name** (items, skills, faces, races, classes, traits), item stats are re-read
  from defs on load, and visited levels are stored as full entity lists merged with the level file by entity id.
  Details under "Saves and new defs" in lane D.


## Lane A findings (game 1.0.7, exe sha256 97d0124c...)

Defs read from `base/def_def_skill.txt.rfile` and `base/def_def.txt.rfile` (status effects) with a scratch DfT
dumper; code from the uk5-a Ghidra copy. "Verified" = read in defs/decompiled code; "inferred" = reasoning only.
Skill def steps apply per level above 1 (value + step x (level - 1)): verified in the code for ignore_armor
(melee attack 0x140130e10: base + step x (lvl-1)) and the skill-power roller 0x140194fe0, and it matches the post's numbers
(Feel the Flow 55 at L5, Flame stun 55% at L5).

SkillDef layout (parser 0x140195800, struct base = its local `local_8c8`): cost +0x40, cost_step +0x44,
do_not_show_cost +0x48, consume_all_zeals +0x49 (byte), **cooldown +0x4c**, effort +0x50, damage +0x54 (min,max),
damage_step +0x5c (min,max), ignore_armor +0x6c, ignore_armor_step +0x70, heal_amount +0x74; skill's
`status_effect` sub-table = a status-effect record at +0x88 (power at +0x98/+0x9c), its chance_step +0x340,
power_step +0x344, duration_step +0x348; bonus +0x55c, bonus_step +0x560, bonus_type +0x568.. . Skill state in
the hero: `Hero+0x280` array, 0x18 each, +0 SkillDef*, +0xc level, +0x10 cooldown turns left.

Status effect ids (name table 0x1400bd740): paladin_divine_guard 0x400001b, provoking_shout 0x4000022,
battle_roar 0x4000023, champions_grip 0x4000024, riposte_stance 0x4000025, invisibility 0x4000029. Hero effect
list: count `Hero+0x2b0`, array `Hero+0x2b8`, 0x2d0 per entry (+0 id, +8 power).

### provoking-shout
- Status in 1.0.7 (verified, defs): `skill_provoking_shout` L2 req, max 5, cost 7 (+1/lvl), cooldown 4,
  target caster; status `provoking_shout` chance 100, power 40 (+15/lvl: 40/55/70/85/100), duration 2 (the
  status def says 3, the skill's 2 wins as far as the def goes). No crit immunity anywhere in it.
- Where (verified): enemy target pick 0x1401ec520 scans each hero's effects for 0x4000022 and, with a
  `power`% roll, puts that hero on the candidate list, so the whole attack goes to the shouter (not a damage
  split). The attack then runs the normal enemy-vs-hero hit 0x14012f700 (caller 0x1401ece50) on the shouter.
- Crit roll against a hero (verified): 0x14012f700, after the dodge roll and armor: crit chance from the attack
  def, then `if Hero+0x205 == 0` multiply by global `enemy_critical_multiplier` (200), else fire script event
  `on_critical_resisted` (prints "immune to critical"). Hero+0x205 = stat block (Hero+0x10c) +0xf9 =
  `immunity_to_critical`, the same flag as Cloak of Ironveil and two other items.
- Status effects already feed that flag (verified): status defs' `bonus:` is parsed by the same stat parser
  0x1400c3210 (status parser 0x140198940 calls it for `bonus`/`bonus_step`), and RecalcStats 0x14017bf20 ORs each
  effect's block into the hero (sum 0x1400d0e10 sets +0xf9 if the effect's is set). Champion's Grip already uses
  `bonus: immunity_to_stun = 1` this way.
- Shape: **pure data patch**, no code. In `def/def.txt` add to `status_effects.provoking_shout`:
  `bonus: { immunity_to_critical = 1 }`. One setting (on/off); nothing to tune. Optional: a text patch on the
  skill description (text_*_en) to mention it (English only, as other mods).
- Effort: S. Risks: none for saves (status defs are read at load; effect instances in a save carry only
  id/power/duration, inferred from the 0x2d0 entry being rebuilt from the def). Conflicts: none known.
- Verdict: **feasible** (data patch).
- Open checks (in game): shout, let an enemy crit-capable attack hit the Warrior: log shows "immune to critical"
  line; stats page shows the immunity while the effect lasts and not after it expires.

### riposte
- Status in 1.0.7 (verified, defs): `skill_riposte` L3 req, max 5, cost 5 (+1/lvl), cooldown 4, effort 1,
  type weapon_attack, target caster, needs a one-handed weapon; `ignore_armor` 1 (+1/lvl: 1..5); status
  `riposte_stance` power 100 (+10/lvl: counter damage 100..140%), duration 1.
  Slice and Dice for comparison: bonus 110% (+12), ignore_armor 1 (+1), cooldown 3, axe.
- Where (verified): proc 0x14017def0 `RiposteCounter(hero, monster)`, called once at the end of the enemy hit
  0x14012f700 when the attack is type 0 (`*attack == 0`) and `attack[3] < 2`. It needs: monster HP > 0,
  monster in the 1-2 tiles in front of the party, hero alive (or not a hero), the 0x4000025 effect, a weapon
  in `Hero+0x230` that isn't two-handed (+0x438), weapon kind +0x100 == 1 and class +0x120 < 5. It then calls the
  hero melee attack 0x140130e10(out, hero, monster, weapon, 0, **NULL skill**, &{power%, 0, 0}) and removes the
  stance (0x140180fd0(hero, 0x4000025, 1)). The NULL skill argument is checked in the disassembly at
  0x14017e096 (`mov [rsp+0x28], rbp` with rbp the zero the code compared against just before). Pattern (unique in 1.0.7):
  `48 89 5c 24 18 56 48 81 ec 90 00 00 00 83 ba d0 00 00 00 00 48 8b f2 48 8b d9 0f 8e`.
- Hit vs. dodge (verified): the dodge roll is the first block of 0x14012f700 (100 - Hero+0x128 [- Hero+0x12c for
  ranged], -50 under 0x1000007 on the monster); a dodge returns at once with result+4 = 1, so **Riposte never
  fires on a dodge** today, and a high-evasion Warrior procs it less. The complaint stands.
- Armor pierce (verified in code, effect inferred): the melee attack takes armor piercing only from the weapon
  skill argument (`SkillDef+0x6c + 0x70 x (lvl-1)`), the weapon (+0x14c) and `Hero+0x178`. The counter passes
  a NULL skill, so **Riposte's `ignore_armor` 1..5 is never applied to the counter**. Nothing else reads the
  stance id. Unless casting Riposte itself makes an attack (weapon_attack type, target caster; not traced), the
  pierce field is dead data and part (a) "replace pierce" is really "add accuracy" (and the tooltip may show
  a pierce that does nothing).
- Shape:
  - (b) on dodge: detour 0x14012f700 (args: out, monster, hero, ranged flag, attack def; pattern unique in 1.0.7:
    `48 89 5c 24 08 55 56 57 41 54 41 55 41 56 41 57 48 8d ac 24 a0 f9 ff ff 48 81 ec 60 07 00 00 48 8b 05 ?? ??
    ?? ?? 48 33 c4 48 89 85 50 06 00 00 44 89 4c 24 34 49 8b f0`); after the
    original returns with out+4 == 1 (dodged), `*attack == 0` and `attack[3] < 2` (the vanilla guard as read),
    call the game's 0x14017def0(hero, monster), which keeps its own checks (adjacent, stance, one-handed
    weapon). The vanilla guard has no explicit melee/ranged test; adding `ranged flag == 0` would be the mod's
    own extra condition (whether ranged enemy attacks can reach the vanilla proc is unchecked; the adjacency
    check limits it anyway). Setting `on_dodge` (default on).
  - (a) accuracy: detour 0x14017def0, raise `Hero+0x164` (melee hit bonus) by `accuracy_per_level x level` (or
    flat) around the original call, restore after (same trick as melee-accuracy). Optionally also feed the
    vanilla `ignore_armor` into the counter (pass the riposte skill state as the 6th arg instead of NULL) if the
    user wants the pierce to work rather than be removed; a data patch `ignore_armor = 0` keeps the tooltip honest
    if the pierce is "swapped out".
- Effort: M (two small detours, one pattern each; both functions are short and called from one place).
- Risks: no save interaction. `melee-accuracy` (detours 0x140130e10, edits Hero+0x164) is compatible
  (checked in mods/melee-accuracy/src/lib.rs): it saves the current value, writes saved+bonus, and restores only
  if the field still holds its own value; so with the riposte detour outside it, both deltas add and unwind
  cleanly as long as the riposte detour also restores only when the field still holds its value. Counter on
  dodge also triggers from attacks the vanilla code would never let through (only melee type 0, so fine).
- **Correction (2026-12-11, riposte lane):** casting Riposte does attack (weapon_attack, SkillDef+0x28 == 1; the cast
  calls the hero attack 0x1401328d0 with the skill state) and that swing pierces armor; only the counter (NULL skill)
  ignores `ignore_armor`. The pierce is not dead data; the mod keeps it.
- Verdict: **feasible**; (b) is cleaner than expected (call the game's own proc function).
- Open checks (in game): does casting Riposte itself attack (and does that attack pierce)? Counter on a dodge
  plays its animation/text correctly; the stance is consumed on the dodge proc; the tooltip's pierce line.

### divine-guard
- Status in 1.0.7 (verified, defs): `skill_divine_guard` is a **passive** (skill type `divine_guard` = 0x1a),
  L1 req, max 5; its `status_effect` = `paladin_divine_guard` power 1 (+1/lvl: +1..+5 armor), duration 1, no
  duration_step. Status def: power 1, duration 1, combine "replace". Sacred Bulwark (passive, bonus 20% +15) for
  comparison.
- Where (verified): PaySkillCost 0x140185c80, Paladin (class 1) branch: after Zeal is paid it looks for a
  learned skill of type 0x1a and adds effect 0x400001b via 0x140180550(hero, 0x400001b, power, duration, 1,
  SkillDef+0x88, 1). Power = roll of the skill's status power +0x98..+0x9c + power_step +0x344 x (lvl-1)
  (0x140194fe0); duration = +0x90..+0x94 + duration_step +0x348 x (lvl-1) (0x140195080). RecalcStats 0x14017bf20
  adds the effect's power to armor (Hero+0x134). So: every Zeal spend gives +lvl armor for 1 turn, refreshed
  (combine "replace") by the next spend, never stacked. "Recast refreshes, doesn't stack" is already how it
  behaves; only the duration is fixed at 1 for every level.
- Shape: **pure data patch** in `def/def_skill.txt`, record `skill_divine_guard`, `status_effect`: set
  `duration` (base) and add `duration_step` (the parser reads `duration_step` inside a skill's `status_effect`
  into +0x348, verified in 0x140195800). Settings: `duration` (default 1 = vanilla base) and `duration_per_level`
  (default 1 -> 1/2/3/4/5 turns at L1..L5); optionally `armor` / `armor_per_level` (power, power_step).
  The `paladin_divine_guard` status def's own duration (1) is not the one used (the skill passes its own).
- Effort: S. Risks: none for saves; "replace" semantics on refresh assumed to reset the duration to the new
  value (0x140180550 not read in full: inferred). Conflicts: none.
- Verdict: **feasible** (data patch).
- Open checks (in game): L3 Divine Guard, spend Zeal once: the effect icon lasts 3 turns, armor +3 on the stats
  page; spending again before it ends refreshes it (no +6).

### flame-of-conviction
- Status in 1.0.7 (verified, defs): `skill_flame_of_conviction` type `damage`, L2 req, max 5, cost 1,
  consume_all_zeals, cooldown 4, `damage = 3`, `damage_step = 3`, fire, spell, no evasion check; stun chance 15
  (+10/lvl: 15..55%), duration 1.
- Where (verified): the cast 0x140184e10 reads the hero's Zeal (`Hero+0x108`, `mov r12d,[rdi+0x108]`
  at 0x140185045) before PaySkillCost empties it, and passes it as the 7th argument to the skill-damage function
  0x140186220. There, for a Paladin (`Hero+0x94 == 1`) and SkillDef+0x5c8 == 0, the "level" used for
  `damage + damage_step x (n - 1)` is that **Zeal count**, not the skill level (other classes use the skill
  level through 0x140194ec0). So damage = 3 x Zeal at every skill level (15 at 5 Zeal, before resistances and
  the fire damage bonuses added right after). The skill level only raises the stun chance. Complaint confirmed.
  Flame is the only Paladin skill of type `damage`; Judgment (weapon_attack), Stun Undead (scriptable) and Lay
  on Hands (Zeal x heal_amount, own branch) don't go through this path.
- Shape: a data patch can only change the per-Zeal number for all levels at once (e.g. damage 5, step 5).
  For per-level scaling: **detour 0x140186220** (7 args: hero, target, 0, ?, skill state*, SkillDef*, zeals);
  when the SkillDef is Flame's (compare the def pointer found once by name, or SkillDef name string), write
  `per_zeal[level]` into SkillDef+0x54/+0x58 (damage min/max) and +0x5c/+0x60 (step min/max) for the call and
  restore after (defs are plain heap data; single-threaded game). Level = skill state +0xc. Settings:
  `damage_per_zeal` list per level, default author's `[3, 4, 5, 6, 8]` (or 3..7.5 rounding; author: "7-8 at
  the top", ~40 at full Zeal = 8 x 5). Stun chance unchanged.
  Pattern for 0x140186220: `48 89 5c 24 20 55 56 57 41 54 41 55 41 56 41 57 48 8d ac 24 70 fd ff ff 48 81 ec 90
  03 00 00 48 8b 05` is unique in 1.0.7 (frame size makes it so); add an inner check (the `Hero+0x94 == 1`
  compare) to catch a changed formula. Alternative
  hook: none simpler; the tooltip will still show the vanilla "3 per Zeal" unless the tooltip builder (skill
  tooltip 0x140247300 per done.md) is also handled or the text is patched.
- Effort: M (one detour + tooltip text). Risks: no saves; the tooltip mismatch (UI). Conflicts: none known
  (bloodmage-cost hooks PaySkillCost, not this function).
- Verdict: **feasible** (detour); a data-only fallback gives a flat higher per-Zeal value.
- Open checks (in game): L1 vs L5 Flame at 5 Zeal on the same enemy (vanilla: same damage); with the mod:
  per-level difference; what the tooltip shows.

### invisibility-cooldown
- Status in 1.0.7 (verified, defs): `skill_invisibility` L5 req, max 5, cost 20 (-2/lvl: 20..12), spell, target
  party, status `invisibility` chance 100, duration 3 (+1/lvl: 3..7); **no `cooldown` field** (Arcane Lock has
  `cooldown = 3`). The author's "7 mana a cast with Archmage clothes" = 12 at L5 minus the item feature 9
  discounts 2+1+1+1 that PaySkillCost subtracts: matches 1.0.7 exactly.
- Where (verified): enemy targeting 0x1401eb020 skips any hero with effect 0x4000029 (and AI
  0x1401ee020 checks it). The effect is removed from a hero when that hero attacks (hero action 0x1401c7580
  removes it before the attack call), when that hero casts any other skill (cast 0x140184e10 end: if the cast
  skill's effect isn't 0x4000029, remove it from the caster), and from all four when a move is blocked
  (0x14012e930). So the heroes attack, the Wizard casts Invisibility last, and the whole party is untargetable
  during the enemies' turn, every round. Still present in 1.0.7.
- Cooldown field (verified): SkillDef+0x4c, parsed from `cooldown` for every skill (parser 0x140195800); every
  cast sets the skill state's turns-left (`state+0x10`) to it (0x140184e10, right after PaySkillCost), and
  CanCastSkill refuses while it's above 0 (done.md, extra-skill-slots). Nothing is skill-specific.
- Shape: **pure data patch**: `def/def_skill.txt`, record `skill_invisibility`, add `cooldown = 3`. Setting:
  `cooldown` (default 3, author 3 or 5). With attacks breaking it each round, a cooldown >= 2 ends the
  every-round loop; out of combat (sneaking) nothing changes since duration (3..7) is untouched.
- Effort: S. Risks: no saves (cooldown state in a save is just a number; a save made while the mod is off has
  0). The HUD/tooltip shows the cooldown by itself (they read SkillDef+0x4c). Conflicts: item-cooldowns /
  extra-skill-slots only display cooldowns; fine.
- Verdict: **feasible** (data patch).
- Open checks (in game): cast Invisibility, the slot shows 3 turns of cooldown and refuses a recast; enemies
  still ignore invisible heroes; the tooltip shows "Cooldown 3".

### feel-the-flow
- Status in 1.0.7 (verified, defs): `skill_feel_the_flow` passive, Wizard, L2 req, max 5, `passive_bonus:
  mana_up = 11`, `passive_bonus_step: mana_up = 11` -> +11/22/33/44/55 max mana. Nothing else. The post's
  "now 55" matches.
- Where (hooks in 1.0.7; verified unless marked):
  - **Kill event**: 0x140138320 `OnMonsterKilled(monster)`: XP (Monster+0x1d4), on-kill item features (0x15),
    and the Gravemind Link trait (effect id 100): every hero with it gets +5 stamina (classes 0/2/3) or +5 mana
    (classes 4/5) via `RestoreMana` 0x14017ea50(hero, amount, String* script event) with event
    `on_mana_restored_no_print_no_sound`. Callers (11 sites): melee 0x140130e10 and skill damage 0x140186220
    (verified: called when the "killed" out-flag of the monster damage call is set), DoT/effect damage
    0x1401e9ac0 (verified: after monster damage 0x1401e5ee0, the function that fires the monsters' `on_kill`
    script, reports a kill); ranged 0x140134690, 0x140133760 (thrown/other), hero-takes-damage 0x14017d060
    (Blood Pact's reflected damage to a monster, 0x1401e5ee0 call at its end) and 3 sites in the enemy turn
    0x1401ece50 (inferred: thorns/riposte/other deaths). No killer argument (party-wide, like Grave Link). Not
    hooked by any mod today. Pattern (unique): `48 83 ec 70 48 63 05 ?? ?? ?? ?? 4c 63 81 d4 01 00 00` at entry
    +0x14 (entry prologue `48 89 5c 24 08 48 89 6c 24 10 48 89 74 24 18 57 41 56 41 57`).
  - `RestoreMana` 0x14017ea50: does nothing unless the hero is valid, alive (+0xfc > 0) and class 4/5 (+0x94);
    clamps Hero+0x104 (mana) to Hero+0xf4 (max); fires the face effect through the event name. The prologue
    alone matches twice (its twin at 0x14017e8d0 is the stamina version); unique pattern: `83 b9 fc 00 00 00 00
    0f 8e ?? ?? ?? ?? 8b 81 94 00 00 00 83 c0 fc 83 f8 01` at entry +0x2c.
  - **Correction (2026-12-11, feel-the-flow lane):** 0x1401328d0 is the melee driver (Flurry Thrust), not a thrown
    attack; the thrown attack is 0x140133760 `(out, item, target)` with no hero argument. One ranged shot is
    0x140134690. Built as shared points `RangedAttack` and `AttackResult` (0x1401293a0), done.md section 9.
  - **Weapon hit**: no single event. Hits are inside melee 0x140130e10 (already detoured by `melee-accuracy`;
    the runtime refuses a second hook on the same address, `HookError::Busy`), ranged 0x140134690 and thrown
    0x1401328d0; three post-hooks, one of them a clash. (Busy verified: `HookError::Busy` in
    crates/runtime/src/hook.rs is "already hooked or patched by another set".)
  - **PaySkillCost** 0x140185c80 (classes 4/5 pay mana `cost + 1 under 0xa0, minus feature 9 items, min 1`):
    already detoured by `bloodmage-cost`, so the same clash. A cost cut would need a shared hook in the core or
    a hook on the caller (cast 0x140184e10 computes `cost + cost_step x (lvl-1)` right before the call).
  - Finding the skill level: the game's find-skill-by-name 0x140181d70(hero, String) (used by Riposte) returns
    the index into Hero+0x280 (0x18 each, level at +0xc), or walk the states and compare SkillDef pointers.
- Recommendation: **mana on kill**, scaling with level, on top of the vanilla max-mana bonus. One detour on
  0x140138320 (call original, then for each party hero with Feel the Flow at level L > 0, `RestoreMana(hero,
  per_kill[L], "on_mana_restored_no_print_no_sound")`). Same mechanism and channel as Grave Link (+5 per kill),
  so it reads as a game feature; it covers every kill source; can't be farmed like Aura of the Void (it needs
  kills, which are finite; summons/endless spawns would be the only farm, unchecked). Settings:
  `mana_per_kill` per level (default e.g. `[2, 3, 4, 5, 6]`; Grave Link's 5 as the yardstick), `keep_max_mana`
  (default on; off = data patch `mana_up = 0`). Mana on weapon hit is weaker for a Wizard (rarely in melee)
  and clashes with melee-accuracy; lower spell cost clashes with bloodmage-cost and overlaps the Archmage items.
- Effort: S-M (one detour + RestoreMana call + skill lookup; optional tooltip/text line). Risks: no saves; the
  skill tooltip still says only max mana unless the description text is patched (English-only text patch).
  Should it fire for a Voidcaller with the skill? Only Wizards learn it (class wizard), RestoreMana itself
  rejects non-mana classes.
- Verdict: **feasible** (kill hook recommended).
- Open checks (in game): kill an enemy with a melee hit and with a spell/DoT: the Wizard's mana rises by the
  setting, with the blue face effect and no log spam; no gain with the skill unlearned.

## Lane B findings (game 1.0.7, exe sha 97d0124c...)

Method: retrore CLI/MCP on the lane copy uk5-b (1.0.7) and a private copy of uk4 (1.0.6, copied into
uk5-b/out/uk4 so the shared project was never opened). Def data dumped from base/*.rfile with the repo's dft
crate (scratch tool). No older *data files* exist on this machine (the flatpak Steam copy is also 1.0.7, same
sha). Older numbers exist indirectly: enemy and gear tables generated from the game's 1.0.6 data, kept outside
this repo ("older tables"); call them "pre-1.0.7".
Tags: **verified** = read in 1.0.7 code/data this session; **older tables** = from those tables; **inferred** = not checked.

Address helper: retrore takes `.text:<VA - 0x140001000>`. Patterns below were checked to match exactly once in
the 1.0.7 exe (entry bytes, shortest unique prefix).

| function (1.0.7) | VA | 1.0.6 VA | unique entry pattern |
| --- | --- | --- | --- |
| Hero::RecalcStats | 0x14017bf20 | 0x14017a9f0 | `4C 8B DC 55 53 49 8D AB 98 FD FF FF 48 81 EC 58` |
| RecalcStats DEX block | 0x14017c5b3 | | `8B 8B 10 01 00 00 B8 67 66 66 66 F7 E9 C1 FA 02` |
| Monster TakeDamage | 0x1401e5ee0 | 0x1401e4de0 | `48 89 5C 24 18 55 56 57 41 54 41 55 41 56 41 57 48 8D 6C 24 B0 48 81 EC` |
| Monster Init (def -> fields) | 0x1401df400 | | `48 8B C4 48 89 58 10 48 89 70 18 48 89 78 20 55 41 54 41 55 41 56 41 57 48 8D A8 68 F5 FF FF 48` |
| hero ranged attack (one shot) | 0x140134690 | 0x1401331b0 | `48 89 5C 24 10 55 56 57 41 54 41 55 41 56 41 57 48 8D AC 24 30 FD FF FF` |
| ranged attack driver (Quickshot) | 0x140133ce0 | | `48 8B C4 4C 89 48 20 89 50 10 48 89 48 08 55 53` |
| hero melee attack | 0x140130e10 | 0x14012f880 | (melee-accuracy's pattern) |
| melee driver (Flurry Thrust) | 0x1401328d0 | | `48 89 5C 24 08 48 89 74 24 10 48 89 7C 24 18 55 41 54 41 55 41 56 41 57 48 8D AC 24 90 FB FF FF` |
| enemy attack on a hero (armor) | 0x14012f700 | 0x14012e170 | `48 89 5C 24 08 55 56 57 41 54 41 55 41 56 41 57 48 8D AC 24 A0 F9 FF FF` |
| damage range (stat/flat/%) | 0x140186ab0 | | |
| stats page rebuild (crit rows) | 0x140237bd0 | | (hidden-stats') |

Runtime constraint (verified, crates/runtime/src/hook.rs): an address already hooked by another set gives
`HookError::Busy`, so **two mods cannot both detour RecalcStats or TakeDamage**. `ranged-balance` and `dex-crit`
both want RecalcStats: either one mod owns the detour, or the runtime gets a shared "after RecalcStats(hero)"
callback in core (preferred; S-M). No existing mod hooks RecalcStats, TakeDamage or Monster Init.

### ranged QoL: show the real ranged numbers

- Status in 1.0.7 (verified, code + data):
  - Enemy ranged resistance is a **per-enemy def field**, not global code: `ranged_physical_resist` in
    `def/def_enemy.txt`, read only by Monster Init 0x1401df400 into **Monster+0x158**
    (`melee_physical_resist` -> +0x154; the key string has no other xref, so saves don't store it under that
    name). In 1.0.7 data: 48 defs at 20, 3 at 25, 11 at 30, 5 at 40, 1 at 60, 5 at 70 (others inherit via
    `parent` or default 0).
  - Applied in Monster TakeDamage 0x1401e5ee0 `(monster, hero, dmg, element, is_ranged, out*)`: marks (status
    0x3000009 / 0x300000a, x(100+power)%) first, then for element 0 (physical) resist = +0x154 (is_ranged 0) or
    +0x158 (is_ranged 1), capped at 100: `dmg = round(dmg * (100 - res) / 100)`. The ranged attack calls it with
    is_ranged = 1 for the physical part; weapon elemental parts use the element resists.
  - TakeDamage is identical 1.0.6 -> 1.0.7 except the status entry stride (0x2c8 -> 0x2d0). The ranged attack
    changed only by field shifts and the new undead damage. So the 1.0.7 "20% less ranged damage" is **data only**.
  - Ranged hit: `Hero+0x168 - Monster+0x138 (ranged evasion) - Monster+0x130 (evasion)`, -50 under hero status
    0x1000007 (blind); a second roll if the hero has item feature 0x11 (inferred: Helmet of Lucky Farsight, per
    the older tables' "second roll").
  - Ranged crit: `Hero+0x184` (+ Aimed Shot's bonus3), skipped if Monster+0x15c (crit immune) and on Quickshot's
    second shot; multiplier from global param `hero_critical_multiplier`.
  - Armor in a ranged hit: `max(0, Monster+0x12c - status 0x1000019 power + DAT_140442334)` minus (weapon pierce
    Item+0x14c + skill pierce + Hero+0x17c), floored at 0 (DAT_140442334 inferred: difficulty armor add).
- Where to show it:
  - `enemy-health` already gets (monster, rect) per bar from its status-row detour (0x140200440); it can read
    Monster +0x154/+0x158 (resists), +0x130/+0x134/+0x138 (evasion, melee, ranged), +0x12c (armor), +0x15c (crit
    immune). Display-only, no new pattern. A second line under the bar, e.g. `Armor 4  Res M10 R20  Ev 30/+20R`
    (own setting, default off), and/or the acting hero's real ranged chance `Hit 63%` and `-20% ranged dmg`.
    The hit line must copy the game's formula (blind -50; Lucky Farsight reroll -> `1-(1-p)^2`).
  - `hidden-stats` (no target on the stats page): its Ranged Hit Chance row already reads +0x168 and its
    description doesn't hardcode DEX x 9 (verified). Possible text-only addition: "most enemies resist 20-70%
    of ranged physical damage since 1.0.7; the enemy bar shows each one's".
  - The game's "Physical Damage" row has no target, so it can never include armor/resist; the enemy bar is the
    honest place.
- Shape: display-only additions to `enemy-health` (+ a text tweak in `hidden-stats`). "Which hero" for the hit
  line: the hero whose turn it is (extra-skill-slots already resolves `g_selected_hero`; reuse) or all four.
- Effort: S for the defenses line; M with per-hero hit chance.
- Verdict: feasible (display only, no save interaction).
- Open checks: in game, layout on bar sizes 1..3 and two enemies side by side; whether this line should be its
  own setting since `enemy-health` is off by default.

### ranged-balance: what changed in 1.0.6 and 1.0.7, and how each becomes a setting

- What changed:
  - **Hit formula** (verified): 1.0.6 changed RecalcStats `ranged_hit += DEX * 9` (`lea eax,[rcx+rcx*8]` at
    0x14017c5e3), x10 in 1.0.5 (done.md section 2). 1.0.7 identical. The DEX block: melee crit `+0x180 += DEX/10`,
    ranged hit `+0x168 += DEX*9`, evasion `+0x128 += DEX*2`, ranged crit `+0x184 += DEX/7`; 1.0.6 the same
    (fields from 0x154 on 4 lower).
  - **Enemy ranged resist** (data; pre-1.0.7 from the older tables, 67 enemies): 43 went 0->20, 5 went 0->30, 2 went 0->40 (Evil Ent, Frog King), 10->30 (Duskwither,
    Ooze Cube), 20->30 (Voidspinner, Tentacle, Bandit Chieftain), 20->40 (Acid Ooze), 30->40 (Mud Ooze), 5->25
    (Scourge of the Tunnels), 20->25 (Orc Fighter), 60->70 (Veinbiter, The Faded, Thornshade, Soul Warden x2),
    unchanged at 20 (Orc Chieftain, Orc Warehouse Keeper) and 40 (Armored Orc). So pre-1.0.7 is **not** "minus 20"
    for every enemy. The same update also raised some **melee** resists (Voidspinner 20->30; Veinbiter, Bogmaw,
    Evil Ent, Basilisk, Frog King, Ixarion 0->20; Orc Fighter, Armored Orc, Demonclaw, Orc Chieftain, Orc
    Warehouse Keeper 0->10) and armor (Veinbiter 7->8, Evil Ent 6->7, Rat Queen 3->4, Frog King 8->10).
  - **Aura of Blades** (verified both builds): RecalcStats adds the party aura value (skill type 0x13, max over
    heroes) to `+0x14c` (melee flat); 1.0.6 also added it to `+0x150` (ranged flat). 1.0.7 dropped the ranged part.
  - **Per-level bonus** (verified, unchanged): `level > 1: +0x148 unarmed, +0x14c melee, +0x150 ranged flat
    += level-1`. Under status 0x6d (low HP) +4 to melee crit and all three flat damages.
  - Learned skills of type 10 (quickshot) / 11 (take_aim) add `bonus + bonus_step*(lvl-1)` (def +0x55c/+0x560)
    to `+0x150` ranged flat (verified; the type enum is from the skill-type parser 0x1400d11b0: generic,
    scriptable 2, heal 3, void_mend 4, damage 5, flurry_thrust 6, skull_rattle 7, slice_and_dice 8, cleave 9,
    quickshot 10, take_aim 11, execution_shot 12, arcane_flight 13 = Runebound Arrows). Neither def has `bonus`,
    so it adds 0 today; a data patch adding `bonus` to Quickshot/Aimed Shot would give a passive ranged flat
    bonus with no code.
  - **Damage range** (verified, 0x140186ab0): `stat/2 + flat (+0x150 for ranged: item type 1 & weapon type 5,
    else +0x14c; unarmed +0x148) + weapon min/max (if usable) + item feature 8 bonus`, then x (100 + pct)/100 with
    pct `+0x174` for ranged, `+0x170` melee, `+0x16c` unarmed. Stat = DEX if Item+0x124 (`uses_dexterity`) else
    STR. Bow/sling defs have no `uses_dexterity` key, yet the older tables say every bow/crossbow/sling scales on DEX
    (inferred: set from weapon_type by code; not traced).
  - Ranged chain after the roll (verified, 0x140134690): + undead/animal/bleeding flat, x110% under effect 0x70
    vs a target below half HP, x skill %, - armor, + weapon extra, x Aimed Shot multiplier, crit, TakeDamage.
  - **Weapons and gear**: no change in 1.0.6 or 1.0.7 per the older data-generated gear tables (only Ranger's
    Guard's undead bonus started working in 1.0.7). Early weapons (1.0.7 data, verified): Sling 1-5 (DEX 4),
    Huntsman Sling 2-5 pierce 1, Shortbow 1-6 pierce 1, Longbow 2-8 pierce 2, Light Crossbow 2-11 pierce 3, Heavy
    Crossbow 4-12 pierce 4. Ranged-hit gear (older tables): Marksman Signet +5, Ranger's Guard +10, Scoutwind Boots +10,
    Lucky Farsight +20.
- Shape, one mod `ranged-balance`, off by default, each knob vanilla by default:
  1. `hit_formula = vanilla | dex_x10 | custom` (+ `hit_custom`): after RecalcStats, `Hero+0x168 += f(stats) -
     DEX*9`. RecalcStats rebuilds the block from zero on every call (verified: it zeroes from +0x10c), so a
     post-adjust is idempotent. Wrap the whole function (it has three `ret`s). Guard: the DEX block pattern above
     must still match, else the knob turns itself off. The clamp 0x1400d10b0 (verified) clamps crit (+0x180,
     +0x184), evasion-type fields to 0..100 but not +0x168, so no re-clamp needed here. hidden-stats shows the
     result for free.
  2. `enemy_ranged_resist = vanilla | pre_1_0_7 | scale | minus | custom` (user, 2026-12-11: no `pre_1_0_7`
     table; build `minus` (default 20), `scale` and `custom` only):
     - `pre_1_0_7`: **data patch** on `def/def_enemy.txt`, records top-level by name, e.g.
       `set = "enemy_giant_rat.ranged_physical_resist"`. Only 73 defs carry the key (others inherit via
       `parent`), and `set` needs an existing key while `add` fails if present, so the op list must be generated
       offline against 1.0.7 data (static TOML, choose set/add per record). Needs a per-def-name table of old
       values (the older tables are by display name -> map to def names). Committing the table is fine
       (decided 2026-12-11: game facts aren't game material; CONTRIBUTING "The one hard rule").
     - `scale` / `minus` / `custom`: a data patch can't compute from the current value (no such op in
       `crates/dft/src/patch.rs`), so either a post-Init detour of 0x1401df400 adjusting Monster+0x158 once per
       monster, or a TakeDamage detour that swaps +0x158 for the call when element == 0 and is_ranged == 1 and
       restores it. Init is cheaper and keeps a display honest; it relies on Init running for monsters restored
       from a save (inferred: only Init references the key; the older tables note 1.0.7 saves max HP, not resists).
     - Alternative: extend the dft patch format with a computed op (`scale`, `set_or_add`) and keep everything a
       data patch - fits the project's "data patches first" rule; S-M in crates/dft.
  3. `aura_of_blades_ranged = false`: in the RecalcStats wrapper add the aura value to `+0x150` as 1.0.6 did.
     The value isn't stored; recompute (max aura skill level over party heroes x the def's bonus) - M, care.
  4. `level_bonus_ranged = 1` (per level; 0 removes, 2 doubles): wrapper adds `(lvl-1) * (setting-1)` to +0x150.
  5. `ranged_damage_pct = 0`: wrapper adds to `+0x174` (verified: it multiplies ranged weapon damage in
     0x140186ab0).
  6. Weapons / gear / early weapon damage: data patches on `def/def_item_weapon.txt` etc., top-level records by
     name (`item_sling.damage[1]`), stable paths. Items save only def name + count + cooldown (done.md
     weapon-swap notes), so existing items pick up the change; no save change. Patch text generated from
     settings at startup (as hidden-stats does for text); a settings change needs a game restart.
  - Formula reuse: `mods/melee-accuracy/src/formula.rs` is mod-local; move it to a shared crate/module and add
    vars LEVEL (and R for resist) for these uses.
- Conflicts: RecalcStats detour shared with `dex-crit` (see runtime constraint above). melee-accuracy's
  `ranged_mirror` preset hardcodes `x 9` ("the ranged rule"); if `hit_formula` changes the ranged rule, mirror
  no longer mirrors it (document, or let mirror read ranged-balance's choice). hidden-stats reads the modded
  fields (desired).
- Effort: M overall (1, 4, 5 S each once the RecalcStats hook exists; 2 S-M depending on route; 3 M; 6 S).
- Verdict: feasible with caveats (shared RecalcStats hook, aura recompute, pre-1.0.7 table policy).
- Open checks: in game, a ranged hit on a 20%-resist enemy with the resist knob at 0 deals the pre-resist
  number; resists right after loading a save in a visited area (Init runs on load); no other code writes
  Monster+0x158 at runtime (only the string xrefs were checked, not every `[reg+0x158]` store).

### dex-crit

- Status in 1.0.7 (verified): RecalcStats DEX block 0x14017c5b3: melee crit `Hero+0x180 += DEX/10`, ranged crit
  `Hero+0x184 += DEX/7` (integer division; the author's "10 DEX = 1% melee, 14 DEX = 2% ranged" holds). Both are
  then clamped to 0..100 by 0x1400d10b0. Melee attack 0x140130e10 reads +0x180, ranged 0x140134690 reads +0x184;
  both skip the crit when Monster+0x15c (crit immune) is set, so "only against crit-susceptible enemies" stays
  automatic. Thrown items read their crit from another struct (+0x78 of their 2nd argument, not the hero DEX
  field; inferred item/projectile side).
- Display: the **game's own** stats page has "Critical Chance (melee)" / "(ranged)" rows (`stats_critical`,
  `stats_ranged_critical`), read straight from +0x180/+0x184 (verified in the rebuild 0x140237bd0 at
  0x14023ac44 / 0x14023ae41), so a modded value shows by itself. Their `_desc` texts state the formula
  ("Melee Critical Chance = Dexterity / 10 + Bonuses", "... / 7 ...") -> a text patch of both `_desc` keys in all
  7 `text_common_*` languages (hidden-stats has the mechanism). hidden-stats has no crit row; optional row
  "Crit from DEX" (melee/ranged part) - not needed since the game shows the total.
- Shape: after RecalcStats (shared hook, see top): `+0x180 += f_melee(DEX) - DEX/10`, `+0x184 += f_ranged(DEX) -
  DEX/7`, then **re-clamp to 0..100** (the post-hook runs after the game's clamp; the game's own +4 under status
  0x6d also comes after its clamp, so replicate "clamp then +4" or accept a rare 104). Settings: `melee =
  "DEX / 10"`, `ranged = "DEX / 7"` (vanilla), presets `dex_div_2`, `dex_div_3` (author), custom via the shared
  formula module. Guard on the DEX block pattern.
- Effort: S (with the shared RecalcStats hook) + S for the text patch.
- Verdict: feasible.
- Open checks: in game, stats page rows show the new values and descriptions; a crit on a crit-immune enemy still
  never happens.

### melee/ranged protection explanation (hidden-stats)

- Status in 1.0.7 (verified): enemy attack on a hero 0x14012f700 (1.0.6 0x14012e170): melee `Hero+0x134 armor +
  +0x140` (+ `+0x13c` if the attacker is an animal, Monster+0x165), ranged `+0x134 + +0x144`, minus the attacker's
  armor pierce, floored at 0; the hit loses `ceil(that x hero_armor_damage_reduction / 100)` (default 60);
  0 or less = blocked. Same as hidden-stats' notes.
- Current rows (verified, mods/hidden-stats/src/stats.rs): "Armor vs Melee: Armor plus melee protection from gear.
  The attacker's armor pierce is taken off it." and the ranged twin, plus "Armor vs Animals". So the rows already
  say protection adds to armor against that kind of attack. Missing: what a point of armor is worth (60% of a
  point per point, rounded up) - the game's own Armor desc only says "Reduces incoming physical damage".
- Item tooltip: the lines are `item_info_part_blunt_protection` ("Melee protection") and
  `item_info_part_ranged_protection` ("Ranged protection"); a text patch could rename them e.g. "Armor vs melee"
  in 7 languages, or hidden-stats could add a sentence to `stats_armor_desc`.
- Shape: text only (hidden-stats' text patches). Optionally one more sentence in the two row descriptions:
  "Each point stops 0.6 damage of a hit (rounded up over the total)".
- Effort: S. Verdict: feasible; mostly already done.
- Open checks: none beyond reading the text in game (stats.rs comment still cites the 1.0.6 address 0x14012e170;
  1.0.7 is 0x14012f700).

### quickshot

- Status in 1.0.7 (verified): def `skill_quickshot` (`skills[0]` in `def/def_skill.txt`): `chance = 20`,
  `chance_step = 5`, max level 5 -> 20/25/30/35/40%; cost 5+1/level, cooldown 2. The driver 0x140133ce0, for
  skill type 10, rolls `rand(1..100) <= chance + step*(lvl-1)` (def +0x580/+0x584; inferred to be
  chance/chance_step from the def layout: bonus 0x55c, bonus2 0x568, bonus3 0x574, chance 0x580, each value/step/
  type 0xc apart, and 20/5 -> 40% matches the data and older tables). On success it fires a second projectile and calls
  the shot again if the target is still alive (+0xd0 > 0), with a flag that skips crits, weapon effects and the
  skill's status effect. `chance = 100` makes it certain (`rand <= 100` always true). So it's a **def field**.
- Flurry Thrust comparison (verified, melee driver 0x1401328d0, type 6): the first strike at `bonus` % (110-150),
  the second **always** if the target lives, at `bonus2` % (35-55%), from the second hand slot when there is one.
  Quickshot's second shot is a full-damage shot (no crit) but chance-based.
- Shape: data patch, `skills[0].chance` / `chance_step` (settings `chance`, `chance_step`; author: guaranteed =
  100/0). Optionally lower the second shot's damage like Flurry (needs a detour of the shot; not worth it).
- Caveat for every skill patch: skills are an **index-only array** (`skills[N]`), and `crates/dft/src/patch.rs`
  has no name selector or guard, so a game update that reorders skills would patch the wrong skill silently.
  Fix once in dft: a selector like `skills[name=skill_quickshot]` or a `test` op (`expect` the name) that makes
  the patch fail cleanly. S in crates/dft; do it before any skill mod.
- Effort: S (+ S for the dft selector). Verdict: feasible.
- Open checks: in game, Quickshot level 1 with chance 100 always fires twice; tooltip shows the patched chance
  (the skill tooltip reads the def - inferred).

### ranger-unarmed (Cloak of Swiftness)

- Status in 1.0.7 (verified): `skill_cloak_of_swiftness` (`skills[4]`), passive, Ranger: `passive_bonus` and
  `passive_bonus_step` each {ranged_hit_chance 5, ranged_critical_chance 2, evasion 2, unarmed_damage_up 1}. No
  melee crit. The Thief's twin `skill_cloak_of_swiftness_thief` (Cloak of Shadows, `skills[56]`) uses
  `critical_chance` (melee). Stat-block names (verified, parser 0x1400c3210): `critical_chance` -> block+0x74 =
  Hero+0x180 (melee crit), `ranged_critical_chance` -> +0x78 = Hero+0x184. RecalcStats applies `passive_bonus`
  once and `passive_bonus_step` (level-1) times, level capped at 5 (verified). Unarmed hits go through the melee
  attack (damage stat function's no-weapon branch: STR/2 + Hero+0x148 + Hero+0x16c %) and roll crit on +0x180.
- Shape: data patch: `add` `critical_chance = N` to both `skills[4].passive_bonus` and
  `skills[4].passive_bonus_step` (setting `melee_crit_per_level`, default 2 = mirror the ranged part). Same
  index caveat as quickshot. The skill tooltip probably lists passive_bonus lines generically (inferred; check).
- Effort: S. Verdict: feasible.
- Open checks: in game, the Ranger's "Critical Chance (melee)" row rises by 2 per Cloak level; the skill tooltip
  shows the new line.

### stillstrike

- Status in 1.0.7 (verified): `skill_stillstrike` (`skills[9]`), type generic, weapon_attack, ranged weapon,
  class level 4, cost 5+1, cooldown 3, `status_effect { type paralyze, chance 25, chance_step 5, duration 1 }`
  -> 25..45%, 1 round, no `duration_step`. Applied in the ranged shot 0x140134690 only on a hit that isn't blocked
  and leaves the target alive: chance `def+0x8c + def+0x340*(lvl-1)`, duration via 0x140195080 = random in
  [dur_min, dur_max] + `duration_step*(lvl-1)` (def +0x90/+0x94/+0x348), then 0x1401e68c0 applies it. Enemies
  with `immunity_to_paralysis` (27 defs) ignore it.
- Shape: data patch on `skills[9].status_effect`: `set chance`, `set chance_step`, `set duration`, `add
  duration_step` (absent today) and `set cooldown`. Settings `chance`, `chance_step`, `duration`,
  `duration_step`, `cooldown`. An extra effect (e.g. stun like Arcane Lock) needs a second status: Arcane Lock
  does it with an `on_cast` script (`skill_add_status_effect_to_enemy "target" "paralyze"`); whether a generic
  weapon_attack skill runs `on_cast` scripts with a target wasn't checked (Hunter's Prey, generic/default, has
  one).
- Effort: S for numbers; M+ for an extra effect. Verdict: feasible (numbers); extra effect needs RE/in-game check.
- Open checks: in game, duration 2 really skips two enemy turns (paralyze tick timing; the older tables note a
  paralyzed target "can still attack"); a scripted second status on a weapon_attack skill.

## Lane C findings (game 1.0.7)

Addresses are 1.0.7 (`underkeep.exe`, image base 0x140000000), from the uk5-c Ghidra copy. "Verified" = read in
code or data; "inferred" = reasoned from it, not tested in game.

### forgetfulness-potion
- Status in 1.0.7 (verified, level data): `item_respec_potion` ("Potion of Forgetfulness") is placed 4 times:
  floor item in `level_Dragon_den` (Sanctum of the Last Flame, entity id 503, x 8 y -53) and `level_Swamp_Dungeon1`
  (The Mireheart); `mausoleum_alcove` loot in `level_Mausoleum_3_2` (Chambers of Endless Sleep, id 413); and in
  `level_Tower_Level4` the chest `chest_mausoleum1` id 34 (entities[29], x 6 y -7), loot
  `"item_generic_balduran_medail item_mega_heal_potion item_feather_of_mercy item_respec_potion"`. It is also shop
  stock in `def_def.txt` (`shop_dwarf_brenna.items` and `shop_village_barlo.items`, `"item_respec_potion:1"`).
  Target levels: "The Furnace" = `level_West_Dungeon_3` (last_static_entity_id 208). "Soulforge" is three levels:
  `West_Dungeon_1` (Soulforge - Outer Halls, 357), `East_Garden` (1001), `West_Garden` (663): **ask the user which**
  (Outer Halls is the natural pick: a dungeon, entered first).
- How levels and saves work (verified in code):
  - Levels reach DefTable_Parse as `level/<Name>.level` (done.md section 3, seen in the `log_defs` log), and
    `runtime::datapatch::patched()` matches a patch's `file` against that name exactly, refusing only names
    starting with `save`/`player_profile` (read in source). So a `file = "level/West_Dungeon_3.level"` patch
    should apply with no detour. Not yet done in game: no level patch has been applied so far.
  - Each level has `last_static_entity_id` and `entities[]` ({id, def, x, y, dir, props}). `LoadBaseLevel`
    (0x14014f9d0) sets the live "last static id" (global `*(0x140440690)+0x424`, via 0x1400d4ba0) from the level
    file and aborts with "Corrupted level file, entity with id %1 does not match last static id %2" if any entity
    id is larger. So an added entity needs `last_static_entity_id` bumped too.
  - The save keeps a full entity snapshot per visited level (`levels.<Name>.entities`, with `state` per entity, plus
    `last_static_entity_id` and `entities_version`). Picked-up items are simply missing from it (checked: save_2
    Starting_forest has 71 fewer static entities than the level, all items: apples, mushrooms, bones...). Dropped/
    dynamic entities are inferred to have negative ids (the merge has an `id < 0` branch; the comparison script
    only looked at positive ids).
  - On load, `MergeLevelEntitiesWithSavedEntities` (0x14014d0e0, called from 0x14014f3f0, from the level-state
    loader 0x14014b390) merges by id. Its log strings spell out the rules, and the comparisons match them:
    a level entity missing from the save is **spawned if its id > the save's last_static_entity_id** ("save is
    older than the level"), else deleted (= picked up / destroyed). A saved static entity missing from the level is
    deleted. Matched entities are built from the level record (def, props) and get the saved `state`.
  - The save writer (0x14014ae40, and 0x140150580) writes `last_static_entity_id` from the live value (+0x424), i.e.
    the patched level's value. The developers use this to add content to old saves: save_2 (1.0.6) has
    Abandoned_Mines_Cave at 476, the 1.0.7 level is 496, so 20 new entities spawn on load.
  - Matched entities (0x14014c610, verified): the level record is kept (def, `props`), and only x, y, dir and
    `state` are copied over from the save (a def mismatch is logged: "Level entity %1 ... has different def than
    saved state"). Chests keep no loot in their saved `state` (opened or not: only script_state, sprite_state ...),
    so a chest's loot always comes from the level's `props.loot`, also in a visited level (that it is read at
    opening time is inferred: there is nowhere else it could come from). Alcoves differ: they save `loot_spawned`
    and their `items` list.
  - Dynamic entities (dropped items etc.) take the `id < 0` path in the merge and are re-added as saved (verified
    branch; that they are exactly the dropped items is inferred).
- Shape: pure data patches, one per level file, as the mod's `Mod::patches`:
  - `file = "level/West_Dungeon_3.level"`: `add = "entities[]"` value
    `{ id = 209, def = "item_respec_potion", x = .., y = .., dir = 2, props = {} }` plus
    `set = "last_static_entity_id"` 209. Same for the Soulforge level (id 358 for Outer Halls). Spot: on a tile that
    already holds a floor item, so it is reachable (Furnace: the bones at x -14 y -62, ids 72/73; Outer Halls: the
    coins at x -23 y -72, ids 85-88). Pick final spots with the map editor or in game.
  - `file = "level/Tower_Level4.level"`: `set = "entities[29].props.loot"` to the same string without
    `item_respec_potion`.
- What it does to saves (inferred from the merge rules above; no in-game test yet):
  - Level not visited yet: the potion is simply there. Visited, any save: the new id is above the save's
    last_static id, so the potion spawns once; after the next save the save's id is the patched one, so it never
    respawns. No lost potions: a picked-up potion stays in the bag.
  - Tower chest: unopened (visited or not) loses the potion; already opened: unchanged (the potion is already out).
  - Why bump the id instead of reusing a free low id: a level entity whose id is not above the save's
    last_static id is treated as picked up and deleted, so a save past Soulforge (Tower chest unopened) would
    lose the potion.
  - Net counts (the user's design gives a new run two copies where vanilla had one Tower copy): a run not yet at
    Soulforge gets the two new copies, Tower copy gone. A run already past Soulforge/Furnace with the Tower chest
    unopened also gets the two (spawned on the next visit). **A run that already opened the Tower chest gets two
    extra copies** (Tower copy already out, plus the two new). That breaks "no doubled potions" for late saves:
    **user decision**: accept (the potion is also shop stock), or add the floor copies only when the save has
    no Tower copy yet (needs code: a detour at level load reading the save's `Tower_Level4` chest state; M effort),
    or tell players to enable it only on runs that haven't opened that chest.
  - Mod turned off later: the vanilla level's last_static id is lower than the save's, so an unpicked added
    potion is deleted ("save is newer than the level"); a picked-up one stays. Double only in a contrived case:
    pick up with the mod on, visit that level and save with it off (the save's id drops back), turn it on again ->
    it spawns again. Acceptable; document.
- Risks:
  - **Stale patch after a game update is fatal, so a guard is required, not optional.** If an update raises the
    level's own last_static id above our fixed 209, our `set` lowers it below real ids and the game aborts with
    "Corrupted level file". Either an `expect` op in `dft::patch` (`expect = "last_static_entity_id"`,
    `value = 208`; fails the whole patch, so the mod just does nothing) or, better, a small code patch in the mod
    that takes `id = last_static + 1` at load (survives updates).
  - The Tower chest is addressed by list index (`entities[29]`); a reorder could hit another chest's
    `props.loot` silently. Same guard (`expect = "entities[29].id"`, value 34) or select by id/def.
  - Saves written with the mod carry the bumped id (209). If a later game update adds a developer entity with that
    same id to that level: where our potion is still in the save, the ids match with a different def (logged; the
    level's record wins, so the dev entity appears with the potion's saved state, inferred); where it was picked
    up, the dev entity counts as "not in save, id not newer" and is deleted for that save. Small, but re-check at
    each game update (the mod's patterns/levels get rechecked anyway).
- Effort: S (data only) + S for the `expect` op, or M with the code-side id and the "Tower copy already taken"
  check. Mod off by default (balance/content change).
- Verdict: **feasible with caveats** (the game's merge design makes it save-safe for loss; doubling for saves
  that already opened the Tower chest is a user decision; a guard against stale patches is required).
- Open checks: user: which Soulforge level; in game (Proton): new game reaches the Furnace and finds the potion;
  an existing save that visited the Furnace sees it spawn once, pick up + save + reload doesn't respawn; Tower
  Level 4 chest no longer has it. The game log (`Documents/Underkeep/game_log.txt`) should show
  "Save compatibility: Static entity 209 ... will be spawned" once.

### alchemy-recipes
- Status in 1.0.7 (verified, `def/def.txt` record `alchemy_recipes`, a list of 25 `{recipe, ingredients[], item}`):
  - The "two lesser into one" twins are still there: [5] `item_heal_potion_dvojka` flask + 2 Minor Healing ->
    Healing; [7] `item_endurance_potion_dvojka` flask + 2 Minor Stamina -> Stamina; [9] `item_mana_potion_dvojka`
    flask + 2 Minor Mana -> Mana. The plain versions are flask + 2 flowers + Crimsonspire ([4], [6], [8]). Other
    twins: [3] Minor Mana (moonpetal + ectoplasm), [14] Cure Poison (spider eye instead of red mushroom).
  - Restore values (def_def_item, unchanged since the post): Minor Healing 4-8 (avg 6) -> Healing 9-15 (12): even
    on average, minus a flask. Minor Mana 12-17 (14.5) -> Mana 17-25 (21): lose 8 + flask. Minor Stamina 10-14 (12)
    -> Stamina 14-22 (18): lose 6 + flask. (Greater Healing `item_mega_heal_potion` 55-80 has no recipe.)
  - Stews: [22] 2 `item_mushroom1` -> `item_food_minor_mushroom_stew` (food_value 1); [23] 4 `item_mushroom1` ->
    `item_food_major_mushroom_stew` (food_value 2): the same food per mushroom, as the post says.
- How the game uses them (verified):
  - `RecipeDef::LoadRecipeDefs` (0x140220130, AlchemyPanel.cpp) builds the recipe table (global 0x1404444a0,
    count 0x140444498, 0x40 bytes each) from `alchemy_recipes`, so a `def/def.txt` data patch is enough.
    Lookup by id: 0x140221410.
  - Craft (0x140223500): walks the table in order and takes the **first** recipe whose match test (0x1402244c0)
    passes: every ingredient must be found in an unused mortar slot (4 slots, compared by item def name), and no
    filled slot may be left over. So it is an exact multiset match, order-free; two recipes with the same multiset
    would make the later one unreachable.
  - On success it adds the recipe **id** (`recipe` string) to the party's learned list (0x14018a7a0;
    `Party+0xb90/+0xb98`, saved as `unlocked_recipes`). The recipe item points at the id through its `recipe`
    param. So the save and `learned-recipes` key on the id only, never on ingredients.
- Shape: data patch on `def/def.txt`, one mod (`alchemy-recipes`, off by default):
  - `set = "alchemy_recipes[5].ingredients"`, value `["item_empty_flask", "item_minor_heal_potion",
    "item_flower_crimsonspire_berries"]`; same for [7] (minor endurance) and [9] (minor mana). The ids stay
    `*_dvojka`, so learned state, saves and `learned-recipes` (marks and tooltips) keep working unchanged: a twin
    learned before is still learned and its recipe item shows the new ingredients. No clash: no other recipe has
    that multiset.
  - Stews: [23] Hearty = `["item_food_minor_mushroom_stew", "item_mushroom1", "item_flower_crimsonspire_berries"]`
    or similar (settings choose; author: small stew + a mushroom + a berry). Alternative from the earlier post:
    raise `item_food_major_mushroom_stew.food_value` (def_def_item) instead. Both are plain data.
  - Settings: per-change toggles (potions, stew) since a data patch is fixed at start; values as patch text.
  - Guard: the paths are list indexes; check `alchemy_recipes[N].recipe` equals the expected id before setting
    (the same `expect` op as forgetfulness-potion), so a reordered list turns the mod off instead of editing the
    wrong recipe.
- Conflicts: `learned-recipes` none (keys on the id). UKMF: it loads its merged defs last, so a UKMF mod that
  redefines `alchemy_recipes` would override ours (known limitation, memory note 2026-11-20). Text: the recipe
  item names/descs don't list ingredients (generic "describes the ingredients"), so no text patch needed.
- Effort: S. Verdict: **feasible**.
- Open checks (in game): a finished stew (food item) is accepted in a mortar slot (potions are, via the vanilla
  twins; food: the toast recipe uses ham/cheese/bread, so very likely); crafting a learned `_dvojka` with the new
  ingredients; the recipe tooltip shows the new list.

### scarlet-shackles
- Status in 1.0.7 (verified, `def/def_skill.txt` `skills[44]` `skill_scarlet_shackles`): the paralyze is not a skill
  field. The skill's `status_effect` is the 100% bleed (power 2 +1/level, duration 1-3 +1/level); the paralyze
  comes from its script line `skill_add_status_effect_to_enemy "all" "paralyze"`, which uses the generic status
  def `paralyze { power = 0, duration = 1, combine = "accumulate" }` in `def/def.txt`. The skill text hardcodes
  it: `skill_scarlet_shackles_stat_3 = "Paralyze duration{a:right}{color_value}1"` (text_skills_*).
- Where (verified, `Hero::SkillAddStatusEffectToEnemy` 0x140183d40, Hero.cpp): the command takes
  `target effect [power] [duration] [evasion_mode]`; for a named effect it fills a status struct from the def
  (0x140198940: +4 chance default 100, +8/+0xc duration min/max read from `duration`, then power), then a non-zero
  3rd arg overrides power (+0x10/+0x14) and a non-zero 4th arg the duration (+8/+0xc). So the order is verified. The game itself uses that form
  (`"from_skill" 0 0 2`; encounters use `paralyze 2 $duration`).
- Shape: data patch, no code. `set = "skills[44].script"` with the line changed to
  `skill_add_status_effect_to_enemy "all" "paralyze" 0 N` (N = setting, default 2), plus the stat_3 text in the
  7 `text/text_skills_<lang>.txt` files. Don't patch the global `paralyze.duration` (that changes Arcane Lock,
  Stillstrike, enemy and encounter paralyzes too). Per-level scaling isn't possible from a fixed script string
  (would need a detour); a fixed duration is what the post asks for. Guard the index (`skills[44].name`).
  The whole script string is replaced, so a game update to that script is overwritten: compare it in the guard.
- Effort: S. Verdict: **feasible** (low priority, as the post's author says).
- Open checks: in game, paralyze shows N turns on the enemies (accumulate: a recast adds up); the post's
  "melee-only" remark is how paralyze works in general, not changed here.

### blood-lance
- Status in 1.0.7 (verified, `skills[41]` Blood Lance / `skills[46]` Bloodfall):
  - Blood Lance: `skill = "damage"`, 6-11 (+1/+3 per level), bleed 50%, `damage_area = 0`, `is_ranged = 1`, cost 6
    (+2), cooldown 2, script `fire_skill_projectile "projectile_blood_lance"`.
  - Bloodfall: `skill = "scriptable"`, 3-5 (+1/+2), `damage_area = 1`, `is_ranged = 0`, cost 12 (+4), cooldown 3,
    script calls `skill_do_damage` **three times**, which is why a flat blood-damage item bonus counts three
    times (inferred from the script; the bonus code not read).
  - Bone cost (verified, PaySkillCost 0x140185c80): a Blood Mage (class 6) cast takes **exactly one bone** from the
    party inventory (first item of type 16 with count > 0, decrement 0x140137110) whatever the skill, except
    `skill_crimson_renewal`; with no bone it costs `cost` HP (minus red-mask item reductions) via LoseHP
    0x14017dc30. `cost`/`cost_step` are HP, not bones. So a "higher bone cost" has no def field.
  - Line pierce: **not found**. Searched skills, items, enemies and fx: `damage_area` is only ever 0 or 1;
    projectile defs (`projectile_*` in def_def_item) have only sprite, fly/death effect and angle; "pierce"
    appears only as weapon `armor_pierce`. No enemy attack hits a line of tiles either (no dragon/breath line
    found; `fx_dragon_fire_wall` is a visual). Exe strings checked too: no `*pierc*` other than armor pierce
    and the Shardpiercer item feature, no `*penetrat*`; the only projectile script commands are
    `fire_party_projectile` and `fire_skill_projectile`; `fire_wall*` is the dragon's tile fire walls. So no
    pierce mechanic to reuse (as far as data and strings show).
- Shape, three options (each its own setting, off by default):
  1. Bloodfall HP cost: data patch `skills[46].cost`/`cost_step` (S). Only matters with no bones.
  2. Bloodfall bone cost N: code. Detour PaySkillCost and CanCastSkill (0x140182300) to require/take N bones for
     that skill. Both are already detoured by `bloodmage-cost`; build it there as a setting (or a shared helper)
     so the two don't fight over the same detours (M).
  3. Blood Lance pierce: (a) cheap: `damage_area = 1` on Blood Lance (hits the target's area like Fireball; S,
     not a line); (b) real line pierce: code in the skill damage path walking tiles along the party's facing and
     applying the skill's damage to each enemy; needs RE of the `damage` skill handler and the enemy-on-tile
     lookup, plus a fitting visual (L).
  Alternative for the triple-bonus: make Bloodfall one `skill_do_damage` with 3x base damage (data; changes the
  feel and the bleed rolls).
- Effort: S (1, 3a), M (2), L (3b). Verdict: **feasible** for 1, 2, 3a; **feasible with caveats** for 3b (needs
  more RE, uncertain visuals).
- Open checks: what `damage_area = 1` hits exactly (Bloodfall "two enemies" suggests the target tile's group);
  in game, Blood Lance with area 1.

### spell-impact
- Status in 1.0.7 (verified, def_def_item): projectile skills end in a projectile `death_effect` particle def:
  `projectile_fireball.death_effect = "fx_projectile_fireball_death"` = 20 `anim_torch_spark` sparks + one
  soft glow (`fx_dot_100_soft`, scale 200, 200 ms) + sound `fireball_death`: the "few sparks". Others:
  `fx_projectile_ice_shard_death`, `fx_projectile_lightning_death`, `fx_projectile_blood_lance_death`,
  `fx_projectile_ooze_death`. Non-projectile area spells (Static Shock, Ice Tower, Storm Chain, Bloodfall) use
  `skill_schedule_enemy_effect`/`schedule_view_effect` fx records in `fx/def_fx.txt` (`fx_static_spark`,
  `fx_ice_tower_spell`, `fx_storm_chain`, `fx_bloodfall`).
- Reusable explosion (verified in data): `fx_smoke_bomb_explosion` (def_def_item, 180 lines, own sound, used by
  the Smoke Bomb projectile and by enemy scripts) and `fx_swamp_boss_smoke_explosion` (fx_def_fx). Sprite atlases
  also have `intro_*_explode*` frames, but those are intro art and may not be loaded in game (not checked).
  Generic building blocks: `fx_dot_100_soft(2)`, `anim_cloud_expand1`, `anim_fire_spark`, `anim_torch_spark`.
- Shape: pure data patches of the fx defs (particle effects are data: count, scale, color, velocity, gravity,
  duration). E.g. add a particle layer to `fx_projectile_fireball_death` (`add = "...particles[]"`) with a large
  orange `anim_cloud_expand1`/soft-dot flash and more, faster sparks; or point `death_effect` at a recoloured copy
  of `fx_smoke_bomb_explosion` added as a new def. Off by default? It's cosmetic: on by default is reasonable.
- Effort: S-M (mostly tuning by eye). Verdict: **needs in-game check**: the look can only be judged in game
  (Fireball at 1, 2 and 3 tiles; check the particle budget/perf and that the effect draws at the target, not the
  party).

### bone-count
- Status in 1.0.7 (verified in code/mods, not in game): the game shows no bone count anywhere in the HUD. Bones =
  party-inventory items of type 16 (`Item+0x100`), stack size `Item+0xd0`; a cast takes one (PaySkillCost
  0x140185c80, see blood-lance). The space: under each portrait the game draws the HP bar and a second bar
  `hud::SECOND_BAR_DY` (6 GUI units) lower; for a Blood Mage (class 6) the second bar is mana, `Hero+0x104` of
  `+0xf4`, and with max mana 0 (the usual case) it is left empty (party-numbers' `pair()` already skips it).
- Reuse (verified in source):
  - Bone scan: `bloodmage-cost::bones()` sums type-16 stacks over the party inventory (count via its
    `party_inventory_count` pattern, entries at +8, 0x18 each). The party inventory is also resolved by
    `inventory-sort`, `weapon-swap` and `item-cooldowns` (`party_inventory` pattern). Better: move one
    `party_inventory()` / `party_bones()` helper into the runtime (`game.rs` or `savehook`) and use it from all.
  - Drawing: `party-numbers` already computes the second bar's centre per hero (`hud::bar_offset()`,
    `hud::face_rect_name(i)`, `bar_geometry()` from sprite `hud_hero_hpbar`, `bar_centre(.., 1)`) and draws
    outlined text there with the overlay. `bloodmage-cost` has the badge drawing (`hud::button` in the skill slot
    corner), a different spot.
- Shape: a small display-only mod `bone-count` (on by default, QoL): for each living Blood Mage whose max mana is
  0, draw "N bones" (or a bone glyph + N) centred on the empty second bar; if the Blood Mage has mana (items), put
  it just right of the bar or skip (setting). Optionally colour it red at 0 (spells will cost HP). Same HUD
  visibility rules as party-numbers (`hud::state().draws(true)`). No patterns of its own if the runtime helper
  exists; otherwise one `party_inventory` pattern.
  Alternative: a setting inside `party-numbers` ("show bones on a Blood Mage's empty bar"); simpler to ship, but
  the backlog wants one mod per feature and this one is on by default while party-numbers may be off.
- Conflicts: party-numbers draws nothing on that bar when max mana is 0, so no overlap; if both run and the mage
  has mana, place bones beside the bar to avoid it. bloodmage-cost's badge is on the skill slot, elsewhere.
- Effort: S. Verdict: **feasible; needs in-game check** of the look: that the empty second bar is really blank
  space on a Blood Mage portrait (screenshot of a Blood Mage with 0 max mana), text size/legibility at the
  portrait scale, and the count updating after a cast and after picking up bones.

### inventory-sort pinned items (section 10)
- Status (verified in source and done.md): the game itself keeps the party inventory ordered by
  (category, entry seq): every grid layout update (0x14019ab10 on 1.0.7) sorts the entries with comparator
  0x14019a230, which calls the category function 0x1400ee4a0(item_type) for both items, then compares seq. The
  layout functions 0x14019acc0 / 0x14019af90 call the category function too (section breaks, inferred). The mod
  can only renumber seqs (`mods/inventory-sort/src/sort.rs::compare`: category, item type, price high-low, name,
  count, old seq), so **it can reorder within a category, never across categories** (weapons, armor, jewelry,
  potions, consumables, food, keys, other, recipes).
  Bones (`item_bones01..06`, item type 16) and the Mortar and Pestle (`item_mortar`, `item_type = "mortar"`) map to
  category 7, "everything else" (bones verified via `category()`; mortar's type number inferred as it isn't in
  any listed case).
- Shape, two levels:
  1. Within category (S, no new RE): a setting `pinned` (list of def names or prefixes, e.g.
     `["item_bones", "item_mortar"]`, default empty or that pair) and maybe `pinned_types` (item type numbers).
     In `compare`, after `category`, rank by the position of the first matching pin (pinned first, in list order),
     then the existing keys. `Entry` already carries `name` (def name) and `item_type`; the change is in
     `sort.rs` plus settings in `mod.toml`, with unit tests like the existing ones. Bones and the mortar then
     lead the "other" section.
  2. Truly first in the whole inventory (M, needs in-game check): detour the comparator 0x14019a230
     (pattern, not checked for uniqueness: `48 83 EC 28 48 8B 01 4C 8B C9 4C 8B C2 8B 88 00 01 00 00 E8 ?? ?? ?? ??
     49 8B 08 44 8B D0 8B 89 00 01 00 00 E8`; both entries' `Item+0x100` go to the category function) (or the
     category function, but that takes only item_type and is shared with shops and other grids) to put pinned
     entries before category 0 for the party grid only; the section/row layout functions must agree, or the
     panel may draw a stray section break. Check in game how the panel looks with an "other" item before the
     weapons.
- Conflicts: `shop-sort` detours the grid layout update 0x14019ab10 for the merchant grid only; option 2 would
  touch the same path for the party grid, so the two detours must chain cleanly (or share code). Option 1 has
  no conflict. Ties in with `bone-count`.
- Effort: S (1), M (2). Verdict: **feasible** (1); **feasible with caveats, needs in-game check** (2).

## Lane D findings (game 1.0.7)

Method: save_1 / save_2 / player_profile copied to the Ghidra copy's out/saves and dumped with a dft-crate dumper;
defs dumped from base/*.rfile; code via retrore on uk5-d. "Verified" = seen in data or decompiled code; "inferred"
= read from code shape without a runtime check.

**Groundwork RE, 2026-12-11:** no clash, no shared point needed.
- The comparator 0x14019a230 (entry*, entry*) -> bool, where entry+0 is Item* and entry+0xc is seq, is used only as
  a function pointer by the two grid layouts 0x14019acc0 / 0x14019af90 (data refs 0x14019ad35, 0x14019afe9). Its
  pattern in this file is unique in the 1.0.7 exe.
- Item-grid hooks today: shop-sort detours the grid layout update 0x14019ab10; learned-recipes detours slot drawing
  0x14019b170. inventory-sort has no detours (it renumbers seqs). No section 9/10 item hooks 0x14019a230, 0x14019ab10
  or the category function 0x1400ee4a0.
- Only pinned items "ahead of every category" detours the comparator, an address of its own, so no HookError::Busy.
  It runs inside shop-sort's update for the merchant grid and must pass through any entry not in the party inventory.
  It tells the grids apart by checking whether the entry lies in the party inventory's entry array (runtime party
  lookup), with no grid_update hook.
- "Pins within a section" needs no detour. In-game check stays: section breaks when an "other" item comes before weapons.

### Saves and new defs (save research)
- Status in 1.0.7 (verified, data): a save (`save_N`, DfT) refers to everything **by name string**, never by index:
  - bag items `party.inventory[i] = {def_name, count, newly_picked}`; equipped items
    `heroes[i].items[slot] = {def_name}` (slot index = equipment slot 0..12; `cooldown` also read).
  - hero `race = "dwarf"`, `class = "paladin"`, `face_name = "face_501"`, `selected_skill`, `skill_states[] =
    {skill_id, skill_level, skill_cooldown}`, racial traits as `status_effects[] = {type = "trait_…", duration -1,…}`.
  - quests, recipes, fast-travel points, hints, secrets: all string ids.
  - Only per-instance state is stored for items (count, cooldown, newly_picked). **Item stats are not copied**:
    every load re-creates the item from its def (GetDef + entity create), so a def patch changes existing items.
  - Hero base stats `base_str/dex/end/wis` are stored; everything derived (hp_class, stamina_class, hp_bonus,
    resists) is re-read from `global_params.base_stats_<class|race>` on load
    (Hero::InitializeBaseStatsAfterLoad 0x140177e80).
- Load code (verified, 1.0.7 addresses):
  - Hero read 0x140178e80 (writer 0x14017a950). Race: HeroRaceFromString 0x1400ba3a0, class: HeroClassFromString
    0x1400bab70. **Races and classes are hard-coded C++ enums** (Constants.h), not defs: race human 0, dwarf 1,
    elk 2, horemount (Stoneborn) 3, raven 4, slugman 5; class warrior 0(inferred), paladin 1, thief 2, archer 3,
    voidcaller/wizard 4/5, bloodmage 6 (enum-to-string at 0x1400ba830 / 0x1400bb060). An unknown string logs
    "Invalid hero race %1." / "Invalid hero class %1." (log level 2, log only, no abort; the logger 0x14000c140
    just writes game_log/OutputDebugString) and falls back to a default enum (race 3 by the epilogue, inferred).
  - Items: equipped slot reader 0x140178c80, bag item reader 0x1401db420 (caller 0x14018aa60 null-checks), level
    chest/spawn item 0x1401db640. All go through GetDef(name, type 3) 0x140104150 -> item factory 0x140142450.
    **Unknown def: GetDef logs "Unknown object def %1." and returns null; the item is silently dropped** (bag:
    `if (item) add`; equipped: slot set to null). No crash.
  - Faces: `face_name` resolved against the `hero_faces` def list (def_def.txt, loaded by
    HeroFaceDef::LoadHeroFaceDefs 0x140171160 into array 0x140444608 / count 0x140444600, 0x40-byte entries).
    Entries: `{sprite, female, race = "human elk", demo, dlc, aliases[]}`; aliases map old names (face_17) to new
    (logs "Encountered old hero face %1, using new face %2."). Unknown face: "Can't find hero face %1." and an
    empty sprite (0x140170530), so a blank portrait (inferred; no crash seen in code).
  - Levels: a visited level is a **full entity snapshot** in the save: `levels.<Name>.{visited, entities_version,
    last_static_entity_id, entities[] = {id, def, x, y, dir, state{…}}, map_notes, fog_of_war, music}`. Opened
    chests stay with `state.opened = 1`, `loot_spawned`, `original_loot = "item_a item_b"` and `items[]` = ids of
    the dynamic entities holding the loot; dead enemies stay as entities with `hp = 0`; picked-up static items are
    **removed** from the list; dynamic entities (loot, blood decals, dropped items) get ids `0x80000000 | n`
    (negative in the dump). Level load 0x14014b390; merge 0x14014f3f0 -> MergeLevelEntitiesWithSavedEntities
    0x14014d0e0 (GameHelpers_Save.cpp). When the level file's `last_static_entity_id` differs from the save's
    (save_1: save 2891 vs Starting_forest file 2892 on 1.0.7), it matches static entities by id: level-only id with
    id > save's last_static -> spawned (new content); level-only id <= save's last_static -> deleted (was picked
    up/destroyed); save-only static id -> deleted. Entity rebuild from a saved record 0x14014f6a0 (def lookup; null
    -> skipped, inferred). This matters for the map editor: **new static entities in an edited level must get ids
    above the old `last_static_entity_id`** and bump it, or existing saves delete them.
- Shape / fallback design (when a save made with a mod is loaded without it):
  - New items: the game drops them silently (bag and equipped). A mod-off load loses the items but is otherwise
    fine. Cleaner fallback without touching saves: keep a sidecar (`qol_save_N.toml`, the runtime already writes
    one) listing new-item def names -> vanilla `parent`; but with the mod off nothing runs, so the only real
    fallback is "the item is gone". Recommend: document it; while the mod is ON, keep its defs loaded even if the
    user disables only the item's sale/loot (so defs are always registered).
  - New races/classes: an unknown string falls back to a default enum (wrong race/class, mis-matched skill_states)
    -> not acceptable; would need a save rewrite, which the project forbids. Use existing enums only.
  - New faces: blank portrait when the mod is off (save keeps the name, so it comes back when the mod is on again).
- Effort: research done. Verdict: items and faces are save-safe-ish (degrade to "missing"), races/classes are not.
- Open checks (in game): load a save with an equipped and a bagged unknown item def (hex-edit a test save copy)
  and confirm it loads, the log shows "Unknown object def", and the next save omits them; same with an unknown
  face name (blank portrait vs. crash at draw time).

#### Save research, follow-up (after review)
- **Level entities are the dangerous case (verified, code).** A saved level entity is rebuilt by SpawnSavedEntity
  0x1401d77a0 (called from 0x14014f6a0): GetDef(def, 3) null -> "Internal error: Can't spawn saved entity %1 (id
  %2) at position %3 %4, def not found!" through 0x14000c410 -> 0x140071e40 = `MessageBoxA("Fatal Error")` and
  `exit(1)`. So any unknown def in a visited level's snapshot (a new item lying on the floor, loot in an opened
  chest, a dropped item, a new enemy or object) **kills the save on load** when the defs aren't registered.
- Bag and equipped items: dropped with a log line (see above). The log writer's level 2 is a "!"-prefixed error
  line in game_log.txt, non-fatal (game_log shows `! … Unknown animation unburrow for enemy enemy_burrower …`).
- Unknown `skill_id` in skill_states: "Invalid skill_states data, invalid skill id %1." (Hero::RestoreState),
  logged and skipped; states are matched by name against the hero's class skill list (hero+0x280), which is
  built from the skill defs, so new skill defs also appear for existing heroes (inferred).
- Status effects (incl. racial traits) are a hard-coded enum too: StatusEffectType from string 0x1400bc6c0
  (to-string 0x1400bd740), unknown -> "Invalid status effect type %1." (log). The def `status_effects.<name>`
  only supplies data (bonus block, icon, duration) for an existing enum value.
- Merge rule runtime evidence (game_log.txt, 2026-12-11): loading saves from 1.0.5/1.0.6/1.0.7 logs "Save
  compatibility: Opening save with version 1 and revision 25/26/27", "Merging level with saved state (level
  last static id 790, save 790)" and "Static entity 630 (def item_bones06 …) is not present in the save file.
  The entity will be deleted." for picked-up items (so the merge runs on every load, not only on a mismatch).
  The "spawned because the save is older than the level" branch is from the strings only (no example in the
  data; save_1's 2891 vs level 2892 was logged as "save 2892", so the number in the file isn't simply the one
  compared). Exact `>`/`>=` comparisons not read: inferred. "The save file is not compatible with the current
  version!" exists in the merge function; trigger not traced.
- Fallback, two cases:
  - Runtime installed, mod disabled in the manager: the runtime can keep registering the mod's item defs (a
    "defs only" mode) so nothing is lost; or detour GetDef 0x140104150 to map an unknown `item_*` name to a
    configured vanilla `parent` (also fixes the fatal level-entity case). Both work without touching saves.
  - Runtime uninstalled: bag/equipped new items vanish (permanent after the next save); a new item anywhere in a
    visited level is a fatal error on load. Mitigation within the rules: none at the data level; document it, and
    keep new items out of world placement (shop/encounter-only rewards straight to the inventory), so the worst
    case is "item gone" not "save dead". Items the player drops on the floor still hit the fatal case.
  - Race/class: an unknown string falls back to an enum default (race: the epilogue returns 3 = horemount,
    inferred; class: the error path appears to return 0 = warrior, inferred) and the writer serialises the enum
    back, so the hero is permanently changed after one save. Not acceptable.

### new-equipment
- Status in 1.0.7: items are defs in `def_def_item*.txt` with `parent`, `icon`, `sprite`, stats; text keys in
  `text_items_<lang>` (`item_x`, `item_x_desc`, `item_x_feat`). Saves keep only def_name/count/cooldown, stats
  re-read from the def (verified), so balance edits of a new item apply to existing copies.
- Where: data patch adding a record (existing `datapatch` hook on DefTable_Parse handles `def/def_item.txt` etc.);
  shops `shop_*` blocks in def_def.txt (`"item_respec_potion:1"` style stock lists); enemy `loot = "item%chance"`;
  chest `loot`/level placement via the level files.
- Shape: data patch only for items built from existing fields; GetDef safety detour (unknown -> parent) as the
  fallback described above. Icons/sprites must be existing ones until sprite injection exists.
- Effort: S for a few items in shops; M with the GetDef fallback; L for new art.
- Verdict: feasible with caveats. The big caveat is the fatal "def not found" on level entities when the mod's
  defs are gone (runtime removed): keep new items out of level placement, document "uninstalling can kill saves
  where a new item lies on the floor / in an opened chest".
- Open checks: in game, a save with a new item in the bag loaded without the patch (expect item gone + log
  line); the same item dropped on the floor (expect "Fatal Error" box, confirming the code path).

### new-races
- Status in 1.0.7: races are a hard-coded enum HeroRace (6 values, Constants.h; from-string 0x1400ba3a0,
  to-string 0x1400ba830 jump table of 6). Data around them: `global_params.base_stats_<race>` (stat ranges,
  mods, `stats_range`, `hp_bonus`), `hero_faces[].race` lists, `party_setups` starting items `"* <race>"`,
  encounter `party_has_race`, text `hero_race_<race>[_desc]`. Racial traits are assigned in code by race enum
  (save shows dwarf -> trait_deep_sight + trait_infravision; per-race mapping not traced).
- Shape: a real new race needs a 7th enum value threaded through every race switch (from/to string, creator
  list, trait assignment, face filter, roll) and a save fallback; an unknown race in a save falls back to race 3.
- Effort: L+. Verdict: not feasible as a new race. Feasible alternative: "variant" races as data (rebalance an
  existing race's ranges/traits) = `race-traits` / `stat-allocation`.

### new-classes
- Status: hard-coded enum HeroClass (7: warrior 0, paladin 1, thief 2, archer 3, voidcaller/wizard 4/5,
  bloodmage 6; 0x1400bab70 / 0x1400bb060); the roll function switches on it (primary stat), skills tie to it by
  `class = "<name>"` in `def_skill.txt`, skill behaviours by `skill = "<handler>"` (hard-coded handlers such as
  `quickshot`, or `generic` with a `status_effect` block).
- Shape: new class = enum extension + skill handlers + UI: not feasible. New skills for an existing class as data:
  feasible where they reuse a handler (`generic` + an existing status effect, or a copy of an existing handler
  with other numbers). Save-safe: an unknown skill_id is logged and skipped.
- Effort: L+ for a class (verdict: not feasible); S–M for a data-only skill (verdict: feasible, needs an in-game
  check of where the skill panel places a new skill and that a `generic` skill with a new status-effect block
  works).

### stat-allocation
- Status in 1.0.7 (verified, code + data): the creator's roll is Hero::RollBaseStatsFromClassAndRace2
  0x140174820 (callers 0x140172230/0x140172430/0x140172500 and 0x14028b470/0x14028b590, the creator buttons,
  not mapped one by one). Algorithm: each of STR/DEX/END/WIS uniform in the race's `[min,max]`
  (`global_params.base_stats_<race>.str/dex/end/wis`); the class's primary stat (warrior/paladin STR,
  thief/archer DEX, voidcaller/wizard WIS, bloodmage END) is replaced by `<race>_mod + class range [8,10]`
  (`base_stats_<class>`); then random non-primary stats are nudged +-1 (within their race range) until the total
  is inside the race's `stats_range`; 100 tries, then "Can't reroll hero base stats!!!" (log).
- The 24-vs-25 complaint is true and is pure data: `stats_range` human [22,24], elk [22,24], dwarf [23,25],
  horemount [23,25], slugman [23,25], raven [22,25]. Race ranges: human 4-7 all; dwarf S7-9 D3-5 E7-9 W3-6; elk
  S3-5 D6-9 E3-5 W6-9; horemount S8-11 D1-3 E6-9 W2-4; raven S3-6 D6-8 E3-6 W5-8; slugman S3-6 D1-3 E6-9 W3-7.
  Mods: dwarf +2/-1/+2/-2, elk -1/+2/-2/+2, horemount +4/-3/+1/-3, raven -1/+1/-1/+1, slugman +1/-3/+2/+1,
  human 0. (The test save's elk thief has 4/10/3/8 = 25, above elk's 24: a preset or an older roll; not traced.)
- Stored: hero +0xb0/+0xb4/+0xb8/+0xbc (base str/dex/end/wis), race +0x90, class +0x94, hp_bonus +0xc4; saved as
  `base_str..base_wis`. Load (InitializeBaseStatsAfterLoad 0x140177e80) re-reads only hp_class, stamina_class,
  hp_bonus, evasion, armor, resist; **it does not re-check the base stats against the ranges**, so allocated
  stats survive in a vanilla save and the mod being off changes nothing. Save-safe.
- Respec in 1.0.6/1.0.7 = `item_respec_potion` ("Potion of Forgetfulness", script command `respec_chosen_hero`):
  "Refunds all spent skill points." Base stats untouched (from its text; handler not decompiled).
- Shape: two mods.
  1. `stat-total` (S, data patch): set `stats_range` to [25,25] (or a setting) for every race; the existing roll
     then always yields 25. Zero code. Check the per-race maxima allow it (they do: e.g. human 7*3+10 = 31).
  2. `stat-allocation` (L): an overlay panel on the creator screen (`party_creator_reroll_rect` in def_def gui
     marks the reroll area) with +/- per stat writing hero +0xb0..+0xbc of the creator hero (creator heroes live
     in the party array 0x140441738, stride 0x2d0, current index 0x140442284), bounded by race min/max and a point
     total; keep the game's reroll as an alternative. Needs overlay widgets placed over the game's panel and a
     check that the creator doesn't re-roll on screen changes (class/race change calls the roll; the overlay must
     re-apply or follow).
- Effort: 1 = S, 2 = L. Verdict: feasible (1 trivially; 2 with UI work).
- Open checks: in game, which creator actions re-roll (class change, race change, face, name) and whether the
  displayed derived stats (HP/mana) refresh after a direct write.

### no-starting-skill (section 9)
- Status in 1.0.7 (verified, code): creator state 7 ("Choose Starting Skill", FUN 0x1401b90a0) sets the "Next"
  button with `FUN_1401be150(this, "party_creator_next", hero.skill_points == 0)` where hero +0x290 is
  `skill_points` (verified from the save reader). So Next stays unusable until the starting point is spent.
- Where: 0x1401b941b `46 39 b4 38 c8 19 44 00` (cmp [rax+r15+0x4419c8], r14d) then 0x1401b9423 `41 0f 94 c0`
  (setz r8b), `48 8d 55 d8`, `48 8b ce`, call 0x1401be150. Pattern: `4c 89 75 d8 48 8d 05 ?? ?? ?? ?? 48 89 45 e0
  c7 45 e8 12 00 00 00 48 69 c3 d0 02 00 00 46 39 b4 38 ?? ?? ?? ?? 41 0f 94 c0`.
- Shape: byte patch `41 0f 94 c0` -> `41 b0 01 90` (mov r8b,1; nop) = Next always enabled; the hero keeps
  `skill_points = 1` and spends it later in the skill panel (the game already handles unspent points: level-ups
  grant them). On by default? It's QoL; setting on/off. Meaning of the third argument (enabled vs. disabled) is
  inferred from the comparison; confirm in game.
- Effort: S. Verdict: feasible; needs in-game check (Next works with the point unspent, the point shows in the
  skill panel after the start, no other step re-checks it, e.g. the party screen's "Start").

### custom-portraits
- Status (verified, data + code): portraits are the `hero_faces` list in def_def.txt (95 entries: `sprite`,
  `female`, `race = "human elk"` filter, `demo`, `dlc = "supporter_pack"` on 15, `aliases`); loaded by
  HeroFaceDef::LoadHeroFaceDefs 0x140171160 into 0x140444608/0x140444600. Per race: human 26, raven 25, dwarf 24,
  slugman 23, horemount 23, elk 22. A hero stores `face_name` = sprite name (hero +0x30, resolved sprite +0x48).
  Unknown name on load: "Can't find hero face %1." and an empty sprite (blank portrait, no crash in code).
- Shape: (a) S, data patch: widen `race` lists so any face is offered to any race (answers Romegotti's "a race
  not disgusting to look at" without art); (b) L: new images need sprite injection (register new textures and
  sprite names at runtime; no such facility in the runtime yet), then `hero_faces` entries pointing at them. Mod
  off -> blank portrait until it's back on; save untouched.
- Verdict: (a) feasible, trivial; (b) feasible with caveats (sprite/texture injection is the real work).
- Open checks: does the creator filter only by `race`, or also by `female`/`dlc`; whether a blank portrait draws
  cleanly in HUD and sheet.

### race-traits
- Status (verified, data + code): traits are status effects: enum StatusEffectType (from-string 0x1400bc6c0),
  data in `def_def.txt` `status_effects.trait_*` (`duration -1`, `show "stats"`, `bonus {…}`). Data values:
  trait_deep_sight +3 to fire/ice/lightning/poison resist; trait_more_exp `experience_bonus = 10`;
  trait_armor_vs_animals `armor_vs_animals = 1`; trait_eye_stalks `immunity_to_critical = 1`. No bonus block on
  infravision, stonebound, twisted_blood (their effects are code: Stonebound's +1 armor at 1/5/9/13 and no body
  armour, Eye Stalks' double fire damage, Twisted Blood's mutations). Which race gets which trait is code
  (dwarf -> deep_sight + infravision seen in the save; assignment site not traced).
- Shape: data patch scaling the `bonus` values (setting per trait, e.g. Fast Learner 10 -> 20%, Deep Sight 3 ->
  6, Beastwarden 1 -> 3). Since the save stores only the trait type and the bonus is re-read from the def,
  existing heroes get the change. Adding a `bonus` block to a trait that has none (e.g. a small fire resist on
  Eye Stalks) likely works if the bonus reader is generic (inferred; other status effects use the same keys).
  Code-side traits (Stonebound per-level armour, Eye Stalks fire x2) need detours (M each).
- Effort: S for the data part. Verdict: feasible (data), code-side traits feasible with caveats.
- Open checks: in game, sheet shows the scaled bonus; a bonus block added to infravision applies.

### skill-cycle
- Status in 1.0.7 (verified, code): the HUD skill slot function 0x14021eae0 (one call per hero per frame, args
  (?, ?, hero index)) does: left click (input +8) -> queues a cast round action (TurnManager 0x140441518, type 4);
  **right click (input +0x18) -> posts UI event 0x1a for that hero = opens the game's skill panel**; control 0x14
  for the selected hero does the same. The selected skill is the pair at hero +0x288 (save:
  `selected_skill` / `selected_skill_slot`), skill states at +0x280 (count +0x278, 0x18 bytes each: name ptr,
  +0xc level, +0x10 cooldown). Weapon slot right-click = weapon swap (0x14021e050), a different slot.
- So the request collides with vanilla: right-click on the skill slot already opens the picker. extra-skill-slots
  already detours this same function (tooltip) and its own buttons use right-click = open panel, consistent with
  vanilla.
- Shape: setting `skill-cycle` in a mod (or in extra-skill-slots): right-click cycles to the next learned active
  skill (level > 0, not passive: SkillDef +0x5b4, and item skills from equipped items as the game's picker
  0x140246520 lists them), Shift+right-click (or a setting) keeps the panel; mouse wheel over the slot as an
  alternative that collides with nothing. Implement by consuming the right-click before the original runs (the
  runtime's SDL event hook) when the pointer is over `face_hand_slot_(2i+2)` and writing +0x288; or by
  suppressing event 0x1a from this call site. Gamepad: a binding for "next skill" on the selected hero.
- Effort: M (shares the detour with extra-skill-slots; one owner for 0x14021eae0 is needed). Verdict: feasible.
- Open checks: in game, writing +0x288 directly updates the slot icon and the cast uses it; item-skill entries
  in the pair (kind 3) cycle correctly.

**Groundwork RE, 2026-12-11:** no shared skill-slot point needed.
- The selected skill is only the 8-byte pair at Hero+0x288 (party array 0x140441738, 0x2d0 per hero, so hero 0's
  pair is at 0x1404419c0). It is either (state index, -1) or (-1, equipment slot).
- The game's skill picker 0x140209070 has no setter function. On a pick it plays the "ui_slot_selected" sound
  (0x140136c20) and stores the pair directly (0x140209ed6, 0x140209f2b), after checking that the index is in range or
  the equipped item has a skill (+0x5a0). Besides that, only the party init at 0x14012cd00/0x14012cd62 writes it.
- Everything else reads the pair when it runs, so a direct write is safe: the slot icon 0x14020b6b0 (every frame),
  CanCastSkill 0x140182300 (a pure check, also called by the slot function each frame) and the round action. The
  mod writes the same pair (from extra-skill-slots' assignable_skills / resolve) and may play 0x140136c20.
- The slot function 0x14021eae0 (extra-skill-slots' tooltip detour) does not read the wheel.
- The game reads the wheel only through its event loop 0x140071e70: SDL event 0x403 adds to the global 0x14044490c.
  Readers: scroll regions 0x140166480 / 0x1400a53b0 (only while hovered, "scroll_offset_y"), zoom code 0x140116ea0 /
  0x140044580 / 0x140266800, and an input-seen flag in 0x14015dda0. Inferred: nothing in vanilla uses the wheel over
  the portrait skill slot (in-game check).
- So the mod needs no game hook: the wheel event, hud::rect(hud::skill_slot_name(i)) (face_hand_slot_(2i+2)) and the
  pointer position decide. Write the pair on the game thread; SDL_PollEvent is called from the game loop.
- Don't cover the slot with a HUD widget instead: hud_hits rects swallow mouse presses, which would break the left
  click (cast) and right click (picker) on the slot.
- Gate it like extra-skill-slots' keys: can_queue_hero_action 0x140141c50(2), interaction mode 0, hud::state().shown().
  That also keeps cycling out of extra-skill-slots' temporary +0x288 swap during target selection.
- extra-skill-slots' own buttons can take the wheel through the same event (hover rect = the button).

### post-game
- Status (verified, data + code): the endings are encounter script commands `game_end <ending>`
  (def_def_encounter: `tower_explode`, four `torren_*`, `frog_king`), dispatched by the script runner
  0x1400dcbc0 to GameEnd 0x1402586a0: tears down the game (0x140257e90), stores the ending name (0x140440af8),
  switches the menu system (0x140440780) to mode 4 (ending cinematic -> credits), plays `ending_music`. The main
  menu then shows `epilogue_cinematic` as its backdrop for `tower_explode`/`frog_king` (0x14025f460). No save write
  seen in that path (not exhaustively checked). The final fights are in the tower; the world state after the
  ending (tower exploded) is never built.
- Shape: a true post-game is not reachable (no post-ending world, story globals would contradict). Feasible
  substitute: a "pre-ending save": detour GameEnd (or the `game_end` dispatch) to call the game's own save into a
  dedicated slot before the ending runs, so the player can reload at the last moment and keep exploring (if the
  map lets them walk back out). Needs the save-function address (not traced).
- Effort: M for the pre-ending save. Verdict: true post-game not feasible; pre-ending save feasible with
  caveats (needs in-game check that the party can leave the final area, and the save call from that context).

### ranger-hunting
- Status (verified, data): enemies carry `animal = 1` (33 defs: rats, wolves, snakes, spiders, frogs, vultures,
  burrowers, basilisks…) and a `loot = "item_x%chance …"` prop (engine_enemy prop type "loot"; levels can override
  per entity). Food defs exist: `item_food_ham`, `item_food_worm_slice`, `item_food_ration`, etc. The script
  language has `party_has_class` only inside `choice_if` (encounters); enemy scripts have `extend on_kill:` and a
  `drop_loot` command, but no general `if` (only `choice_if`), so a class condition can't be written in data.
- Shape: (a) S, data patch, off by default: append `item_food_ham%N` (setting) to the `loot` of animal enemies
  (affects every party). (b) M, Ranger-only: detour the monster death loot spawn (not traced; reached from the
  `loot` prop) to add a food drop when the party has a living archer (class enum 3) or the killing blow was the
  archer's, `animal` set. Drops are vanilla defs, so saves stay vanilla.
- Verdict: feasible ((a) trivially, (b) after tracing the loot spawn). Open check: per-level `loot` overrides on
  placed animals (patch the def only if the level doesn't override).

### tavern-crow
- Status (verified, data): the crow is not an entity; it's part of the tavern encounter (def_def_encounter,
  `tavern_*` states: picture `scene_tavern`/`scene_tavern2`, sound `play_entity_sound "raven_mock"` on the
  menu state, texts `tavern_visit_first_03`, `tavern_visit_raven_01..03`). States accept conditions
  (`[state x and not is_global_true y]`).
- Shape: data patch of the encounter script string: a new choice in `tavern_questions` ("Silence the bird") ->
  state with new text keys, `set_global_int` a flag (the command the game uses, e.g. `set_global_int we_have_all`), and the `raven_mock` line moved under `and not is_global_true`
  the flag; the pictures still show the bird (no art). A new global in `gvars` is harmless if the mod is off
  (inferred: gvars are name -> value; unknown names just sit there).
- Effort: S (text + one script edit; script patch replaces the whole script string, so it must be re-synced on
  game updates). Verdict: feasible and cheap, low value; the bird stays visible in the picture.
