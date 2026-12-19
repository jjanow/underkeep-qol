# Sessions (older log)

Newest first. The latest session is in PLAN.md's "Last session".

- 2026-12-12 (late): released **v1.1.2** (`minimap-notes`, the `item-highlight` forest boulder fix), release notes
  written by hand.
- 2026-12-12 (evening): built `minimap-notes` (call-site hooks in the minimap draw; flags tested in game under
  Proton; done.md section 6, not released). Proton spot checks for `item-highlight` (button, tree hole, barrel,
  non-switchable brazier, mid-session fallback) and `learned-recipes` passed (done.md section 4). The forest boulder
  that "kept glowing" still held a ring; it now stops glowing once the ring is taken (`SPENT_BY_GLOBAL`, encounter
  global read through DefTable_GetInt; tested in game). Report watching dropped from the plan (the user gets issue
  and PR emails).
- 2026-12-12 (afternoon): planning only, no code. Added `minimap-notes` (backlog.md section 6, fuzzlecutter on
  Discord): the flag of the player's map notes on the minimap, by hooking the game's minimap draw (the user's choice
  over drawing it in our HUD layer); a first look found `PlayerMapNote`, `minimap_rect`/`minimap_tile_size` and the
  minimap sprites, the draw routine is still to find. Krugmods (Awakened Evil) replied: AE checks everything once
  at startup, our v1.1.1 order is fine; their patch list checked against all our patterns, no overlap, nothing to
  change (done.md section 2, save hooks). They offered pre-release AE builds for compatibility checks.
