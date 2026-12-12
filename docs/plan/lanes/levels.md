# Lane `levels` (night run 2026-12-12)

Items: `forgetfulness-potion` (backlog.md section 9), `post-game` pre-ending save (section 10, built as the mod
`pre-ending-save`), `item-highlight` spot checks. Game 1.0.7 (exe sha256 97d0124c...), Proton, two lock turns
(01:35-01:58 and 03:11-03:27, five launches). Addresses are 1.0.7.

## forgetfulness-potion (done, tested in game)

Mod `mods/forgetfulness-potion`, off by default, no settings (`enabled` only).

- Three level data patches (`patches/`), applied by the runtime's DefTable_Parse hook each time a level loads (the
  first level patches ever applied; `log_defs` confirmed the names `level/West_Dungeon_1.level`,
  `level/West_Dungeon_3.level`, `level/Tower_Level4.level`):
  - Outer Halls (`West_Dungeon_1`): `expect last_static_entity_id = 357`, add entity 358 `item_respec_potion` at
    (-23, -72) (the coins and great-axe tile in the corridor next to the entrance), set the last id to 358.
  - The Furnace (`West_Dungeon_3`): `expect = 208`, add entity 209 at (-14, -62) (the ash urn and two bones), set 209.
  - Tower Level 4: `expect entities[id=34].def = chest_mausoleum1`, then `replace` cuts ` item_respec_potion` out of
    `entities[id=34].props.loot` (selected by id, no list index, no copy of the game's string).
- Cross-file guard: an `expect` guards only its own file, and levels are parsed one by one as the player enters
  them, so on its own a changed Furnace could fail while the Tower patch still applies (potion gone). `on_load` dry-runs
  all three patches against the install's `base/level_*.rfile` and returns Err unless all apply: the mod is then
  "failed" with the reason in the overlay and log, and the host skips its patches (`active_patches` only takes
  Active mods). The per-file `expect`s stay as a second line.
- Merge rule, read in code (MergeLevelEntitiesWithSavedEntities 0x14014d0e0, called from 0x14014f3f0): a level entity
  the save lacks is spawned when `save_last_static < entity_id` (the save's own `levels.<L>.last_static_entity_id`,
  logged as "save %2"), else deleted as picked up. The save writer stores the patched level's id, so after one save
  the spawned potion never comes back.
- Default off: it adds a potion (two copies where vanilla had one), so it's a balance/content change, as research.md
  already proposed; the backlog doesn't say otherwise.
- Unit tests: manifest, patch files and their targets; the guard on a tiny level document (the patch fails on a raised
  last id and on a chest without the potion); `check()` on the install (`UNDERKEEP_DIR`) and on a missing folder; all
  three patches on the install with the resulting ids, positions and loot string.

In-game evidence (2026-12-12, Proton, saves patched before launch, all restored afterwards):
- Launch 1, mod on, log: "forgetfulness-potion: the three levels match ...", each level "applied 1 of 1 patches".
- Unvisited Outer Halls (save_1 moved there by a save edit; it had never been in Soulforge): the potion lies on the
  coins tile one step west of the start, glowing with item-highlight; tooltip "Potion of Forgetfulness"; picked up
  into the bag. game_log: "Initializing static entity ids to 358".
- Unvisited Furnace (save_2 moved there): the potion lies on the ash urn at (-14, -62), tooltip checked.
- Tower Level 4 (save_auto moved next to the chest): the closed chest opened and dropped only the Potion of Mega
  Healing and the green pile (feather, medal); no Forgetfulness potion in the bag after picking everything up.
- Visited Furnace: F5 on the Furnace save wrote `last_static_entity_id = 209` with entity 209 in the snapshot; between
  launches the quicksave was edited to the state of a pre-mod visit (last id 208, entity 209 removed). Launch 2:
  game_log "Merging level with saved state (level last static id 209, save 208)" and "Static entity 209 (def
  item_respec_potion, position -14 -62) is not present in the save file because the save is older than the level.
  The entity will be spawned."; the potion was there, picked up, F5, F9: "(level last static id 209, save 209)",
  "Static entity 209 ... is not present in the save file. The entity will be deleted.", potion still in the bag, none
  on the floor.
- Visited Outer Halls (second turn, same recipe): F5 in the Outer Halls stored last id 358 with entity 358; the
  quicksave was edited back to 357 without it; on load game_log "Merging level with saved state (level last static
  id 358, save 357)" and "Static entity 358 (def item_respec_potion, position -23 -72) ... will be spawned".
