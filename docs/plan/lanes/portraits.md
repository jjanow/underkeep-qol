# Lane `portraits` (night run 2026-12-12): `custom-portraits`

Backlog section 10 `custom-portraits`, user's decision: both (a) any face for any race and (b) new portrait
images from a folder. Game 1.0.7 (exe sha256 97d0124c...). Addresses are 1.0.7 VAs.

## RE findings (2026-12-12, Ghidra copy `uk5-night-portraits`)

### Faces
- `HeroFaceDef` (0x40 bytes), table at `0x140444608` (pointer), count `0x140444600`, filled by
  `HeroFaceDef::LoadHeroFaceDefs` 0x140171160 from `def_def.txt` `hero_faces`:
  +0x00 String sprite name; +0x18 sprite resource id (`Resource_Get(9, name, 1)`); +0x1c blink sprite id
  (`<name>_blink`); +0x24 female; +0x25 special; +0x26 demo; +0x28 race mask (bit per race enum);
  +0x2c primary race (first token of `race`); +0x30 dlc (0 none, 1 supporter pack).
- `HeroFaceDef::GetFace(String)` 0x140170530: linear search by name (after alias mapping 0x1401700b0);
  unknown -> "Can't find hero face %1." and an empty def.
- Hero: +0x30 String `face_name`, +0x48 HeroFaceDef copy (so sprite id at hero+0x60, blink at +0x64), race +0x90.
  The game re-resolves +0x48 from +0x30 on load (0x140178e80), in the mushroom-face restore (0x1401733b0)
  and in the creator (0x1401c2b20 face pick, 0x140187730 random face, 0x140172500).
- Hero writer 0x14017a950 `(hero, writer)` writes `face_name` from hero+0x30 (the only save write of it).
  0x140149320 is the save-slot preview reader (reads `face_name` back from a save file into a preview), not a writer.
- Face list for a race 0x140171890 `(list*, race)`: two passes over the table, first faces whose primary race
  is `race`, then faces whose race mask has `race`; skips `special` and DLC faces the player doesn't own
  (no `female`/`demo` filter); then sorts. Callers: the creator's face grid 0x1401c12d0 and the random face
  0x140187730 `(hero)` (creator race change etc.), so widening the races also widens the random pick.

### Resources (engine)
- `Resource_Get(type, String*, bool must_be_loaded)` 0x1400a8ef0 -> proxy id; creates an empty proxy for an
  unknown name (logs "Cannot get %1 %2 because the resource is not loaded." when the flag is set).
  Proxy table: RVA 0x37b540 (0x28 bytes each): +0x00 loaded object (null until loaded), +0x08 String name,
  +0x20 type byte. Types: 6 texture, 9 sprite (table 0x140307d28).
- Sprite object (from the loader 0x140083db0): +0x00 texture proxy id, +0x04 w, +0x08 h, +0x0c/+0x10 pivot,
  +0x14.. colour, +0x28..+0x48 four corner positions, +0x48..+0x68 four UVs, +0x68 indices; pool links at +0x78.
- Texture object from `RenderDevice_CreateTexture` 0x14007f470 `(_, _, setup*)`: +0x00/+0x04 and +0x08/+0x0c
  size, +0x10 GL name, +0x14 target, +0x18/+0x1c formats. `setup` = {TextureImage*, u8 srgb, ..., +0x18 filter
  (1 nearest), +0x1c wrap (0 repeat, 1 clamp)}. TextureImage (0x918 bytes): +0x04 format (4 = RGBA8),
  +0x08 mip count, +0x10 w, +0x14 h, +0x18 size, +0x20 pixel pointer. PNGs load straight (not premultiplied).
- Faces are 60x70 sprites in `atlas1.atlas_0` (nearest, srgb flag, repeat).

## (a) any face for any race: dropped (the game already does it)

- **Finding (in game, 2026-12-12, all mods of this lane off for the check):** the 1.0.7 creator's face screen
  has race categories with arrows under the grid ("Humans", "Dwarfs", "Elks", ...), and any category can be
  picked for any hero: a human Warrior was given a dwarf face from "Dwarfs" with no mod (screenshot
  described: portrait box shows the dwarf face, label "Human"). The face list builder 0x140171890 is called
  with the *category's* race (0x1401c12d0), not the hero's. research.md's "any face for any race needs a data
  patch" missed this; the request (Romegotti, CatPrince) is answered by vanilla 1.0.7.
