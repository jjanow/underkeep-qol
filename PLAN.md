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

Sections 0–5, 7 and 8 are all done; all 14 mods of section 6 are released. Latest release **v1.0.20** (2026-12-11) for game
1.0.7 ("Weapon Swap"). The five open section 6 items are released: four are Proton-tested, `melee-accuracy` formulas still
needs its Proton check, and all five need Windows. Section 9 groundwork is done (unreleased, on main): data patches select
list items by a field and can `expect` values, the runtime owns the party-inventory lookup (four mods moved onto it),
and RecalcStats and OnMonsterKilled are shared hook points (PaySkillCost, the melee attack and the skill slot are
deferred: backlog.md section 9). Not tested in game yet, including the four mods moved onto the inventory lookup.

## Next, in order

1. Section 9 balance mods (backlog.md section 9; user 2026-12-11: one mod per change, off by default, build now). Data-patch
   mods first (`provoking-shout`, `divine-guard`, `invisibility-cooldown`, `quickshot`, `ranger-unarmed`,
   `stillstrike`, `alchemy-recipes`, `spell-impact`, `scarlet-shackles`; skills by name + `expect`), then the
   detour ones (`feel-the-flow`, `dex-crit`, `riposte`, `flame-of-conviction`, `blood-lance`). Scope of each
   was decided 2026-12-11 (line under each item). Before a release: the groundwork's in-game checks (done.md section 9).
2. Section 10 players' feature requests (backlog.md section 10): scope decided per item 2026-12-11; `new-races`,
   `new-classes` and `tavern-crow` dropped (done.md section 10). Large ones: `stat-allocation` point-buy overlay,
   `custom-portraits` texture loading. Map editor: sister repo `jjanow/underkeep-map-editor`.
3. Game 1.0.7 in-game checks not done yet (Proton): a Blood Mage cast, an item on cooldown, `learned-recipes`,
   `shop-sort`, a melee attack by heroes 2-4, the section 9 groundwork (`grep -n '\[ \] In game 1.0.7' docs/plan/*.md`).
4. `melee-accuracy` formulas: Proton check of `ranged_mirror` and a broken custom formula; Windows.
5. `party-numbers`: Windows.
6. `enemy-health`: Windows.
7. `hidden-stats`: Windows; Spell Mana Cost with Archmage items in game.
8. `item-cooldowns`: Windows.

Open sub-checks inside done items (item-highlight in-game objects, melee-accuracy, learned-recipes, shop-sort; mostly
Windows): `grep -n '\[ \]' docs/plan/done.md`.

## Parked branches

None.

## Open questions for the user

None.

## Last session

2026-12-11 (latest): walk-through of every open section 9 and 10 decision with the user; each answer is recorded under its
item in backlog.md ("User's decision (2026-12-11, walk-through)"). Dropped: `new-races`, `new-classes`,
`tavern-crow`. Notable scope: `blood-lance` gets area damage, a Bloodfall bone cost and a true line pierce;
`stat-allocation` and `custom-portraits` both parts now; `race-traits` all traits; `forgetfulness-potion` accepts
the extras. Older sessions: [docs/plan/sessions.md](docs/plan/sessions.md).
