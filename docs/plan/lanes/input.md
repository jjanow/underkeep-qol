# Lane `input` (night run 2026-12-12): skill-cycle, inventory-sort pins

Branch `worktree-agent-a97b74954f882c8c2`. Game 1.0.7 (Steam). Addresses are 1.0.7 VAs.

## 1. `skill-cycle` (new mod, QoL, on by default)

What it does: the mouse wheel over a hero's skill slot (`face_hand_slot_2`, 4, 6, 8) switches the hero's
selected skill to the next (wheel down) or previous (wheel up) one, in the order of the game's skill picker:
learned active class skills, then the skills of items in equipment slots 0..10. Right-click on the slot is
untouched (the game's picker). The wheel event over the slot is swallowed (the game does nothing with it there).

Findings (verified in code; in-game results below):
- The slot function 0x14021eae0 opens the picker (UI event 0x1a) on right-click when `bVar1` holds:
  `can_queue_hero_action(2)` (0x140141c50) **or** the HUD's own input check (not `HudInputBlocked`
  0x1400545b0, game state 0x14043eb50 != 3, menu state 0x140440780 == 0, HUD modal 0x1404435bc == 0, HUD mode
  0x140442598 in 1..3, 6..9 or 10), and interaction mode 0x140444ee4 == 0. The mod uses exactly that gate (plus
  game state 4 = playing), so the wheel switches skills whenever the game would let the player open the picker,
  in or out of combat, and never during target selection or with the skill panel open.
- The write is the 8-byte pair at Hero+0x288, (state index, -1) or (-1, equipment slot), as the picker 0x140209070
  writes it. The current pair is read the way the game reads it (index if in range, else the slot). An unknown
  current pair (nothing selected, or a passive) starts at the first choice going forward, the last going back.
  One skill: no change ("nothing to switch to" in the log). The game's "ui_slot_selected" sound
  (0x140136c20, `void ()`, optional pattern) plays on each switch, from the frame hook.
- Patterns (all unique in 1.0.7): `can_queue_hero_action` (as extra-skill-slots), `input_blocked` and
  `hud_modal` (as inventory-sort), `slot_selected_sound` (new, optional). Hero array via the runtime's
  `savehook::party_heroes()`; game state, HUD mode, menu and interaction via `hud::state()`. No hooks.
