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

## (a) `any-race-faces` (new mod, on by default)

- Data patch on `def/def.txt` built at start from the installed `base/def_def.txt.rfile` (so faces a game
  update adds are covered): for every `hero_faces` entry, `expect` its `race` and `set` it to the old list
  with every missing race appended in enum order (`human dwarf elk horemount raven slugman`). The first word
  (the face's own race, +0x2c) is kept, so each race's own faces still come first in the creator's list.
  DLC (`supporter_pack`) faces stay DLC-gated (the list builder checks ownership).
- Two optional detours keep the random face vanilla: `random_face` 0x140187730 sets a flag with the hero's
  race, `face_list` 0x140171890 (only while the flag is set) cuts the list down to faces whose primary race
  is that race and that aren't `custom-portraits` pictures (if any remain). Without these patterns the data
  patch still applies (logged).
- **On by default, why:** looks only (no stats, no balance), additive (native faces first, nothing removed),
  and save-safe (saves hold the game's own face names, so a save loads the same without the mod). The one
  side effect that would surprise players, random faces from other races on a race change, is what the two
  detours prevent.
- Settings: none (`enabled` is the switch). Takes effect at the next start (data patch).

## (b) `custom-portraits` (new mod, on by default; does nothing without pictures)

Design (save-safe by one invariant: a picture's name never reaches a save file):
- Folder `uk_qol/portraits/*.png` read at start (settings_patches): each valid picture becomes a
  `hero_faces` entry `qol_portrait_<stem>` (every race, after the game's faces). `<stem>_blink.png` is its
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
- Menu: the folder, its problems, and per party hero a picker (game face or any picture).
- `on_unload` (mod turned off in the menu) gives heroes with a picture their game face, since the writer
  detour goes away.
- The save-slot preview (0x140149320) reads `face_name` from the save, so it shows the game face (cosmetic).

Runtime addition (additive): `runtime::texture` (`load_png`, `Image`, `spread_uvs`, `static_string`,
`Resources { resource_get, proxies, create_texture }` with `id`, `object`, `set_object`, `upload`,
`register_texture`, `sprite_from`, `register_sprite`); `sprite::decode_png` became `pub(crate)`.
