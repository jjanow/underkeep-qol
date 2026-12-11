# PLAN — underkeep-qol (index)

What needs to be done next, in order. The design is in [README.md](README.md).
Check items off as they land; add findings under the item they belong to.

**This file is the short index: keep it under ~5 KB.** The items themselves, with findings, addresses and test
evidence, live in `docs/plan/`; read those only when the work needs them.

| File | What's in it | When to read it |
| --- | --- | --- |
| [docs/plan/backlog.md](docs/plan/backlog.md) | the open §6 items in full (`melee-accuracy` formulas, `party-numbers`, `enemy-health`, `hidden-stats`, `item-cooldowns`) | before working on one |
| [docs/plan/done.md](docs/plan/done.md) | §0–§8: everything checked off, with findings, patterns and test evidence | when a section or mod comes up (grep the mod name) |
| [docs/plan/sessions.md](docs/plan/sessions.md) | older "Last session" entries | rarely |

Sections and item names never change: "PLAN §4" in code comments and docs means §4 in done.md (open §6 items are in
backlog.md). A finished item moves from backlog.md to done.md under its section. Decisions are recorded inline
under the item they concern ("decided 2026-11-14", "the user's decision"); there is no separate decisions file.

**Repo:** public (`jjanow/underkeep-qol`, MIT), so everything here is public too. Targets: Windows, Linux/Proton
(Steam); Steam Deck and macOS (Wine bottle) left to user reports. Only the current Steam build (1.0.7) is supported.

## Where we are

All of §0–§5, §7 and §8 are done; all 14 mods of §6 are released. Latest release **v1.0.20** (2026-12-11) for game
1.0.7 ("Weapon Swap"): every mod's patterns updated, the core hero size fixed (0x2b8 -> 0x2d0), `weapon-swap` retired
(it only returns old slot II weapons to the party inventory; the game has weapon sets now). The five open §6 items are
released: four are Proton-tested, `melee-accuracy` formulas still needs its Proton check, and all five need Windows.

## Next, in order

1. Game 1.0.7 in-game checks not done yet (Proton): a Blood Mage cast, an item on cooldown, `learned-recipes`,
   `shop-sort`, a melee attack by heroes 2-4 (`grep -n '\[ \] In game 1.0.7' docs/plan/*.md`).
2. `melee-accuracy` formulas: Proton check of `ranged_mirror` and a broken custom formula; Windows.
3. `party-numbers`: Windows.
4. `enemy-health`: Windows.
5. `hidden-stats`: Windows; Spell Mana Cost with Archmage items in game.
6. `item-cooldowns`: Windows.

Open sub-checks inside done items (item-highlight in-game objects, melee-accuracy, learned-recipes, shop-sort; mostly
Windows): `grep -n '\[ \]' docs/plan/done.md`.

## Parked branches

None.

## Open questions for the user

None.

## Last session

2026-12-11: game 1.0.7 ("Weapon Swap") broke nine mods. Four parallel lanes fixed the patterns and struct offsets
(hero 0x2d0, item and status entries 0x2d0), retired `weapon-swap` to a handover of slot II weapons, and a fifth lane
updated the Steam guide to v27 (published). Proton test of the local build; v1.0.20 released. Details: the 1.0.7 line
in done.md §2. Older sessions: [docs/plan/sessions.md](docs/plan/sessions.md).
