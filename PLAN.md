# PLAN — underkeep-qol (index)

What needs to be done next, in order. The design is in [README.md](README.md).
Check items off as they land; add findings under the item they belong to.

**This file is the short index: keep it under ~5 KB.** The items themselves, with findings, addresses and test
evidence, live in `docs/plan/`; read those only when the work needs them.

| File | What's in it | When to read it |
| --- | --- | --- |
| [docs/plan/backlog.md](docs/plan/backlog.md) | open items (none open in sections 6, 9 and 10 since 2026-12-12) and the content requests out of reach | when a new item is added |
| [docs/plan/done.md](docs/plan/done.md) | sections 0–8: everything checked off, with findings, patterns and test evidence | when a section or mod comes up (grep the mod name) |
| [docs/plan/research.md](docs/plan/research.md) | sections 9 and 10 checked against game 1.0.7 (2026-12-11): addresses, data fields, shapes, in-game checks per item | before building a section 9 or 10 mod (grep the name) |
| [docs/plan/sessions.md](docs/plan/sessions.md) | older "Last session" entries | rarely |

Sections and item names never change: "PLAN section 4" in code comments and docs means section 4 in done.md (open section 6 items are in
backlog.md). A finished item moves from backlog.md to done.md under its section. Decisions are recorded inline
under the item they concern ("decided 2026-11-14", "the user's decision"); there is no separate decisions file.

**Repo:** public (`jjanow/underkeep-qol`, MIT), so everything here is public too. Targets: Windows, Linux/Proton
(Steam); Steam Deck and macOS (Wine bottle) left to user reports. Only the current Steam build (1.0.7) is supported.

## Where we are

Sections 0–10 are done. Latest release **v1.1.1** (2026-12-12, runs next to Awakened Evil; v1.1.0 before it) for game 1.0.7: 12 new mods from players' requests
(`bone-count`, `skill-cycle`, `no-starting-skill`, `stat-total`, `stat-allocation`, `custom-portraits`,
`pre-ending-save` on by default; `new-equipment`, `ranged-balance`, `race-traits`, `ranger-hunting`,
`forgetfulness-potion` off), the 14 section 9 balance mods (off by default) and new features in `enemy-health`,
`hidden-stats`, `inventory-sort`, `extra-skill-slots`, `melee-accuracy`, `feel-the-flow` and `bloodmage-cost`.
Testing is Proton only (no Windows machine; the user's decision 2026-12-12).

## Next, in order

1. Watch for player reports on v1.1.x (Steam threads, GitHub issues), above all `new-equipment` saves,
   `custom-portraits` pictures and running next to Awakened Evil; a reply from its author (Krugmods, messaged on
   Nexus 2026-12-12: do AE's checks run again later, could they follow a jump already at a head).
2. Optional Proton spot checks (`grep -n '\[ \]' docs/plan/done.md`): `item-highlight` lever or wall button,
   forest boulder, tree hole, village barrels, non-switchable brazier, the mid-session fallback look;
   `learned-recipes` mark on a moving item.
3. Possible follow-ups: `custom-portraits` picker for an existing hero in the F10 menu (code in d292b77; the menu
   wouldn't scroll to it in tests); pad focus for `stat-allocation`'s buttons; `bloodmage-cost` `red_mask` row in
   `hidden-stats`. The next game update: pattern triage per CONTRIBUTING.

## Parked branches

None.

## Open questions for the user

None.

## Last session

2026-12-12 (morning): v1.1.1 for a player report (Discord, screenshot): Awakened Evil (Nexus mod 18, a plugin
of the Underkeep Mod Framework) turned off its save check ("Game_LoadFromSlot head not found") next to us. Its
plugin searches memory for ~70 function heads and their calls when the framework loads it, after our hooks used to
go in; ours also broke its enchanting (`itemmap`'s GetDef), casting enchantments and Storage. Moving the load hook
to its call sites alone wasn't enough (AE checks the calls too). Fix: hooks installed at the game's first winmm
call, patterns resolved on the exe file. Tested in game with AE installed (then removed, game folder verified
against a hash manifest); details in done.md section 2 (save hooks). AE's files and the player's logs are in the
untracked `3rdparty/` (local exclude). The user messaged Krugmods on Nexus; decided: no Mod Framework plugin build of
our runtime (players who want it get it from GitHub like everyone else).
Older sessions: [docs/plan/sessions.md](docs/plan/sessions.md).