- Code: the creator's face grid builder 0x1401c12d0 `(grid, category)` takes categories 0..5 = races (face
  list for *that* race), 6 = every face (0x140171ad0, DLC-gated), 7 = supporter-pack faces; the pick handler
  0x1401c2b20 copies the picked face to the hero with no race check.
- Proof in game (launch 5, 03:28, no mod changing faces besides custom-portraits): a Dwarf Wizard "Thordan"
  given face `face_601` (its `race = "slugman"` only) from the Slugmen category; the new game's autosave holds
  `face_name = "face_601"`, `race = "dwarf"`, and the HUD shows the slug face.
- A data-patch mod (`any-race-faces`, widening every `hero_faces` `race` list, built from the install) was
  built and seen working in game (launch 1: every category then listed all 95 faces, own race first; the
  one random face rolled on a race change was a native one). It only blurred the categories, so it
  was removed from the branch (commit b59fb97..ba84f01 has it if ever wanted). Nothing to fold into
  README/done.md except this finding (backlog: tick part (a) as "already in the game since 1.0.7").

## (b) `custom-portraits` (new mod, on by default: looks only, does nothing without pictures): done

Design (save-safe by one invariant: a picture's name never reaches a save file):
- Folder `uk_qol/portraits/*.png` read at start (settings_patches): each valid picture becomes a
  `hero_faces` entry `qol_portrait_<stem>` (every race; its first race is human, so under Humans it sits among the human faces, elsewhere at the end). `<stem>_blink.png` is its
  blink (else the face doesn't blink); a stem ending in `_f` marks it female (the def's `female` field).
  Names: letters, digits, `_`, `-` (lower-cased); at most 200; up to 2048 px a side. Any size is drawn in the
  60x70 face box (nearest filtering), so 60x70 (or an exact multiple) looks best.
- `LoadHeroFaceDefs` makes empty sprite proxies for these names. On the first frames (`on_frame`, render
  thread, GL context current, outside the overlay's GL save) the runtime's new `texture` module makes each
  picture a game texture with the game's own `RenderDevice_CreateTexture` (forged `TextureImage`, RGBA8, one
  level, nearest, clamp) in a new texture proxy, copies a loaded game face sprite (size, pivot, colour, quad),
  points it at the texture with UVs over the whole texture, and fills the face's sprite and blink proxies.
- Hero writer detour 0x14017a950: if hero+0x30 is a picture's name, the String is swapped for a literal of a
  game face for the call and put back after. The face written: the hero's own earlier face (remembered when
  a picture is picked in the menu, and kept in the sidecar as `fallback`), else the first plain face (not
  special, no DLC) of the hero's race.
- Sidecar (`[mods.custom-portraits.heroes."<id>:<name>"]`): `portrait = "<stem>"`, `fallback = "<face>"`.
  `on_load_save` gives the hero the picture's face again (name + HeroFaceDef copy, references added like the
  game's String copy); if the picture isn't there it logs and keeps the entry for the next save, and the
  hero shows the game face from the save. New game: nothing touched (creator choices stay).
- Random faces (creator race change, "Random Party") never pick a picture: optional detours of the random
  face 0x140187730 (flag) and the face list 0x140171890 (while the flag is set, the pictures are dropped from
  the list if any game face is left). Without these patterns the rest works (logged).
- Menu: the folder and the files that were skipped (read-only). A per-hero picker for existing heroes was
  written but removed before merge: it couldn't be tried in game (the F10 menu wouldn't scroll down to the
  mod with uinput wheel, drag at x 2070..2104, or Tab, in two sessions), so it isn't shipped. Its code is in
  commit d292b77 if someone wants to finish it (sets the hero's face via the table entry and remembers the
  old face as `fallback`).
- `on_unload` (mod turned off in the menu) gives heroes with a picture their game face, since the writer
  detour goes away.
- The save-slot preview (0x140149320) reads `face_name` from the save, so it shows the game face (cosmetic).

Runtime addition (additive): `runtime::texture` (`load_png`, `Image`, `spread_uvs`, `static_string`,
`Resources { resource_get, proxies, create_texture }` with `id`, `object`, `set_object`, `upload`,
`register_texture`, `sprite_from`, `register_sprite`); `sprite::decode_png` became `pub(crate)`.