- Settings: `reverse` (bool, off: wheel down = next), `sound` (bool, on).
- Interplay with `extra-skill-slots`: its round-action swap of Hero+0x288 runs inside one detour call, and its
  target-selection swap is kept only while interaction mode is 1, when skill-cycle is gated off. Edge case: a
  wheel turn in the 0.5 s after a target pick (extra-skill-slots' settle window) changes the pair, so
  extra-skill-slots then leaves it (it restores only if the pair is still its own): the player's new pick wins.

`extra-skill-slots` decision (consistency): its HUD buttons now take the wheel too (new setting `wheel_cycle`,
on): wheel over an extra slot's button assigns that slot the hero's next/previous skill from the same list the
game's picker offers (`assignable_skills`), same direction as skill-cycle. The wheel reaches `on_input` over
egui buttons (the router hands wheel events to mods whenever the mod menu is closed). Each mod works with the
other off.

## 2. `inventory-sort` pinned items

Settings (new):
- `pinned` (string, default `"bone, mortar"`): comma-separated; an item type name of the game's
  `ItemTypeFromString` 0x1400bb260 (weapon 1, shield 2, ring 3, amulet 4, armor 5, belt 6, helmet 7, gloves 8,
  boots 9, cloak 10, potion 11, food 12, coins 13, book 14, mortar 15, bone 16, consumable 17, key 18, recipe 19;
  a plural `s` is accepted) or the start of an item definition name (`item_bones`). Empty = no pins.
- `pin_place` (enum `top` / `section`, default `top`).

Mortar and Pestle: item type `mortar` = 15 (verified in ItemTypeFromString), category 7 ("everything else"),
the same section as bones (type `bone` = 16). So research.md's "inferred" is now verified.

- `section`: the mod's sort orders (category, pin rank, item type, price, name, count, seq): pins lead their
  own section when the player sorts. No hook.
- `top`: a plain detour of the grid comparator 0x14019a230 (`bool (Entry*, Entry*)`, pattern unique). For the
  party inventory only, pin rank first, then the game's (category, seq). The sort is MSVC `std::sort`
  (0x140286a40): its insertion sort compares a stack copy against array elements, so a call counts as party
  inventory when **either** argument lies in the party inventory's entry array. Shops, chests and other grids
  pass through. Pins stay on top automatically (every layout rebuild sorts), not only after a Sort. The mod's
  own sort uses (pin rank, category, ...) in this mode, so after renumbering the game's detoured sort keeps
  exactly the mod's order (unit test `game_sort_agrees_after_renumbering`).
- Pins empty, or `section`: the detour calls the original at once (vanilla order by construction).
- Both layouts 0x14019acc0 / 0x14019af90 draw a section header whenever the item's category differs from the
  last header's, so with pins on top the pinned items get a header of their own category at the top and that
  category's header shows again further down. In-game look: below.
- A change of `pinned` / `pin_place`, loading and unloading the mod flag the inventory listeners
  (`InventoryView+0x100`) so the panels re-sort at once.
- The 1.0.7 fix on main (sort on every character sheet tab, modes 6..9) is untouched.

## In-game tests (2026-12-12, one launch, ~10 min, Proton)

Release DLL of this branch; `save_quick` (Fangroot Forest, party Flandall paladin / Slimethor voidcaller / Raven
and Creaux archers, 95 inventory entries incl. item_bones01..06 and item_mortar) patched before launch so Raven's
Cloak of Swiftness is level 0; restored afterwards, with config.toml and the DLL. `uk_qol.log`: every pattern
of the three mods resolved (grid_compare 0x19a230, slot_selected_sound 0x136c20), no miss, no panic.

inventory-sort:
- Default (`pin_place = "top"`, `pinned = "bone, mortar"`): right after loading, before any sort, the inventory
  panel shows an "Other" section on top with the six bone stacks and the Mortar and Pestle, then Weapons. Scrolled
  down, a second "Other" header follows Food with the remaining other items (as expected from the layout code;
  looks like a normal section). Log: mortar is item type 15, category 7.
- Z: "sorted 95 entries"; entries 0-5 bones, 6 mortar, 7.. weapons by price. Z again and the Sort button:
  "already sorted" both times (the detoured game sort keeps exactly the mod's order).
- config.toml `pin_place = "section"` (live reload): the panel re-sorted at once, Weapons on top again (pins only
  on Sort in this mode). Z: sorted; Other section starts with the bones and the mortar (screenshot), then scrolls,
  gems, tools, herbs. Sort button: "already sorted".
- `pinned = ""`: Z sorted Other by item type as before this change (scrolls 14, mortar 15, bones 16). With
  `pin_place = "top"` and empty pins: Weapons on top (game order), Z "already sorted".
- Not tried: a shop or chest grid while pins are on top (the detour passes through any entry outside the party
  inventory's array; unit-tested with a fake second inventory); the gamepad sort binding.

skill-cycle:
- Wheel down over Flandall's skill slot: Stun Undead -> Lay on Hands (slot icon and the game's tooltip changed).
  Further turns: Righteous Strike (state 4) -> the Runeguard Tunic's item skill (pair (-1, 3)) -> wraps to Stun
  Undead; wheel up goes back. 4 choices = exactly what the game's picker lists (right-click opened it afterwards:
  same four, the current one highlighted).
- Slimethor: 3 choices (Void Mend, belt skill slot 8, Ring of Lightning Bolt slot 10; his auras are passive and
  skipped), cycling and wrapping both ways.
- Raven (one active skill after the patch) and Creaux (one active skill): "nothing to switch to (1 choices)",
  no change.
- Right-click still opens the game's picker, in and out of combat; the wheel with the picker open does nothing.
- Combat (Burrower): wheel switched Slimethor to the ring's Lightning; a left click on the slot cast it
  ("Slimethor hits Burrower for 11 [lightning] damage", the slot went on its 20-round cooldown). Wheel on a hero who
  had acted worked once the round finished; one turn sent while the round was still resolving did nothing.
- Void Mend's "Who to cast on?" target pick open: the wheel over the slot did nothing.
- The "ui_slot_selected" sound was not checked by ear (the call is made; no crash).

extra-skill-slots `wheel_cycle`: wheel over Flandall's extra slot 1 button: Lay on Hands -> Righteous strike ->
the Runeguard item skill (log "slot 1 = ... (wheel)", the button label changed to SB); the hero's own slot
didn't change.

## README paragraphs (ready to paste)

```
### `skill-cycle`

Turn the mouse wheel over a hero's skill slot (the slot beside the weapon on each portrait) to switch that
hero to their next skill (wheel down) or previous one (wheel up), in the order of the game's own skill list:
learned active skills, then the skills of equipped items. Right-click on the slot still opens the game's skill
list. Works whenever the game lets you open that list, in combat too; not while you pick a target. On by
default.

- `reverse` (off): wheel up for the next skill instead.
- `sound` (on): the game's click sound on each switch.
```

```
`inventory-sort`, new: pinned items. `pinned` (default `bone, mortar`) lists item types (bone, mortar,
potion, key, ...) or the start of item names (item_bones) to put first, in that order. `pin_place`: `top`
(default) keeps them at the very top of the inventory, ahead of the weapons, all the time (their section's
header then shows twice); `section` puts them first inside their own section when you sort. Empty `pinned`:
the game's order.
```

```
`extra-skill-slots`, new: the mouse wheel over one of the HUD buttons switches that slot to the hero's next or
previous skill (setting `wheel_cycle`, on).
```

## For the coordinator

- Shared files touched: workspace `Cargo.toml` (member + dependency `uk-qol-mod-skill-cycle`),
  `crates/proxy/Cargo.toml`, `crates/proxy/src/lib.rs` (BUILTIN list, appended after blood-lance).
  `.github/workflows/build.yml` lists every mod crate in its Windows clippy step; `-p uk-qol-mod-skill-cycle`
  is not added there (lanes don't touch CI): add it at merge.
- No runtime changes. New detour: inventory-sort on 0x14019a230 (nobody else hooks it).
- Pre-existing oddity, left alone: extra-skill-slots' `g_interaction_mode` pattern and the runtime's core one
  resolve to 0x1404435bc (the same dword inventory-sort calls `hud_modal`); it does behave as the interaction
  mode (1 target pick, 4 skill panel, 5 shop).
- Mod versions not bumped (the release bumps them).
