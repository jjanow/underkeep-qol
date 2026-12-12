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