- Launch 3, a one-off DLL with the Furnace `expect` set to 207 (not committed): log "forgetfulness-potion: a game update
  changed the levels this mod patches, so it changes nothing until it is updated: level/West_Dungeon_3.level doesn't
  match the mod (op 1 (expect last_static_entity_id): the entry is 208)", status "failed", "22 patches for 8
  documents" (3 fewer), Tower Level 4 parsed unpatched, and its chest dropped four items (vanilla, potion included).
- No pattern miss, no panic in uk_qol.log in any launch.

Not tried: a new game walked to Soulforge (the unvisited case was done by save edit); turning the mod off on a save
that holds the raised ids (research.md: an unpicked added potion is deleted, a picked one stays).

README paragraph:

```
**Forgetfulness potion out of the Tower** (`forgetfulness-potion`, off by default). The last Potion of
Forgetfulness sits in a chest on Tower Level 4, past the point of no return. With this mod that chest no longer holds
it, and a copy lies on the floor in Soulforge's Outer Halls (in the long corridor by the west stairs) and another in
The Furnace, so a
respec is still possible before the end. It works on existing saves: the potions appear the next time you enter
those levels, also if you have been there before, and only once. A save that already opened that Tower chest ends up
with two extra potions. If a game update changes one of the three levels, the mod turns itself off and says why.
No settings; takes effect the next time the game starts.
```

## post-game: pre-ending save (done, tested in game; mod id `pre-ending-save`)

Mod `mods/pre-ending-save`, on by default (QoL). Setting `save_name` (string, default "Before the ending"): the name
shown in the Load Game list. Named `pre-ending-save` rather than `post-game` because the user decided against a
true post-game; the coordinator may rename it.

- RE (1.0.7):
  - GameEnd 0x1402586a0 `(const String* ending)`: only caller the script runner 0x1400dcbc0 (`game_end` command, case
    4, after a fade and music stop). It tears the game down first (0x140257e90), so the detour saves before calling it.
  - Every save path does `SaveState_Build()` 0x140149c70 (fills the save table 0x140443d70: version, play time,
    difficulty, current level and level snapshots, party, messages), optionally `PlayerProfile::Save` 0x140193e10,
    then `SaveGame_Write(&table, name, custom_name)` 0x1401c5d60 (core pattern `savegame_write`). Autosave
    0x140160ae0 ("save_auto"), quick save in 0x140141ed0 ("save_quick"), save menu 0x140270340 / 0x1402892a0.
  - The save list (0x1401c3970) is every Steam Cloud file `save_*` without an extension; `save_quick` is type 1,
    `save_auto` type 2, everything else a player save that shows its custom name. The "new save" slot counter
    (0x1401c5eb0) parses the number after `save_`; `save_before_ending` gives 0, so no numbered slot is touched.
    The list is cached behind a flag at table + 0x20 (set by the list builder; only init clears it directly);
    the mod clears it after writing so the next menu rebuilds the list.
