# PLAN — underkeep-qol (index)

What needs to be done next, in order. The design is in [README.md](README.md).
Check items off as they land; add findings under the item they belong to.

**This file is the short index: keep it under ~5 KB.** The items themselves, with findings, addresses and test
evidence, live in `docs/plan/`; read those only when the work needs them.

| File | What's in it | When to read it |
| --- | --- | --- |
| [docs/plan/backlog.md](docs/plan/backlog.md) | the open section 6 items in full (`melee-accuracy` formulas, `party-numbers`, `enemy-health`, `hidden-stats`, `item-cooldowns`) section 9 balance mods and section 10 players' feature requests | before working on one |
| [docs/plan/done.md](docs/plan/done.md) | sections 0–8: everything checked off, with findings, patterns and test evidence | when a section or mod comes up (grep the mod name) |
| [docs/plan/research.md](docs/plan/research.md) | sections 9 and 10 checked against game 1.0.7 (2026-12-11): addresses, data fields, shapes, in-game checks per item | before building a section 9 or 10 mod (grep the name) |
| [docs/plan/sessions.md](docs/plan/sessions.md) | older "Last session" entries | rarely |

Sections and item names never change: "PLAN section 4" in code comments and docs means section 4 in done.md (open section 6 items are in
backlog.md). A finished item moves from backlog.md to done.md under its section. Decisions are recorded inline
under the item they concern ("decided 2026-11-14", "the user's decision"); there is no separate decisions file.

**Repo:** public (`jjanow/underkeep-qol`, MIT), so everything here is public too. Targets: Windows, Linux/Proton
(Steam); Steam Deck and macOS (Wine bottle) left to user reports. Only the current Steam build (1.0.7) is supported.

## Where we are

Sections 0–5, 7 and 8 are done; all 14 mods of section 6 are released. Latest release **v1.0.20** (2026-12-11) for
game 1.0.7 ("Weapon Swap"). The five open section 6 items are released: four are Proton-tested, `melee-accuracy`
formulas still needs its Proton check, and all five need Windows. **Section 9: 14 balance mods built and
Proton-tested on main, unreleased** (done.md section 9): nine data mods (`provoking-shout`, `divine-guard`,
`invisibility-cooldown`, `quickshot`, `ranger-unarmed`, `stillstrike`, `alchemy-recipes`, `spell-impact`,
`scarlet-shackles`) and five hook mods (`feel-the-flow`, `dex-crit`, `riposte`, `flame-of-conviction`, `blood-lance`;
Bloodfall bones in `bloodmage-cost`), all off by default. Six section 9 items stay open (backlog.md).

## Next, in order

1. Open in-game checks of the new section 9 mods (`grep -n '\[ \] In game 1.0.7' docs/plan/done.md`): Riposte counter
   on a dodge, Blood Lance area and pierce on a group, Provoking Shout immunity in combat (non-slugman Warrior),
   Flame at 5 Zeal, feel-the-flow `mana_on_hit` / `spell_cost`, 2-round paralyzes. Then a release (user decides).
2. Rest of section 9 (backlog.md): ranged QoL display, `ranged-balance`, `forgetfulness-potion`, protection text,
   `no-starting-skill`, `bone-count`. Possible follow-up: CanCastSkill as a shared point (feel-the-flow spell_cost
   still needs the full mana to start a cast).
3. Section 10 players' feature requests (backlog.md section 10): scope decided per item 2026-12-11; `new-races`,
   `new-classes` and `tavern-crow` dropped (done.md section 10). Large ones: `stat-allocation` point-buy overlay,
   `custom-portraits` texture loading. Map editor: sister repo `jjanow/underkeep-map-editor`.
4. Game 1.0.7 in-game checks not done yet (Proton): `learned-recipes`, `shop-sort` (both need the shop recipe), an
   item on cooldown, rest of `inventory-sort` and `melee-accuracy`, a MonsterKilled from a spell kill
   (`grep -n '\[ \] In game 1.0.7' docs/plan/*.md`).
5. `melee-accuracy` formulas: Proton check of `ranged_mirror` and a broken custom formula; Windows.
6. Windows: `party-numbers`, `enemy-health`, `hidden-stats` (plus Spell Mana Cost with Archmage items in game),
   `item-cooldowns`.

Open sub-checks inside done items (item-highlight in-game objects, melee-accuracy, learned-recipes, shop-sort; mostly
Windows): `grep -n '\[ \]' docs/plan/done.md`.

## Parked branches

None.

## Open questions for the user

None.

## Last session

2026-12-11 (latest): built all 14 section 9 balance mods. Groundwork first on main: patches built from settings
(`Mod::settings_patches`, `runtime::patchtext`), a `replace` patch op (no game strings copied), the formula module in
the runtime (`floor`, per-level lists). Nine data mods on main, five hook mods in four parallel lanes (new shared points
RangedAttack and AttackResult). One Proton pass: everything loads, every patch applies, no bugs; four checks not
reached (PLAN "Next" 1). Corrections in research.md: 0x1401328d0 is the melee driver; casting Riposte does pierce.
Older sessions: [docs/plan/sessions.md](docs/plan/sessions.md).
