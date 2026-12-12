# Backlog: open items

The roadmap items not yet checked off, in full, moved out of PLAN.md (2026-12-09); PLAN.md lists them in order.
Section numbers and item names are unchanged. Done items: [done.md](done.md).

## 6. Mods

In order of difficulty; each ships when done, with settings and tests.

`hidden-stats`, the last of the original list, was checked off on 2026-12-12 and moved to done.md section 6.

- [ ] `minimap-notes`: show the player's own map notes on the minimap as their marker only (the flag, no
  text), the way the minimap already shows its automatic icons (grave, portal, treasure, door). Request:
  fuzzlecutter on Discord (2026-12-12): "I add notes like 'trap', and then end up running into them later
  anyway"; marker only, since text would crowd the small minimap. Visual only, no save or file changes; on by
  default (user, 2026-12-12).
  - **Approach (the user's decision 2026-12-12): hook the game's minimap draw.** After the game draws its own icons,
    loop over the current level's player notes and draw the flag with the same sprite call and tile-to-screen
    transform the icons use, so clipping, scale, fog and draw order match the game. Not chosen: drawing in our HUD
    layer from `minimap_rect` with our own copy of the mapping (fragile if the minimap scrolls or turns; would show
    through `hud_minimap_fg`).
  - Known on 1.0.7 (quick look, 2026-12-12): levels save `map_notes` (research.md, Levels); notes are
    `PlayerMapNote` with a `Symbol` read by `PlayerMapNote::SymbolFromString` 0x1400d70a0 (`Level.h`; it seems to
    accept a single name, likely the flag); GUI layout `minimap_rect` and `minimap_tile_size` (read in
    0x140120280); sprites `hud_minimap`, `hud_minimap_fg` (0x1401ac9a0 is a sprite loader, not the draw);
    `{color_map_note}` in 0x140218fe0 (probably the full map's note text); setting
    "Automapping: 0 enabled, 1 minimap only, 2 disabled".
  - RE to do: the minimap draw routine and its icon loop (transform, clip, fog test); where the live level keeps
    its notes; the full map's flag sprite. Follow the game for the automapping setting and for unexplored tiles.
  - Test: a save with notes near the party, Proton screenshot of the minimap (ask before launching the game).
  - Size: S-M (one RE session, one build and test session). Check that it hooks nowhere Awakened Evil patches
    (done.md section 2, save hooks).

## 9. Balance mods (ConsideredHamster's Steam post, 2026-12-11)

Source: "More things about game balance",
<https://steamcommunity.com/app/2411200/discussions/0/564801682560757021/> (game 1.0.7). A developer (sirrobbo)
replied that another skill and balance review is already on their list. The same author's earlier post, "Some
thoughts on the game balance" (2026-11-15,
<https://steamcommunity.com/app/2411200/discussions/0/564799430246667460/>, game 1.0.5), is added at the end of
this section (user, 2026-12-11).

User's choices (2026-12-11):
- **One mod per change, off by default**, like `melee-accuracy`: each changes the game's balance, and a pattern
  miss turns off only that one mod. The names below are working names.
- **Build now**, without waiting for the developers' review ("it could be weeks"). If a game update overlaps a mod,
  rework or retire that mod then.
- Ranged: **show the real numbers** (QoL) **and** a flexible mod that lets players control the nerfs and their
  formulas as much as possible.
- Feel the Flow: **decide after RE** which of the three options to build.
- The author's numbers become settings, with the author's values as defaults.
- Mods still never alter saves or game files: skill and recipe changes are in-memory def patches (data patches
  first, see the 2026-11-20 sustainability review) or detours.

Groundwork (shared hooks, select-by-name, inventory lookup, `expect`): done 2026-12-11, done.md section 9. Data
patches select skills by name (`skills[name=skill_x]`) and start with an `expect`; RecalcStats and
OnMonsterKilled, PaySkillCost (`bloodmage-cost`) and the melee attack (`melee-accuracy`) are shared points
(`cx.hooks.shared`, up to eight integer arguments), all tested in game; mods get mouse-wheel events. The skill
slot and the sort comparator need no point (research.md).

Built 2026-12-11 and moved to done.md section 9 (with findings and in-game evidence): `provoking-shout`, `riposte`,
`divine-guard`, `flame-of-conviction`, `invisibility-cooldown`, `feel-the-flow`, `alchemy-recipes`, `dex-crit`,
`spell-impact`, `quickshot`, `ranger-unarmed`, `stillstrike`, `scarlet-shackles`, `blood-lance` (plus a Bloodfall bone
cost in `bloodmage-cost`). Built 2026-12-12 (night run) and moved to done.md section 9: ranged (QoL display and
`ranged-balance`), the protection text, `no-starting-skill`, `bone-count`, `forgetfulness-potion`, plus two follow-ups
(CanCastSkill as a shared point for `feel-the-flow`'s `spell_cost`; Bloodfall's tooltip with `bloodfall_bones`).

Open items, in the post's order:

None open.
### From the earlier post, "Some thoughts on the game balance" (2026-11-15, game 1.0.5)

Each was checked against 1.0.7 on 2026-12-11 (verdicts below, details in research.md). Same rules as above (own mod
each, balance mods off by default; QoL ones on by default, as usual).

All three were built on 2026-12-12 (night run) and moved to done.md section 9.

## 10. Players' feature requests ("Over a Month in Underkeep!", 2026-12-11)

Source: the developers' announcement "Over a Month in Underkeep!" (Rake in Grass, 2026-12-11, with patch 1.0.7),
which asked players for "ONE feature you'd love to see added"; its comments, pages 1-2 (22 comments):
<https://steamcommunity.com/app/2411200/eventcomments/564801682560730862>. The announcement also says the
developers will look at skill balance and equipment requirements next, then port the game to other platforms, and
that mods are a good way to get changes that don't fit their vision.

User (2026-12-11): every suggestion goes in the backlog. All of them were checked against game 1.0.7 on 2026-12-11
(verdicts under each item, details in research.md) and all went into the plan (user, 2026-12-11); the user
went through them one by one the same day (decision under each item): `new-races`, `new-classes` and
`tavern-crow` were dropped (done.md section 10), the rest stay. Each is tagged **moddable**, **done** (an existing mod covers it) or **content** (new maps and story:
out of reach for this project, listed so nothing is lost; maps go to the sister project `underkeep-map-editor`).
Equipment, races and classes were first filed as content and moved to moddable on 2026-12-11 (user); the save
research (done.md section 10) then showed races and classes are compiled into the game.

Built 2026-12-12 (night run) and moved to done.md section 10: `new-equipment`, `stat-allocation` (as two mods,
`stat-total` and `stat-allocation`), `skill-cycle`, `inventory-sort` pinned items, `race-traits`, `ranger-hunting`,
`custom-portraits`, `post-game` (as the mod `pre-ending-save`).

Moddable:

None open.

Done already:

- [x] Inventory sort button (Ahmintar; Skinner): `inventory-sort` has a hotkey (Z) and a Sort button.
- [x] More skills on the HUD without opening the skill list (Naiko, "like the mod that adds them"; Ivo: more
      quick-use ability slots): `extra-skill-slots`.

Content (not moddable here; listed for completeness):

- More content, endgame, DLC or a sequel (Ghrym Silver-Hammer, MOX, snot91, Ivo: five more levels, two dungeons,
  enemies, items and quests).
- A separate side story that doesn't touch the main game (treefrog, seconded by TZODnmr2K5).
- A map editor (Ahura, Ivo, Sneed) and official mod support (Shoikan, Sneed): started as the sister project
  `underkeep-map-editor` (<https://github.com/jjanow/underkeep-map-editor>, 2026-12-11). Levels are DfT files
  (`base/level_<Name>.level.rfile`, 41 in 1.0.7) that the `dft` crate parses and writes back byte-identical;
  user-made levels would load through this runtime's data-patch hook. Its plan lives in that repo.
- No suggestion (thanks only): Canadian Bacon.
