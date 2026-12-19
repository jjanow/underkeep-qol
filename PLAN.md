# PLAN — underkeep-qol (index)

What needs to be done next, in order. The design is in [README.md](README.md).
Check items off as they land; add findings under the item they belong to.

**This file is the short index: keep it under ~5 KB.** The items themselves, with findings, addresses and test
evidence, live in `docs/plan/`; read those only when the work needs them.

| File | What's in it | When to read it |
| --- | --- | --- |
| [docs/plan/backlog.md](docs/plan/backlog.md) | open items (none in 6, 9 and 10) and the content requests out of reach | when a new item is added |
| [docs/plan/done.md](docs/plan/done.md) | sections 0–8: everything checked off, with findings, patterns and test evidence | when a section or mod comes up (grep the mod name) |
| [docs/plan/research.md](docs/plan/research.md) | sections 9 and 10 checked against game 1.0.7 (2026-12-11): addresses, data fields, shapes, in-game checks per item | before building a section 9 or 10 mod (grep the name) |
| [docs/plan/sessions.md](docs/plan/sessions.md) | older "Last session" entries | rarely |

Sections and item names never change: "PLAN section 4" in code comments and docs means section 4 in done.md (open section 6 items are in
backlog.md). A finished item moves from backlog.md to done.md under its section. Decisions are recorded inline
under the item they concern ("decided 2026-11-14", "the user's decision"); there is no separate decisions file.

**Repo:** public (`jjanow/underkeep-qol`, MIT), so everything here is public too. Targets: Windows, Linux/Proton
(Steam); Steam Deck and macOS (Wine bottle) left to user reports. Only the current Steam build (1.0.8) is supported.

## Where we are

Sections 0–10 are done. Latest release **v1.1.2** (2026-12-12: `minimap-notes`, the forest boulder fix; v1.1.1 runs next to Awakened Evil; v1.1.0 before it) for game 1.0.7: 12 new mods from players' requests
(`bone-count`, `skill-cycle`, `no-starting-skill`, `stat-total`, `stat-allocation`, `custom-portraits`,
`pre-ending-save` on by default; `new-equipment`, `ranged-balance`, `race-traits`, `ranger-hunting`,
`forgetfulness-potion` off), the 14 section 9 balance mods (off by default) and new features in `enemy-health`,
`hidden-stats`, `inventory-sort`, `extra-skill-slots`, `melee-accuracy`, `feel-the-flow` and `bloodmage-cost`.
Testing is Proton only (no Windows machine; the user's decision 2026-12-12).

**Game 1.0.8 (2026-12-17)** broke dex-crit, ranged-balance, stat-allocation and race-traits' Stonebound
(`Hero::RecalcStats` changed); fixed on main, not released. Details: done.md section 2, "1.0.8".

## Next, in order

0. Game 1.0.8: the in-game check (done.md section 2, "1.0.8"), then a release (v1.1.3) with notes and the
   pinned game-update issue per CONTRIBUTING, if the user wants them.
1. Tell fuzzlecutter (Discord) that `minimap-notes` is out in v1.1.2.
2. Optional Proton spot checks, still unchecked: an `item-highlight` lever and a village barrel, the
   `learned-recipes` mark during a shop buy or sell (`grep -n '\[ \]' docs/plan/done.md`).
3. Possible follow-ups: `custom-portraits` picker for an existing hero in the F10 menu (code in d292b77; the menu
   wouldn't scroll to it in tests); pad focus for `stat-allocation`'s buttons; `bloodmage-cost` `red_mask` row in
   `hidden-stats`. The next game update: pattern triage per CONTRIBUTING (old exe: `uk6`).

## Parked branches

None.

## Open questions for the user

None.

## Last session

2026-12-12 (late): released **v1.1.2** (`minimap-notes`, the `item-highlight` forest boulder fix), release notes
written by hand. Before it (evening): `minimap-notes` built and tested in game, Proton spot checks, the boulder fix
(details in sessions.md). Older sessions: [docs/plan/sessions.md](docs/plan/sessions.md).
