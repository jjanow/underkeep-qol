# PLAN — underkeep-qol (index)

What needs to be done next, in order. The design is in [README.md](README.md).
Check items off as they land; add findings under the item they belong to.

**This file is the short index: keep it under ~5 KB.** The items themselves, with findings, addresses and test
evidence, live in `docs/plan/`; read those only when the work needs them.

| File | What's in it | When to read it |
| --- | --- | --- |
| [docs/plan/backlog.md](docs/plan/backlog.md) | the open §6 items in full (`melee-accuracy` formulas, `party-numbers`, `enemy-health`, `hidden-stats`, `item-cooldowns`) §9 balance mods and §10 players' feature requests | before working on one |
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

1. §9 balance mods from a Steam post (backlog.md §9; user 2026-12-11: one mod per change, off by default, build
   now; ranged gets real numbers plus a flexible `ranged-balance` mod; Feel the Flow option after RE; plus the
   author's earlier post: DEX crit, Ranger and Blood Mage skills, bone count in the HUD, no forced starting skill;
   written for game 1.0.5, so check each against 1.0.7 first).
2. §10 players' feature requests from the devs' "Over a Month" post (backlog.md §10, all added 2026-12-11, none
   decided): go through them with the user and pick; top candidates `stat-allocation`, `skill-cycle`,
   `inventory-sort` pinned items; the save research item decides new equipment, races and classes. Map editor:
   sister repo `jjanow/underkeep-map-editor`.
3. Game 1.0.7 in-game checks not done yet (Proton): a Blood Mage cast, an item on cooldown, `learned-recipes`,
   `shop-sort`, a melee attack by heroes 2-4 (`grep -n '\[ \] In game 1.0.7' docs/plan/*.md`).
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

- §10: which feature requests to build (sort them together).
- §9 `forgetfulness-potion`: does the Tower copy stay as well as the new Soulforge and Furnace copies?

## Last session

2026-12-11 (latest): the players' feature-request comments on the developers' "Over a Month in Underkeep!" post
went into backlog §10 (none decided yet). Equipment, races and classes count as moddable, behind a save research
item. A map editor was started as the sister repo `jjanow/underkeep-map-editor` (level reader, `ukmap` CLI; all 41
levels round-trip byte-identical); custom levels are meant to load through this runtime.
Older sessions: [docs/plan/sessions.md](docs/plan/sessions.md).
