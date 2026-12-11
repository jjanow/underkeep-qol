# Backlog: open items

The roadmap items not yet checked off, in full, moved out of PLAN.md (2026-12-09); PLAN.md lists them in order.
Section numbers and item names are unchanged. Done items: [done.md](done.md).

## 6. Mods

In order of difficulty; each ships when done, with settings and tests.

- [ ] `melee-accuracy` formulas (a player's request, 2026-11-17): setting
      `formula` picks the base chance that replaces the game's 100;
      the mod adds `base - 100` to `Hero+0x160` (now possibly negative).
  - `stat_bonus` (default, the 1.0.5 rule): `100 + max(0, WSTAT x
    per_point)`. `ranged_mirror` (the player's): `(STR + DEX + 5) / 2 x 9
    + RS x righteous_strike` (`x 10` until game 1.0.6 made ranged DEX x 9;
    changed 2026-11-19 at the user's request) (default 10, flat at every rank, the player's
    suggestion for Paladins). `custom`: `custom_formula`, a string parsed
    by `src/formula.rs` (+ - * / x, parentheses, min, max; STR DEX END WIS
    WSTAT RS; f64, rounded at the end). A parse error turns the effect off
    with a toast and a log line; a non-finite result leaves that attack to
    the game.
  - Effective END/WIS are `Hero+0x114`/`+0x118` (`RecalcStats` copies them
    beside STR `+0x10c` and DEX `+0x110`).
  - RS = `Hero+0x20a != 0 && a6 == 0`: the melee attack's own condition for
    Righteous Strike's damage (a6 = the weapon skill, null on a plain
    attack); the hero attack routine 0x1401313a0 clears the flag after the
    attack. The cast sets it for skill effect 0x18 when the class is 1 or 3
    (Paladin, or Archer?); unchecked which Archer skill, if any, uses it.
  - [ ] Proton: `ranged_mirror` on forest rats (a hero with STR + DEX < 18
    gets a negative change), a broken custom formula shows the toast. No
    Paladin in the test party, so RS is untested in game.
  - [ ] Windows.
- [ ] `party-numbers` (a player's request, 2026-11-20: "display character
      hit points, mana & stamina on screen"): numbers on the portrait bars.
      User's choice: its own mod, separate from enemy health (a pattern miss
      in one mustn't take the other down; enemy health is a balance choice).
      Released together with `enemy-health` and `hidden-stats`.
  - Bars (1.0.5 0x14021e6b0, same code in 1.0.6 with the hero array 0x20
    later): at `face_rect_N` + `face_hp_mana_offset` (GuiLayout+0xe0), the
    second 6 lower; sprite `hud_hero_hpbar` 60x5, pivot 0. HP `+0xfc`/`+0xec`;
    by class `+0x94`: Paladin Zeal pips `+0x108`/`+0xf8`, classes 0/2/3
    stamina `+0x100`/`+0xf0`, 4/5/6 mana `+0x104`/`+0xf4`; max 0 = no fill.
    The portrait position is `face_rect_N` except while a portrait is
    dragged.
  - No patterns of its own (core `g_party`, `g_gui_layout`). New runtime
    hook: `Mod::hud_display_only`, drawn also in interaction mode 1
    (target pick); clickable widgets stay plain-HUD only.
  - Game 1.0.7: the hero grew to 0x2d0 bytes, so heroes 2-4 came from the
    wrong address until the core `HERO_SIZE` fix (§2). The bar fields and
    class (+0x94, +0xec..+0x108) and the portrait bar drawing are unchanged.
    Not tried in game on 1.0.7.
  - [x] Proton: numbers line up with the bars; Zeal 0/5 -> 1/5 after a
    hit, mana 44 -> 37 after Void Mend, HP 32 -> 36/37 healed; shown during
    the Void Mend target pick and on the character sheet.
  - Proton, 2026-11-20, game 1.0.6, 3440x1440, Abandoned Caves autosave
    (Paladin, Voidcaller, two Rangers) and a Fallen Swordsman fight; the
    user also checked everything in game and found it fine.
    Not tried: 720p / 1080p (the transform is unit-tested), a dead hero.
  - [ ] Windows.
- [ ] `enemy-health` (a player's request, 2026-11-20: "an enemy hit point
      display ... where their current health is"): numbers on the game's own
      enemy health bars. Off by default (balance choice). Released together
      with `party-numbers` and `hidden-stats`.
  - The game already draws enemy bars: enemy-bar HUD 0x1401ffc60 (1.0.6
    0x1401ffd50), called each frame by the dungeon HUD; up to two faced
    enemies (0x1401feaf0); skipped if Monster+0x128 (`invisible_hp_bar`);
    size by +0x1f1 (`hpbar_size` 1..3); fill +0xd0 / +0x120; name centred in
    the bar; y = dung_view.y + 12, x projected. Then the status row
    0x1401ff4a0 (1.0.6 0x1401ff590; one caller) gets (monster, {x, y+h, w, h}).
  - Monster: +0xd0 HP (TakeDamage 0x1401e4cf0 subtracts it), +0x120 max,
    +0x108 def `health` (copied to +0x10c/+0x120/+0xd0 by Init 0x1401de310).
  - Detours both; the status row records (hp, max, bar rect) while inside
    the bar function, which publishes the frame's list; hud() paints lists
    under 250 ms old. Display only (`hud_display_only`).
  - Not covered: the `enemy_dragon_territory` bar (third path, no status row).
  - Game 1.0.7: `enemy_bars` 0x140200c00, `enemy_status_row` 0x140200440.
    Monster +0xd0/+0x120/+0x128/+0x1f1/+0x208 and the status-row call
    (monster, rect) are unchanged; the changes are the HUD's own fields
    (+0xeb8 -> +0xf88), the interact hint's pad action id (0x26 -> 0x27),
    a 32-slot entity pool's stride (0x3b8 -> 0x3c0) and, in the status row,
    the effect entry stride (0x2c8 -> 0x2d0). No code change. Not tried in
    game on 1.0.7.
  - [x] Proton: "79/79" above the Fallen Swordsman's bar, 69/79 after a
    10-damage hit, shown during a target pick.
  - Proton, 2026-11-20, game 1.0.6, 3440x1440, Abandoned Caves autosave
    (Paladin, Voidcaller, two Rangers) and a Fallen Swordsman fight; the
    user also checked everything in game and found it fine.
    Not tried: other bar sizes, two enemies side by side, `on_bar`.
  - [ ] Windows.
- [ ] `hidden-stats` (2026-11-20, asked with party-numbers and
      enemy-health): the hidden hero stats on the stats page. Own RE only
      (not taken from the Nexus mod of the same idea). On by default,
      setting `show_zero`.
  - Stats page (1.0.5 / 1.0.6): row rebuild 0x140236f20 / 0x140237010
    (page, hero), called every frame by the page draw 0x14023b290 /
    0x14023b380. Row vector at page+0x28 {count, cap, data}, rows 0x140:
    +0 kind (0 stat, 1 header, 2 effect), +8 key String, +0x20 value String;
    label = text(key) with %1 = value; description = text(key + "_desc") if
    it exists (Text_Exists 0x1400ecac0). Push 0x14027a860 / 0x14027af30
    moves the strings in.
  - Hero stat block: RecalcStats 0x14017a8b0 sums item/effect blocks
    (0x1400cfe80) into Hero+0x10c..; names from the parser 0x1400c2880;
    units from the item tooltip (0x140169cb0: 0 flat, 1 percent, 2 plain).
    Melee hit 100 + 0x160; ranged 0x164; armor vs melee 0x134+0x140
    (+0x13c animals), vs ranged 0x134+0x144 (1.0.5 0x14012e120, 1.0.6 0x14012e170); evasion cap
    clamp(60 + 0x130); ranged evasion 0x12c; heals 0x1e0 / 0x1e8 / 0x1e4;
    immunities bytes 0x200..0x206.
  - Detours the rebuild; appends rows with the game's push, then moves
    them bytewise to the end of Hero / Offense / Defense. Values made with
    String_Concat so the game frees them. melee-accuracy on (read from the
    config every 2 s): the melee row's description says so.
  - [x] Proton: gray rows at the end of Offense and Defense, Void
    Resistance in its color, descriptions in the side panel (Evasion Cap),
    mouse-wheel scrolling; Ranged Hit Chance 27% for DEX 3 (x 9, 1.0.6).
  - Proton, 2026-11-20, game 1.0.6, 3440x1440, Abandoned Caves autosave
    (Paladin, Voidcaller, two Rangers) and a Fallen Swordsman fight; the
    user also checked everything in game and found it fine.
    Not tried: pad scrolling, `show_zero`, the mod turned on mid-game.
  - [ ] Windows.
  - 2026-11-21 (1.0.17, a player's report: "-x mana cost for spells" was
    missing): row Spell Mana Cost in Offense, Voidcaller/Wizard only. It's
    not in the stat block: PaySkillCost (1.0.6 0x140184940), classes 4/5,
    pays cost + 1 with effect 0xa0 (Arcane Appetite) minus the bonuses of
    item feature 9 (`cloak_of_the_spells`: Archmage Hat 2, Cloak of the
    Archmage 1, Archmage's Seal 1, Staff of the Archmage 1) over the 11
    equipped items that pass CanUseItem (0x14017ba30, pure: race 3 no
    armor, class, STR/DEX/WIS/END), counted only when feature 9 is the
    item's first, a two-handed item not again in slot 5; at least 1. The
    mod mirrors that in Rust (no new pattern).
    - [ ] In game: Archmage items on a Wizard or Voidcaller.
    The Blood Mage's equivalent (`red_mask`, feature 0x13, HP cost) isn't
    shown yet.
  - Game 1.0.7 (2026-12-11): rebuild 0x140237bd0 and push 0x14027c020
    missed: stats page rows grew to 0x148 bytes (`imul 0x148`; kind, key,
    value as before). The stat block (parser 0x1400c3210) has the new
    `damage_up_to_undead` at block+0x48 = `Hero+0x154`, so every field from
    `damage_up_to_animals` on is 4 bytes further: animals 0x158, bleeding
    0x15c, objects 0x160, melee hit 0x164, ranged hit 0x168 (DEX x 9,
    unchanged), void resist 0x19c, heals 0x1e4 / 0x1e8 / 0x1ec, immunities
    0x204..0x20a. RecalcStats 0x14017bf20: same formulas (evasion cap
    60 + 0x130), except the aura of blades no longer adds to ranged damage
    and the HP/mana/stamina change; the mod only reads the fields.
    Undead / animal / bleeding damage are added to melee and ranged hits
    (0x1401311e7, 0x140134978; Monster+0x163 undead). New row **Damage to
    Undead** (Offense, shown when not 0). PaySkillCost 0x140185c80 is the
    same code: effects at `Hero+0x2b0` / `+0x2b8`, 0x2d0 each; item
    features `Item+0x444`, two-handed `+0x438`. Text_Exists 0x1400eda70:
    only its jump table moved.
    - [ ] In game 1.0.7: stats page of a Ranger (ranged hit, Damage to
      Undead with Ranger's Guard or a Gravebane/Corpsebane ring), a
      Wizard with an Archmage item (Spell Mana Cost), descriptions in the
      side panel, `show_zero` on; the game's own rows unchanged.
- [ ] `item-cooldowns` (2026-11-21, a player's request: see a belt's
      ability cooldown without equipping it): a line at the bottom of an
      item's tooltip with the turns of cooldown left, or Ready. On by
      default, setting `show_ready`.
  - Game 1.0.6: an item's ability state is at Item+0xd8 (+0 SkillDef*,
    +0xc level, +0x10 = Item+0xe8 turns left); has-ability flag
    Item+0x598. Casting (0x140183ad0) sets turns left to SkillDef+0x4c;
    the party tick 0x140187da0 counts every inventory item down and the
    per-hero tick 0x140180370 every equipped one; equip/unequip don't touch
    it. The game's skill tooltip (0x140243780) shows only SkillDef+0x4c.
  - Detours the item tooltip builder 0x1402495f0 (9 arguments), since
    learned-recipes owns the outer item tooltip 0x140249370 and a function
    takes one detour. A real item is recognised by params == skill + 0x48
    (the other caller, 0x14024daa0, builds from a def on its stack). Ready
    only for party inventory and hero equipment items.
  - [x] Proton, 2026-11-21, game 1.0.6, 3440x1440, edited quicksave
    (Abandoned Caves): Belt of Second Wind "Cooldown left 37", 36 after one
    waited turn; Ring of Lightning Bolt "Ready" in green; a plain sword has
    no line. Not tried: an equipped item, slot II, other languages, shops.
  - Game 1.0.7 (2026-12-11): the builder (0x14024a280, frame 0x10 bigger,
    same 9 arguments; the outer tooltip still passes `Item+0x120` and
    `+0xd8`) and `party_inventory` missed (Hero::EquipItem now `mov r12d,
    edi; test r14d, r14d` after the call; site 0x14017f62d, inventory
    0x140442450). Has-ability flag moved to params +0x480 (`Item+0x5a0`,
    the builder's `cmp [rdi+0x480], 0`). Cast (0x140185098: turns left =
    SkillDef+0x4c) and the inventory tick (0x14018914a: `Item+0xe8` - 1)
    unchanged. Heroes now hold 13 item pointers at +0x210 (11 worn + the
    native weapon swap's other set); the per-hero tick (0x14018187c..) now
    counts all 13 down (11 in 1.0.6), and Ready counts all 13. Hero stride comes
    from the core `HERO_SIZE` (0x2d0 in 1.0.7, core lane's fix).
    - [ ] In game 1.0.7: an item with an ability on cooldown in the
      inventory (turns left, one less after a turn), equipped, and in the
      other weapon set (Ready / turns); a shop item has no Ready.
  - [ ] Windows.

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

Items, in the post's order:

- [ ] `provoking-shout` (Warrior): Provoking Shout redirects damage but isn't worth five skill points. Add
      immunity to critical hits while it lasts (complements Champion's Grip's stun immunity). RE: the Shout's
      effect and duration, and where a crit is rolled against a hero.
- [ ] `riposte` (Warrior): Riposte overlaps Slice and Dice (both deal damage and ignore armor). (a) Replace its
      armor piercing with extra melee accuracy (setting, amount TBD after RE); (b) let it also trigger on dodged
      attacks, so Riposte builds don't have to lower Evasion (setting, author: "if possible"). RE: Riposte's proc
      site (hit vs. dodge branch in the enemy attack, 0x14012e170 on 1.0.6) and its pierce flag.
- [ ] `divine-guard` (Paladin): practically a waste of points; Sacred Bulwark gives almost the same for the same
      cost. Duration grows with skill level; recasting refreshes, doesn't stack. Settings: duration per level.
- [ ] `flame-of-conviction` (Paladin): damage per Zeal scales with skill level, from 3 (vanilla) up to 7-8 at the
      top level (author's numbers; ~40 damage before resistances at full Zeal). Stun chance (55%) unchanged.
      Settings: damage per Zeal at each level.
- [ ] `invisibility-cooldown` (Wizard): Invisibility has no cooldown and can be cast as the last action of every
      turn (author: 305 mana, 7 mana a cast with Archmage clothes = 43 casts). Give it a cooldown, setting with
      3 turns as default (author: 3 or 5). RE: the skill def's cooldown field (Arcane Lock has one).
- [ ] `feel-the-flow` (Wizard): only bonus max mana (60, now 55); not scalable, worthless late. Options from the
      author: (1) mana regen like the Grave Link mutation, not abusable like Aura of the Void: mana on kill, or
      on weapon hits; (2) lower spell costs. It should scale with skill level. **Decide after RE** (user,
      2026-12-11): which hooks exist (kill event, weapon-hit event, PaySkillCost 0x140184940 on 1.0.6).
- [ ] Ranged, two parts. The last two updates cut ranged accuracy (1.0.6: DEX x 9) and raised every enemy's
      ranged resistance; the author would rather the equipment bonuses or Ranger skills were cut, and says the
      character screen "lies" about ranged damage.
  - [ ] QoL: show the real ranged numbers (damage after the target's ranged resistance, hit chance), probably
        in `hidden-stats` and/or the enemy-health / tooltip display. RE: where enemy ranged resistance is
        applied.
  - [ ] `ranged-balance`: flexible control of the nerfs and their formulas, "as much as possible" (user):
        ranged hit formula (vanilla DEX x 9, old DEX x 10, custom formula via `src/formula.rs` like
        `melee-accuracy`), enemy ranged resistance (vanilla / pre-nerf / scale / custom), ranged damage scaling,
        maybe equipment ranged bonuses, early ranged weapon damage and the hidden per-level ranged damage
        bonus (the author's alternatives in the 1.0.7 patch-notes comments: 1.0.7 made every monster take
        20% less ranged damage). RE: what exactly changed in 1.0.6 and 1.0.7 (`tools/pattern-diff.py`,
        the uk4 Ghidra project vs. the 1.0.7 one).
- [ ] `forgetfulness-potion`: move the last Potion of Forgetfulness out of the Tower (point of no return, <30 min
      before the end). **User's choice (2026-12-11): duplicate it, one copy in Soulforge and one in The
      Furnace** (read as: the Tower copy goes; confirm if the user meant to keep it too). RE first: how map
      pickups are placed and whether the save records them (an existing save must not lose or double the
      potions; may only work for areas not yet visited).
- [ ] `alchemy-recipes`: recipes that turn two lesser potions into one stronger potion restore less than the two
      inputs. Change them to augment one lesser potion: e.g. Empty Flask + Potion of Minor Healing + Crimsonspire
      Berries -> Potion of Healing (same for mana and stamina). Mushroom Stew: make Hearty Mushroom Stew an
      upgrade of the small stew (e.g. add a mushroom + another berry) instead of the same food per mushroom.
      Numbers from the earlier post (1.0.5): Minor Mana 12-17 (avg 14.5), Mana 17-25 (avg 21), so two Minor
      Mana (29) crafted into one Mana (21) lose 8 and a flask; stews: 2 mushrooms -> 1 food, 4 -> 2 food.
      Alternative from that post: the big stew gives more food but is found later.
      Data patch of the recipe defs; check `learned-recipes` (learned state, `_dvojka` twins) and UKMF
      coexistence.

### From the earlier post, "Some thoughts on the game balance" (2026-11-15, game 1.0.5)

Check each against 1.0.7 first; some may have changed since. Same rules as above (own mod each, balance mods
off by default; QoL ones on by default, as usual).

- [ ] Larger potions and the two stews: merged into `alchemy-recipes` above.
- [ ] `dex-crit`: crit chance from DEX is tiny (10 DEX = 1% melee crit, 14 DEX = 2% ranged). Raise it to
      DEX / 2 or DEX / 3 (setting; author's numbers), or a custom formula. Only against crit-susceptible
      enemies, as now. Check whether `hidden-stats` shows the DEX crit part; add a row if not.
- [ ] Melee/ranged protection is never explained (QoL). `hidden-stats` already shows armor vs melee
      (0x134 + 0x140) and vs ranged (0x134 + 0x144); check the rows' descriptions say that protection adds to
      armor against that attack kind, and consider a line in the item tooltip.
- [ ] `spell-impact` (cosmetic): Fireball and other area spells end with a few sparks; give them an explosion
      effect on impact. RE: the projectile/effect sprites and whether the game has an explosion effect to reuse.
- [ ] `no-starting-skill` (QoL): character creation forces a skill pick (an unarmed Thief must take a
      dagger/sword skill). Allow finishing a character with the point unspent. Known workaround: change the
      class in the editor and skip the skill (Neo007 in the thread), so the game already handles a hero with
      no skill.
- [ ] `quickshot` (Ranger): at max level only 40% chance to shoot twice; feels like 60% wasted stamina. Make
      the second shot guaranteed like Warrior's Flurry Thrust, or a higher chance (setting).
- [ ] `ranger-unarmed` (Ranger): Rangers have 3 skills usable unarmed vs. the Thief's 5, and the Ranger's
      Cloak of Swiftness raises only ranged crit, not melee. Make it raise melee crit too (setting).
- [ ] `stillstrike` (Ranger): unlocked at level 4, 45% chance to paralyze for one turn, 3-turn cooldown, no
      other effect, useless in melee; Wizard's Arcane Lock is 100% paralyze plus stun, earlier. Raise the
      chance and/or duration (settings); maybe an extra effect.
- [ ] `scarlet-shackles` (Blood Mage): its paralyze is melee-only and wears off before the party can move away.
      The author later called it a minor side bonus (it also stops Burrowers burrowing; the 100% bleed is the
      point), so low priority: a longer paralyze (setting) at most.
- [ ] `blood-lance` (Blood Mage): Bloodfall beats Blood Lance: blood damage items add a flat bonus that
      Bloodfall applies three times per hit, and with bones it costs nothing. Options: a higher bone cost for
      Bloodfall, or Blood Lance pierces enemies on several tiles in a line (author's ideas). Note: Bloodfall is
      close range only, Blood Lance is ranged (trismegistus).
- [ ] `bone-count` (QoL, on by default): show the party's bone count in the HUD, in the empty space under a
      Blood Mage's HP bar (where others have mana/stamina). Bones = Item type 16, count +0xd0 (bloodmage-cost
      already scans them); fits next to the `bloodmage-cost` badge or `party-numbers`. The author also asked
      the developers (2026-11-19) whether it's possible.

## 10. Players' feature requests ("Over a Month in Underkeep!", 2026-12-11)

Source: the developers' announcement "Over a Month in Underkeep!" (Rake in Grass, 2026-12-11, with patch 1.0.7),
which asked players for "ONE feature you'd love to see added"; its comments, pages 1-2 (22 comments):
<https://steamcommunity.com/app/2411200/eventcomments/564801682560730862>. The announcement also says the
developers will look at skill balance and equipment requirements next, then port the game to other platforms, and
that mods are a good way to get changes that don't fit their vision.

User (2026-12-11): every suggestion goes in the backlog; we sort out which are solid improvements together. Nothing
below is decided yet. Each is tagged **moddable**, **done** (an existing mod covers it) or **content** (new
maps and story: out of reach for this project, listed so nothing is lost; maps go to the sister project
`underkeep-map-editor`). Equipment, races and classes were first filed as content and moved to moddable on
2026-12-11 (user): they are defs plus pictures plus, for classes, code, and the save question below decides them.

Moddable:

- [ ] **Saves and new defs (research first; decides `new-equipment`, `new-races`, `new-classes`).** Mods
      never alter saves, but the game itself writes a new item in a bag, or a hero of a new race or class, into
      the save. Find out: how a save refers to items, races, classes and skills (def name like
      `item_battle_axe`, or an index into a def list, where an added record could shift others); what the game
      does on load with a reference it can't resolve (crash, skip, default); whether the save copies item stats
      or rereads the def. Then design the fallback for a save made with the mod and loaded without it (e.g. map
      an unknown item to its `parent` def on load, or refuse cleanly with a message). Saves are DfT like the defs
      (`save_1`, `save_auto` reach DefTable_Parse, §3), so the `dft` crate can read them. Also check how levels
      refer to entities (`last_static_entity_id`; the save likely records opened chests and dead enemies by
      entity id), which matters for the map editor too.
- [ ] `new-equipment` (CatPrince: "more equipment, as much variety as possible"): new items as data patches. An
      item def inherits from a `parent` and names its picture in `icon` (done.md, `weapon-swap` icons), so a
      new item can be a copy of an existing one with its own name, stats, requirements and an existing icon.
      Effects the game already has (element damage, stat bonuses, procs) are fields; a new kind of effect needs
      code. Where they appear: shop stock, loot tables, or placed in levels. Text through `text_*_en` patches.
      Original icons possible later (no game art in the repo). Blocked by the save research above.
- [ ] `new-races` (CatPrince, Romegotti): a race as data: stat ranges, traits, portrait set. New combinations of
      existing traits are a data patch; new portraits share the problem of `custom-portraits` (original art or
      runtime recolors). Pairs with `stat-allocation` (per-race min/max) and `race-traits`. Blocked by the save
      research above.
- [ ] `new-classes` (CatPrince, e.g. a warrior-mage who enchants a sword with fire or lightning): the hardest:
      a skill tree, skill defs, class screen layout, text and skill behaviour. Skills built from existing
      effects may be data; new behaviour needs combat hooks. Several mods' worth of RE; maybe start with one
      new skill for an existing class. Blocked by the save research above.
- [ ] `stat-allocation` (character creation; the most asked-for: Burnsie, seconded by TZODnmr2K5 and CatPrince):
      replace the stat reroll with point allocation. Burnsie: the reroll cycles through 25 points for some races
      and 24 for others; make it 25 for all, with racial minimums and maximums, and let players spend them.
      CatPrince adds bonuses, penalties or limits by race and class. Settings: total points (25), per-race
      min/max (defaults from the game's roll ranges), maybe "keep the reroll button too". RE: the creation
      screen's roll function and the race stat ranges; how 1.0.6's respec (Patch 1.0.6 "Character Respec Is
      Here!") treats base stats; the screen needs +/- controls (overlay, or reuse the game's widgets).
- [ ] `skill-cycle` (Aldin): right-click a hero's skill slot to cycle through their learned active skills, in
      the spirit of 1.0.7's right-click weapon swap. Check against `extra-skill-slots`, whose right-click on its
      own slots opens the skill panel: same gesture, different slot, so no clash, but the two should feel
      consistent. Gamepad: maybe a modifier binding.
- [ ] `inventory-sort` pinned items (Skinner): sort "manually or automatically", with bones first so their
      count shows at a glance, and the Mortar & Pestle near the front. Extension of the existing mod: a setting
      listing item types or names to put first (default: none, or bones + Mortar & Pestle). Ties in with §9
      `bone-count` (bones in the HUD), which answers the same wish.
- [ ] `race-traits` (Pysassin): race choice feels meaningless (Slug's fire weakness never mattered, Raven traits
      never felt like anything). A balance mod (off by default) that scales racial traits up; settings per race.
      RE: where race traits live (race defs, data patch first). Ties in with CatPrince's request for bigger
      race and class differences.
- [ ] `post-game` (lilBugger): keep exploring after the ending, e.g. to hunt missed enemies for the level-15
      achievement, without a new run or an old save. RE: what the ending does (credits, back to the menu, the
      save it writes) and whether the party can be put back in the dungeon afterwards. Probably hard; check
      feasibility before deciding.
- [ ] `ranger-hunting` (Xenos): Rangers can get food from hunting when broke, for class identity. Possible
      shape: Ranger kills of beasts drop meat (loot-table data patch or a kill hook), or a Ranger skill that
      makes food. A pet (Xenos's alternative) is content.
- [ ] `custom-portraits` (CatPrince; Romegotti asks for a race "not disgusting to look at"): more character
      portraits, or a portrait editor. Moddable part: load extra portrait images from a folder next to the mod
      and offer them at creation (and maybe on an existing hero). RE: how portraits are stored per hero (index
      into a list, or a texture name) and whether the save can hold a non-vanilla one; mods never alter saves,
      so a custom portrait must fall back cleanly when the mod is off. No game art in the repo.
- [ ] `tavern-crow` (GeusedBetel): an option to kill the crow in the tavern. Low value, likely a joke; RE only
      if it turns out cheap (is the crow an NPC or a decoration?).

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
