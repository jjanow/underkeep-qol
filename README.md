# Underkeep QoL

A mod loader and a set of quality-of-life mods for **Underkeep**, for the
**Steam** version of the game, on Windows and on Linux / Steam Deck (Proton).

**Questions, ideas, or just retro RPG talk?** Join the Discord server
[Disassemble Your Party](https://discord.gg/EWZm3q2znf).

Underkeep has no official mod support. This project adds it in a way that:

- **never modifies the game's own files**, so Steam's *Verify integrity* and
  game updates can't break or undo it, and uninstalling is just removing one
  DLL;
- **survives game patches**: mods find the code they change by byte patterns,
  not fixed addresses. A mod whose patterns aren't found on your game version
  turns itself off and says so, and the game still starts normally;
- **keeps your saves loadable without the mods**: the save file format is never
  changed. Anything a mod has to remember lives in a separate file next to the save.
  One exception, off by default: items from [`new-equipment`](#new-equipment) need
  uk-qol installed to load (read its section before uninstalling).

**Status:** released. The current version is
[1.1.3](https://github.com/jjanow/underkeep-qol/releases/latest), for the
current game version, 1.0.8. Older game versions aren't supported: Steam
always updates the game to the latest version. Everything is tested on Linux with
Proton (Proton runs the game's Windows build); native Windows hasn't been tested.
Every mod has been tried on game 1.0.7 with Proton, and the mods game 1.0.8 touched
(`dex-crit`, `ranged-balance`, `race-traits`, `stat-allocation`) again on 1.0.8; what a mod's test didn't
cover is in its section (for example `new-equipment`'s uninstall case, the
hostile path through `pre-ending-save`'s wizard meeting, and pad input on
`stat-allocation`'s buttons). The manager keeping other launch options when it
sets ours (new in 1.0.14) is unit-tested only. `weapon-swap` is
retired since game 1.0.7 added weapon sets (see its section). Steam Deck and macOS bottles are
expected to work but haven't been tested; reports are welcome in the
[issues](https://github.com/jjanow/underkeep-qol/issues).

## Mods

| Mod | What it does |
|---|---|
| `bloodmage-cost` | Choose how Blood Mages pay for spells: bones, or their own health. |
| `inventory-sort` | Sort an inventory with one key press or button. |
| `weapon-swap` | Retired (the game has weapon sets since 1.0.7): gives weapons left in its old second weapon slot back to the party inventory. |
| `extra-skill-slots` | More active-skill slots per hero, so you stop swapping skills in and out. |
| `skip-logos` | Go straight to the main menu: no studio and audio logos at startup. |
| `borderless-compat` | Borderless fullscreen stays a real borderless window (fast Alt+Tab, HDR works) instead of taking over the screen. |
| `item-highlight` | Items on the ground, containers, switches, objects you can still use and things you can break glow in the dungeon view, each group in its own color; **H** turns it off and on. |
| `melee-accuracy` | Melee hit chance from the hero's stats, as ranged hit chance comes from Dexterity: a bonus from the weapon's stat, a ranged-style Strength + Dexterity formula, or your own formula. **Off by default**: it changes the game's balance. |
| `learned-recipes` | Recipes you have already learned get a green check mark on their icon in the inventory and in shops, and every recipe's tooltip says **Learned** or **Not learned yet**. |
| `shop-sort` | The merchant's list in every shop stays sorted: swords together, axes together, helmets together, boots together, and so on, cheapest first. |
| `party-numbers` | Each hero's health and stamina, mana or Zeal as numbers on the portrait bars (34/50, 34 or 68%), so you don't have to open the character sheet to check them. |
| `enemy-health` | Each enemy's health as numbers (23/40, 23 or 58%) with the game's own enemy health bar, and under it the selected hero's real chance to hit, the enemy's armor, evasion and resistances. **Off by default**: the game shows only the bar. |
| `hidden-stats` | The stats the game keeps hidden, added to each hero's stats page: hit chances, damage bonuses, armor ignored, armor against melee and ranged attacks, evasion cap, void resistance, element and spell bonuses, healing bonuses, immunities and more, each with a description. |
| `item-cooldowns` | An item's tooltip shows how many turns its ability still needs before you can use it again (or **Ready**), so you can check a belt or ring in your bag without equipping it. |
| `bone-count` | A Blood Mage's spells cost bones: the party's bone count under each Blood Mage's portrait. |
| `skill-cycle` | Turn the mouse wheel over a hero's skill slot to switch to their next or previous skill. |
| `no-starting-skill` | Character creation no longer forces a starting skill: the hero keeps the point to spend later. |
| `stat-total` | A new hero's four base stats add up to the same total (25 by default) whatever the race. |
| `stat-allocation` | Point-buy at character creation: - and + buttons move base stat points between STR, DEX, END and WIS within the game's limits for the race and class. |
| `custom-portraits` | Your own hero portraits: PNG pictures from a folder, offered at character creation; saves keep a game face, so they load without the mod. |
| `new-equipment` | 11 new weapons, armor pieces and rings in the shops. **Off by default**; read its section before uninstalling uk-qol. |
| `pre-ending-save` | Two extra saves to keep exploring: "Before the Tower" when the Tower's door to the outside shuts for good, and "Before the ending" when an ending starts. Your own saves are never touched. |
| `minimap-notes` | Your own map notes show on the minimap too, as their flag (no text), so a note like "trap" warns you before you walk into it. |
| `provoking-shout` | While Provoking Shout lasts, the Warrior is also immune to critical hits. **Off by default** (balance). |
| `divine-guard` | Divine Guard's Armor lasts longer at higher skill levels (1 to 5 turns by default). **Off by default** (balance). |
| `invisibility-cooldown` | Invisibility gets a cooldown (3 turns by default), so it can't hide the party every single round. **Off by default** (balance). |
| `quickshot` | Quickshot's second shot is certain (or the chance you set). **Off by default** (balance). |
| `ranger-unarmed` | Cloak of Swiftness also raises melee critical hit chance, which unarmed hits use. **Off by default** (balance). |
| `stillstrike` | Stillstrike paralyzes more often and for longer. **Off by default** (balance). |
| `alchemy-recipes` | Upgrade recipes take one lesser potion plus berries instead of two potions; the Hearty Mushroom Stew is made from the small one. **Off by default** (balance). |
| `spell-impact` | Fireball ends in an explosion instead of a few sparks. Looks only. **Off by default**. |
| `scarlet-shackles` | Scarlet Shackles' paralyze lasts 2 rounds (setting) instead of 1. **Off by default** (balance). |
| `feel-the-flow` | Feel the Flow also feeds the Wizard mana by skill level: per kill (default), per weapon hit, or cheaper spells. **Off by default** (balance). |
| `dex-crit` | More crit chance from Dexterity (Dexterity / 3 by default, / 2, or your own formula); the character sheet shows it. **Off by default** (balance). |
| `riposte` | Riposte's counterattack gets extra hit chance per level and also fires when the Warrior dodges. **Off by default** (balance). |
| `flame-of-conviction` | Flame of Conviction's damage per Zeal grows with skill level (3, 4, 5, 6, 8 by default); the tooltip shows it. **Off by default** (balance). |
| `blood-lance` | Blood Lance options: hit the whole group on the target's tile, and pierce to the enemies behind it. **Off by default** (balance). |
| `ranged-balance` | Control the last two updates' ranged nerfs: turned on, Dexterity x 10 for ranged hit chance again and 20 points off every enemy's ranged resistance, or your own formulas. **Off by default** (balance). |
| `race-traits` | Stronger racial traits, a setting per race (Fast Learner, Deep Sight, Beastwarden, Stonebound, Eye Stalks, Twisted Blood). **Off by default** (balance). |
| `ranger-hunting` | Beasts can drop a Ham, by default when a Ranger lands the last hit. **Off by default** (balance). |
| `forgetfulness-potion` | The last Potion of Forgetfulness moves out of the Tower (past the point of no return): one in Soulforge's Outer Halls, one in The Furnace. **Off by default**. |

Details for each are in [Mod designs](#mod-designs).

## Screenshots

In game: the **Sort** button on the inventory, the Blood Mage's **HP** badge
and the extra skill slots (**BL**, **FI**, **+**) next to each hero's skill
slot.

![The game's HUD with the mods' buttons](docs/screenshots/hud.png)

The mod menu (F10):

![The in-game mod menu](docs/screenshots/mod-menu.png)

The manager: compatibility with your game build, and each mod's settings.

![The manager](docs/screenshots/manager.png)

![The settings of two mods in the manager, Divine Guard duration and Enemy health](docs/screenshots/manager-settings.png)

The in-game screenshots show Underkeep's own art, © Rake in Grass and its
publishers, used here only to show what the mods do.

## Installing

Downloads are on the [releases page](https://github.com/jjanow/underkeep-qol/releases).
Each release has the manager for Windows, Linux and macOS, the loader
(`uk-qol-runtime-windows-x64.zip`, one `winmm.dll`) and `SHA256SUMS`. You
only need the manager: it downloads the matching loader itself, or uses a
`winmm.dll` placed next to it.

Close the game first; the manager won't change files while it runs.

**Windows**

1. Download `uk-qol-windows-x64.exe` and run it.
2. It finds the game (or click **Browse…** and pick the folder with
   `underkeep.exe`). Click **Install**.
3. Start the game from Steam. **F10** opens the mod menu.

**Linux (Proton)**

1. Download `uk-qol-linux-x64.tar.gz`, unpack it and run `uk-qol`
   (`./uk-qol gui` from a terminal).
2. Click **Install**.
3. The game needs one Steam launch option, so Proton loads the mod loader:
   `WINEDLLOVERRIDES="winmm=n,b" %command%`. With Steam closed the manager
   can set it for you (**Set it in Steam for me**); otherwise click **Copy**
   and paste it in
   Steam, under the game's *Properties → General → Launch Options*.
4. Start the game. **F10** (or **L3+R3** on a gamepad) opens the mod menu.

**Steam Deck**: switch to Desktop Mode and follow the Linux steps, then go
back to Gaming Mode and play. Open the mod menu with **L3+R3**.

**macOS (CrossOver, Whisky, Wine)**: download `uk-qol-macos-arm64.tar.gz`,
run `uk-qol`, choose the game folder inside the bottle and click
**Install**. Then set a DLL override in the bottle: open its Wine
configuration (*winecfg*), and on the *Libraries* tab add `winmm` and set it
to *Native then Builtin*. Without it the bottle uses Wine's own winmm and no
mod loads. Checked in a Wine prefix with that override, not on a Mac.

**By hand**: unzip `winmm.dll` from the runtime zip into the game folder
(next to `underkeep.exe`), plus the launch option above on Linux. To remove
it, delete that `winmm.dll` and the `uk_qol` folder.

From the command line the same is `uk-qol install` (add
`--set-launch-option` on Linux); `uk-qol help` lists every command.

**Updating**: the manager checks for a new release when it starts and asks
before updating itself, the loader and the mod patterns (`uk-qol update`
from a terminal).

**Uninstalling**: if you used weapon-swap's second weapon slot before game
1.0.7, load and save each save that had a weapon in it first, so the weapon is
back in the game's save (see [`weapon-swap`](#weapon-swap)). If you used
[`new-equipment`](#new-equipment), pick up or sell its items lying on a level's
floor first (see its section). Close the game,
then **Uninstall** in the manager (`uk-qol uninstall`). On Linux remove the
launch option too. The files next to your saves are kept, so reinstalling
later brings the mods' state back.

**If the game misbehaves**: hold **Shift** while it starts to run it with
every mod off. After a game update a mod may turn itself off until its
patterns are updated; the mod menu says which one and why.

**With other mod loaders**: this loader can be installed next to another
one, such as the Underkeep Mod Framework (a `version.dll` that changes the
game's data and loads mods from a `mods` folder). They use different DLL
names, and the framework itself doesn't change the game code our mods
hook. Its mods can bring their own DLLs, though: if one of those changes a
function a mod here needs, that mod turns itself off and the mod menu says
why. Since 1.1.1 our hooks go in once the framework has started its
mods, on top of theirs, so its mods find the game's code as shipped
(checked in game with Awakened Evil 1.9.2: its save check, enchanting and
every other feature stay on, and our mods all load). On Linux each needs its own DLL
override, in one launch option:
`WINEDLLOVERRIDES="version=n,b;winmm=n,b" %command%`. The manager's **Set
it in Steam for me** adds ours to an override that is already there and
keeps your other launch options. Two limits when both are installed:

- The framework writes the game data its mods change as whole definitions
  that load after the game's own. When one of its mods changes a
  definition that a mod here also changes in memory (the text that
  `learned-recipes` adds, or your own `uk_qol/patches`), the framework's
  version wins. `learned-recipes` then shows its lines in English.

This was checked by reading the framework's documentation and its DLL, not
by playing with both installed. `uk-qol report` lists other loaders it finds
in the game folder; please include it if something goes wrong with both.

## How it works

```
underkeep.exe ──loads──> SDL3.dll / fmod.dll ──import──> winmm.dll  (our proxy, in the game folder)
                                                            │
                                                            ├─ forwards every winmm call to the real system winmm.dll
                                                            └─ starts the mod runtime (uk_qol)
                                                                 ├─ identifies the game build (exe hash)
                                                                 ├─ loads enabled mods from  mods/
                                                                 ├─ resolves each mod's byte patterns, installs hooks
                                                                 ├─ patches game data in memory as it is loaded
                                                                 └─ draws the in-game overlay (settings, buttons)
```

### 1. Loader: a proxy `winmm.dll`

The game exe imports only `SDL3.dll`, `fmod.dll`, `steam_api64.dll` and core
Windows DLLs. `SDL3.dll` and `fmod.dll` both import `winmm.dll`, which isn't a
Windows "KnownDLL", so Windows (and Wine) look for it in the game folder first.
Our `winmm.dll` forwards all of winmm's exports to the real one in the system
folder and starts the mod runtime on a separate thread.

Why not the alternatives:

- Replacing `SDL3.dll`, `fmod.dll` or `steam_api64.dll` means overwriting game
  files, which updates and file verification put back.
- An external injector would need to run every time you start the game.

On **Linux** (Proton) Wine prefers its built-in winmm, so the game needs a DLL
override. In Steam, *Properties → Launch Options*:
`WINEDLLOVERRIDES="winmm=n,b" %command%`

Windows needs no extra setup for this (it looks in the game folder first).
Tested under Steam (Flatpak) with Proton: the runtime loads in game version 1.0.8 and audio, gamepad,
save/load and quit work normally.

The manager sets this up or prints the exact line to paste.

### 2. Mod runtime

Written in Rust, built as a Windows DLL (`x86_64-pc-windows-gnu`, cross-compiled
from Linux too).

- **Build detection.** Identifies the game build by the exe's SHA-256, so each
  build is treated as its own binary, and reads the version string the title
  screen shows (`version 1.0.8`). Both go into the log and bug reports.
- **Byte-pattern scanning.** Each mod lists the functions it needs as patterns
  with wildcards (`48 8B ?? ?? 0F 85 ...`) plus how to get from the match to the
  target. Patterns are resolved once at startup, on the exe file as shipped
  (so hooks other software already put in don't hide them), and the hooks go
  in when the game's own startup begins, after other loaders' plugins. If a required pattern finds no
  match or more than one, that mod is disabled and the reason is logged and
  shown in the overlay. Other mods keep working.
- **Hooks.** Function detours and small in-place patches, applied and removed
  as a unit per mod, so a mod can be turned off at runtime. A game function
  several mods need is hooked once by the runtime, which chains the mods'
  callbacks.
- **Data patches.** The game's definition files (`base/*.txt.rfile`, a binary
  "DfT" format) are patched in memory as the game reads them: change a value,
  add a record, move a HUD element. The files on disk are never touched.
- **Overlay.** The game renders with OpenGL through SDL3. The runtime hooks
  `SDL_GL_SwapWindow` and `SDL_PollEvent` (named SDL3 imports of the exe,
  redirected in its import table, not patterns) to draw an
  [egui](https://github.com/emilk/egui) overlay on the game's GL context and
  read input. **F10** (or **L3+R3** on a gamepad) opens the mod menu: enable
  and disable mods, change their settings, rebind their keys, see which ones
  failed to load and why. While it's open the game gets no input.
- **Hotkeys** are read from SDL input events, so they work the same with
  keyboard and gamepad and don't fight the game's own key bindings. Each mod's
  keys are configurable (`S`, `Shift+1`, `Pad:Y`, `Pad:LB+Pad:X`, …), and a
  key a mod handles never reaches the game. Hotkeys are off while you type in
  a game text field.
- **Logging** to `uk_qol/uk_qol.log` in the game folder. The first line names
  the version and the git commit of the build.

### 3. Mods

Each mod is one folder with a manifest:

```
mods/
  bloodmage-cost/
    mod.toml          # id, name, version, author, description
                      # supported game builds, conflicts, dependencies
                      # settings schema with defaults (drawn in the overlay)
    patterns.toml     # named byte patterns, per build if they differ
    patches/          # in-memory data patches for rfile definitions
```

Built-in mods are compiled into the runtime (Rust modules behind a common
`Mod` trait: `on_load`, `on_unload`, `on_frame`, `on_input`, `on_save`,
`on_load_save`). The folder layout and manifest are the same so that
data-only mods (patches, no code) can be dropped in by anyone later.

User settings live in `uk_qol/config.toml` in the game folder, one table per
mod. The overlay edits the same file.

### 4. Save safety

- The game's save files are never rewritten by a mod.
- State a mod must keep (extra skill slot assignments, per-hero toggles) is written to a sidecar file next to the
  save, keyed by hero, whenever the game saves (menu, quick save,
  autosave), and read when it loads. Deleting a save in game deletes its
  sidecar; a new game starts every mod empty.
- Saves always load without the mods (one exception: `new-equipment`, below). One leftover from before game 1.0.7:
  a weapon in weapon-swap's old second weapon slot exists only in the
  sidecar file until the mod gives it back to the inventory and the game
  is saved. See [`weapon-swap`](#weapon-swap).
- The one mod whose items the game itself writes into a save is
  [`new-equipment`](#new-equipment) (off by default): with uk-qol installed such
  a save always loads, but with uk-qol removed its new items vanish, and a new
  item lying on a level's floor stops that save from loading. Its section says
  what to do before uninstalling.
- The game keeps its saves in Steam Cloud storage (its log says "Save
  location: Steam cloud"); on disk they are `save_1`, `save_auto`, … in
  Steam's `userdata/<account>/2411200/remote/` folder, not in the game folder
  or the Wine prefix. The game writes them only through Steam's cloud API.
- Sidecars go there too, as `qol_save_1.toml`, `qol_save_auto.toml`, …,
  written through the same API, so mod state follows a save to other
  computers and the Steam Deck. The game's load list doesn't show them.
- Without Steam the sidecars are kept locally, in
  `uk_qol/saves/<Steam account id or default>/<save>.qol.toml` in the game
  folder. Local sidecars from older versions are moved into the cloud the
  first time the game saves or loads with Steam (the newer copy wins); the
  local files are kept in `uk_qol/saves/<account>/migrated/` as a backup.

### 5. Manager

**Underkeep QoL Manager**, a desktop app for Windows, Linux / Steam Deck and
macOS (CrossOver / Whisky bottles), built like Underkeeper: one self-contained
file, nothing else to install, dark and light mode.

- Finds Steam installs on its own (Steam libraries, Flatpak, Proton, Wine
  bottles), or lets you pick the folder.
- **Install / Uninstall** buttons. Getting weapons back from weapon-swap's
  old second slot before an uninstall is up to the player (see
  [`weapon-swap`](#weapon-swap)). On Linux
  it shows the launch option to paste, with a copy button, and checks whether
  it's set in Steam.
- A mod list with on/off switches and each mod's settings.
- A **compatibility** panel: your game build, and for each mod whether it works
  on it.
- **Updates itself** and the installed mods from this repository's GitHub
  releases, after asking, with SHA-256 checks.
- Refuses to install or change files while the game is running.

The same actions are available as a command line, for scripts and support:

```
uk-qol detect                  # find Steam installs (Steam libraries, Flatpak,
                               # Wine bottles), show the game build
uk-qol install [--game PATH]   # copy winmm.dll + runtime + mods, print/set the
                               # Linux launch option
uk-qol status                  # installed version, game build, which mods work on it
uk-qol enable  <mod>           # same as toggling in the overlay
uk-qol disable <mod>
uk-qol config  <mod> <key> <value>
uk-qol uninstall               # remove everything the installer added
uk-qol report                  # bundle log, config and build info for a bug report
uk-qol update                  # update the manager, loader and patterns from
                               # the latest release (asks first)
uk-qol reset-safe-mode         # turn the mods back on after safe mode
```

Install discovery and the DfT file parser are shared with
[Underkeeper](https://github.com/jjanow/underkeeper), the save editor.
Sister project: [underkeep-map-editor](https://github.com/jjanow/underkeep-map-editor), a map editor for
your own dungeons (early groundwork; custom levels will load through this runtime).

## Mod designs

### `bloodmage-cost`

The game's rule: Blood Mage spells consume bones, and when you have none they
cost the Blood Mage's own health. This mod adds a setting per Blood Mage:

| Mode | Behavior |
|---|---|
| `bones` (game default) | Use bones; health only when out of bones. |
| `health` | Always pay with health, keep your bones. |

Toggled with a hotkey while the hero is selected, or by clicking the badge on
the Blood Mage's skill slot (**B** for bones, **HP** for health; setting
`hud_badge`). Implementation: hook the bone check in
the spell-cost path (the opcode handlers for Blood Mage skills feed into it)
and report "no bones" in `health` mode, so the game's own health payment runs.

### `inventory-sort`

Sorts the open inventory (party stash or a hero's bag).

- Order: the game's own inventory sections (weapons, armor, jewelry,
  potions, consumables, food, keys, other, recipes) stay as they are; inside
  each, by item type, then value high to low, then name.
- Stackable items are merged into full stacks first.
- Equipped items and hotbar / quick slots are never moved.
- A hotkey (default **Z**: the game uses S), and a small **Sort** button
  drawn by the overlay in the inventory panel's top-right corner while a sort
  is possible (setting `hud_button`). The result shows on screen ("Inventory
  sorted", "Inventory already sorted"): the game already keeps the sections
  apart, so a small inventory is often already in order.
- Runs only when nothing is being dragged and no trade window is mid-transaction.
- Pinned items: setting `pinned` (default `bone, mortar`) lists item types
  (bone, mortar, potion, key, ...) or the start of item names (`item_bones`)
  to put first, in that order. `pin_place`: `top` (default) keeps them at the
  very top of the party inventory, ahead of the weapons, all the time (their
  section's header then shows twice); `section` puts them first inside their
  own section when you sort. Empty `pinned`: the game's order. Shops and
  chests are never changed.

### `weapon-swap`

**Retired.** Game 1.0.7 added its own weapon sets: every hero has a second
weapon and off-hand set, swapped with a right-click on a weapon slot, the
small switch buttons on the character sheet, **RT+X** on a gamepad, or the
control **Swap Weapons (Hero)**, for the selected hero (unbound on the
keyboard by default; to bind it, add a line such as
`control_swap_weapons x none gamepad_rtrigger+gamepad_x` to the game's
`game_config.txt`, which keeps the gamepad binding). The game's sets cover shields and two-handed
weapons, cost no turn, and are kept in the game's own save. So this mod's
second weapon slot ("slot II"), its keys, HUD button and settings are gone.

What it still does: before 1.0.7, a weapon in slot II was kept by the mod
in the save's sidecar file, not in the game's save. So that no weapon is
lost, the mod now gives them back:

- When you load a save whose sidecar holds a weapon in slot II, the weapon
  goes into the party inventory, with a message naming the weapon and the
  hero (also in the mod's section of the overlay menu and in the log).
- **Save the game afterwards.** The sidecar entry is cleared only when the
  game saves with the weapon in the inventory. If you quit without saving,
  the next load gives it back again; it is added once per load.
- Weapons the old mod had *parked* (their hero had left the party, or the
  sidecar didn't match its save) come back too. The old mod warned that
  those may already be in the party; check for a duplicate.
- If the game doesn't take a weapon, it stays in the sidecar and the message
  says so.

Once you have loaded and saved each save that had a weapon in slot II, you
can turn the mod off or uninstall it. Leaving it on does no harm: with
nothing to give back, it does nothing. Keep it on until then: while it's
off, a save's slot II weapons stay in its sidecar, and saving with the mod
off right after it gave a weapon back can give that weapon back a second
time on the next load.

### `extra-skill-slots`

Today each hero has one active-skill slot next to the basic attack. This mod
adds 3 more (configurable 1–5).

- New slots appear as small buttons in a column right of the hero's skill
  slot on the HUD, drawn by the overlay at the game's own layout positions
  and labelled with the skill's initials (the game's skill tooltip on
  hover). The
  game's layout can't take new slots (its code reads a fixed set of rects).
- Each new slot gets its own key binding (unbound by default, set in the
  overlay) for the selected hero, and its button casts it for that hero on a
  left click. Right-click (or a click on an empty slot) assigns a skill with
  the game's own skill panel; the mod's menu section has a list too.
- Assignments are stored in the save's sidecar file. Without the mod the hero
  just has their original slot.
- A cast from an extra slot goes through the game's own cast queue, the
  same path as its skill slot, so its checks apply ("Cooldown not finished
  yet!").
- A button turns red while its skill is on cooldown, and grey if the hero
  no longer has the skill, so you can see every option before you act. The
  menu list says "on cooldown" too.
- Hovering a button with a skill shows the game's own skill tooltip (the
  one its skill slot shows, in the same place), with a line under it about
  the slot and its clicks, and "On cooldown." while it is. Empty slots and
  skills the hero no longer has show the mod's short hover text. If the
  game's tooltip can't be found (a game update), every button falls back
  to that short text. The added lines are in English.
- The buttons show text labels, not the game's skill icons (setting
  `hud_buttons` turns them off).
- The mouse wheel over a button switches that slot to the hero's next or
  previous skill, like [`skill-cycle`](#skill-cycle) on the game's own slot
  (setting `wheel_cycle`, on).

### `skip-logos`

Each launch shows the Rake in Grass and FMOD logos (about 3 s) before the
main menu. This mod skips them, so the game starts on the main menu.

- The intro cinematic needs nothing: the game plays it once and then skips
  it on its own (`intro_was_played` in `game_config.txt`). The main menu's
  own reveal animation is left as is.
- It patches the per-frame check that keeps the logo running, so the game
  takes its own hand-over to the main menu right away. The game is held at
  startup until the patch is in, so the logos never show.
- One on/off switch, on by default; nothing saved.

### `borderless-compat`

The game draws with OpenGL. In its default borderless mode (Video settings →
Borderless Mode → **Performance**) Windows graphics drivers often take the
screen over as if it were exclusive fullscreen: Alt+Tab is slow and HDR
displays look wrong. The game's other borderless mode, **Compatibility**,
keeps a normal desktop window, but players have to know to pick it.

- The mod makes borderless fullscreen always use the Compatibility path,
  whatever the setting says. Windowed and exclusive fullscreen are
  unchanged.
- Side effect (the game's own, from its tooltip): screenshots and recordings
  can show a one-pixel edge.
- One on/off switch, on by default; nothing saved. It takes effect the next
  time the game sets the display mode (at start, or when a video setting
  changes).
- Under Proton/Wine the driver takeover doesn't happen, so it changes
  little there; it's meant for Windows. NVIDIA users can get the same
  result without the mod: NVIDIA Control Panel → *Vulkan/OpenGL present
  method* → *Prefer layered on DXGI swapchain*.

### `item-highlight`

Things you can pick up or use are easy to miss in the dungeon art. This mod
colors them in the dungeon view, each group in its own color.

- Groups, each with its own switch: **items** on the ground or in
  alcoves; **containers** (chests until they're opened, alcoves and shelves
  while something is in them); **switches** (wall buttons, levers, secret
  buttons and keyholes); **usable objects** (scenery you can click and
  haven't used up yet: tree holes and hiding places, plants to pick, signs,
  paintings, wells, statues, graves to dig, rocks that start an event);
  **breakable objects** (barrels, crates, urns, webs and furniture, until
  broken); **torches, braziers and campfires** (off by default: there are
  many and they never run out, but some puzzles use braziers). Floor
  braziers and campfires are drawn only as effects, so the mod colors those
  effects: logs, stones and bowls take the color, while flames and light
  glows are only tinted toward it so they don't glare.
- Default colors: items green, containers gold, switches cyan, usable
  objects violet, breakables red, lights pale yellow. Each can be changed.
- Usable objects follow the game's own bookkeeping: each object has an
  interaction priority, which the game sets to 0 when there's nothing to do
  and lowers after the first use. An object stops glowing once the game
  considers it used, or once its picture changes (a dug grave keeps its
  priority but shows the empty grave). Apple trees go by their picture:
  a tree showing apples glows until its last apple drops (the game can
  leave such a tree at priority 0 after loading a save, though it still
  drops apples). Objects with their own script (signs, event rocks)
  stay usable, so they keep glowing. The exception is the Fangroot Forest
  rock with the hole: it stops glowing once its event has nothing left (the
  ring taken). Scenery the game doesn't let you click
  (most flowers and bushes) never glows. The whole sprite is colored, so a
  tree with a hole in it glows as a whole tree.
- Only what the game draws is marked: anything behind a wall stays hidden,
  and the game's fog and shade still apply. The item under the cursor (or
  picked with the gamepad) keeps the game's own highlight. With the game's
  option **Show items behind objects** on, the see-through copies it draws
  of items take the item color too.
- **H** turns the highlight off and on (a pad button can be bound; none by
  default). The choice is kept for the next game (setting `shown`).
- Settings: a **color** per group, the **strength** (0 only tints things,
  1 colors them fully; default 0.85) and the groups.
- How: the game draws each thing in the dungeon view as a sprite and already
  passes a "highlight" amount per sprite for its hover effect. The mod finds
  the sprites of the marked things (by the entity's class, from the exe's
  type information, so no byte pattern per class) and gives them the color
  and a highlight amount the game never uses itself. At startup it also adds
  one branch to the game's sprite shader, compiled in memory, that recolors
  only sprites with that amount; every other sprite, including the game's own
  hover highlight, draws exactly as before. The see-through item copies
  are drawn by the game's interface pass instead, so the mod recolors those
  after that pass; the effects of marked lights are colored the same way,
  with additive ones (flames, glows) only tinted. Nothing in the game's files or saves changes.
- If the mod is turned on after the game has started, the shader is already
  compiled: things are then tinted with the game's plain white glow until
  the next start.

### `melee-accuracy`

In the game, a ranged hit chance is **DEX × 9** + ranged hit bonuses −
the enemy's evasion, but a melee hit chance is a flat **100** + melee hit
bonuses − evasion: no stat counts. This mod replaces that 100 with a
formula of the hero's stats; melee hit bonuses and evasion still apply as
in the game. Setting **formula** picks one:

- **`stat_bonus`** (default): **100 + stat × 2**. The stat is the one the
  game scales the attack's damage on: **Strength**, or **Dexterity** for
  weapons that scale with it (Scimitar, Embersand Saber, daggers);
  Strength when unarmed. A 6 STR Warrior gets +12, a 5 DEX Thief with a
  dagger +10. It only ever adds: the game's own chance is the floor (a stat
  lowered below 0 by a mutation adds nothing). Setting: **hit chance per
  point** (0 to 10, default 2).
- **`ranged_mirror`**: **(STR + DEX + 5) / 2 × 9**, the ranged rule with
  the average of Strength and Dexterity, so Thieves aren't left out.
  15 points of STR + DEX give 90 (as 10 DEX does at range), 14 give 86,
  17 give 99, 18 give 104, 20 give 113: **heroes with less than 18 hit less
  often than in the game.** (Before game 1.0.6 ranged was DEX × 10 and so
  was this formula; for the old numbers, use `custom` with
  `(STR + DEX + 5) / 2 * 10 + RS * 10`.) While
  [`ranged-balance`](#balance-mods-from-players-suggestions-game-107) is on,
  it follows that mod's hit rule instead (x 10 or your formula, with the
  average of Strength and Dexterity in place of Dexterity). An attack
  that Righteous Strike empowers gets a flat **+10** on top, at every rank,
  so Paladins, who also want END and WIS, keep up. Setting: **Righteous
  Strike hit bonus** (0 to 50, default 10).
- **`custom`**: your own formula, in setting **custom formula**. It gives
  the base chance that replaces the 100. You can use numbers, `+ - * /`
  (`x` works for times), parentheses, `min(a, b, …)`, `max(a, b, …)` and
  these variables:
  - `STR`, `DEX`, `END`, `WIS`: the hero's current stats, gear and
    mutations included;
  - `WSTAT`: the weapon's stat (DEX for weapons that scale with it, else
    STR);
  - `RS`: 1 on an attack Righteous Strike empowers, else 0.

  The result is rounded at the end, so `/ 2` doesn't lose half points.
  Examples:
  - `100 + max(0, WSTAT * 2)` is `stat_bonus`;
  - `(STR + DEX + 5) / 2 * 9 + RS * 10` is `ranged_mirror`;
  - `max(100, 50 + STR * 8)` never goes below the game's chance.

  A formula with a mistake leaves melee to the game until it is fixed: a
  message says what is wrong, and so does the runtime log. A formula that
  divides by zero for some hero leaves that attack to the game.

Righteous Strike counts for the plain attack it empowers, as in the game,
not for weapon skills.

- Covers plain melee attacks and weapon skills, which use the same roll.
  Ranged attacks, thrown items and spells are unchanged; so are enemies'
  attacks.
- **Off by default**, because it changes the game's balance: turn it on in
  the overlay or the manager.
- The chance isn't shown on the character sheet (the game doesn't show a
  melee hit chance there either); the runtime log has one line per attack
  with the stats and the base chance used.
- How: the mod hooks the game's hero melee attack and changes the hero's
  melee hit bonus by (formula − 100) for that one call, putting it back
  afterwards. Nothing in the game's files or saves changes.

### `learned-recipes`

To see whether you know a recipe, the game makes you find the mortar, open
the crafting menu and look through it. This mod shows it where you meet the
recipe:

- A **green check mark** on the icon of every recipe you have learned, in
  the inventory and in shops (your list and the merchant's).
- A line at the bottom of every recipe's tooltip, and in the shop's item
  panel: **✓ Learned** or **Not learned yet**, in the game's language.
- Settings: **check mark on learned recipes** and **learned line in the
  tooltip**, both on by default.

What counts as learned is what the game counts: a recipe is learned once
it's in the mortar's recipe list, and the game adds it there **the first
time you craft it**. Buying, finding or carrying the recipe item doesn't
teach it; the item shows the ingredients, so you can craft it and learn it.

Some potions have **two recipes with the same name** and different
ingredients: Healing, Mana and Endurance potions (from herbs, or from two
of the minor potion), Minor Mana (a second Moonpetal, or Ectoplasm) and
Cure Poison (Red Mushroom, or Spider Eye). The game learns each recipe on
its own, so after brewing one, the other recipe item of the same name
still says **Not learned yet**. The inventory tooltip lists the
ingredients, which tells the two apart; the shop's item panel doesn't
show them.

- How: the mod reads the party's learned-recipe list (the one the save
  keeps as `unlocked_recipes`). It detours the game's item tooltip
  function and appends the line with the game's own text functions; the
  two lines are text keys the mod adds to the game's text tables in
  memory (`uk_qol_recipe_learned`, `uk_qol_recipe_not_learned`), so a
  player's own data patch can reword them. It detours the drawing of item
  lists and queues the game's quest check-mark sprite on each learned
  recipe's icon, in the same batch as the icons, so the list's scrolling
  and clipping apply to it. Nothing in the game's files or saves changes.

### `shop-sort`

The game lists a merchant's goods by section (weapons, armor, jewelry,
potions, ...) but, inside a section, in the order the shop got them, so
swords, axes and bows are mixed, and so are helmets, boots and body armor.
This mod keeps the merchant's list sorted, every time a shop opens and
after every purchase or sale:

- Order: the game's sections stay as they are; inside each, by item type
  (shields, body armor, helmets, gloves, boots, cloaks each together), for
  weapons by kind (swords together, axes together, bows together, ...),
  then by price, **cheapest first**, then by name.
- Only the merchant's list. Your own side of the shop stays as you left it
  (sort it with `inventory-sort`).
- No settings: turn the mod off to get the game's order back.
- How: when a shop opens, the game copies the shop's stock into a temporary
  list for the screen and sorts that list (section, then the order the
  items came in) whenever it changes. The mod detours that step for the
  merchant's list only and renumbers the items' order just before the game
  sorts them. Buying and selling work on the item itself and change the
  shop's real stock by item name, so only the order on screen changes.
  Nothing in the game's files or saves changes.
- Turned on after the game has started, the tooltip lines are in English
  until the next start (the game reads its texts once).

### `party-numbers`

The game shows each hero's health and second bar under the portrait as
bars only; the numbers are on the character sheet. This mod writes them on
the bars:

- **Health** on the red bar, and on the second bar what the game shows
  there for the class: **stamina** (Warrior, Thief, Ranger), **mana**
  (Voidcaller, Wizard, Blood Mage) or **Zeal** (Paladin). A bar the game
  leaves empty because its maximum is 0 (a Blood Mage without mana) gets
  no number, and a fallen hero none at all.
- Settings: **Format** `current_max` (34/50, the default), `current` (34)
  or `percent` (68%); **Stamina, mana and Zeal too** (off: health only);
  **Text size** (6 HUD pixels by default, the bars' spacing); **Numbers on**
  with a toggle key and pad button, both unbound by default.
- Also shown while you pick a target for a skill or spell (healing an ally,
  say), when other mods' HUD buttons hide.
- How: it reads the values the game's own bars are drawn from and paints
  the numbers with the mod overlay. Nothing in the game's state, files or
  saves changes.

### `enemy-health`

In a fight the game draws a health bar, with the enemy's name in it, for each
enemy the party faces, but no numbers, so you can't tell a 12-health rat from
a 120-health brute until the bar starts to move. This mod writes the numbers
with the game's bar. **Off by default**: it shows what the game keeps vague.

- Format `current_max` (23/40, the default), `current` (23) or `percent`
  (58%); position `above` the bar (default) or `on_bar` (at its right end;
  the name is in the middle); text size; **Numbers on** with a toggle key
  and pad button, both unbound by default.
- Only enemies the game shows a bar for get numbers: enemies whose bar the
  game hides stay hidden.
- With `details` on (default), three small lines go under each enemy's bar,
  below its status icons: the selected hero's real chance to hit that enemy
  with the attack button ("Raven: 63% to hit (ranged)", or "can't reach" for
  a melee hero in the back row; setting `hit_chance`), the enemy's armor and
  evasion ("Armor 4  Evasion 10 (+20 ranged)"), and the resistances it has
  ("Resists ranged 20%, fire 50%"). The hit chance is the game's own roll:
  evasion, blindness and Lucky Farsight's second roll included, and
  `melee-accuracy`'s formula when that mod is on. Armor comes off each of
  your hits point for point (less your armor pierce); a resistance takes that
  percent of the damage. Since game 1.0.7 most enemies resist part of ranged
  damage, which the character screen doesn't show; with `ranged-balance` on,
  the line shows the resistance that mod applies. Setting `details_size` (5).
- Also shown while you pick a target for a skill or spell.
- How: it detours the game's enemy-bar drawing to note each bar's position
  and the enemy's health as the game draws it, and paints the numbers with
  the mod overlay. Nothing in the game's state, files or saves changes.

### `hidden-stats`

The stats page shows a hero's main stats, but the game tracks many more
that it never shows. This mod adds them at the end of the page's Hero,
Offense and Defense sections, in the page's dim text color; select one
and the panel beside the list says what it does, as for the game's own rows.

- Always shown: melee and ranged hit chance (before the target's
  evasion), melee and ranged damage (flat) and damage bonus (percent),
  armor ignored (melee, ranged), armor against melee and against ranged
  attacks, ranged evasion, the evasion cap and void resistance.
- Shown when the hero has them: experience bonus; healing received, spell
  healing and Void Mend healing; unarmed damage; damage to undead,
  animals, bleeding enemies and objects; fire, ice and lightning damage and bonus;
  spell damage and bonus (all, fire, ice, lightning, blood); spell mana
  cost (Voidcaller and Wizard: what the Archmage items take off every
  spell's cost, and the +1 of Arcane Appetite); chance to
  burn, burn duration, chance to freeze, ice spell freeze chance, bleed
  damage; armor against animals; immunity to stun, critical hits, freeze,
  blindness, paralysis, disease and fall damage. Setting **Show stats that
  are 0** shows them all.
- The numbers are the game's own, after gear, traits and active effects.
  With `melee-accuracy` on, the melee hit chance shown is the game's; the
  row's description says the mod's formula replaces it in attacks.
- The Armor rows say what a point of armor is worth (it takes 0.6 damage off
  a hit, rounded up over the total), and the ranged rows say that the
  target's ranged resistance comes off a ranged hit too (`enemy-health`
  shows each enemy's).
- Setting `armor_tooltips` (on): item tooltips call melee and ranged
  protection "Armor vs melee" and "Armor vs ranged", in all of the game's
  languages, since that is what they are (next launch).
- How: the game rebuilds the page's list of rows every frame; the mod
  adds its rows to that list, with text keys of its own added to the game's
  text tables in memory (English in every language for now, so a
  translation can replace it). Nothing in the game's state, files or saves
  changes.
- Turned on after the game has started, it shows nothing until the next
  start (the game reads its texts once).

### `item-cooldowns`

Some items have an ability: the Belt of Second Wind heals 8 health every
100 turns, a Ring of Lightning Bolt casts Lightning every 20. The game keeps
counting that cooldown down while the item sits in your inventory, but its
tooltip only shows the full cooldown; to see how much is left you had to
equip the item. This mod adds a line at the bottom of the tooltip:

- **Cooldown left: 37** while the ability is recharging (the number of
  turns left), wherever the item is shown.
- **Cooldown left: Ready** when it can be used again, for items in your
  inventory or equipped by a hero (not for shop or chest items).
- Setting **Show Ready**, on by default; off, the line appears only while
  the ability is recharging.
- In the game's language (Czech, German, Spanish, French, Polish and
  Russian texts included).
- How: the mod detours the game's item tooltip builder and appends the line
  with the game's own text functions, using text keys it adds to the game's
  text tables in memory. It only reads the item's cooldown; nothing in the
  game's state, files or saves changes. Turned on after the game has
  started, it uses English until the next start.

### `bone-count`

A Blood Mage's spells cost one bone each (any bone in the party inventory;
with none left they cost health), but the game only shows bones as an
inventory item. This mod writes the party's bone count under each Blood
Mage's portrait, in the bar below the health bar that a Blood Mage leaves
empty ("12 bones", red at 0). On by default.

- Settings: `shown` (the toggle key flips it), `toggle_key` / `toggle_pad`
  (unbound), `with_mana` (`beside`: if gear gives the Blood Mage mana, the
  count goes just right of the mana bar; `hide`: no count then),
  `text_size` (6).
- How: it counts the bones the way `bloodmage-cost` does and paints the
  number with the mod overlay. Display only.

### `skill-cycle`

Turn the mouse wheel over a hero's skill slot (the slot beside the weapon on
each portrait) to switch that hero to their next skill (wheel down) or
previous one (wheel up), in the order of the game's own skill list: learned
active skills, then the skills of equipped items. Right-click on the slot
still opens the game's skill list. Works whenever the game lets you open
that list, in combat too; not while you pick a target. On by default.

- `reverse` (off): wheel up for the next skill instead.
- `sound` (on): the game's click sound on each switch.
- `extra-skill-slots`' buttons take the wheel the same way.

### `no-starting-skill`

On the character creation screen the last step, "Choose Starting Skill", no
longer needs a pick: Next works with the skill point unspent, and the hero
keeps the point to spend later in the skill panel, like a level-up point.
Useful for a Thief or Ranger whose weapon skill you want to choose once you
know your gear. On by default, no settings.

### `stat-total`

A new hero's four base stats (STR, DEX, END, WIS) always add up to the same
total, whatever the race. In the game the total is 22 to 24 for humans and
elks, 23 to 25 for dwarves, Stoneborn and slugmen, and 22 to 25 for ravens.
On by default.

- Setting `total` (default 25, 24 to 28; every race and class can roll
  those). Only heroes made after the change; it takes effect the next time
  the game starts.

### `stat-allocation`

Stat point-buy on the character creation screen: a - and a + button next to
STR, DEX, END and WIS in the hero panel move base stat points from one stat
to another, and a line under them shows the points left. On by default.

- Each stat stays within the game's own limits for the race and class (the
  race's roll range; the class's main stat from the class range plus the
  race's bonus): hover a button to see them.
- The stats the game rolls are the starting point, and the game's dice on
  the picked race still re-rolls. With [`stat-total`](#stat-total) at the
  same number, every roll starts with no point left to spend.
- Settings: `total` (default 25, the points the four stats may add up to)
  and one `<race>_limits` per race (`human_limits`, `dwarf_limits`,
  `elk_limits`, `horemount_limits` for the Stoneborn, `raven_limits`,
  `slugman_limits`; empty: the game's limits; or four ranges such as
  `3-8, 4-9, 3-8, 4-9` in STR, DEX, END, WIS order).
- Mouse only (no gamepad buttons for the panel).
- Heroes made this way are ordinary heroes in the save: they keep their
  stats with the mod off or removed.

### `custom-portraits`

Your own hero portraits. Put PNG pictures in `uk_qol/portraits/` in the game
folder (make the folder if it isn't there): 60x70 pixels like the game's
faces (other sizes are scaled to that box, so use 60x70 or an exact multiple
such as 120x140). On by default (it changes nothing without pictures); no
settings.

- File names may use letters, digits, `_` and `-`. A picture named
  `<name>_blink.png` next to `<name>.png` is shown when the hero blinks;
  without one the face doesn't blink. A name ending in `_f` marks the face as
  female.
- The pictures are offered at character creation in every race's face list
  (among the human faces under Humans, at the end of the others). Random
  faces ("Random Party", a race change) never pick your pictures.
- Saves keep one of the game's faces (the first face of the hero's race), so
  a save loads fine without the mod or without the picture: the hero then
  shows that face, and the picture comes back when both are there again.
  The picture to use is kept in the save's sidecar file.
- New pictures are read when the game starts. The mod's menu section lists
  the folder and any files it skipped.
- Any face for any race needs no mod: since game 1.0.7 the face screen's
  arrows under the grid switch between the races' face lists, for any hero.

### `new-equipment`

11 new items in the shops, using the game's own pictures: a Knight's Sword,
Hunter's Spear (extra damage to animals), Recurve Bow, Brigandine, Studded
Gloves and Scout's Helmet from Ronan, a War Pick, Tower Shield and Ring of
the Bear (strength and health) from Brenna, and the Rings of the Fox
(dexterity and critical hits) and Owl (wisdom and mana) from Barlo, one of
each. Names and descriptions in all seven languages. They are only sold,
never found in the dungeon. **Off by default**; it takes effect the next
time the game starts.

**Before uninstalling uk-qol:** this is the one mod whose items the game
writes into your save. Without uk-qol, new items in your bag or equipped
vanish from the save, and **a new item lying on the floor of a level you
visited (dropped, thrown, or left in an alcove) makes that save fail to
load**. Pick such items up or sell them first. A new item you sold to a
merchant does no harm. With uk-qol installed and this mod turned off, new
items load as a similar game item (the Ring of the Fox as a Whispering Ring,
say) and come back when you turn the mod on again.

### `pre-ending-save`

Two extra saves you can load to keep exploring; your own saves, the quick
save and the autosave are never touched. **"Before the Tower"** is written
when you meet the wizard on Tower Level 5, the moment the game shuts the
Tower's door to the outside for good: load it to roam the whole world again,
for example to hunt the enemies you missed for the level-15 achievement. It
is taken inside that meeting, which is used up in it, so finish the game
from your own saves. **"Before the ending"** is written when an ending
starts (after the last fight or choice); for the Tower endings the way out
is already shut, so from it you can explore the Tower and the Undertower.
The next time either moment comes, its save is replaced; delete them in the
save menu like any other. On by default. Settings: each save's name in the
list (`save_name`, `pnr_name`), and whether the point-of-no-return save is
written (`pnr_save`).

### `minimap-notes`

The full map shows the notes you write on it; the minimap shows only its own
icons (graves, portals, treasure, doors). This mod adds the **flag of each
of your notes** to the minimap, without the text, which wouldn't fit. A note
like "trap" or "pit" then warns you while you walk, without opening the map.
On by default, no settings.

The flags follow the minimap's own rules, like its icons: they scroll with
it, stay inside its frame and under the party arrow, and show only on tiles
the minimap shows. So a note on a tile you haven't explored yet stays off the
minimap (the full map still shows it), and with **Automapping** set to
disabled in the game's options the minimap shows no flags either.

- How: the mod hooks two calls inside the game's minimap drawing. Just
  before the game draws the party arrow, it queues the flag sprite the full
  map uses for notes (`mtile_symbol_default`) for each of the current
  level's notes within the minimap's view, with the same draw call, position
  and fog test as the minimap's icons. Nothing in the game's files or saves
  changes.

### Balance mods from players' suggestions (game 1.0.7)

These follow players' suggestions on the Steam forum: a player's detailed
balance posts, and the replies to the developers' call for features (the
last two below). Each is its own mod, so you pick the changes you want, and
each is **off by default**. They change the game's definitions in memory as the game reads
them (never its files or your saves), so turning one on or off, or
changing one of its settings, takes effect the next time the game starts.
If a game update changes what a mod expects, that mod turns itself off
(the log says why) instead of changing the wrong thing.

- **`provoking-shout`** (Warrior): while Provoking Shout draws the enemies'
  attacks, the Warrior is immune to critical hits, through the same
  immunity Cloak of Ironveil gives (the game's log says "immune to
  critical" when one is resisted). The English skill summary says so.
- **`divine-guard`** (Paladin): the Armor that every Zeal spend gives lasts
  **1 turn + 1 per level above 1** by default (the game: always 1).
  Spending Zeal again refreshes it; it never stacks. Settings: turns at
  level 1, extra turns per level.
- **`invisibility-cooldown`** (Wizard): Invisibility gets a cooldown,
  **3 turns** by default (setting). Without one, casting it as the last
  action of each round hides the whole party from every enemy turn.
- **`quickshot`** (Ranger): the second shot comes **every time** by default
  (the game: 20% at level 1 to 40% at level 5). Settings: chance at level
  1, extra chance per level. The second shot still can't crit or trigger
  weapon effects.
- **`ranger-unarmed`** (Ranger): Cloak of Swiftness also gives **+2% melee
  crit per level** (setting), the crit unarmed hits use, like the Thief's
  Cloak of Shadows.
- **`stillstrike`** (Ranger): the paralyze chance is **50% at level 1, +10%
  per level** (90% at level 5) and lasts **2 rounds** by default (the game:
  25% to 45%, 1 round). Settings for each number. Enemies immune to
  paralysis still are.
- **`alchemy-recipes`**: the game's recipes that turn two lesser potions
  into one stronger potion lose value (two Minor Mana potions restore 29 on
  average, the Mana potion they make 21). With this mod those recipes take
  **Empty Flask + one lesser potion + Crimsonspire Berries** (Healing,
  Stamina, Mana), and the **Hearty Mushroom Stew** is made from a Minor
  Mushroom Stew + a Mushroom + Crimsonspire Berries instead of four
  mushrooms. A setting for each. Learned recipes stay learned and show the
  new ingredients (`learned-recipes` keeps working).
- **`spell-impact`** (looks only): Fireball ends in a flash, a burst of
  flame, fast sparks and a puff of smoke where it lands. Settings: size,
  smoke, and the Smoke Bomb's explosion sound (off by default).
- **`scarlet-shackles`** (Blood Mage): the paralyze lasts **2 rounds**
  (setting) instead of 1; the tooltip shows the new number in every
  language. Only this skill's paralyze changes.

The rest change how the game computes something, so they hook its code
instead (shared hook points where two mods need one function). Their
settings take effect at once, except where a description says otherwise.

- **`feel-the-flow`** (Wizard): on top of the max-mana bonus, Feel the Flow
  feeds the Wizard mana by skill level. Setting **mode**: `mana_on_kill`
  (default; every Wizard with the skill gets 2, 3, 4, 5, 6 mana by level
  when the party kills an enemy, like the Gravemind Link mutation),
  `mana_on_hit` (1, 1, 2, 2, 3 per melee or ranged weapon hit that deals
  damage; not spells or thrown items) or `spell_cost` (spells cost 1, 1,
  2, 2, 3 less, never below 1; a cast can start with the reduced cost in
  mana, but the skill tooltip still shows the full cost). The amounts are settings, one
  number per level: `"2, 3, 4, 5, 6"`.
- **`dex-crit`**: crit chance from Dexterity is Dexterity / 3 for melee and
  ranged by default (the game: / 10 melee, / 7 ranged; 10 Dexterity = 1%).
  Presets `dex_div_3`, `dex_div_2`, `vanilla`, or `custom` with your own
  formulas (as in `melee-accuracy`, plus `floor()`). The character sheet's
  crit rows show the result at the next stat update; their descriptions
  show the formula from the next start, in every language. Crit-immune
  enemies stay immune.
- **`riposte`** (Warrior): the counterattack gets **+10 hit chance per
  Riposte level** (setting) and, with **on_dodge** (default on), also
  strikes back when the Warrior dodges, so Riposte builds needn't give up
  Evasion. The game's own conditions still apply (enemy next to the party,
  one-handed weapon, the counter uses up the stance). Casting Riposte is
  unchanged: it attacks and ignores armor. Works together with
  `melee-accuracy`.
- **`flame-of-conviction`** (Paladin): fire damage per Zeal is **3, 4, 5,
  6, 8** by skill level (setting; the game: 3 at every level), so level 5
  at 5 Zeal deals 40 instead of 15 before resistances. The skill tooltip
  shows the number for the hero's level, in every language.
- **`blood-lance`** (Blood Mage), each option off until you turn it on:
  **area_damage** hits every enemy on the target's tile (from the next
  start); **pierce** also hits enemies on the tiles behind the target, in a
  line away from the party up to 4 tiles, stopped by walls and closed
  doors (one enemy per tile, the whole group with area_damage on; the
  lance's flight still ends at the first target).
- **`bloodmage-cost`** has a new balance setting for Bloodfall: **Bones per
  Bloodfall** (1 = the game's rule). With fewer bones than that, Bloodfall
  costs health and the bones are kept. Bloodfall's tooltip shows the number
  of bones.
- **`ranged-balance`**: control the last two updates' ranged nerfs. Turned
  on, it undoes both: the ranged hit chance from Dexterity goes back to
  Dexterity x 10 (the game's is x 9 since 1.0.6), and every enemy's ranged
  resistance (raised for most enemies in 1.0.7) loses 20 points, never below
  0. Settings: `hit_formula` (`dex_x10`, `vanilla`, or `custom` with your own
  formula in `hit_custom`, variables DEX, STR, END, WIS, LEVEL),
  `enemy_resist` (`minus` by `resist_minus`, `scale` by `resist_scale`
  percent, `custom` with `resist_custom`, variables R and MR, or `vanilla`),
  `ranged_damage_pct` (extra ranged damage %, default 0), `level_bonus` (the
  hidden flat ranged damage per level above 1, game 1) and
  `aura_of_blades_ranged` (Aura of Blades also adds to ranged damage, as
  before 1.0.7; default off). The resistance change applies to the party's
  ranged weapon shots from the next shot on (not thrown items or spells);
  the hit chance changes at a hero's next stat update, and the character
  sheet's Dexterity description shows the new rule from the next game start.
  `melee-accuracy`'s `ranged_mirror` and `enemy-health`'s lines follow it.
- **`race-traits`**: makes the choice of race matter more, with a setting per
  trait. Human Fast Learner gives 20% more experience (game: 10%), Dwarf
  Deep Sight 8 elemental resistance (game: 3), Elk Beastwarden 3 armor
  against animals (game: 1), Stoneborn Stonebound 2 armor at levels 1, 5, 9
  and 13 (game: 1), Slugman Eye Stalks adds 5 hit chance and makes fire do
  300% (game: 200%), and a Raven starts with two stable mutations (game:
  one; only heroes made while the mod is on). The trait texts say so
  (Stonebound's in every language, the other two in English). Existing heroes
  get the new numbers at once or at the next start of the game.
- **`ranger-hunting`**: beasts can drop a Ham, so a party low on coins can
  hunt for food. By default (`mode = ranger`) only a Ranger's hunting
  counts: when a beast (rats, wolves, snakes, frogs, vultures, burrowers,
  worms, basilisks, wyverns, hypogryphs) dies and the last hit it took was a
  Ranger's arrow, blow or skill, a Ham drops where it fell with the chance
  you set (`chance`, default 30%). Thrown items don't count. `mode =
  any_party` gives every party the drop on any beast kill (takes effect the
  next time the game starts). Insects, spiders and plant creatures never
  drop meat.
- **`forgetfulness-potion`**: the last Potion of Forgetfulness sits in a
  chest on Tower Level 4, past the point of no return. With this mod that
  chest no longer holds it, and a copy lies on the floor in Soulforge's
  Outer Halls (in the long corridor by the west stairs) and another in The
  Furnace, so a respec is still possible before the end. It works on
  existing saves: the potions appear the next time you enter those levels,
  also if you have been there before, and only once. A save that already
  opened that Tower chest ends up with two extra potions. If a game update
  changes one of the three levels, the mod turns itself off and says why.
  No settings.

## Reliability (for a public release)

- **Safe mode.** If the game exits abnormally twice in a row after the mods
  load, the next start runs with all mods off and the overlay says why. Hold
  **Shift** while the game starts to force safe mode.
- **Contained failures.** Every hook and mod callback catches its own errors
  (Rust panics included). A failing mod is turned off for the session and
  logged; the game keeps running.
- **Unknown builds.** On a game build no release has seen, each mod still
  tries its patterns, and turns on only if every one matches exactly once.
  A mod is never run on a "best guess" address.
- **Pattern updates without new code.** Pattern files are data. After a
  game patch, most mods need only new patterns: a release with them is built
  and offered by the manager on its next start, with no code to write.
- **Crash reports.** The game ships its own crash reporter. Crashes caused by
  a mod must not end up in front of the game's developers as game bugs, so the
  runtime notes in its log which mod was active, and `uk-qol report` makes a
  bundle to attach to an issue here.
- **Languages.** Overlay and manager text is in English and translatable.
  Tables for the game's other languages (Czech, German, Spanish, French,
  Polish, Russian) are in place but empty, so they show English for now.
- **Steam Deck.** The overlay works with a gamepad (L3+R3 opens it, the d-pad
  or left stick moves, A selects, B closes), and the Linux launch option is all
  that's needed.
- **Builds.** Every release is tested and built from a fresh checkout of its
  tag, with checksums. GitHub Actions only builds the macOS manager.

## Repository layout

```
crates/
  proxy/        winmm.dll: export forwarding + runtime bootstrap
  runtime/      pattern scanner, hooks, data patcher, overlay, config, mod host
  dft/          reader/writer for the game's DfT definition files
  manager/      Manager app and uk-qol CLI
mods/
  bloodmage-cost/  inventory-sort/  weapon-swap/  extra-skill-slots/  skip-logos/
  borderless-compat/  item-highlight/  melee-accuracy/  learned-recipes/
  shop-sort/  party-numbers/  enemy-health/  hidden-stats/  item-cooldowns/
  provoking-shout/  divine-guard/  invisibility-cooldown/  quickshot/
  ranger-unarmed/  stillstrike/  alchemy-recipes/  spell-impact/  scarlet-shackles/
  feel-the-flow/  dex-crit/  riposte/  flame-of-conviction/  blood-lance/
  bone-count/  ranged-balance/  no-starting-skill/  stat-total/  stat-allocation/
  skill-cycle/  race-traits/  ranger-hunting/  new-equipment/  custom-portraits/
tools/
  pattern-diff.py  every pattern on two game builds, and what changed (game updates)
```

## Building

Requires Rust (stable, edition 2024). The mod loader is a Windows DLL (the
game is a Windows program, also under Proton/Wine), built on Linux by
cross-compiling with MinGW-w64:

```sh
rustup target add x86_64-pc-windows-gnu

# MinGW-w64 linker, one of:
sudo apt install gcc-mingw-w64-x86-64     # Debian, Ubuntu
sudo dnf install mingw64-gcc              # Fedora
sudo pacman -S mingw-w64-gcc              # Arch

# winmm.dll (proxy + runtime) → target/x86_64-pc-windows-gnu/release/winmm.dll
cargo build --release --target x86_64-pc-windows-gnu -p uk-qol-proxy

# Manager / uk-qol CLI for this computer → target/release/uk-qol
cargo build --release -p uk-qol-manager

# Checks
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

`.cargo/config.toml` sets the MinGW linker for the Windows target. On
Windows the DLL builds with the GNU toolchain and a MinGW-w64 install
such as WinLibs (done once); Linux or WSL is the tested route. With
`UNDERKEEP_DIR` pointing at the game folder, the tests also use the local
install: `dft` round-trips every data file, and the runtime tests run build
detection and the pattern scanner against `underkeep.exe`.

Release builds use `panic = "unwind"`, unlike Underkeeper: the runtime
catches a panic in a mod and turns that mod off instead of ending the game.

Releases are built on the maintainer's machines; GitHub Actions
(`.github/workflows/build.yml`) only builds the macOS manager for them.
Nothing runs on pushes, tags or pull requests.

## Supporting a new game version

When the game updates:

1. `uk-qol status` lists every pattern that no longer resolves.
   `tools/pattern-diff.py <old exe> <new exe> --disasm` shows the same for
   both builds side by side, and which of the functions the mods hook
   changed.
2. Find the moved function in the new exe (start from the old match) and
   update `patterns.toml`.
3. Patterns are kept per build, so players still on an older build keep working.
4. Publish a release with the new pattern files; installed managers offer
   it on their next start (`uk-qol update`).

Players follow a pinned "game updated" issue; the full process is in
[CONTRIBUTING](CONTRIBUTING.md#when-the-game-updates-maintainers).

## What this repository contains

Only original code and documentation. **No game files or anything taken from
them** are committed: no executables or DLLs, no `base/` files or assets, no
extracted text, data tables or decompiled code. The one exception is a few
screenshots of the game in `docs/screenshots/`, credited in
[Screenshots](#screenshots), to show what the mods look like. Mods describe what to change
(byte patterns, field names, new values); the runtime finds the game's own
data on the player's computer at run time. `.gitignore` blocks game file
types as a safety net.

## Disclaimer

Unofficial and not affiliated with the developers or publishers of Underkeep.
Back up your saves. Use at your own risk.

## License

[MIT](LICENSE)
