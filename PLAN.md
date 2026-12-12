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
game 1.0.7 ("Weapon Swap"). The five open section 6 items are released and Proton-tested; all five need Windows.
**Section 9: 14 balance mods built and Proton-tested on main, unreleased** (done.md section 9), all off by default;
every in-game check passed. Also unreleased: an `inventory-sort` fix (sort on every character sheet tab in
1.0.7). Six section 9 items stay open (backlog.md). All Proton leftovers are closed; only Windows checks remain
open from testing. **No more releases until all remaining work and requests are done** (the user's decision,
2026-12-12).

## Next, in order

1. Rest of section 9 (backlog.md): ranged QoL display, `ranged-balance`, `forgetfulness-potion`, protection text,
   `no-starting-skill`, `bone-count`. Possible follow-ups: CanCastSkill as a shared point (feel-the-flow
   spell_cost still needs the full mana to start a cast); Bloodfall's tooltip still says 1 bone with
   `bloodfall_bones` > 1.
2. Section 10 players' feature requests (backlog.md section 10): scope decided per item 2026-12-11; `new-races`,
   `new-classes` and `tavern-crow` dropped (done.md section 10). Large ones: `stat-allocation` point-buy overlay,
   `custom-portraits` texture loading. Map editor: sister repo `jjanow/underkeep-map-editor`.
3. Windows checks, run by the user (no Windows machine here): the list is
   [docs/plan/windows-checks.md](docs/plan/windows-checks.md) (`melee-accuracy`, `party-numbers`, `enemy-health`,
   `hidden-stats`, `item-cooldowns`, `item-highlight`, `learned-recipes`, `shop-sort`).
4. Optional Proton spot checks (need a particular place in the game): `item-highlight` chests, levers, keyholes,
   scenery and braziers; `learned-recipes` English fallback (`grep -n '\[ \]' docs/plan/done.md`).
5. One release when all of the above is done (user decides; release notes by hand).

## Parked branches

None.

## Open questions for the user

None.

## Last session

2026-12-12 (later): PLAN items 4 and 5. One Proton launch on main 50cbcbf, saves edited before launch. Walls stop
Blood Lance's pierce (the vulture behind a tree wall within reach was untouched, the one in front of it hit).
A class skill (Void Mend) cast from an extra slot of a hero in party slot 2, with the game's target prompt.
Merging split stacks closed as not reachable in 1.0.7 (the game always merges). Windows can't be tested here:
the user's checklist is docs/plan/windows-checks.md. The user's decision: no releases until all work is done.
Older sessions: [docs/plan/sessions.md](docs/plan/sessions.md).