### In-game evidence (Proton, 3440x1440, 2026-12-12 02:09-02:33, four launches, commit 7c4d5a8 + ba84f01)
Test pictures (made for the test, not committed): `qol_smiley.png` 60x70 (yellow smiley on blue, "QOL"),
`qol_smiley_blink.png` (same, eyes shut), `big_f.png` 120x140 (smiley on pink).
1. Log: `custom-portraits: 2 picture(s) in ...\uk_qol\portraits`, `def/def.txt: applied`, then
   `big_f.png (120x140) is face qol_portrait_big_f` and `qol_smiley.png (60x70) is face
   qol_portrait_qol_smiley` about 1.4 s after start (main menu). No pattern miss, no panic in any launch.
2. Creator (New Game, Create Party, Add Hero): both pictures at the end of the face grid in every category
   (Dwarfs, Elks; among the human faces in Humans, since a picture's first race is human), the 120x140 one
   scaled into the 60x70 box. Picking the smiley showed it in the hero box and the party grid, then on the
   difficulty screen.
3. Started the game (Edit Hero gave hero 0, a human Ranger "Thordan", the smiley): HUD portrait and character
   sheet (Equip tab) show the smiley; the blink picture appears for one frame now and then (caught in 1 of 40
   screenshots).
4. The new game's autosave and an F5 quicksave: `face_name = "face_300"` for Thordan in both saves (DfT dump),
   `qol_portrait` occurs 0 times in `save_auto`, `save_quick` and `player_profile`; sidecar
   `[mods.custom-portraits.heroes."0:Thordan"] fallback = "face_300", portrait = "qol_smiley"`. The HUD kept
   the smiley after saving. F9 quickload: smiley back on the HUD.
5. Picture removed (launch 2, mod on): the load list preview and the HUD show the game face `face_300` (no
   blank), log `0:Thordan: picture qol_smiley.png isn't there; the game's face stays`; F5 kept the sidecar
   entry (portrait + fallback), so the picture comes back when the file does.
6. Mod off (launch 3, `custom-portraits` disabled in config.toml): the quicksave loads with `face_300` on the
   HUD.
7. Random faces (launch 4, picture folder back, mod on): 10 x "Random Party" = 40 random heroes, none with a
   picture (pixel check for the pictures' background colours: 0 in every roll; ~3 expected without the
   guard).
Not tested in game: turning the mod off mid-session from the menu (`on_unload` gives heroes with a picture
their game face; same F10 problem), a GL context change (texture objects would need re-uploading; no
"GL context changed" line in any log of these runs), Windows. Launch 5 also restored saves from a full
backup of the remote folder taken just before it (all files compared equal afterwards).
Save restore note: launch 1's new game overwrote `save_auto` / `qol_save_auto.toml`, which this lane hadn't
backed up; they were restored from the creation lane's backup
(`night-creation/backup/remote/`, 306933 bytes, 2026-12-02 14:48:40, the same size and time the files had
when other lanes restored them earlier). Coordinator: confirm that copy is the baseline.

### README paragraph (ready to paste)

```
### `custom-portraits`

Your own hero portraits. Put PNG pictures in `uk_qol/portraits/` in the game folder (make the folder if it
isn't there): 60x70 pixels like the game's faces (other sizes are scaled to that box, so use 60x70 or an
exact multiple such as 120x140). File names may use letters, digits, `_` and `-`. A picture named
`<name>_blink.png` next to `<name>.png` is shown when the hero blinks; without one the face doesn't blink.
A name ending in `_f` marks the face as female. The pictures are offered at character creation in every
race's face list (among the human faces under Humans, at the end of the others). Random faces ("Random Party", a race change) never pick your pictures. Saves keep one
of the game's faces (the hero's earlier face, or the first face of its race), so a save loads fine without
the mod or without the picture: the hero then shows that face, and the picture comes back when both are
there again. New pictures are read when the game starts. On by default (it changes nothing without
pictures). No settings.
```
Contributors: `runtime::texture` makes game textures and sprites from PNG files (see its module docs);
other mods can use it for their own pictures (item icons etc.) with the same three patterns.
