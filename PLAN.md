# PLAN — underkeep-qol (index)

What needs to be done next, in order. The design is in [README.md](README.md).
Check items off as they land; add findings under the item they belong to.

**This file is the short index: keep it under ~5 KB.** The items themselves, with findings, addresses and test
evidence, live in `docs/plan/`; read those only when the work needs them.

| File | What's in it | When to read it |
| --- | --- | --- |
| [docs/plan/backlog.md](docs/plan/backlog.md) | the open §6 items in full (`melee-accuracy` formulas, `party-numbers`, `enemy-health`, `hidden-stats`, `item-cooldowns`) §9 balance mods and §10 players' feature requests | before working on one |
| [docs/plan/done.md](docs/plan/done.md) | §0–§8: everything checked off, with findings, patterns and test evidence | when a section or mod comes up (grep the mod name) |
| [docs/plan/research.md](docs/plan/research.md) | §9 and §10 checked against game 1.0.7 (2026-12-11): addresses, data fields, shapes, in-game checks per item | before building a §9 or §10 mod (grep the name) |
| [docs/plan/sessions.md](docs/plan/sessions.md) | older "Last session" entries | rarely |

Sections and item names never change: "PLAN §4" in code comments and docs means §4 in done.md (open §6 items are in
backlog.md). A finished item moves from backlog.md to done.md under its section. Decisions are recorded inline
under the item they concern ("decided 2026-11-14", "the user's decision"); there is no separate decisions file.

**Repo:** public (`jjanow/underkeep-qol`, MIT), so everything here is public too. Targets: Windows, Linux/Proton
(Steam); Steam Deck and macOS (Wine bottle) left to user reports. Only the current Steam build (1.0.7) is supported.

## Where we are

All of §0–§5, §7 and §8 are done; all 14 mods of §6 are released. Latest release **v1.0.20** (2026-12-11) for game
1.0.7 ("Weapon Swap"). The five open §6 items are released: four are Proton-tested, `melee-accuracy` formulas still
needs its Proton check, and all five need Windows. §9 groundwork is done (unreleased, on main): data patches select
list items by a field and can `expect` values, the runtime owns the party-inventory lookup (four mods moved onto it),
and RecalcStats and OnMonsterKilled are shared hook points (PaySkillCost, the melee attack and the skill slot are
deferred: backlog.md §9). Not tested in game yet, including the four mods moved onto the inventory lookup.

## Next, in order

1. §9 balance mods (backlog.md §9; user 2026-12-11: one mod per change, off by default, build now). Data-patch
   mods first (`provoking-shout`, `divine-guard`, `invisibility-cooldown`, `quickshot`, `ranger-unarmed`,
   `stillstrike`, `alchemy-recipes`; skills by name + `expect`), then the detour ones (`feel-the-flow` and
   `dex-crit` use the shared points). Before a release: the groundwork's in-game checks (done.md §9).
2. §10 players' feature requests (backlog.md §10): all in the plan, checked against 1.0.7; the user peels out
   what won't work or isn't worth it. Not feasible as asked: new races and new classes (compiled into the game),
   a true post-game. Save research done (done.md §10). Map editor: sister repo `jjanow/underkeep-map-editor`.
3. Game 1.0.7 in-game checks not done yet (Proton): a Blood Mage cast, an item on cooldown, `learned-recipes`,
   `shop-sort`, a melee attack by heroes 2-4, the §9 groundwork (`grep -n '\[ \] In game 1.0.7' docs/plan/*.md`).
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

- §9/§10: which items to peel out (all are in the plan; verdicts in backlog.md).
- `forgetfulness-potion`: saves that already opened the Tower chest get two extra potions: accept, add code to skip
  them, or "enable on early runs". (Soulforge level decided: Outer Halls.)
- `ranged-balance`: commit a table of the pre-1.0.7 enemy ranged resists (game numbers) for the exact mode? (The
  user asked for a fuller explanation first, 2026-12-11.)

## Last session

2026-12-11 (latest): §9 groundwork built: `[key=value]` selectors and an `expect` op in data patches (checked on the
game's skill file), the party inventory in the runtime (inventory-sort, weapon-swap, item-cooldowns, bloodmage-cost
moved onto it), shared hook points RecalcStats and OnMonsterKilled (a chain of mod callbacks; live test under Wine).
User's answers: Feel the Flow gets all three options as a setting; skill-cycle on the mouse wheel, right-click
unchanged; Soulforge level left to us (Outer Halls). Older sessions: [docs/plan/sessions.md](docs/plan/sessions.md).
