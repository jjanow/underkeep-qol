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
every in-game check passed except one sub-check (walls stopping Blood Lance's pierce). Also unreleased: an
`inventory-sort` fix (sort on every character sheet tab in 1.0.7). Six section 9 items stay open (backlog.md).

## Next, in order

1. A release of the section 9 mods and the `inventory-sort` fix (user decides). Known: Bloodfall's tooltip still
   says 1 bone with `bloodfall_bones` > 1.
2. Rest of section 9 (backlog.md): ranged QoL display, `ranged-balance`, `forgetfulness-potion`, protection text,
   `no-starting-skill`, `bone-count`. Possible follow-ups: CanCastSkill as a shared point (feel-the-flow
   spell_cost still needs the full mana to start a cast); Bloodfall's tooltip bone count.
3. Section 10 players' feature requests (backlog.md section 10): scope decided per item 2026-12-11; `new-races`,
   `new-classes` and `tavern-crow` dropped (done.md section 10). Large ones: `stat-allocation` point-buy overlay,
   `custom-portraits` texture loading. Map editor: sister repo `jjanow/underkeep-map-editor`.
4. Small Proton leftovers (`grep -n '\[ \]' docs/plan/done.md`): walls stop Blood Lance's pierce; `inventory-sort`
   merging split stacks (no way to split a stack found in 1.0.7); a successful class-skill cast from an extra slot.
5. Windows: `melee-accuracy` formulas, `party-numbers`, `enemy-health`, `hidden-stats`, `item-cooldowns`, and the
   open Windows sub-checks in done.md (item-highlight in-game objects and others).

## Parked branches

None.

## Open questions for the user

None.

## Last session

2026-12-12: PLAN "Next" items 1, 4 and 5 (in-game checks) done in two lanes sharing the game by a lock, four
Proton launches. Combat lane: all six section 9 combat checks pass (crit immunity under the Shout, Riposte on a
dodge, Flame at 5 Zeal, feel-the-flow hit and cost modes, 2-round paralyzes, Blood Lance area and pierce), plus
`ranged_mirror`, Righteous Strike, the formula-error toast, the bonus restore and a Fireball kill through
MonsterKilled. Shop lane: `learned-recipes`, `shop-sort`, `item-cooldowns`, `hidden-stats`, extra skill slots pass;
one `inventory-sort` bug fixed (1.0.7 sheet tabs are HUD modes 7–9). No other mod bugs.
Older sessions: [docs/plan/sessions.md](docs/plan/sessions.md).
