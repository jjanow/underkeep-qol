# Lane combat-data (night run 2026-12-12)

Items: `race-traits`, `ranger-hunting`, `new-equipment` (backlog.md section 10), and the `learned-recipes`
English-fallback spot check. Game 1.0.7, exe sha256 97d0124c...; addresses are 1.0.7 VAs.

## RE findings (2026-12-12)

### Racial traits (code)
- StatusEffectType ids (to-string 0x1400bd740): trait_armor_vs_animals 0x46 (Beastwarden), trait_more_exp 0x47
  (Fast Learner), trait_deep_sight 0x48, trait_infravision 0x49, trait_eye_stalks 0x4a, trait_stonebound 0x4b,
  trait_twisted_blood 0x4c; mutations 0x64..0x7b (positive), 0x96..0xa4, 0xaa, 0xab (negative).
- Hero status effects: count `Hero+0x2b0`, array `Hero+0x2b8`, 0x2d0 bytes each, type at +0. Race `Hero+0x90`
  (human 0, dwarf 1, elk 2, Stoneborn 3, raven 4, slugman 5), class `Hero+0x94`, level `Hero+0x98`,
  HP `Hero+0xfc`, armor `Hero+0x134`.
- Trait assignment `Hero::InitRaceTraits` 0x140173db0 `(Hero*)`: removes a fixed list of trait types (table at
  0x14033f260..), then by race adds: human Fast Learner, dwarf Deep Sight + Infravision, elk Beastwarden,
  Stoneborn Stonebound, raven Twisted Blood, slugman Eye Stalks; for race 4 (raven) it then calls the stable
  mutation roller 0x1401740d0 `(Hero*, bool)` and the unstable one 0x140174420 `(Hero*, bool)`. The stable
  roller picks a random positive mutation the hero doesn't already have (so calling it again gives a different
  one). Callers: hero constructors 0x140172230 / 0x140172430 / 0x140172500 and the creation screen's race and
  class pickers 0x14028b470 / 0x14028b590. Not called on load (traits come back from the save's
  `status_effects`).
- Stonebound, in `Hero::RecalcStats` 0x14017bf20 (branch at 0x14017c1cf): `armor += (level - 1) / 4 + 1` for
  level >= 1, i.e. +1 at levels 1, 5, 9, 13.
- Eye Stalks, in hero damage `Hero::TakeDamage` 0x14017d060 `(Hero*, int amount, int element, int a4) -> int`:
  for element 1 (fire; resist `Hero+0x188`) the post-resist amount is doubled if the hero has 0x4a, and doubled
  again for trait 0x97 (Molting Season). Shields (0x4000020/21, party shields) absorb before the resist and the
  multiplier.

### Loot
- Enemy kill loot: `engine_enemy`'s script `on_kill: drop_loot $loot`. Script command ids: drop_loot 0x9e,
  drop_loot2 0x9f (registration 0x1400eb9f1); handled in the entity script executor 0x1400dcbc0 (jump table
  case 0x9e at 0x1400e35c9).
- drop_loot calls `SpawnLoot` 0x140147920 (a thunk to 0x140147730) `(String* loot, int2 tile, int2 tile,
  float2* offset, int a5, String* a6)` with the entity's `+0x34` tile (qword, twice), `&(+0x48)` offset,
  `+0x40` int and an empty String. It splits the loot string on spaces; each token goes to 0x1401469d0, which
  rolls `%chance`, expands drop lists (`global_params`... `drop_lists`) and `GRAVE_LOOT`, and spawns the items
  through 0x140144fe0 as entities on the floor.
- So **loot lands on the floor as level entities**; with the runtime gone, a new item there kills the save on
  load (research.md, SpawnSavedEntity). new-equipment therefore goes to shops only (user's rule).
- Monster: `Monster+8` is its Entity (`Entity+0x34` tile, as Riposte's counter 0x14017def0 reads it);
  `Monster+0x163/+0x164/+0x165` bytes are undead / demon / animal (monster info effects 0x1401e6e50).
- Animal enemies with `animal = 1`: 34 defs, of which test/demo/placeholder ones are left out (see the mod).
  Per-entity `loot` overrides in levels: 31 placed animals (all 12 mine worms, which already drop worm meat;
  some burrowers, vultures, giant rats, apple critters, a cave rat with a key, the Basilisk boss with a ring).
  A def patch doesn't reach those.

### Items, shops, saves
- `GetDef(const String&, DefType)` 0x140104150: lookup in the table for the type; unknown -> logs
  "Unknown object def %1." and returns null. Item factory 0x140142450 `(String* name) -> Item*` calls
  `GetDef(name, 3)` then creates the entity with the name and the def (0x1401d5d60).
- Shops: `shop_*` records in def/def.txt, `items = ["item_x:count", ...]` (-1 = unlimited). Shop save
  (Shop::SaveState 0x14019fb30 / RestoreState 0x14019fe00): per shop a list of `{item, balance}`; a positive
  balance for an item not in the stock list (an item the player sold) is added to the stock. So an item sold
  to a merchant lives on in the save's shop state.