- 2026-12-12 (morning): v1.1.1 for a player report (Discord, screenshot): Awakened Evil (Nexus mod 18, a plugin of the
  Underkeep Mod Framework) turned off its save check ("Game_LoadFromSlot head not found") next to us. Its plugin
  searches memory for ~70 function heads and their calls when the framework loads it, after our hooks used to go in;
  ours also broke its enchanting (`itemmap`'s GetDef), casting enchantments and Storage. Moving the load hook to its
  call sites alone wasn't enough (AE checks the calls too). Fix: hooks installed at the game's first winmm call,
  patterns resolved on the exe file. Tested in game with AE installed (then removed, game folder verified against a
  hash manifest); details in done.md section 2 (save hooks). AE's files and the player's logs are in the untracked
  `3rdparty/` (local exclude). The user messaged Krugmods on Nexus; decided: no Mod Framework plugin build of our
  runtime (players who want it get it from GitHub like everyone else).
- 2026-12-12 (night run, user asleep; release approved in advance if no problems or questions): everything left done in
  seven parallel lanes sharing the game by a lock (display, ranged, combat-data, levels, creation, portraits, input),
  each built, unit-tested and seen in game under Proton, merged one by one with full checks; a docs pass folded the lane
  notes into done.md, README and CONTRIBUTING. Coordinator decisions: `pre-ending-save` also keeps a point-of-no-return
  copy ("Before the Tower"); `enemy-health` shows the ranged resistance `ranged-balance` applies; `custom-portraits`
  part (a) dropped (vanilla 1.0.7 already lets any race take any face, proven in game). Final smoke test of merged main
  passed (defaults and the combination run). v1.1.0 released.
- 2026-12-12 (docs only): Windows testing dropped from the plan. The user has had no Windows machine for over a
  year; Wine/Proton stands in for Windows (the user's decision). `windows-checks.md` deleted, every `[ ] Windows.`
  line removed; `melee-accuracy` formulas, `party-numbers`, `enemy-health` and `item-cooldowns` (open only for
  Windows) moved to done.md section 6. The 2026-11-14 "user's Windows tests" in done.md were false: a correction
  heads done.md section 1, and the README now says Proton-tested only.
- 2026-12-12 (later): PLAN items 4 and 5. One Proton launch on main 50cbcbf, saves edited before launch. Walls stop
  Blood Lance's pierce (the vulture behind a tree wall within reach was untouched, the one in front of it hit).
  A class skill (Void Mend) cast from an extra slot of a hero in party slot 2, with the game's target prompt.
  Merging split stacks closed as not reachable in 1.0.7 (the game always merges). The user's decision: no
  releases until all work is done.
- 2026-12-12 (in-game checks): PLAN "Next" items 1, 4 and 5 (in-game checks) done in two lanes sharing the game by a
  lock, four Proton launches. Combat lane: all six section 9 combat checks pass (crit immunity under the Shout, Riposte
  on a dodge, Flame at 5 Zeal, feel-the-flow hit and cost modes, 2-round paralyzes, Blood Lance area and pierce), plus
  `ranged_mirror`, Righteous Strike, the formula-error toast, the bonus restore and a Fireball kill through
  MonsterKilled. Shop lane: `learned-recipes`, `shop-sort`, `item-cooldowns`, `hidden-stats`, extra skill slots pass;
  one `inventory-sort` bug fixed (1.0.7 sheet tabs are HUD modes 7-9). No other mod bugs.
- 2026-12-11 (section 9 build): built all 14 section 9 balance mods. Groundwork first on main: patches built from settings
  (`Mod::settings_patches`, `runtime::patchtext`), a `replace` patch op (no game strings copied), the formula module in
  the runtime (`floor`, per-level lists). Nine data mods on main, five hook mods in four parallel lanes (new shared points
  RangedAttack and AttackResult). One Proton pass: everything loads, every patch applies, no bugs; four checks not
  reached (PLAN "Next" 1). Corrections in research.md: 0x1401328d0 is the melee driver; casting Riposte does pierce.
- 2026-12-11 (groundwork finished): all section 9 groundwork finished and tested in game in parallel lanes:
  PaySkillCost and melee attack shared points (eight arguments), the debug probe, mouse-wheel events; RE showed the
  skill slot and the sort comparator need no shared point. Two Proton passes all green. The section sign is gone from
  every doc and comment (global rule now).
- 2026-12-11 (walk-through): walk-through of every open section 9 and 10 decision with the user; each answer is
  recorded under its item in backlog.md ("User's decision (2026-12-11, walk-through)"). Dropped: `new-races`,
  `new-classes`, `tavern-crow`. Notable scope: `blood-lance` gets area damage, a Bloodfall bone cost and a true line
  pierce; `stat-allocation` and `custom-portraits` both parts now; `race-traits` all traits; `forgetfulness-potion`
  accepts the extras.
- 2026-12-11 (latest before the walk-through): section 9 groundwork built: `[key=value]` selectors and an `expect` op in
  data patches (checked on the game's skill file), the party inventory in the runtime (inventory-sort, weapon-swap,
  item-cooldowns, bloodmage-cost moved onto it), shared hook points RecalcStats and OnMonsterKilled (a chain of mod
  callbacks; live test under Wine). User's answers: Feel the Flow gets all three options as a setting; skill-cycle on
  the mouse wheel, right-click unchanged; Soulforge level left to us (Outer Halls).
- 2026-12-11 (night): the Tower potion goes (user). Four research lanes checked every sections 9 and 10 item against game
  1.0.7 (static analysis; nothing in game yet): verdicts under each backlog item, details in docs/plan/research.md.
  The save research is done (saves name everything by string; an unknown entity in a saved level is a fatal load
  error), races and classes turned out to be compiled in, and a groundwork item (shared hooks, skill-by-name patch
  op) leads section 9. All requests stay in the plan for the user to peel out.
- 2026-12-11 (evening): the players' feature-request comments on the developers' "Over a Month in Underkeep!" post
  went into backlog section 10 (none decided yet). Equipment, races and classes count as moddable, behind a save research
  item. A map editor was started as the sister repo `jjanow/underkeep-map-editor` (level reader, `ukmap` CLI; all 41
  levels round-trip byte-identical); custom levels are meant to load through this runtime.
- 2026-12-11 (later): a Steam post on game balance (ConsideredHamster) went into the backlog as section 9: one mod per
  change, off by default, build now; ranged gets real numbers plus a flexible `ranged-balance` mod; Feel the Flow's
  option after RE. Then the author's earlier post went in too, and the Forgetfulness potion is doubled (Soulforge
  and The Furnace). Open: Riposte's accuracy bonus (after RE).
- 2026-12-11: game 1.0.7 ("Weapon Swap") broke nine mods. Four parallel lanes fixed the patterns and struct offsets
  (hero 0x2d0, item and status entries 0x2d0), retired `weapon-swap` to a handover of slot II weapons, and a fifth
  lane updated the Steam guide to v27 (published). Proton test of the local build; v1.0.20 released. Details: the
  1.0.7 line in done.md section 2.
- 2026-11-25: v1.0.19, item-highlight colors per group (a player's report), apple trees, campfires, dug graves,
  see-through items; Proton-tested. 2026-12-09: PLAN.md split into an index plus docs/plan/ (backlog.md, done.md).
- Before 2026-11-25: `git log`.
