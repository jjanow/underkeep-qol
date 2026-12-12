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

## race-traits (built 2026-12-12)

- Mod `mods/race-traits`, balance, **off by default**. Patterns: `init_race_traits` 0x140173db0,
  `stable_mutation` 0x1401740d0 (call in InitRaceTraits' raven tail), `hero_take_damage` 0x14017d060. Shared point:
  `RecalcStats` (subscribed, the point itself unchanged).
- Settings (game value -> default): `fast_learner_xp` 10 -> 20, `deep_sight_resist` 3 -> 8, `beastwarden_armor`
  1 -> 3, `stonebound_armor` per step 1 -> 2, `eye_stalks_hit_chance` none -> 5 (melee and ranged; added to the
  trait's bonus block), `eye_stalks_fire_damage` 200 -> 300 (%), `twisted_blood_stable` 1 -> 2.
- Data: one patch file per trait on `def/def.txt` `status_effects.trait_*.bonus`, each with an `expect` on the
  game's value. Eye Stalks' own bonus is `immunity_to_critical = 1` (all or nothing), so its "scaling" is the
  added hit chance (the "Nothing escapes your sight" line) plus the bigger fire weakness Pysassin asked for.
- Code: Stonebound adds `(per_step - 1) x steps` armor after RecalcStats (steps = `(level - 1) / 4 + 1`, the
  game's own formula); logged once per hero/level/armor change. Eye Stalks scales the incoming fire amount by
  `percent / 200` before the game's x2 (shields absorb before resist, so with a shield up the absorbed part is
  scaled too; Molting Season's own x2 stacks as in the game). Twisted Blood calls the stable roller
  `stable - 1` more times after InitRaceTraits for race 4; InitRaceTraits first removes every trait and mutation
  (its table covers 0x46..0x4c, 0x64..0x7b, 0x96..0xa4, 0xaa, 0xab, checked), so re-picking the race on the
  creation screen doesn't pile mutations up. New heroes only (not run on load).
- Texts: Stonebound "+1" -> "+N" in all 7 languages (each its own patch file); English only: Eye Stalks "Take
  double Fire damage" -> "triple"/"N%", Twisted Blood "Start with one stable" -> "two". The other languages keep
  the game's wording for those two lines (not translated: the phrases differ per language).
- Merge watch: the mod detours `Hero::TakeDamage` 0x14017d060 and `Hero::InitRaceTraits` 0x140173db0; a second
  detour of either by another lane fails with Busy. InitRaceTraits is also called by the creation screen's race
  and class pickers (0x14028b470 / 0x14028b590), near the **creation** lane's work.

README paragraph:

```
- **Stronger racial traits** (`race-traits`, off by default): makes the choice of race matter more, with a
  setting per race. Human Fast Learner gives 20% more experience (game: 10%), Dwarf Deep Sight 8 elemental
  resistance (game: 3), Elk Beastwarden 3 armor against animals (game: 1), Stoneborn Stonebound 2 armor at
  levels 1, 5, 9 and 13 (game: 1), Slugman Eye Stalks adds 5 hit chance and makes fire do 300% (game: 200%),
  and a Raven starts with two stable mutations (game: one; only heroes made while the mod is on). Existing
  heroes get the new numbers at once or at the next start of the game.
```

## ranger-hunting (built 2026-12-12)

- Mod `mods/ranger-hunting`, balance, **off by default**. Pattern `spawn_loot` 0x140147920 (SpawnLoot wrapper).
  Shared points: `AttackResult`, `MonsterKilled` (subscribed, unchanged).
- Settings: `mode` = `ranger` (default) | `any_party`; `chance` 1..100, default 30.
- `ranger`: the AttackResult callback records (target monster, attacker name's byte pointer) for the last 16
  landed hits (result outcome `+4 == 0`); on MonsterKilled, if the last landed hit on that monster came from a
  living party hero of class 3 whose name
  String shares that byte pointer, and the monster's animal byte (`Monster+0x165`) is set and its entity's def
  name (`Entity+0x78`) is in the mod's beast list, the mod calls SpawnLoot like `drop_loot` does
  (`item_food_ham%<chance>`, the entity's tile twice, `&Entity+0x48`, `Entity+0x40`, empty String). Melee,
  ranged and skill damage pass AttackResult with the hero's name; a thrown item passes its own name, so thrown
  kills don't count. Damage over time doesn't pass AttackResult, so a beast that bleeds or is poisoned to death
  counts for whoever last landed a hit on it.
- `any_party`: per beast one patch on `def/def_enemy.txt`: `expect`+`set` where the def has its own loot (snake,
  wolf, Caerlin wolf), else `exists <def>.animal` + `add <def>.loot`. The two modes are exclusive (ranger mode
  adds no data patch), so no double drops.
- Beast list (19): giant/Barlo/angry/cave rats, rat queen, snake, wolf, Caerlin wolf, mine worm, burrower,
  Caerlin and vampire burrowers, giant frogs (2), vulture, basilisk, basilisk boss, wyvern, hypogryph. Left out
  although the game flags them `animal`: bee, apple critter, vampire beetle, the spiders, mushroom, swamp
  tentacle, and demo/test/placeholder defs (research.md's 33 counted some of these; the game has 34 `animal`
  defs). Placed beasts with their own level `loot` (31, e.g. all 12 mine worms) keep it in the any_party mode;
  level patches belong to the levels lane.

README paragraph:

```
- **Ranger hunting** (`ranger-hunting`, off by default): beasts can drop a Ham, so a party low on coins can hunt
  for food. By default only a Ranger's hunting counts: when a beast (rats, wolves, snakes, frogs, vultures,
  burrowers, worms, basilisks, wyverns, hypogryphs) dies and the last hit it took was a Ranger's arrow, blow or
  skill, a Ham drops where it fell with the chance you set (default 30%). Thrown items don't count. The other
  mode gives every party the drop on any beast kill (takes effect the next time the game starts). Insects,
  spiders and plant creatures never drop meat.
```

## new-equipment (built 2026-12-12)

- Mod `mods/new-equipment`, **off by default**: it changes three shops' stock, and the backlog asks nothing else;
  being content, the player opts in. No patterns of its own.
- Loot check (the user's condition): enemy and chest loot spawns as floor entities (SpawnLoot -> 0x140144fe0),
  so new items go to **shops only**.
- Items (11, prefix `item_qol_`, def `parent` = a game item, its picture inherited or an existing `icon`):
  Knight's Sword (item_sword: 5-8, str 6), Hunter's Spear (item_spear: 4-7, dex 5, +2 vs animals), War Pick
  (item_flail: 7, pierce 4, str 7), Recurve Bow (item_longbow: 3-9, ranged crit 3), Brigandine (item_scale_armor:
  armor 3, evasion -3, ranged protection 1), Studded Gloves (item_miners_gloves: armor 1, evasion -1, str 3),
  Scout's Helmet (item_chain_helmet: armor 1, evasion -1, ranged protection 1), Tower Shield (item_iron_shield:
  armor 4, evasion -8, ranged protection 4), Rings of the Bear (str +1, hp +3), Fox (dex +1, crit 2), Owl
  (wis +1, mana +3) on `template_item_ring`. Sold one each: Ronan (armorer) the sword, spear, bow, brigandine,
  gloves, helmet; Brenna the pick, shield, Bear ring; Barlo the Fox and Owl rings.
- Patches: per item one file on its def document (`exists <parent>.parent`, then the record added field by
  field so `parent` comes first), per shop one file on `def/def.txt` (`exists <shop>.items`, append), per
  language one text file (`text_items_<lang>`, name + `_desc`). English plus cs/de/es/fr/pl/ru translated.
  If an item's def patch failed while its shop line applied, the shop would offer an unknown name; with the
  runtime installed it shows as the fallback game item.
- Runtime piece (owned here): `runtime::itemmap`, core pattern `get_def` 0x140104150 (`GetDef`). Detour: when
  the game's lookup of an object def (type 3) returns null and the name is in the fallback table, it returns the
  fallback's def. The item factory 0x140142450 passes the asked-for name on to the entity (`Entity+0x78`), so the
  next save still writes the new name and the item is whole again when the mod is back. The table is
  filled at startup from every built-in mod's new `Mod::item_fallbacks()` (a defaulted trait method; read
  whether the mod is on or off, so it works on a second machine where the mod was never on: saves travel
  through Steam Cloud), plus `uk_qol/item_fallbacks.toml` (`[items] name = "fallback"`), which
  `itemmap::remember` adds to from a mod's `on_load` and never prunes (covers items a later mod version drops).
  The new-equipment mod gives its 11 items both ways.
- Uninstall risk (in the mod description and README): with uk-qol removed, bag/equipped new items vanish (logged
  "Unknown object def"); a new item lying on a visited level's floor (dropped, thrown: the sword and spear can be
  thrown, or left in an alcove) makes that save fail to load
  (SpawnSavedEntity's fatal error); an item sold to a merchant is in the shop's save state (`balance`), which the
  game looks up by name when the shop opens (Shop::Open 0x14019d670 creates each stock line through the item
  factory and skips a null item, so with the def gone the line is silently left out: harmless).

README paragraph:

```
- **New equipment** (`new-equipment`, off by default): 11 new items in the shops, using the game's own
  pictures: a Knight's Sword, Hunter's Spear (extra damage to animals), Recurve Bow, Brigandine, Studded Gloves
  and Scout's Helmet from Ronan, a War Pick, Tower Shield and Ring of the Bear (strength and health) from
  Brenna, and the Rings of the Fox (dexterity and critical hits) and Owl (wisdom and mana) from Barlo. Names and descriptions in all seven languages. They are only sold, never found in the dungeon.
  Before uninstalling uk-qol: new items in your bag or equipped vanish from the save, and a new item lying on
  the floor of a level you visited (dropped, thrown, or left in an alcove) makes that save fail to load, so
  pick it up or sell it first. With uk-qol
  installed and the mod turned off, new items load as a similar game item and come back when you turn it on.
```

## In-game evidence (Proton, game 1.0.7, 2026-12-12, three launches, lock held 02:34-02:46)

Setup: release DLL from this branch; save_2 ("002 - Fangroot Forest") patched before launch (coins 500, party at
(-22,-48) facing east, Creaux made Stoneborn with `trait_stonebound`, two level vultures 1619/1620 enabled at
(-19,-48), the welcome encounter reset); test-only player patches: the welcome encounter opens Barlo's shop
(`open_shop shop_village_barlo`, `auto_start`), vultures at 5 health / 0 evasion with a fire spell attack (6-10).
All saves, config, DLL restored afterwards; test patches and `item_fallbacks.toml` removed. No pattern miss, no
panic in any of the three logs.

- Launch 1 (race-traits on, ranger-hunting `ranger` chance 100, new-equipment on, learned-recipes off):
  - Patches: def.txt 7/7, def_item 3/3, def_item_weapon 4/4, def_item_armor 4/4, all text documents applied.
  - **new-equipment**: Barlo's list shows Ring of the Fox and Ring of the Owl at 75 gold with their pictures; the
    Fox's panel reads "Dexterity +1, Melee critical hit chance +2%, Required dexterity 5" and the English
    description; the Owl's "Wisdom +1, Mana +3, Required wisdom 5". Bought the Fox (500 -> 425 coins), F5, F9:
    the ring is in the bag's Apparel section; the quicksave holds `def_name = "item_qol_ring_of_the_fox"` and the
    shop balance line `item = "item_qol_ring_of_the_fox"`.
  - **learned-recipes English fallback** (done.md open check): turned learned-recipes on in the F10 menu
    mid-session ("switched on in the menu: active"; its text patches were not applied at start), hovered Barlo's
    Potion of Healing recipe: the panel shows "Not learned yet" (the built-in English). Checked.
  - **race-traits Stonebound**: log `Stonebound hero ... level 4: armor 1 -> 2 (+1)` on load (per_step 2).
  - **ranger-hunting, ranger mode**: Raven (archer) shot a vulture: log `2:Raven (Ranger) killed enemy_vulture at
    tile (-19, -48): rolling item_food_ham`; the next quicksave has a dynamic entity `item_food_ham` at
    (-19,-48). Flandall (paladin) then killed the other vulture: no line, no drop (correct).
  - **race-traits Eye Stalks**: the fire vulture hit Slimethor (slugman): `takes fire 9 -> 14` and `10 -> 15
    before the game's x2 (300% in all)`; the combat log showed 22 fire damage (after resist).
  - **race-traits Deep Sight**: Flandall (dwarf, wisdom 5) sheet: fire/ice/lightning/poison resistance 18,
    blood 14. With the random dwarf wizard below (wisdom 6: 20 and 14) both fit "2 x wisdom + 8" for the four
    elements, i.e. the +8 setting, if the base is 2 x wisdom (the base formula is not traced; inferred).
- Launch 2 (new-equipment **off**, runtime installed, fallback file present): loaded the quicksave with the
  bought ring: log `item fallbacks: unknown def item_qol_ring_of_the_fox: using item_ring_of_whisper`; the bag's
  Apparel slot shows the Whispering Ring picture; Barlo's list has no new rings. (Not saved.) The ranger-hunting mode setting was read
  before my config edit landed, so any_party moved to launch 3.
- Launch 3 (ranger-hunting `any_party`): def_enemy.txt "applied 20 of 20" (19 beasts + the test patch); loaded
  002, Flandall (paladin) killed a vulture: no mod line (data mode), the quicksave holds a dynamic `item_food_ham`
  entity. Then Quit without Saving -> New Game -> Create Party -> Random Party: `race-traits: Raven hero ...: 1
  extra stable mutation(s) rolled` (twisted_blood_stable 2). That build's log line didn't count the mutations;
  the count (before -> after) was added afterwards (see launch 4).

- Launch 4 (lock 03:06-03:11; build with `Mod::item_fallbacks`; new-equipment **off**, **no**
  `item_fallbacks.toml`, as on a second machine): save_2 patched with the Fox ring in the bag and a War Pick
  entity lying on the floor (dynamic id, (-21,-48)). It loads without the fatal error: `unknown def
  item_qol_war_pick: using item_flail` and `... item_qol_ring_of_the_fox: using item_ring_of_whisper`. The
  ring's tooltip shows the raw key `item_qol_ring_of_the_fox` as its name (its text belongs to the disabled
  mod) with the Whispering Ring's stats (Dexterity +1, Evasion +2%). F5: the quicksave still writes
  `def_name = "item_qol_ring_of_the_fox"` and the floor entity `def = "item_qol_war_pick"` (names kept).
- Launch 5 (new-equipment and race-traits on): loaded that quicksave: no fallback lines, the ring is the Ring of
  the Fox again (name, Dexterity +1, Melee critical hit chance +2%, its description). Quit without Saving ->
  New Game -> Create Party -> Random Party: `Raven hero ...: rolled 1 extra stable mutation(s); stable
  mutations 1 -> 2`.

Not tested in game: Fast Learner's 20% experience and Beastwarden's 3 armor vs animals (data patches applied,
numbers not read off a sheet); the Eye Stalks hit chance bonus;  the Stonebound and Twisted Blood text patches in languages other than English; new items other
than the two rings and the War Pick as a floor entity (all 11 defs applied; only Barlo's shop opened); the
Char-tab trait tooltips; uninstalled-runtime behaviour (documented from code); a floor item with the mod off
and no runtime at all (the fatal case, from code only).