- The mod: detour GameEnd; before the original, if a game is in play (table pointer non-null), call SaveState_Build
  and then SaveGame_Write at its real (detoured) address, so the runtime's save hook also writes
  `qol_save_before_ending.toml` with the mods' state. File `save_before_ending`, custom name from the setting
  (trimmed, max 60 bytes, default when empty). Patterns: `game_end`, `save_state_build`, `g_save_table`
  (SaveState_Build's `mov rdi, [table]`), each unique in 1.0.7; `savegame_write` comes from
  `corehooks::address`. No lock is held by the mod's detour when the runtime's save hook runs (guard::call takes no
  host lock).
- Unit tests: manifest and patterns parse, default on, file name listed but no game slot, name cleaning.

In-game evidence (2026-12-12): a test-only user patch (`uk_qol/patches/zz-levels-test-ending.toml`, removed after)
replaced `start_rain` in the Fangroot pressure plate 1771's script by `game_end tower_explode`, and the quicksave was
edited to re-arm the plate. Stepping on it: uk_qol.log "pre-ending-save: ending tower_explode: saved "Before the
ending" as save_before_ending", game_log "Save: Writing file save_before_ending (307477 bytes)...", then the ending
cinematic and credits ran as usual. In the remote folder only `save_before_ending` and its sidecar were new; the
other saves' timestamps were unchanged. Back at the main menu, Load Game listed "Before the ending" first (2h 43m,
the party's portraits). Loading it: "load hook: save_before_ending loaded", the party stood on the plate, stepped off
and back on, and the ending did not fire again (the plate's trigger state was saved). The save was deleted again
through the game's own Delete (the runtime removed the sidecar). No pattern miss, no panic.

Second turn, inside an encounter as the real endings are (none of the four ending encounters,
`encounter_wizard_defeat`, `encounter_torren_killed_regular`, `encounter_torren_pushed_portal`,
`encounter_frog_king`, has `auto_start`): a test-only patch on `def/def_encounter.txt` made
`encounter_welcome_underkeep` auto-start and, after its two texts, `continue` into a state with `game_end
tower_explode` (the shape of the real ending states), with the quicksave's entity 2594 reset to `begin`. Loading the
quicksave opened the dialog; two Continues; "pre-ending-save: ending tower_explode: saved ..."; ending and credits.
The copy holds the encounter at `script_state = "zz_test_end"`, `triggered = 1`. Loaded with the test patch still on,
the auto-start re-ran the dialog from its first text (an artefact of the test's `auto_start`, which also re-ran it
on 002); running that ending again replaced the copy (the list still had one "Before the ending", now 2h 44m). Next
launch, test patch removed: the copy loaded with no dialog and no picture, the party turned and walked, nothing
fired. Deleted through the game's Delete again.

Can the party leave after loading? Read in the level data, not tried: every Tower ending comes after the wizard
meeting, whose encounter states set the global `open_underkeep_main_door`. Tower Level 1's stone door 236 at (3, -2)
(between the stairs down to Underkeep Surroundings and the rest of the Tower) has `on_spawn: [is_global_true
open_underkeep_main_door] close`, and door 84 at (8, -3) opens instead, to the stairs down to the Undertower, whose
only exits are the demon portal and Torren's portal encounter. So a pre-ending save from a Tower ending can explore
the Tower and the Undertower but (unless the map's fast travel works from there, not checked) not walk back out:
the game's own point of no return. The frog king's bad ending is in the swamp, with the world open. The mod
description says so. **Question for the user:** for the "hunt missed enemies" use, a second copy taken at the
point of no return (when `open_underkeep_main_door` is set) would keep the whole world open; not built.

Not tried: a real ending (the Tower fights, Torren, the frog king).

README paragraph:

```
**Save before the ending** (`pre-ending-save`, on by default). When an ending starts, the game first writes one
extra save, "Before the ending" in the Load Game list, so you can load it after the credits and keep playing from
that moment (after the last fight or choice). For the endings in the Tower, the Tower's door to the outside has been
shut since the meeting with the wizard (the game's point of no return), so from there you can explore the Tower and
the Undertower but probably not walk back out. Your own saves, the quick save and the autosave are never touched;
the next ending you reach replaces this one save, and you can delete it in the save menu like any other. Setting:
the name it shows in the list.
```

## item-highlight spot checks (done for what the save edits could reach)

From the open `[ ]` lines in done.md (item-highlight), Proton 2026-12-12, each compared with an H off/on screenshot
of the same view (`lights = true` for the test):
- Closed chest: Tower Level 4 `chest_mausoleum1` tinted while closed, plain once opened; its loot glowed.
- **H** key: `shown` in config.toml flipped false and back to true.
- Keyhole: Outer Halls `wall_lock_silver` 198 at (-29, -67), seen from (-28, -67) facing west: tinted light blue
  (switches), plain with H off.
- Floor brazier: Outer Halls unlit `brazier1*` at (-21, -63) / (-17, -63), seen from (-19, -60): pale yellow tint
  (lights), dark with H off. The pedestal alcove with an item there glowed too (container, item).
- Shallow grave: Fangroot `shallow_grave_no_cross` 1722 at (0, -32): tinted purple (usable object) when undug; with
  its saved `sprite_state = 1` (the dug look) no glow, identical with H off.
- Berry bushes: a used one (2745, `sprite_state 1`) no glow; near the unused 916 at (-8, -45) a small sprite glowed
  purple and stopped glowing after a click on it (no message in the log, so whether berries were picked is not
  proven).
- Not checked: lever and wall button (keyhole is the same Button class), the forest event boulder, a tree hole, village
  barrels, a non-switchable brazier (`brazier2_non_switchable` 700 at (22, -37) in Underkeep Surroundings, stand at
  (23, -37) facing west), the fallback look when the mod is turned on mid-session.

## For the coordinator

- Shared files: both mods appended to the workspace `Cargo.toml` (members, dependencies), `crates/proxy/Cargo.toml`
  and `BUILTIN` in `crates/proxy/src/lib.rs`. Not added to the Windows clippy line in `.github/workflows/build.yml`
  (lane rule: don't touch CI); add `-p uk-qol-mod-forgetfulness-potion -p uk-qol-mod-pre-ending-save` there.
- No runtime changes. New patterns are mod-local (`pre-ending-save/patterns.toml`); it uses the existing core
  `savegame_write` through `corehooks::address`.
- CONTRIBUTING could note that level documents (`level/<Name>.level`) take patches like the defs, parsed at each level
  load, and that new static entities need ids above `last_static_entity_id` (raised with it); not edited here.
- Scratch dir was `/tmp/uk-night-levels` (scratch-mk refused the prescribed path under the session root).
