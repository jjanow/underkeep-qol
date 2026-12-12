# Lane `creation` (night run 2026-12-12): `no-starting-skill`, `stat-total`, `stat-allocation`

Work in progress. Findings first; test evidence and README paragraphs follow as the items land.

## Findings (game 1.0.7, static RE)

- Character creator: `Creator::Update(this, dt)` 0x1401b90a0 switches on `*this` (creator state):
  1 party overview, 2 difficulty, 3 select class, 4 select race, 5 select face, 6 name, 7 select skill. In
  every state but 2 (and 1 with an empty slot) it draws the current hero's quick info at
  `party_creator_hero_quick_info_position` (20, 20). The state-enter function (UI set-up per state) is
  0x1401b9520.
- The hero being made is party hero `[0x140442284]` (current index) of the party array 0x140441738, stride
  0x2d0 (`movsxd rbx, [idx]` at 0x1401b93e6). Base stats +0xb0/+0xb4/+0xb8/+0xbc (STR/DEX/END/WIS), race +0x90,
  class +0x94, skill points +0x290.
- Race enum (to-string 0x1400ba830): 0 human, 1 dwarf, 2 elk, 3 horemount, 4 raven, 5 slugman. Class enum
  (0x1400bb060): 0 warrior, 1 paladin, 2 thief, 3 archer, 4 voidcaller, 5 wizard, 6 bloodmage.
- Who rolls (Hero::RollBaseStatsFromClassAndRace2 0x140174820): new hero 0x140172230, 0x140172430 and
  0x140172500 (not traced one by one), and the creator's list callbacks: set race 0x14028b470
  (`hero+0x90 = value`) and set class 0x14028b590 (`hero+0x94 = value`). Each caller then runs the racial
  traits (0x140173db0), sets skill points to 1, resets skills (0x140176ee0), runs RecalcStats(hero, 0) and
  fills HP/stamina/mana (+0xfc..+0x104 = +0xec..+0xf4).
- **There is no reroll button in 1.0.7**: `party_creator_reroll_rect` is in def_def's gui table but no code
  reads it (no "reroll" string in the exe but the roll's error message; none in the English text). Players
  re-roll by picking the class or race again.
- Roll: STR/DEX/END/WIS uniform in the race ranges; the class's primary stat = race `<stat>_mod` + class
  range (paladin STR 7-9, every other class 8-10); then random non-primary stats are nudged by 1 inside their
  race range until the total is in the race's `stats_range`; no fit after the nudges = a fresh roll, up to 100,
  then the "Can't reroll" log line and the last roll is kept.
- Totals reachable per race (any class, depends on the primary stat's roll): every race and class can make a
  total from 24 to 28 for at least one primary-stat roll; dwarf thief/archer can't go below 24, slugman
  bloodmage not above 28. Hence `stat-total`'s setting range 24..28.

## Item `no-starting-skill` (section 9)

- Mod `mods/no-starting-skill`, QoL, on by default, no settings. Pattern `next_enabled` (the research pattern,
  match + 37 = `setz r8b` 41 0F 94 C0 at 0x1401b9423); on load it checks those four bytes, then patches them to
  `mov r8b, 1; nop` (41 B0 01 90).
- Confirmed statically: the button helper 0x1401be150 stores `!enabled` at button+0x18 (its third argument is
  "enabled"), so the patch enables Next. The party overview's Next/Start (0x1401bc2f0) only checks that all
  four slots hold a hero, never skill points.

## Item `stat-allocation` (section 10), as two mods

- (a) `mods/stat-total`, QoL, on by default: a settings patch on `def/def.txt`, `expect`s on each race's
  `global_params.base_stats_<race>.stats_range` (1.0.7 values), then both ends set to the `total` setting
  (int, default 25, 24..28: the range every race and class can reach; see the findings above). No code.
- (b) `mods/stat-allocation`, QoL, on by default (it only adds buttons; the stats stay inside the game's own
  roll limits and total, and the save stays vanilla): a - and + button right of each of STR/DEX/END/WIS in
  the creator's hero panel and a "Points left: n" line under them. Settings: `total` (int, default 25, 20..30,
  the points the four stats may add up to) and `<race>_limits` for the six races (string, empty = the game's
  limits; else four ranges "3-8, 4-9, 3-8, 4-9" in STR/DEX/END/WIS order for every class of that race).
  - Limits are per race **and class**: the race's roll ranges, but the class's main stat is the class range +
    the race's modifier (horemount warrior STR 12-14, not the race's 8-11). Read at load from the install's
    `base/def_def.txt.rfile` (`global_params.base_stats_*`), fallback the 1.0.7 table in `rules.rs` (a unit
    test checks the two agree).
  - Hooks: detour of Creator::Update 0x1401b90a0 (pattern `creator_update`; doesn't overlap
    `no-starting-skill`'s byte patch in the same function). Each creator frame it records the step and the
    creator's hero (`creator_hero_index` = 0x140442284, hero = `savehook::party()` + 0x10 + index x 0x2d0),
    then applies the panel's queued clicks: write +0xb0..+0xbc, call RecalcStats(hero, 0) (pattern
    `hero_recalc_stats`, the core pattern's bytes), copy max HP/stamina/mana +0xec..+0xf4 to +0xfc..+0x104,
    exactly what the game does after a roll. Only there, so nothing is written outside the creator.
  - "Keep the reroll button too" (from the request): there is no reroll button in 1.0.7 (see findings); picking
    the class or race again still re-rolls, and the panel starts from whatever the roll gave. So no setting.
  - Gamepad: not supported (HUD widgets have no pad focus in the runtime); mouse only. The game's pad controls
    of the creator are untouched.
  - Runtime addition (additive): `Mod::hud_anywhere()` (default false) in `crates/runtime/src/host.rs`; when
    true the mod's HUD pass runs on every game screen (it gates itself in `has_hud`). `Host::wants_hud` and
    `Host::hud` use a new `hud_runs` helper (unit test `hud_anywhere_runs_off_the_hud`).

## README paragraphs (ready to paste)

**No forced starting skill** (`no-starting-skill`, on by default). On the character creation screen the last
step, "Choose Starting Skill", no longer needs a pick: Next works with the skill point unspent, and the hero
keeps the point to spend later in the skill panel, like a level-up point. Useful for a Thief or Ranger whose
weapon skill you want to choose once you know your gear. No settings.

**Same stat total for every race** (`stat-total`, on by default). A new hero's four base stats (STR, DEX,
END, WIS) always add up to the same total, whatever the race. In the game the total is 22 to 24 for humans
and elks, 23 to 25 for dwarves, horemounts and slugmen, and 22 to 25 for ravens. Setting: `total` (default
25, 24 to 28; every race and class can roll those). Only heroes made after the change; it takes effect the
next time the game starts.

**Stat point-buy** (`stat-allocation`, on by default). On the character creation screen, a - and a + button
next to STR, DEX, END and WIS in the hero panel move base stat points from one stat to another, and a line
under them shows the points left. Each stat stays within the game's own limits for the race and class (the
race's roll range; the class's main stat from the class range plus the race's bonus): hover a button to see
them. The stats the game rolls are the starting point; picking the class or race again still re-rolls. With
**Same stat total for every race** at the same number, every roll starts with no point left to spend.
Settings: `total` (default 25, the points the four stats may add up to) and one `<race>_limits` per race
(empty: the game's limits; or four ranges such as `3-8, 4-9, 3-8, 4-9` in STR, DEX, END, WIS order). Mouse
only (no gamepad buttons for the panel). Heroes made this way are ordinary heroes in the save: they keep
their stats with the mod off or removed.
