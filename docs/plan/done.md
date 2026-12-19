# Done items (sections 0–10)

The checked-off roadmap items with their findings, addresses, patterns and test evidence, moved out of PLAN.md
(2026-12-09). Section numbers and item names are unchanged: "PLAN section 2" in code comments and docs means section 2
here. Open items (sections 9 and 10; section 6 has none left) are in [backlog.md](backlog.md). Some done items
still carry open sub-checks (`- [ ]`, mostly in-game checks): `grep -n '\[ \]' docs/plan/done.md`.

## 0. Groundwork

- [x] Cargo workspace: `crates/proxy`, `crates/runtime`, `crates/dft`,
      `crates/manager`; edition 2024, release profile as in Underkeeper.
  - Deviation: `panic = "unwind"` (Underkeeper uses abort). Panic containment
    in section 2 needs unwinding, and Cargo can't set `panic` per package.
  - `dft` is Underkeeper's `dft.rs`, with the save-fragment hex test replaced
    by a hand-built document (no game data in the repo). With `UNDERKEEP_DIR`
    set, all 107 DfT files of the current install round-trip byte for byte.
  - `manager` is a command skeleton (`uk-qol`, commands print "not implemented").
- [x] Cross-compile setup: `x86_64-pc-windows-gnu` target and MinGW-w64 on
      Linux; document it in README *Building*.
  - The built `winmm.dll` imports only kernel32, ntdll, msvcrt and
    api-ms-win-core-synch; no MinGW runtime DLLs.
- [x] CI (GitHub Actions): build the Windows DLLs and the Linux/Windows
      manager; `cargo fmt`, `clippy`, tests.
  - Runs **only on `v*` tags and manual runs** (`workflow_dispatch`), not on
    pushes or PRs: builds happen only for a release or a deliberate test.
    Tags publish a release with `SHA256SUMS`. A manual run can tick
    **Windows only** (`windows_only`) to skip the Linux and macOS managers
    for a quick test build (the macOS runner is slow to get).
- [x] `.gitignore` blocking game file types (no game material in the repo).
- [x] `CONTRIBUTING.md`: how to add a mod and update patterns, and the rule
      that no game files, assets, extracted text or decompiled code go in
      the repo.
- [x] Issue templates (bug report asks for `uk-qol report`; game-update template).

## 1. Prove the loader (go/no-go for the whole design)

- [x] `winmm.dll` proxy: forward every winmm export to the system DLL,
      start a thread that writes `uk_qol/uk_qol.log`.
  - The game's only winmm users: `SDL3.dll` imports `timeBeginPeriod` and
    `timeEndPeriod`, `fmod.dll` imports `timeGetTime`.
  - Exports (`crates/proxy/winmm.exports`, 217 names) are the union of Wine's
    winmm (186) and mingw-w64's `winmm.def` (209), which follows Windows. The
    31 Windows-only names are WOW thunks, `*32Message` driver entry points,
    the `gfx*` effects API, logon and debug helpers; 8 names are Wine-only
    (`Drv*`, `OpenDriverA`, `GetDriverFlags`, `mmioInstallIOProc16`). A name
    the system DLL lacks resolves to a stub returning 0, and the log says how
    many (31 under Proton). Ordinal-only exports (Windows' nameless ordinal 2)
    aren't forwarded.
  - Each export is an asm stub jumping through a table that is filled on the
    first call (LoadLibrary of `<system dir>\winmm.dll`), not in DllMain.
    PE forwarders can't be used: `winmm.x` would resolve back to the proxy.
  - The DLL also exports `DllMain` (harmless; the real winmm doesn't).
  - Smoke test (2026-11-14): a MinGW test exe calling `timeBeginPeriod`,
    `timeGetTime`, `timeEndPeriod`, run with Proton 11's wine and
    `WINEDLLOVERRIDES="winmm=n,b"` in a fresh prefix: calls forwarded (no
    self-recursion through the full-path LoadLibrary), exits cleanly, log
    line written.
  - In the game folder only `SDL3.dll` and `fmod.dll` import winmm; the
    BugSplat reporter (`BsSndRpt64.exe`) doesn't, so it won't start the runtime.
- [x] Confirm it loads on **Steam + Proton** with
      `WINEDLLOVERRIDES="winmm=n,b" %command%`.
  - 2026-11-14: Flatpak Steam, Proton Hotfix (`hotfix-20261110`), game 1.0.5.
    The log shows `uk-qol 0.1.0 loaded into S:\steamapps\common\Underkeep\underkeep.exe`.
    The launch option is set in `userdata/<account>/config/localconfig.vdf`
    (`LaunchOptions` in the app's block) while Steam is closed.
- [x] Confirm it loads on **Windows** with no extra setup.
  - **Correction, 2026-12-12:** the user has had no Windows machine for over a year, so the "Windows tests",
    "Windows reports" and "the user's Windows PC" dated 2026-11-14 in this file did not happen as written. Their
    source isn't known; treat every native-Windows result in this file as unverified. The fixes they led to were
    tested under Proton. Testing is Proton only (section 6).
  - 2026-11-14, the user's first Windows test: it loads and runs. Found:
    the HUD widgets covered the game's cursor, slot II looked flat, and a
    held drag into slot II bounced back (all fixed, see section 6 weapon-swap).
  - 2026-11-14, second Windows test (build d545bbd): the cursor layering is
    fixed; drops into slot II still bounce back to the hand, and the Sort
    button seemed to do nothing. Neither reproduces under Proton with a
    real (uinput) mouse (section 6). The Sort button only logged its result (now a
    toast). For the drops, the log now carries what's needed: the build's
    commit on the first line, the window / pixel / point geometry
    (`overlay: window …`), and for the first 60 mouse presses while HUD
    widgets are up, where each landed and whether it hit a widget or went
    to the game (`overlay: mouse … down at …`). Next: the user's
    `uk_qol.log` from a build with these lines, the drag source and style
    (click-click or held), whether slot II turns green, and the display
    scale and window mode.
  - 2026-11-14, debugged on the user's Windows PC (3dd841a built there with
    the GNU toolchain + WinLibs MinGW; first native Windows build, imports
    unchanged): the drops reached the slot and were **refused because the
    second-slot notice wasn't acknowledged** (`uk_qol/` was fresh, so no
    `weapon-swap.notice-acknowledged`; the Proton install had one). The
    slot showed green and the refusal was a long, brief toast, so it looked
    like a bounce. The gate is gone (the user's decision: the warning lives
    in the README and slot II's tooltip only). Geometry was right
    (2560x1440, scale 4, presses on the sheet's weapon slot and on slot II).
  - Every module in the process that imports winmm binds to the proxy
    (Steam overlay, Discord, GPU driver DLLs, MangoHud). Check the Steam
    overlay still works, and diff our export list against a real
    `System32\winmm.dll`: a name missing from ours makes its importer fail to load.
  - Under Proton `GameOverlayRenderer64.dll` is mapped into the game with the
    proxy in place; the overlay itself wasn't opened. The export list now
    covers mingw-w64's Windows list, but hasn't been checked against a real
    `System32\winmm.dll`.
  - 2026-11-14, after the fixes above (824e396, built and run on the user's
    Windows PC): the user reports Windows working fine. The two checks above
    (overlay opened, export diff) weren't done separately; nothing in the
    process failed to load.
- [x] Confirm the game runs normally with the proxy and no mods: audio
      (fmod uses winmm), controller input, save/load, quit.
  - Proton, 2026-11-14: the game's audio stream plays (a 4 s capture of it
    is not silent); a virtual Xbox 360 pad (uinput, `python-evdev`) is opened
    by SDL and drives the menus; a save loads, a new save is written and
    deleted in game; quit works from the menu and by closing the window.
    Not yet checked with a real pad or through Steam Input, nor on Windows.
  - Saves are in Steam Cloud storage: `userdata/<account>/2411200/remote/`
    (`save_1`, `save_auto`, `player_profile`); the game log says "Save
    location: Steam cloud". `game_log.txt` and `game_config.txt` are in the
    prefix's `Documents/Underkeep/`. The log is rewritten each launch.
- [x] Fallback if winmm fails anywhere: `version.dll` (also imported by
      SDL3). Record the result here.
  - Not needed: winmm works on Proton (2026-11-14).
  - Dropped (2026-11-20): `version.dll` is what the Underkeep Mod Framework
    installs, so it is no longer free to use as a fallback. The two loaders
    can be installed side by side (README, "With other mod loaders").

## 2. Runtime core

- [x] Build detection: exe SHA-256, game version string if the exe has one.
  - `runtime::build`. The version comes from the `.rdata` literal
    `version X.Y.Z` (the title screen's), falling back to a lone bare `X.Y.Z`
    string. The exe has no VERSIONINFO resource. The runtime logs
    `exe sha256 <hex>, game version <v>` at start.
  - 1.0.5 (Steam, 2026-11-11): `d3158ad0f94d6770deb64b32d48aeb412a3c5ef3a0b2e37a0e092a7ce66bb4a4`.
  - 1.0.6 (Steam, 2026-11-19, "Character Respec"): `556f696519db3a948f1ef1f37e4fdc23293c330d00d93399380dd2c3606055ba`.
    Two required patterns missed, so weapon-swap and bloodmage-cost turned
    themselves off (a player's report: "weapon swap isn't working").
    `script_command` (still 0x1400dbc20) gained one command (switch bound
    0xa5 -> 0xa6) and a 0x10 smaller frame; its ids (0x18
    remove_party_item) and `script_condition`'s (0x10, 0x11) are unchanged.
    `CanCastSkill` moved to 0x140180fc0, recompiled with rsi/rdi but with the
    same five callers, return codes and offsets; the new function at
    0x140180f40 before it is called only by the new script command. Every
    other hooked function (mods and core) is the same code at a new address,
    apart from the skill tooltip builder (bigger frame, same arguments).
    `RecalcStats` now gives ranged DEX x 9 (was x 10). Globals moved +0x20.
    Fixed in 1.0.12 with per-build candidates. Proton, 2026-11-19: all ten
    mods active; Shift+1 swapped Odena's flail and sword; quicksave and
    quickload kept the slot (no mismatch); extra-skill-slots' tooltip shows
    the 1.0.6 text. Not tried on 1.0.6: a Blood Mage cast, quest-item
    scripts, Windows.
  - 1.0.7 (Steam, 2026-12-11, "Weapon Swap"): `97d0124cdc079fc206d439935941a959c75ae29fcad4482abe759ca7f1ddbc15`.
    Required patterns missed for nine mods, which turned themselves off:
    bloodmage-cost, extra-skill-slots, hidden-stats, inventory-sort,
    item-cooldowns, learned-recipes, melee-accuracy, shop-sort, weapon-swap.
    Every core pattern resolved, but the hero struct grew from 0x2b8 to
    0x2d0 bytes (one more equipment slot: the array at +0x10c ends at +0x20c
    instead of +0x208, everything after shifts by 4 to 0x18), so the core
    party list (`savehook::HERO_SIZE`) and party-numbers read heroes 2-4 at
    the wrong address until the fix. Fields up to `+0x108` (valid, id, name,
    class, HP/stamina/mana/Zeal and maxima) didn't move. Party globals moved
    (+0x20e8), `g_party+0x10` is still the hero array. Status-effect entries
    grew 0x2c8 -> 0x2d0, and a 32-slot entity pool's entry 0x3b8 -> 0x3c0.
    `game_load_from_slot` differs only in an assert line number,
    `party_init_from_setup` only in the hero stride; the GuiLayout loader
    and its rect offsets are unchanged. `build::tests::game_exe_build`
    checks 1.0.7. Fixed in 1.0.20. Proton, 2026-12-11 (local build of
    1.0.20): all 14 mods active, every pattern resolved; skip-logos went
    straight to the menu; save 001 gave back Ingwam's sling with the
    message, a menu save cleared the weapon-swap tables from
    `qol_save_1.toml`, and the reload gave nothing twice; party-numbers
    right on all four heroes; hidden-stats rows on Brazkin's page; Z
    sorted 19 entries; enemy-health 74/74 -> 61/74 after a 13-damage hit on
    a Burrower; melee-accuracy logged Flandall (hero 0, base 122) and
    Slimethor (hero 1, base 108), the archers' shots bypassed it;
    extra-skill-slots cast Raven's (hero 2) Aimed Shot from slot 1 by click
    (stamina 22 -> 16, cooldown 3) with the game tooltip and the mod's
    footer; item tooltips draw with item-cooldowns and learned-recipes
    hooked. The game's own swap (RT+X) took no turn: Flandall swapped twice
    and still attacked that round. Not tried: a Blood Mage cast, an item on
    cooldown, a recipe, a shop, heroes 2-4 in melee. Test note: with other
    virtual pads connected, mouse clicks on the game's dialog buttons and
    sheet tabs did nothing (hover worked); a pad's A/RB did.
  - 1.0.8 (Steam, 2026-12-17, a Christmas content drop): `9b60a3480240d3a99e70be737717e77f42c87aeb588dbd1ccf33d948aa8b836d`.
    Checked 2026-12-18 (`tools/pattern-diff.py --disasm`, Ghidra project `uk6`, decompiled old vs new):
    - Three required patterns missed, all in `Hero::RecalcStats` (now 0x14017c710): the core
      `hero_recalc_stats` (and stat-allocation's copy), and ranged-balance's `aura_melee_add`. The function
      gained a third argument, `(Hero*, bool, int)`, and 0x10 bytes of frame. With `(1, 1)` (two callers: 0x140135e50 gives a random
      hero with the Mushroom Bond trait, effect 0x17 `mushroom_bond`, its effect for 2 steps and sets the next
      in 300-500; 0x1401820b0 when that runs out) the current HP, mana and
      stamina move by the change of their maximums (HP at least 1); every other caller passes `(1, 0)` or
      `(0, 0)`. The stat rules themselves are unchanged (DEX block, level bonus, Aura of Blades, the clamps),
      but their offsets in the function moved: DEX block 0x6b3 (was 0x693), level bonus 0x215 (0x1f4), Aura
      0x5b6 (0x59d); dex-crit and ranged-balance check them at load. No mod callback raises a maximum
      (race-traits: armor; dex-crit: crit; ranged-balance: ranged), so the in-call HP follow is safe with
      them. stat-allocation calls it as `(hero, 0, 0)`.
    - Every other pattern resolves. The ~25 functions with changed instructions differ only by relocations,
      misread jump tables, input-action ids +1/+2 (two new actions; `0x1400f8ef0(action)` got a second
      argument, 0) and the RecalcStats argument; in all of them the struct field offsets are the same. No
      mod uses action ids. Struct strides (`imul`) are all the same over the whole `.text`. `.data` globals
      moved +0x1000.
    - Saves: `save_file_revision` 27 -> 28 and the game version 1.0.8 in the save table; nothing of ours
      reads either.
    - Data (64 files: item, armor, enemy, encounter, object, fx defs, four levels, all text, sprites):
      every data patch still applies (the install tests; an `add` fails on an existing entry, so the new
      items don't collide with new-equipment's), and the `expect` guards and stat-allocation's def_def check
      still hold.
    - Tests: the address tests that only run on the current build were moved to 1.0.8 (they skipped on it
      before). All tests, fmt and both clippy runs pass; `uk-qol status` on 1.0.8: all 41 mods work.
    - [x] In game 1.0.8 (Proton, 2026-12-19, loader from main 68ee21b, dex-crit/ranged-balance/race-traits
      switched on for it): all 28 enabled mods active, every data patch applied, skip-logos straight to the
      menu. Creator: a Stoneborn Warrior logged `race-traits: Stonebound ... armor 1 -> 2 (+1)` (sheet Armor 2);
      stat-allocation's buttons moved STR 13 -> 12, DEX 1 -> 2 by mouse, stamina and evasion recalculated
      (evasion 2 -> 4), the armor stayed 2. Quicksave (made on 1.0.7) loaded: ranged-balance logged every hero
      (Raven ranged hit 140 at DEX 12), Raven's sheet melee crit 4% = DEX / 3 (the game's DEX / 10 gives 1%),
      Beastwarden +3 (race-traits' data). F5 saved the save and its sidecar, F9 loaded it back with the same
      values and extra skill slots. Not tried: a Mushroom Bond hero (none in the saves; the trait is game
      code, and no mod raises a maximum), Windows.
  - 2026-11-21: only the current Steam build is supported (Steam has no
    version branches, so every player gets the latest). The 1.0.5 pattern
    candidates are gone, every manifest lists the 1.0.6 build only, and the
    installed-game tests (patterns, `build::tests::game_exe_build`) check
    1.0.6. Enemy-hit armor re-checked in 1.0.6 (`0x14012e170`; the old
    `0x14012e090` note was a wrong address). RE comments that cite
    1.0.5 addresses are left as they are (each names its version).
  - Saves record the version they were made with (the log says "Game
    version: 1.0.3" when loading one).
  - Seen in game (Proton, 2026-11-14): the log shows the 1.0.5 hash above and
    `game version 1.0.5`, stamped in the same second as the load line.
- [x] Byte-pattern scanner with wildcards, unique-match rule, RIP-relative
      and call-target resolution helpers. Unit tests against the current exe.
  - `runtime::pe` (minimal PE32+ reader; `map_file` lays a file out as
    mapped, so offline tools and the game see the same RVAs) and
    `runtime::pattern` (`Pattern`, `Image::scan`/`scan_section`,
    `rip_target`, `call_target`). Patterns can't start with a wildcard;
    code scans cover executable sections only.
  - The real-exe test stores no game bytes: it finds the `lea` that loads a
    known `.rdata` string, then cuts a pattern from that site and scans it
    back. A full `.text` scan takes ~150 ms in a debug build.
- [x] Hook layer (detours + byte patches), applied and removed per mod.
  - `runtime::hook` (`HookSet`): detours through a relay within ±2 GB, with
    a 14-byte absolute jump as fallback; byte patches restore the originals.
    A hook overwritten by another tool is left in place on disable.
  - Code writes are serialized (2026-11-14, first native Windows build):
    two writers on one page raced on `VirtualProtect`, one restoring
    read-execute mid-store of the other, and parallel `cargo test` died with
    0xc0000005 in about half the runs. 10/10 parallel runs pass since.
- [x] Panic and SEH containment around every hook and callback; failing
      mod is disabled for the session.
  - `runtime::guard`: Rust panics are contained (`call`, `call_or` falls
    back to the original). Hardware exceptions aren't recovered: the crash
    handler logs the active mod and marks the session for safe mode.
- [x] Safe mode: crash counter across launches, Shift-at-start override.
  - `runtime::safe`, state in `uk_qol/session.toml`; two abnormal exits in a
    row turn all mods off. `uk-qol reset-safe-mode` clears it.
- [x] Config: `uk_qol/config.toml`, per-mod tables, defaults from the
      mod manifest, reload on change.
  - `runtime::config`, shared with the manager; unknown keys are kept, a
    file that doesn't parse is never overwritten; reload polls mtime/length.
- [x] Mod host: `Mod` trait (`on_load`, `on_unload`, `on_frame`,
      `on_input`, `on_save`, `on_load_save`), manifest + `patterns.toml` loading.
  - `runtime::host`; `runtime::bridge` wires it to the overlay, hotkeys,
    frames and config.
- [x] Save hooks: find the game's save and load functions; write and read
      `<save name>.qol.toml` sidecars keyed by hero.
  - `runtime::savehook`, patterns in `crates/runtime/patterns/core.toml`
    (override: `uk_qol/patterns/core.toml`; mod id `core` is reserved).
    Detours, each calling the original first: SaveGame_Write (every save
    path) → `Host::save` and write the sidecar; Game_LoadFromSlot →
    read it and `Host::load_save` (no sidecar = empty state);
    Save_DeleteFile → delete the sidecar; Party_InitFromPartySetup (only
    called for a new game) → empty state. Saving starts from the state of
    the game in play, not from the target file's old sidecar.
  - Game_LoadFromSlot is hooked at its two calls (1.0.7: 0x1400d8b36 with
    silent = 1, 0x1400d8af4 with silent = 0, both in the game-state switch
    0x1400d8450; patterns `game_load_call_1`/`_2`) with
    `HookSet::call_site`, not at its first bytes (2026-12-12, v1.1.1); if
    the calls aren't found, the function itself is detoured as before.
    `game_load_from_slot` also resolves through `game_load_call_1`. Tests:
    `hook::win_tests::call_site_hook_leaves_the_callee_alone` (Wine),
    `savehook::tests::load_call_sites_checks_both_calls`,
    `corehooks::tests::load_resolves_with_a_hooked_head` (real exe).
  - Running next to Awakened Evil (Nexus mod 18, a plugin of the Underkeep
    Mod Framework; player report 2026-12-12, "Save check 1.9.2 is off:
    Game_LoadFromSlot head not found"), v1.1.1. AE searches memory for
    about 70 function heads and checks the calls to them when the
    framework loads it, about 10 s after our hooks used to go in. With our
    hooks in first it turned off its save check, enchanting (`GetDef`,
    our `itemmap`), casting enchantments (`can_cast_skill`), Storage and
    more; moving our load hook to its call sites only changed the message
    ("the load menu doesn't call the load the plugin found"). Fix: `run`
    waits for the game's first winmm call (the startup gate, right after
    the framework's "starting the game") before resolving patterns and
    installing hooks, and `host::own_image` maps the exe file from disk,
    so patterns match whatever others patched and our detours chain on
    top of theirs. The user messaged AE's author (Krugmods, on Nexus) the
    same day to coordinate; decided 2026-12-12: no Mod Framework plugin
    build of our runtime ("they can grab it from GitHub like everyone
    else").
  - AE's author replied (2026-12-12; AE 1.9.2, game 1.0.7): all of AE's pattern searches, head checks and
    hook installs run once, before the framework logs "starting the game"; nothing is checked again later,
    and AE never unhooks or rewrites a head it patched. Mid-game it only flips one `jne` in the difficulty
    row for a DR save (0x14025b05c, checking those 6 bytes before each flip), swaps one slot in monster
    behaviour vtables during Dreadfall night (data), and changes Lone Wolf and fast summon turns. Its
    patches: a 5-byte `E9` at the heads of GetDef 0x140104150, the text lookup 0x1400edcb0 and HasText
    0x1400eda70 (its trampoline replays 15 bytes and returns to head + 15, so a detour on top must write
    within those 15 bytes; AE calls the three through its trampolines, so its own calls skip our
    detours); inside Game_LoadFromSlot at the enter-level call 0x140160e88 (it only checks that the menu
    calls 0x1400d8af4 and 0x1400d8b36 go to the function); inside CanCastSkill at 0x140182578,
    0x14018260c, 0x140182646 and 0x14018264e (it calls the function at its head); inside PaySkillCost at
    0x140185dd5 (checking 50 bytes from there); the sprite record queue's caller 0x140152135 (head
    checked once; the call still goes to the head, so through our detour); inside the melee attack at
    0x140130efa, 0x14013193a and 0x140131a0e. Following a jump at a head (our old order) would need AE to
    mask the head bytes in most of its patterns; possible later, not needed now.
  - Checked against that list (2026-12-12): every pattern of ours resolves on the 1.0.7 exe, and none is
    within 16 bytes of an AE site except `get_def` (our one detour on an AE head: 5-byte `jmp`, or 14 bytes
    in the far fallback, both within AE's 15) and the text lookup and HasText, which our mods only call
    (through AE's hook). No mod of ours writes a vtable slot or the difficulty row. So nothing to change.
    One effect: AE's own GetDef calls skip `itemmap`, so AE would get null for a `new-equipment` item
    whose def is missing (the mod off); the game's own lookups still get the fallback.
  - [x] In game 1.0.7 (Proton, 2026-12-12) with framework 1.0.5 + AE 1.9.2
    and 21 of our mods on: AE's warnings match a run without us (three
    unrelated ones); its save check, GetDef hook, casting enchantments,
    Storage and Dreadfall eyes are in; ours all active, the game waited
    688 ms at the gate. Loading a save started without AE: AE refused it
    (its save check working through our call-site hook), our load hook
    ran. Without AE: menu load and F9 quickload both through the load
    hook, F5 quicksave wrote the sidecar.
  - The game writes saves only through `ISteamRemoteStorage` (1.0.5).
    Sidecars go there too (next item); the local fallback is
    `uk_qol/saves/<account>/<save>.qol.toml`, `<account>` from
    `SteamAPI_SteamUser_v023` / `SteamAPI_ISteamUser_GetSteamID` (low 32
    bits), `default` without Steam.
  - Hero keys: `hero_id` is only the creation slot, so mods key heroes by
    `savehook::hero_key` = `"<hero_id>:<name>"`; `savehook::party_heroes()`
    reads the 4 heroes at `g_party+0x10` (stride 0x2b8; valid +0, hero_id
    +8, name String +0x10, class +0x94), every read checked with
    `VirtualQuery` (`runtime::game`).
  - In game (Proton, 2026-11-14): loading save_1 logged `no sidecar at
    …\uk_qol\saves\4229148\save_1.qol.toml` and the party
    `0:Odena (paladin), 1:Kabam (thief), 2:Brazkin (bloodmage), 3:Ingwam
    (voidcaller)`; a new save wrote `save_2.qol.toml`, loading it read it,
    deleting it in game removed it; "Autosave and Quit" wrote
    `save_auto.qol.toml`; Quick Start logged `new-game hook: new party; mod
    state reset`. The account id matched Steam's `userdata/4229148`.
  - A sidecar that can't be read (tested with `format = 99`) is logged on
    load and left as it is when the game saves over that slot (merged build
    with the overlay, same day).
- [x] Sync sidecars through Steam Cloud (decided 2026-11-14): write and read
      them through `ISteamRemoteStorage` like the saves (e.g.
      `qol_save_1.toml`; the game's save list ignores names with a `.`), so
      mod state, and stored weapons above all, follows a save to other PCs
      and the Deck. Without Steam, stay local. Move existing local sidecars
      into the cloud once, without losing one that's newer locally.
  - 2026-11-14: `runtime::steam` (flat exports `SteamAPI_SteamRemoteStorage_v016`,
    FileWrite/Read/Exists/Delete, GetFileSize/Timestamp; any missing → local,
    logged once), `save::Store`, name `qol_<save>.toml`. Read = the newer of
    cloud and a local leftover (tie: cloud); write = cloud, local if
    FileWrite fails; delete = both. Migration runs at the first hook of each
    session with Steam: a local sidecar whose save is in the cloud is
    uploaded byte for byte if newer than the cloud copy, then moved to
    `saves/<account>/migrated/` (never replacing an older backup); others
    stay. `saves/default/` is never migrated. Unreadable guard keyed by save
    name, so it covers whichever copy was read.
  - Save list (1.0.5, `0x1401c27b0`): the only caller of the cloud listing
    (`GetFileCount`/`GetFileNameAndSize`, `0x1400633a0`) keeps names matching
    the anchored, case-sensitive glob `save_*` (`0x1400291a0`), then drops
    any with an extension. `qol_*.toml` fails both.
  - In game (Proton, 2026-11-14): the first load migrated `save_1` and
    `save_auto` sidecars (copied, local moved to `migrated/`) and read
    `qol_save_1.toml`; a new save wrote `qol_save_2.toml` in `remote/`, loading
    it read it, deleting it in game removed it; the load and save lists
    showed only the saves. After exit `remotecache.vdf` had the `qol_*`
    files synced (`syncstate` 1, `remotetime` set) and dropped
    `qol_save_2.toml`. A newer local `format = 99` sidecar was read, flagged,
    and left (local and cloud) when the game saved over that slot.
  - Not tested: a second PC / Deck pulling the files, the no-Steam path in
    game (unit tests only), a full cloud quota, an unreadable file in the
    cloud itself (same code path as local).
- [x] Note in the log which mods were active, for crash triage (the game's
      BugSplat reporter will also see our crashes).
  - `active mods: …` in `uk_qol.log` and in `session.toml`; the next start
    logs which mods the previous abnormal session had.

## 3. Data patching

- [x] `dft` crate: read and write the DfT format (header, string table,
      varint records, value types). Round-trip test on every `base/*.txt.rfile`.
      Reuse Underkeeper's `dft.rs` as the starting point. (Done in section 0.)
- [x] Hook the rfile loader and apply in-memory patches from `patches/`.
  - `runtime::datapatch`: detour of DefTable_Parse (data, size, name), the
    funnel of every DfT parse (defs, text, levels, saves, profile). Patches
    from active mods (`Mod::patches`) then `uk_qol/patches/*.toml`, fixed at
    start; the patched buffer is leaked (kept for the process lifetime) and
    reused for identical input. Saves and `player_profile` are refused.
  - Names the loader passes are `<folder>/<name>.txt` (`def/def_skill.txt`,
    `text/text_common_en.txt`, `menu/def_menu.txt`), as `dft::patch`
    assumed; `log_defs = true` under `[runtime]` in config.toml lists them.
    Saves arrive as `save_1` / `save_auto`, the profile as `player_profile`,
    levels as `level/<Name>.level`.
  - In game (2026-11-14): a user patch setting
    `text_common_en.menu_new_game` showed "QOL PATCHED" on the main menu.
  - Timing: core hooks installed at .519, the startup gate released the game
    at .519 ("waited 11 ms"), the first DefTable_Parse (`def/def.txt`) came
    1.27 s later, so every def load is patched.
- [x] Patch format: path-based set/add/remove on records, declarative TOML.
  - `dft::patch`; documented in CONTRIBUTING, "Data patches".

## 4. Overlay and input

- [x] Hook `SDL_GL_SwapWindow` and `SDL_PollEvent` (named SDL3 exports).
  - Done by IAT patching of `underkeep.exe` (`runtime::iat`), not detours:
    the exe imports both by name from `SDL3.dll`, and each name occurs once
    in the exe (only in the import table), so it doesn't fetch them through
    `GetProcAddress`/`SDL_GL_GetProcAddress`. SDL's internal calls aren't
    redirected (not needed). `overlay::install()` runs from the runtime
    thread right after the first log line; the exe's imports are bound by
    then. A slot that doesn't hold SDL's own address is chained and logged.
  - Also hooked: `SDL_GetGamepadButton` and `SDL_GetGamepadAxis`, which the
    game imports to poll pad state; they read "released" while the menu is
    open and for buttons whose press was swallowed. Optional: missing imports
    are logged, not fatal.
  - The game ships SDL 3.4.18 (`SDL-release-3.4.18` in `SDL3.dll`). Event
    layouts and constants (`overlay::sdl`) are from the 3.4.18 headers, with
    size/offset tests.
  - Panic containment: each hook calls the original SDL function exactly
    once, outside `guard::call_or("overlay", …)`; a panic in the overlay
    delivers the event / presents the frame, and after one the hooks are
    pass-throughs.
  - Wine test (2026-11-14, Proton 11 wine, fresh prefix): a MinGW SDL3 GL
    program linked against the game's `SDL3.dll` (copied to scratch, not the
    repo) with the proxy: hooks installed, a synthetic F10 opens the menu
    and never reaches the program, and GL state compared before and after
    every `SDL_GL_SwapWindow` (program, VAO, buffers, texture unit and
    binding, viewport, scissor, blend, depth, cull, stencil, sRGB, color
    mask, unpack state, framebuffers) is identical over ~2400 frames on a
    3.3 core and a 4.6 compatibility context.
- [x] egui on the game's GL context; F10 opens the mod menu.
  - Renderer: **egui + egui_glow** (0.37), not Dear ImGui: no MinGW C++
    compiler is installed, a C++ build would add a C toolchain to CI and risk
    libstdc++/libgcc imports, and egui is pure Rust and matches the manager.
    GL functions are loaded through `SDL_GL_GetProcAddress` (opengl32 is not
    imported). Default fonts cover Latin, Czech/Polish and Cyrillic.
  - The DLL grows to ~4.7 MB and imports `bcryptprimitives.dll` (std's
    random seed for egui's hash maps; a system DLL on Windows 10+ and Wine).
  - Every GL state egui touches is saved and restored around the frame
    (`overlay::gl`, a drop guard, so a panic also restores); the painter is
    created inside that scope. The context version and profile are logged:
    `overlay: GL 3.3 core profile; GL_VERSION …`. A new GL context (e.g. after
    a mode change) gets a new renderer.
  - UI scale: 1 at 1080 lines and below (Steam Deck), proportional above.
    While open the cursor is shown if the game hid it, and restored on close.
- [x] Mod list, settings forms generated from manifests, per-mod status
      and failure reasons.
  - The host registers `overlay::set_host(Arc<dyn OverlayHost>)` (mod rows:
    name, version, on/off, `ModState` Active/Off/Failed(reason)/
    Unsupported(reason), settings with `SettingKind` bool/int/float/string/
    enum/key) and `overlay::set_input_sink(fn(&InputEvent) -> bool)`.
    `SettingKind::from_manifest` reads `type`, `min`, `max`, `choices` from
    a `[settings.<key>]` table. Not wired to the host yet.
  - The sink gets presses and releases (a release's return value is
    ignored). Host and sink run inside the overlay's guard, so the host must
    wrap each mod call in `guard::call(mod_id, …)`. If the overlay itself
    fails, the menu is force-closed so pad polling and the cursor recover.
  - The log notes each change of the game's text-input state
    (`overlay: game text input on/off`), since hotkeys pause while it's on.
- [x] Hotkey system on SDL events: keyboard and gamepad, rebindable,
      swallows the event when a mod handles it.
  - `runtime::hotkey`: specs `S`, `Shift+1`, `Ctrl+Alt+F5`, `Num5`, `Pad:Y`,
    `Pad:LB+Pad:X`, `Pad:LT` (triggers count as pressed past half way);
    modifiers match exactly. A `key` setting is a hotkey: the host calls
    `hotkey::set_binding`, mods test `hotkey::pressed` in `on_input`.
  - A swallowed press's release and repeats are swallowed too; releases of
    keys the game saw pressed always reach it (no stuck keys when the menu
    opens). No mod input while the game has SDL text input active or the
    menu is open.
  - Rebinding in the menu: "Change", then a key (with modifiers) or pad
    buttons; a pad chord is captured when its first button is released.
- [x] Gamepad navigation of the overlay (Steam Deck).
  - L3+R3 (`Pad:LS+Pad:RS`) opens and closes the menu: stick clicks are
    the least likely game binding. The first stick's press reaches the game.
    D-pad or left stick moves focus (with repeat), A activates, B closes
    (or leaves a text field), LB/RB page. Not yet checked with a real pad or
    whether the game uses L3/R3.
- [x] Translatable strings (en first; cs, de, es, fr, pl, ru later).
  - `runtime::i18n`: ids with English text; empty tables for cs, de, es, fr,
    pl, ru fall back to English. The language comes from SDL's preferred
    locales unless `i18n::set_lang` was called.
- [x] HUD widgets for mods (`runtime::hud`, `Mod::has_hud` / `Mod::hud`;
      CONTRIBUTING, "HUD widgets").
  - 2026-11-14, game 1.0.5: the game's GUI is a virtual 640x360 space
    (y down), fitted into the window with `s = min(w/640, h/360)` and
    centred, `pixel = ((w - 640s)/2, (h - 360s)/2) + gui * s`, unrounded
    (the per-frame camera setup; the same values are its letterbox
    viewport, and the mouse goes back through the inverse). The HUD's named
    rects are f32 `{x, y, w, h}` in the `GuiLayout` global (`def_def`'s
    `gui` table), read live. The HUD is up when game state is 4, the HUD
    mode is 1, 2, 3 or 6 (0: no HUD; 11: the full-screen map, seen in
    game), and the menu state and HUD interaction mode are 0. Five core
    patterns.
  - The overlay runs a HUD pass only while an active mod's `has_hud` is true
    and the HUD is up; a mouse press inside a clickable widget of the last
    frame is swallowed with its release, everything else (and all motion)
    reaches the game. No gamepad focus on HUD widgets.
  - Checked in game with the `uk_qol/hud-debug` outlines: at 3440x1440
    (scale 4, bars of 440 px) and in a 1280x800 window (scale 2, bars of
    40 px) every layout rect sits on its HUD element. Clicks pushed as real
    SDL events at both sizes (a temporary test build): widget clicks reached
    the mods and were swallowed, a click on the dungeon view was delivered.
  - Cost: with the widgets of all four mods up, the overlay's draw takes
    about 0.14-0.19 ms of CPU per frame at 3440x1440 (600-frame averages).
    Nothing runs while no active mod has HUD widgets.
  - Not followed: the GUI camera's screen-shake offset. The character
    sheet (HUD mode 6) was seen in game with weapon-swap's sheet slot
    (2026-11-14). Not seen in game: alchemy (10, excluded), the widgets
    in a fight (static: nothing on the battle path sets the menu state or
    interaction mode; target selection hides them).
  - 2026-11-14 (Windows report: the cursor disappeared behind HUD
    widgets): the game draws its UI into an offscreen frame in three
    layers (panels, popups, the dragged item), copies it to the window,
    then draws its own cursor sprite, so widgets drawn at swap time covered
    both. The HUD (and toasts) now draw when the game submits its top UI
    layer (`overlay::layer`, core pattern `ui_layers_draw`), into the
    game's framebuffer (3440x1440 at a 3441x1440 window); the menu stays at
    swap time. Without the pattern the HUD draws at swap time and the
    game's cursor sprite (`g_cursor_cvar` / `g_cvars` pick cursor1..3) is
    redrawn over widgets under the pointer. Both checked in game 1.0.5 with
    pushed SDL events (a temporary test build): the cursor over the Blood
    Mage badge and the Sort button, a carried flail over the badge's
    tooltip and over the second weapon slot, the menu (F10); the fallback
    with `ui_layers_draw` broken by a pattern override. Not checked: a
    real mouse on Windows.

## 5. Reverse engineering per mod

Do in the current Ghidra project of the exe; record function names,
offsets and patterns in each mod's `patterns.toml` with a comment.

- [x] **Blood Mage:** the bone check and payment in the spell-cost path
      (start from the skill opcode handlers, e.g. `blood_pact` 0xa5).
      Where bones are counted (party inventory item?).
  - See `mods/bloodmage-cost/patterns.toml`.
- [x] **Inventory:** inventory container struct, item struct (category,
      rarity, value, stack size, max stack), "dragging" and trade state,
      the function that marks the inventory changed / refreshes the UI.
  - See `mods/inventory-sort/patterns.toml`.
- [x] **Weapon swap:** how the character sheet draws and handles equipment
      slots (to add a ranged slot that behaves like them), the game's equip
      function, how combat turns are spent (to charge a turn on swap), the
      `ranged_weapon` flag, two-handed weapons vs shields, how to serialize
      an item into the sidecar and rebuild it on load.
  - 2026-11-14, game 1.0.5 (`mods/weapon-swap/patterns.toml`):
    `Hero::EquipItem(hero, item, slot, mode, notify)`; mode 1 = from the
    inventory panel (mode 3, the HUD hand slot, reads the UI context
    through a pointer that is null outside the game's UI pass: crash). A two-handed weapon
    unequips the shield into the inventory. Ranged = item type 1, weapon
    type 5 (bows, crossbows and slings). An item is def name + count +
    cooldown (`Item::SaveState`); `Item_Create(def)` rebuilds it;
    `Item_Take(item, all, n)` (the game's "used up" path) removes and
    deletes one. In battle = the game's own check (living, aware monster);
    a hero's turn ends with round action 3 (`TurnManager` queue), which
    sets `+0x208`/`+0x209` and moves on. `g_state` is 4 after loading a
    save.
  - 2026-11-14 (game 1.0.5, Ghidra project `uk3`; `uk2` is an older exe):
    the GUI is an immediate-mode UI whose context the `cursor` global
    points at only during the UI pass (null between frames, pad or not);
    the context itself is in its own global (`ui_context`). Item drags are
    click to pick up, click to drop (drag style 1); the item stays where
    it was until a drop target equips or moves it, then the target ends
    the drag (`drag_end`). `drag_item` returns the carried item (kind 0: a
    hero's slot, 1: party inventory, 2: floor). The sheet (`char_sheet`,
    selected hero) rewrites its 11 slot rects every frame. All in
    `mods/weapon-swap/patterns.toml`.
- [x] **Skill slots:** how `selected_skill_slot` and the skill slot are
      stored per hero, the cast path from the HUD button, the HUD layout
      entries (`hud_skill_slot_*`, `face_hand_slot_*` in `def_def`).
  - 2026-11-14: `face_hand_slot_(2i+1)` / `(2i+2)` are hero i's weapon and
    skill slots (29x29 in GUI space), `face_rect_1..4` the portraits,
    `inventory_rect` the party inventory panel. The game's code reads a
    fixed set of rects, so new slots are overlay widgets (`runtime::hud`),
    not layout patches. The rest: `mods/extra-skill-slots/patterns.toml`.

- [x] **Skip logos:** where `anim_startup_logo` (Rake in Grass and FMOD
      logos, ~3 s on every launch) is started and how it hands over to the
      main menu.
  - The per-frame update's logo wait (`mods/skip-logos/patterns.toml`).
  - 2026-11-14, game 1.0.5: launch shows ~1 s of black window, the logos,
    then the main menu. The intro cinematic plays only on first run
    (`intro_was_played 1` in `game_config.txt`), so no mod is needed for it.

## 6. Mods

In order of difficulty; each ships when done, with settings and tests.

Testing is on Linux with Proton only: no Windows machine, and Wine/Proton stands in for Windows (the user's
decision, 2026-12-12). No item waits on a Windows check.

- [x] `skip-logos`: start on the main menu without the startup logos; one
      on/off setting, nothing saved.
  - Works in game 1.0.5; a startup gate holds the game until the hooks are in.
  - Game 1.0.7: `logo_wait` 0x14015f0f5 (per-frame update 0x14015edd0). The
    state-1 block (logo check, the `jne` patched, the main-menu / intro
    hand-over callees) is the same code; the rest of the update differs
    (frame layout, hero stride, a pad-action id argument, a party check
    moved out). Not tried in game on 1.0.7.
- [x] `bloodmage-cost`: per-hero `bones` / `health` toggle, hotkey, icon on
      the skill button, sidecar persistence.
  - 2026-11-14: HUD badge (**B** / **HP**) in each Blood Mage's skill slot
    corner, click toggles (`hud_badge`, default on); seen in game, the click
    path tested with pushed SDL clicks.
  - 2026-12-11, game 1.0.7: `can_cast_skill` (0x140182300) and
    `selected_hero` (0x140442284) missed: the Hero grew 0x2b8 -> 0x2d0 (two
    more equipment pointers at +0x268, so skill count/states/selected skill
    moved +0x10 to 0x278/0x280/0x288; a new stat field moved Hero+0x158..
    +0x20a by +4). Patterns updated. CanCastSkill, PaySkillCost (0x140185c80)
    and LoseHP (0x14017dc30) changed only in those offsets and the Item size
    (0x2c8 -> 0x2d0); same arguments, return codes (8 = not enough health),
    callers (5, 1, 1) and bone scan. What the mod reads is unchanged: HP
    +0xfc, class +0x94, party inventory count 0x140442458 with entries at
    +8 (0x18 each), Item count +0xd0, type +0x100 (16 = bone). The runtime's
    `savehook::HERO_SIZE` (0x2b8) must become 0x2d0 for the badge and the
    hotkey on heroes 2-4 (not this mod's file).
    - [x] In game 1.0.7: with a Blood Mage not in the first party slot, a
      cast in `health` mode costs HP and keeps the bones, `bones` mode takes
      a bone; the badge sits on that hero's slot and its click and the **B**
      key switch the mode (log line per cast: hp and bones before/after).
      Passed 2026-12-11 (Proton): Creaux in the 4th slot, Blood Lance in combat.
  - 2026-12-12 (night run): `can_cast_skill` moved into the runtime as the shared point `CanCastSkill`
    (the mod subscribes, same behaviour; done.md section 9 groundwork), the bone scan uses
    `savehook::party_bones()` and friends (section 9 `bone-count`), and Bloodfall's tooltip shows
    `bloodfall_bones` (pattern `skill_cost_lines`; section 9 `blood-lance`).
- [x] `inventory-sort`: category → rarity/value → name, merge stacks,
      skip equipped and quick slots; hotkey **S** first, then the overlay
      button anchored to the inventory panel.
  - 2026-11-14: **Sort** button in `inventory_rect`'s top-right corner,
    shown while a sort is allowed (window focus not required for showing),
    `hud_button` (default on); a pushed click sorted ("already sorted").
  - 2026-11-14: the result is a toast ("Inventory sorted", "… already
    sorted", "not sorted: not now", "sort failed"), and the button's tooltip
    says the order. Clicked with a real (uinput) mouse under Proton: works.
  - Game 1.0.7 (2026-12-11): `gui_ctx` missed (the `addss` registers after
    it changed; pattern now ends at `F3 0F 58`). Globals moved +0x20e0 to
    +0x2218 (gui_ctx 0x14043eb68, inventory 0x140442450 +0x2148). ItemParams fields from
    `recipe` on moved 8 bytes up: price `Item+0x430`, stackable `+0x43a`
    (Inventory::Add 0x140199d80 reads the new offset; otherwise the same
    code). Installed-game test re-pointed to 1.0.7.
    - [x] In game 1.0.7: sort a mixed inventory (key Z and the button) on
      the plain HUD, the character sheet and the pad inventory cursor;
      prices order within a category; no sort while dragging an item.
      2026-12-11 (Proton): Z and the button on the plain HUD pass.
      2026-12-12 (Proton, main c5bb38e, edited save_2): the character sheet's Equip tab sorts (`sorted 99
      entries`, toast "Inventory sorted"); the pad inventory cursor (BACK opens it, HUD mode 3) takes Z
      (`already sorted (99 entries)`); an item held on the cursor blocks it (`key ignored: mouse press or drag
      in progress (2)`). **Found and fixed:** in 1.0.7 each sheet tab is its own HUD mode (6 Equip, 7 Char,
      8 Skills, 9 Quests; the party inventory is on screen beside all four), and only 6 sorted (`key ignored:
      HUD mode 7`, no Sort button). `SORT_MODES` is now 1, 3, 6-9 (test `sort_modes_cover_every_sheet_tab`);
      relaunched with the fix: the Char tab sorts (`sorted 101 entries`, button shown), Skills and Quests
      take Z (`already sorted`).
    - [x] Merging split stacks in game: not reachable in 1.0.7. The game never leaves two stacks of one
      stackable item: shift-click picks up and moves the whole stack, buying and picking up add to the
      existing stack (Inventory::Add merges), and loading merges a save's duplicates. The merge stays as
      a guard, covered by the unit test `finds_duplicate_stacks` (closed 2026-12-12; reopen if a game
      update adds stack splitting).
  - 2026-12-12 (night run): pinned items (`pinned`, `pin_place`, a detour of the grid comparator
    0x14019a230): done.md section 10 "`inventory-sort` pinned items".
- [x] `weapon-swap`: ranged slot on the character sheet (ranged weapons
      only), drag in/out like other slots, swap via the game's equip function;
      Shift+1..4 and a selected-hero key; `swap_costs_turn` (default true);
      the slot's item saved to and restored from the sidecar.
  - 2026-11-14, 0.1.0 works in game 1.0.5: slot per hero in the mod's
    overlay menu section (store the bow in hand or one from the inventory,
    swap, move to inventory), symmetric swap through `Hero::EquipItem`,
    keys (tested with pad bindings), sidecar save / load / other save
    loaded with an empty slot; item counts logged before and after every
    action, all conserved.
  - Combat tested 2026-11-14 (new game, the giant rats): a swap ends the
    hero's turn (greyed out, next hero selected, monsters act after the
    last hero, next round normal); swaps during the monsters' turn are
    refused; `swap_costs_turn = false` swaps for free.
  - Not tested in game: a hero who already acted being refused, a level
    change (static: the level change runs `Game_SaveGameState` right
    before re-restoring the party, so its snapshot is current): no fight
    or stairs were reached in this session (the test save starts in the
    opening forest). New-game `g_state` 3 is static only.
  - 2026-11-14: the slot on the character sheet, an overlay widget left of
    the helmet slot (placed from the sheet's live slot rects), drawn like
    the game's empty slots (`sheet_slot`, default on; its bow silhouette
    was later replaced by the game's sword sprite and a "II", below). Tested in game with pushed SDL mouse and
    key events (3440x1440 and a 1706x960 window): a sling from the hand
    and from the inventory clicked into it, a shortbow onto the filled
    slot (the sling went to the inventory), the hand's bow onto the filled
    slot (a swap), a potion refused (red, stays on the cursor), the stored
    weapon clicked onto the sheet's weapon slot and the HUD hand slot
    (swaps) and onto the inventory, right-click to the inventory, Shift+3
    swaps; a two-handed sling pushed a buckler out and the swap back put
    it on. Item counts conserved in every action. A pushed click on the
    HUD hand slot didn't pick its weapon up while the sheet was open, so
    a bow from another hero's hand (same `Hero::Unequip` path) wasn't
    tried.
  - 2026-11-14: HUD button on the weapon hand slot of heroes with a filled
    slot, showing the stored weapon's initials; click swaps (`hud_button`,
    default on). Seen in game (a sling stored for Kabam: "Sl"); its click
    wasn't pushed (the same path as the other mods' buttons).
- [x] Slot II loss warning: in the README, plus a one-line reminder in
      slot II's tooltip. The player handles emptying slots.
  - 2026-11-14: the first-use notice that had to be acknowledged before the
    slot worked, the menu's notice and the manager's pre-uninstall text are
    removed (the user's decision: README and tooltip only, no blocker).
- [x] `weapon-swap`: turn the ranged slot into a second weapon slot that
      takes any weapon (decided 2026-11-14), so the swap covers sword and
      shield ↔ two-hander and melee ↔ melee as well as melee ↔ ranged. Drop
      the ranged-only check (item type 1, weapon type 5); rename "ranged
      slot" in settings, overlay text, README, the loss warning and the
      manager's pre-uninstall text. Keep the shield behaviour (a two-hander
      puts it in the inventory, swapping back puts it on). Test in game:
      one-hander ↔ one-hander with a shield, two-hander ↔ sword and shield.
  - 2026-11-14: any item of type 1 (weapon) fits; shields are their own item
    type, so they never do. No second shield slot: a shield only moves for a
    two-hander, and the swap already puts it back. The sidecar key stays
    `ranged`, so existing sidecars load.
  - 2026-11-15 (player report: J'Axe refused as "a quest item"): quest
    weapons now go in slot II. The block existed because quest scripts look
    for them where the slot isn't: `encounter_jacob_release` asks
    `party_has_item item_jacob_hand_axe`, then `remove_party_item`s it (400
    XP), and `encounter_wizard_defeat` picks the good ending with
    `party_has_item item_soulforge_axe`. Those are the only weapons with
    `quest_item` (Item+0x433) and the only scripts that name them. The mod
    detours `script_condition` (0x1400da910; condition 0x10
    party_has_item, 0x11 party_has_all_items) and `script_command`
    (0x1400dbc20; command 0x18 remove_party_item). Before one runs, a slot
    II weapon named in its arguments (ctx+0x30) is created in the
    inventory; the slot is cleared on the mod's next frame or save, with a
    toast. In game (Proton, 2026-11-15): with a player patch adding
    `[party_has_item item_damaged_flail]` to the minor heal potion's
    `on_use`, the flail in Kabam's slot II went to the inventory when the
    potion was drunk (the hook read `["item_damaged_flail"]`), the slot
    emptied with the toast, and the potion worked as usual. The Jacob and
    wizard scenes themselves weren't reached, and `remove_party_item` was
    only checked statically (same argument layout, runs the same move).
  - Icon (the user's choice): the game's own empty-weapon-slot sword with a
    pixel "II" drawn by the mod in the slot's top-right corner. The sword is
    read at run time from the player's install (`runtime::sprite`: sprite
    `hud_barbie_sword` in `base/_sprite.db`, its texture in `_texture.db`,
    cut out of the atlas PNG), so no game art is in the repo. The `.db`
    files are a format separate from DfT (`dft::db`, read-only). If the
    sprite can't be read, only the "II" is drawn (logged). The `png`
    decoder adds no DLL imports.
  - In game 1.0.5 (Proton, 2026-11-14, pushed SDL events at 3440x1440): the
    slot looks like the sheet's own slots. Mace in slot II with the rusty
    sword and a wooden shield on: Shift+1 swapped them, the shield stayed
    on; back again. Greatsword dropped on the filled slot (the mace went to
    the inventory), Shift+1: greatsword in hand, shield to the inventory;
    Shift+1: sword in hand, shield back on. Right-click emptied the slot.
    Item counts conserved in every action.
  - 2026-11-14, after the user's Windows test (real mouse): three fixes.
    - The slot's background is now the game's stone, cut out of
      `hud_barbie_equip_slots` (the helmet's cell, x 39..77, y 0..37, stone
      top-left on the rect's), and the highlights are the game's
      `hud_barbie_slot_allow` / `_deny` / `_selected`; the flat drawing is
      the fallback if the sprite is missing or changes size.
  - 2026-11-14: the filled slot (and the weapon following the cursor after
    a click on it) shows the stored weapon's own icon instead of its
    initials on a green square. Each item def in `def/def_item*.txt`
    (`base/def_def_item*.txt.rfile`) names its sprite in `icon`, inherited
    through `parent` (`item_battle_axe` -> `item_axe_02`); the runtime reads
    them once (`sprite::item_icon`). 419 of the 420 item defs in game 1.0.5
    resolve to a sprite that loads (`item_coins` has none). Icons bigger
    than the slot (up to 29x97) are shrunk to fit, keeping their shape. The
    initials stay as the fallback, and on the 11-unit HUD swap button.
    - Held drags: the game's drag source (style 1) turns a press into a
      carry only when the button comes up over the pressed item; released
      elsewhere it cancels (`drag_end`), so a held drag moves nothing in the
      game either. While phase is 1 the context holds the pressed widget's
      id at +0x68 (HUD hand slot: `0x1c + 2 * hero, 0`; inventory: `panel,
      UI object id`), but no payload. The slot remembers the pressed item
      (inventory: `drag_item` with the payload filled in for the call, then
      restored; sheet weapon / two-hander's shield slot: by the pointer's
      position when the press is first seen) and drops it in when the
      phase goes from 1 to 0 with the pointer over the slot. In game (test
      build with pushed SDL events): Oris's two-handed sling held from the
      sheet's weapon slot onto slot II: green frame while held, in the slot
      on release, counts conserved. Held drags from the inventory: see the
      real-mouse test below.
    - The cursor covering: see the HUD widgets item (`ui_layers_draw`).
  - 2026-11-14, after the second Windows report (drops still bounce back),
    tested under Proton with a real mouse (a uinput device, so the whole OS
    input path, not pushed SDL events) on build d545bbd: from the sheet's
    weapon slot and from the inventory, click-then-click and held drags
    (also a 2 s hold and a slow drag) all put the weapon in slot II; counts
    conserved. Only a press and release within a frame or two bounced back
    (the press is never seen; no human drag is that fast). The HUD hand
    slot takes no clicks while the sheet is open (game behaviour), so it
    can't be a drag source there. Cause found on Windows: the unacknowledged
    notice gate (section 1), now removed.
  - 2026-11-17 (player request: slot II showed no game tooltip): a filled
    slot II shows the game's own item tooltip (`tooltip.rs`). The game has
    one tooltip, armed per frame by `tooltip_show` 0x140167270 (text, pos,
    delay; clears the compare text 0x140371750) and drawn, then disarmed,
    by `tooltip_draw` 0x140166850 near the end of the frame (after the
    inventory panel 0x1401fc2c0). The HUD pass records the hovered slot;
    a detour of `tooltip_draw` arms the tooltip just before the original,
    at the layout point `inventory_item_tooltip_position` (lookup
    0x14011e950), with the compare text set to the weapon in hand, as the
    panel does for an inventory weapon. Texts come from `item_tooltip`
    0x140248ed0 (out, item, compare, hero, 0, 0) on a temporary item
    (`Item_Create`, then `Item_Take` at once), plus two appended lines (the
    right-click hint and the loss warning); rebuilt when the hover starts
    or the hero, weapon or hand weapon changes. The compare text must be
    set with String_Copy 0x140027970: 0x140027a00 *moves* (empties its
    source), which made the compare panel vanish after one frame. All
    tooltip patterns are optional; without them the slot keeps its egui
    text. In game (Proton, 1.0.5, uinput mouse, save 001): flail in
    Ingwam's slot (bare hands) shows its tooltip, "Required strength" red;
    in Kabam's slot it shows the arrows against her dagger and the
    dagger's **Equipped** panel, like the inventory flail; 15 hovers in and
    out with no flicker or stale tooltip; afterwards "items conserved" and
    nothing extra in the inventory or on the floor. Windows not tried.
  - 2026-12-11, game 1.0.7 ("Weapon Swap"): the game has native weapon
    sets, so the mod is retired (decommissioned, see below). What the game
    does (static RE, 1.0.7 addresses):
    - Each hero has two sets of weapon hand + off hand. The swap
      (0x14017f330) flips `Hero+0x2a4` (the active set, 0/1), exchanges
      `Hero+0x230`/`+0x238` (equipment slots 4 weapon, 5 shield) with
      `+0x268`/`+0x270` (new slots 11 and 12: the equipment array grew from
      11 to 13), plays sound `swap_weapons` and recalculates the stats
      (0x14017bf20). So shields and two-handers are covered by the game.
    - It queues no round action (nothing on the TurnManager queue,
      0x1401c9540, in it or its callees): a swap costs no turn, in or out
      of combat. The key's caller (0x14021c090) checks `g_game_state != 3`,
      HUD mode 1 or 6, no target mode, the menu closed and an unidentified
      0x1400545b0 being false; not checked whether that blocks the
      monsters' turn.
    - Callers: the character sheet's small switch buttons on the weapon and
      shield slots (`barbie_slot_quick_switch_rect`, sprites
      `hud_barbie_slot_switch_1/2`, 0x14022c3b0), right-click on a HUD
      hand slot (0x14021e050), and the control `control_swap_weapons`
      ("Swap Weapons (Hero)", id 0x1e, on the selected hero, 0x14021c090,
      with the hint `tooltip_swap_weapons`). Its control table entry
      (0x140308520) defaults to `none none gamepad_rtrigger+gamepad_x`:
      unbound on the keyboard. Its label sits with the other "(Hero)"
      controls in the text file, but whether the Keyboard Controls menu
      lists it wasn't checked; a `game_config.txt` line
      (`control_swap_weapons <key> none ...`, like `control_hero1`) works
      either way. One
      key for the selected hero; no per-hero keys (select with
      `control_hero1..4` first). Tutorial `tutorial_swap_weapon`: "Right-click
      a weapon slot to swap weapons."
    - Saved by the game: `active_swap_weapon_slot` in the hero's state
      (Hero::SaveState 0x140178e80, RestoreState 0x14017a950); the second
      set's items go with the equipment slots.
    - Also 1.0.7: hero struct 0x2b8 -> 0x2d0 bytes (party heroes at
      0x140441738), Item two-handed flag 0x430 -> 0x438, stackable 0x432 ->
      0x43a; Item count +0xd0 and cooldown +0xe8 unchanged (Item restore
      0x140178c80); the party inventory is 0x140442450 (+8 count, +0x10
      entries of 0x18 bytes, unchanged layout).
    - What the mod still added: one key per hero (Shift+1..4) instead of
      select + swap, the HUD button, and the optional turn cost. Not
      substantial next to the game's own sets, which also cover the shield
      and are saved in the game's own save. Decision (user's rule): retire
      it safely.
  - 2026-12-11, decommissioned (same id, so installs with it on pick it
    up): slot, sheet widget, HUD button, keys, swap, turn cost, quest
    detours, cooldown ticks, tooltip and all settings removed (`cooldown`,
    `quest`, `slot`, `tooltip` gone). Its one job: on `on_load_save` it
    reads every `heroes."<key>".ranged` and `global.parked` entry of the
    sidecar (no `party_items` or hero-key check: saves made on 1.0.7 while
    the mod was off carry stale fingerprints, and those are the saves that
    need it), and the next `on_frame` creates each weapon (`Item_Create`,
    count +0xd0, cooldown +0xe8) and adds it to the party inventory
    (`Inventory::Add`, newly picked), checked by finding it in the
    inventory list; toast + menu line + log per weapon ("<hero>'s slot II
    weapon (<item>) is back in the party inventory"). `on_save` (only
    after the game's save succeeded) removes exactly the returned entries
    from the carried sidecar state (matched by value) and, once no weapon
    is left, the shield notes, empty `parked` and `party_items`. Unreadable
    entries and weapons the game refused stay untouched. Each load hands
    every entry out once; turning the mod on mid-game or off resets it, so
    it never touches a sidecar before it has seen a load. Known gap: if
    the mod is turned off after returning a weapon and the game is saved
    while it's off, the carried entry survives and the next load returns
    the weapon again (README says to keep it on until saved). Patterns: 4
    (`item_create`, `item_take` only to delete an item the inventory
    refused, `inventory_add`, `party_inventory` new anchor in
    Hero::Unequip 0x140180170); all resolve once on 1.0.7. Unit tests in
    `state.rs` cover parsing, cleared-only-after-a-save, once per load,
    refused and unreadable entries.
  - In-game check (lead, 1.0.7): `qol_save_1.toml` (save 001) holds
    `3:Ingwam` `item_sling` in slot II; no other sidecar holds one. The
    save (Nov 25) is newer than its sidecar (Nov 14), so first count the
    slings in save 001 with the mod off (baseline). Mod on, load 001: toast
    "Ingwam's slot II weapon (sling) is back in the party inventory",
    baseline + 1 slings, log line. Load 001 again without saving: again
    baseline + 1 (001's game file never had it). F5: only
    `qol_save_quick.toml` loses the entry (reloading 001 still returns
    it, as it should). Save from the menu to slot 1: the log says the entry
    is cleared, `qol_save_1.toml` has no `[mods.weapon-swap...]` tables;
    load 001 again: no toast, baseline + 1. Autosave: load 001, take a
    level change (autosave), load the autosave: the sling, no toast.
    Parked, missing hero and bad def: append to the quicksave's sidecar
    `[mods.weapon-swap.global] parked = [{ def = "item_short_bow", hero =
    "9:Gone" }]` and `[mods.weapon-swap.heroes."0:Nobody".ranged] def =
    "item_does_not_exist"`, load the quicksave: "a parked slot II weapon
    (short bow, from Gone)" comes back; the bad def gives a "couldn't
    return" toast and stays in the sidecar after a save. Also check: is
    "Swap Weapons (Hero)" listed in Keyboard Controls?
- [x] `extra-skill-slots`: 3 extra slots (1–5), HUD layout data patch,
      right-click to assign, unbound keys, sidecar persistence.
  - Deviation: overlay HUD buttons instead of a layout data patch (section 5).
  - 2026-11-14: HUD buttons in a column right of each hero's skill slot
    (9 GUI units, smaller for 4–5 slots), the skill's initials, full name
    on hover; left-click casts for that hero (the same queue path as the
    keys), right-click or a click on an empty slot opens the game's skill
    panel for it (`hud_buttons`, default on). In game: a pushed left click
    cast through the game's checks ("Cooldown not finished yet!"), a right
    click opened the panel, closing it put the original skill back. Text
    labels, not the game's skill icons (their textures weren't traced).
  - 2026-11-15 (player request): a button is red while its skill is on
    cooldown ("on cooldown" in the hover text and the menu). Read
    where CanCastSkill (0x140180ed0) reads it: skill state +0x10 for a class
    skill, Item+0xd8+0x10 for an item skill; above 0 means "Cooldown not
    finished yet!". The game's own slot greys out for any refusal and shows
    no count; its tooltip prints the def's cooldown as a bare number, so the
    unit of what's left wasn't settled and no count is shown. Static RE
    only; not yet seen in game.
  - 2026-11-17 (player request): hovering a button with a skill shows the
    game's own skill tooltip (`tooltip.rs`), in the place the game's skill
    slot shows it, with two lines added: which slot and the clicks, and
    "On cooldown." while it is. The HUD skill slot (0x14021dd40, once per
    hero per frame, before the tooltip pass) builds its text with
    0x140246580 (out, hero, skill state, 1 class / 3 item skill, 1) and
    arms it at (dung_view.x - GuiLayout+0x40c - 6, dung_view.y). The mod
    detours that slot function and does the same for the hovered extra
    slot's hero (weapon-swap already holds the tooltip pass). All new
    patterns optional; without them the buttons keep their own text.
    Empty slots and skills the hero lost keep the mod's text. The added
    lines are English only. Proton, game 1.0.5: a class skill (Lay on
    Hands) showed the game's tooltip beside the dungeon view, where the
    game's own slot shows it; 10 hover cycles between the extra slot and
    the game's slot, no errors, nothing left behind. Not tried: an item
    skill, a slot on cooldown, Windows.
  - 2026-12-11, game 1.0.7 ("Weapon Swap"): 9 patterns missed (3 required).
    Hero is 0x2d0 bytes (was 0x2b8) and holds 13 equipment pointers at
    +0x210 (the 11 worn slots, then the other weapon set); skill count,
    states and the selected-skill pair moved to +0x278/+0x280/+0x288.
    SkillDef passive +0x5a4 -> +0x5b4; Item skill +0x578 -> +0x580, has-skill
    +0x598 -> +0x5a0; Item skill state stays +0xd8. The game's skill picker
    (0x140246520) still lists item skills from slots 0..10 only, so
    `EQUIP_SLOTS` stays 11. New addresses: TurnManager 0x140441518 (the HUD
    slot's queue call, now with r14d/r13d), heroes 0x140441738, selected
    hero 0x140442284, UI event init/post/free 0x1400d7ab0/0x1400d7f90/
    0x1400d7cf0 (event 0x1a, hero at +0x10, unchanged), HUD skill slot
    0x14021eae0 (rewritten, smaller frame, same (?, ?, hero) arguments, one
    call per hero per frame from 0x14021d492), skill tooltip 0x140247300
    (same arguments), width 0x14043ef7c. `_DoRoundAction` changed only in
    offsets and a cancel-control check (control id 0x46 -> 0x47, a new
    control was added); PushAction, the queue gate (0x140141c50, still
    called with 2), Text_Get and the RoundAction fields are unchanged. The
    installed-game test now checks the 1.0.7 tooltip addresses.
    - [x] In game 1.0.7: assign a class skill and an item skill to extra
      slots of a hero not in the first party slot; cast both by key and by
      click (the game's checks run: "Cooldown not finished yet!"), the red
      cooldown state, right-click opens the game's skill panel and the pick
      lands in the slot, the hover tooltip shows beside the dungeon view.
      Swap weapon sets with an item skill assigned: the slot turns missing,
      then works again after swapping back.
      2026-12-12 (Proton, main c5bb38e, save_2, Slimethor in party slot 2, keys F6/F7 set in config):
      click on slot 2 cast Void Mend (Belt of Second Wind; "Slimethor healed for 8"), the slot turned red
      and its tooltip (left of the dungeon view) adds "On cooldown."; a second click and F7 give the game's
      "Cooldown not finished yet!"; F6 and a click on slot 1 (Void Veil, level 0) give "The skill must be
      unlocked first!" (log `slot N runs for Slimethor: <skill>` each time). Right-click on slot 3 opened
      the game's skill panel (Skills and Items rows), the Ice Shard pick landed (`slot 3 =
      item_skill_ice_shard (from the skill panel)`). With the Staff of Ice Crystals in set II, swapping to
      set I (right-click on the HUD weapon slot) makes the slot "Ice Shard (not available)", swapping back
      restores it and a click cast it (cooldown 5). An unequipped belt shows "Void Mend (not available)"
      the same way.
      2026-12-12 (Proton, main 50cbcbf, quicksave): a successful class-skill cast from an extra slot.
      Right-click on Slimethor's slot 1 (party slot 2) opened the skill panel, and A on Void Mend
      (Voidcaller class skill, level 1) gave `slot 1 = skill_void_mend (from the skill panel)`. A left click
      then logged `slot 1 runs for Slimethor: skill_void_mend` and `waiting for a target`, and the game asked
      "Who to cast the Void Mend on?". A click on Flandall's portrait gave "Flandall healed for 5 health
      points" (30 -> 35), Slimethor's mana went 44 -> 37 (cost 7), and the log said `target selection over;
      original skill back`. The slot turned red and its tooltip ends "On cooldown."; Slimethor's turn was
      used.
  - 2026-12-12 (night run): setting `wheel_cycle` (on): the mouse wheel over an extra slot's button
    assigns it the hero's next/previous skill (`assignable_skills`), as `skill-cycle` does on the game's
    slot; seen in game (done.md section 10 `skill-cycle`).
- [x] `borderless-compat`: borderless fullscreen always takes the game's
      Compatibility ("emulated borderless") path; one on/off setting, on
      by default, nothing saved.
  - Why: players report that on Windows the default Performance mode takes
    the screen over like exclusive fullscreen (OpenGL), which breaks HDR;
    the game's own fix is the Compatibility setting, which few find.
  - 2026-11-14: a 6-byte patch of the display-mode setter's `je` to the
    emulated path (`mods/borderless-compat/patterns.toml`); the pattern
    matches once in 1.0.5. Leaving the mode uses the game's own state
    flag, so windowed and exclusive still work.
  - [x] Test in game: HDR and Alt+Tab on Windows (section 1).
    - Proton, 2026-11-14, game 1.0.5: with `fullscreen 1` and
      `borderless_fullscreen_mode 0` (Performance; both are the game's
      defaults, so `game_config.txt` leaves them out), the game log says
      `Changing display mode to emulated borderless fullscreen...`. Without
      the mod the same settings log `...to borderless fullscreen...`.
    - Windows: not tested (see the correction in section 1).
  - Game 1.0.7: `borderless_choice` 0x14006d3c1, the same code.
- [x] `item-highlight`: items on the ground, containers, switches, usable
      and breakable objects are recolored in the dungeon view (default `#33FF33`, strength 0.85),
      each group switchable; **H** toggles, the choice is kept (`shown`).
  - How: a detour of QueueWorldSprite (`sprite_submit`) finds the entity
    from the sprite's pick id (`pick_lookup`) and its class from RTTI
    (Item, Container, Chest, Button, and Decorations named `*wall_lock*`);
    chests only while closed, alcoves only with items in them. The
    `DungObject` shader gets a branch for highlight amounts >= 2 through a
    `glShaderSource` wrapper (exe import of `SDL_GL_GetProcAddress`); the
    game's own highlight statement is kept for everything else.
  - Runtime: new `color` setting type (overlay and manager pickers) and
    `bridge::request_setting` for a mod's own setting changes.
  - [x] Proton, 2026-11-15, game 1.0.5: floor items, an alcove and the
    items in it glow; the toggle hides it and saves `shown`.
  - [x] In game: a closed chest, a lever or wall button, a keyhole (only
    checked in the disassembly so far), the **H** key itself, and the
    fallback look when the mod is turned on mid-session.
    2026-12-12 (Proton, 1.0.7): closed chest (Tower Level 4) tinted, plain once opened; **H** flips `shown`;
    keyhole (Outer Halls `wall_lock_silver` 198) tinted. Still open: a lever or wall button (same Button class as
    the keyhole), the mid-session fallback look.
    2026-12-12 (later, Proton, 1.0.7, build 172c341): wall button (Fangroot `forest_stone_wall_button` 1639 at
    (-2, -26)) glows in the switches color and keeps glowing after it is pressed (`triggered = 1`; the game still
    offers "Press"; Button has no used-state check, as designed). No lever tried. Fallback look: mod off at start,
    turned on in F10 ("switched on in the menu: active"): button and potion close to the normal look, a barrel only
    a lighter mauve-red tint over its texture (weaker than the normal flat red); H and "stop after breaking" work.
    Screenshots kept in `~/.cache/uk-qol/spot-checks-2026-12-12/` (local, not committed).
  - 2026-11-15: released in 1.0.2 (tag `v1.0.2`). The shader anchor (one
    statement of the game's GLSL, kept verbatim in the mod as its search
    string) was approved by the user.
  - 2026-11-23 (1.0.18, a player's request: also mark clickable and
    breakable scenery for a completionist run): three Decoration groups
    from live state, no new pattern. Entity +0x18 disabled, +0x1c
    interact_disabled, +0x48 interact priority, interact area +0xb0 (w/h
    +0xb8/+0xbc); the picker (1.0.6 0x14013be40) uses vtable slot 9
    (0x1401cbfa0) for can-interact. The engine_decoration script sets the
    priority to 0 with nothing to do, 500 with a custom on_interact, and 50
    or 0 after the first use, so **usable** = can interact and priority
    > 50. **Breakable** = Decoration +0xd0 hp > 0 (def `health`, < 0 once
    killed) and +0xd4 sprite_state 0 (barrels, crates, urns, webs,
    furniture). **Torches and braziers** (by def name) are their own group,
    off by default (they never run out; some puzzles use braziers). Keyholes
    stay switches only. Debug log adds priority/hp per decoration.
    - [x] In game: the forest event boulder, a tree hole, berry bushes,
      village barrels (glow, then stop after use / breaking).
      2026-12-12 (Proton, 1.0.7): a used berry bush no glow; near an unused one (Fangroot 916) a small sprite
      glowed and stopped after a click (berries picked not proven). Boulder, tree hole, barrels still open.
      2026-12-12 (later, Proton, 1.0.7): tree hole (Underkeep Surroundings `tree_oak1_with_hide` 1259 at
      (15, -25)) glows, plain after the stash is found; a barrel (Fangroot `barrel1` 630 moved by save edit; no
      village barrel tried) glows red, debris plain after one hit, drops glow. **Boulder fails "stop after use":**
      Fangroot `boulder_caerlin_large2_no_mud_hole` 2582 at (16, -42) still glows after "Probe the hole" started
      and ended the Grassfang snake event: its own state never changes (`script_state "0"`, priority unchanged;
      the wrist hole 1911 gets `triggered = 1`), so the usable rule can't see it; using it again only shows "the
      hole at its base lies quiet now". Open: a fix would need the linked hole's state or a per-def rule.
      **Not a bug at that point (2026-12-12, encounter script read):** the boulder's `on_interact` only passes
      the click on (`@target1 trigger`, target the encounter object 1911, `encounter_forest_wrist_hole`); after
      the snake (`rock_snake_out`) "Reach inside" still gives `item_ring_beastbane` and sets
      `rock_golden_coin_out`, and the encounter offers its choices forever. Fix (2942fdf, released in 1.1.2): `SPENT_BY_GLOBAL`, a
      list of definition names with the encounter global that means "nothing left"; the boulder stops glowing
      once `rock_golden_coin_out` is non-zero. The mod reads it with DefTable_GetInt (pattern
      `deftable_get_int`, 0x1400f9d70) on the globals table (save manager 0x140443d70 + 8, pattern
      `g_save_table`; both optional, same patterns as `pre-ending-save`) with a key of its own: the name and
      the script runner's hash (`h ^= h * 32 + (h >> 2) + byte`, found in `set_global_int`, ExecuteCommand case
      0x7f, 0x1401ca5f0). The same definition is also placed in East Garden (and the demo level); there it
      follows the same global.
      Proton, 2026-12-12, game 1.0.7, build 2942fdf: save with `gvars.rock_snake_out = 1` only, the boulder
      glows (H on/off); "Reach inside" gives the Beastbane Ring and the glow is gone on the ring's screen; a save
      with both globals loaded mid-session, no glow. Both patterns resolved, no errors, clean exit.
  - 2026-11-25 (1.0.19, a player's report): one color per group (items
    `color`, then `color_containers`, `_switches`, `_objects`,
    `_breakables`, `_lights`). Apple trees (`tree2`) go by sprite state:
    the game can leave a tree with apples at priority 0 after a load
    (it still drops apples). Usable objects also need sprite state 0, so
    dug graves (`shallow_grave_dirt` keeps priority 250) stop glowing.
    Lights add `campfire`; `*non_switchable` braziers are left out.
    Campfires and floor braziers have no sprite, only effects: the mod
    swaps Decoration vtable slot 7 (0x1401d0100, effect draw) to note the
    decoration and detours the particle quad builder 0x140153160 (pattern
    `effect_quad`, optional); additive particles (record +0x28, sprite
    +0x24) are only tinted, others recolored. "Show items behind objects"
    (on by default, cvar 3) draws see-through item copies as GUI batch
    commands in 0x14013ed40 (pattern `behind_overlay`, optional); the mod
    recolors those after the pass. The shader recolor is now weighted by
    texture alpha. Runtime: `iat::swap_pointer`.
    - [x] Proton, 2026-11-25, game 1.0.6: group colors, an apple tree at
      priority 0 (glowed after the fix, dropped an apple), bare trees not
      marked, unlit and lit campfire, lit and unlit torches, see-through
      copies recolored (debug log), chest, barrels, weapon rack.
    - [x] In game: a dug grave, a floor brazier, a non-switchable brazier.
      2026-12-12 (Proton, 1.0.7, H off/on screenshots): undug grave (Fangroot 1722) tinted, dug (`sprite_state 1`)
      no glow; unlit floor brazier (Outer Halls (-21, -63)) pale yellow with `lights` on. Still open: a
      non-switchable brazier (`brazier2_non_switchable` 700 at (22, -37), Underkeep Surroundings).
      2026-12-12 (later): that brazier, lit, is not marked with `lights` on (H on/off identical); control unlit
      `campfire1` 412 at (25, -25) tinted (pale grey-green rather than clearly `#FFFF80`).
  - Game 1.0.7: `sprite_submit` 0x140150990, `pick_lookup` 0x1401d5660,
    `effect_quad` 0x140154620 are the same code; `behind_overlay`
    0x1401403c0 only reads one of its own struct's fields 0x18 later (the
    GUI batch and sprite command layout the mod uses are unchanged). The
    Item, Container, Chest, Button and Decoration vtables have the same
    slots, and the functions behind slots 7 (effects), 8 and 9 (can
    interact) are unchanged. Not tried in game on 1.0.7.
- [x] `melee-accuracy` (asked 2026-11-16): melee hit chance gets
      `max(0, stat x per_point)` (default 2), the stat being the one the
      attack's damage scales on (DEX for `uses_dexterity` items, else STR,
      also unarmed). Off by default (balance change).
  - The rules (1.0.5): melee hit = `100 + Hero+0x160 - Monster+0x134 -
    Monster+0x130` in the hero melee attack 0x14012f830; ranged uses
    `Hero+0x164`, which `RecalcStats` (0x14017a8b0) fills with DEX x 10 +
    bonuses (DEX x 9 since game 1.0.6: `lea eax,[rcx+rcx*8]`). Only that function, ranged (0x140133160), thrown (0x140132230)
    and `SkillAddStatusEffectToEnemy` (0x140182910, a status chance)
    subtract monster evasion, so weapon skills share the melee roll.
  - How: detour of the melee attack (7 arguments); for the call it raises
    `Hero+0x160` by the bonus and puts it back unless `RecalcStats` rebuilt
    it meanwhile; party heroes only, no nesting. The mod checks the hit
    computation sits at attack+0x134, so a changed formula turns it off.
  - [x] Proton, 2026-11-16, game 1.0.5, rats in Fangroot Forest: a STR 13
    Warrior with a sword got +26, a DEX 5 Voidcaller with a dagger +10, a
    STR 6 Wizard's staff swing +12; the Ranger's sling shot didn't go
    through the hook; the Warrior's next attack started from the game's 0
    again.
  - 2026-12-11, game 1.0.7: both patterns missed. The melee attack is
    0x140130e10 (still 7 arguments, the 6th the weapon skill); its hit
    check, now at +0x135, reads the melee bonus from Hero+0x164 (a new
    Hero field moved +0x158..+0x20a by 4; Righteous Strike flag 0x20a ->
    0x20e) and is otherwise the same: `100 + bonus - Monster+0x134 -
    Monster+0x130`, -50 under status 0x1000007. The damage stat function
    (0x140186ab0) still takes DEX (+0x110) for `uses_dexterity`
    (Item+0x124), else STR (+0x10c). Ranged (0x140134690): `Hero+0x168 -
    Monster+0x138 - Monster+0x130`, RecalcStats (0x14017bf20) still adds
    DEX x 9 to +0x168; thrown (0x1401328d0) still 100 minus the melee
    evasions. The 1.0.7 changes in these functions (undead bonus damage,
    the ranged damage cut, aura of blades) all come after the hit roll, so
    `ranged_mirror` and the other numbers stand. Code: `HERO_MELEE_HIT`
    0x164, `HERO_RIGHTEOUS` 0x20e, `HIT_CHECK_OFFSET` 0x135. Party heroes
    are found through `savehook`, whose `HERO_SIZE` must be 0x2d0 for
    heroes 2-4.
    - [x] In game 1.0.7: a melee attack by a hero in slots 2-4 logs `base N
      instead of 100` with the right STR/DEX and the bonus is back to the
      game's value afterwards; a Paladin's Righteous Strike attack with
      `ranged_mirror` shows RS 1; a ranged shot doesn't go through the hook.
      2026-12-11 (Proton): Slimethor (slot 2) logs `base 108`; a bow shot doesn't go
      through the hook. 2026-12-12 (Proton, main 2673acc, `ranged_mirror`): Flandall (Paladin, STR 11 DEX 3)
      after casting Righteous Strike `RS 1 -> base 96 instead of 100 (melee bonus 0 -> -4)`, his next plain
      attack `RS 0 -> base 86 (melee bonus 0 -> -14)`; every attack starts from `melee bonus 0` again, so the
      bonus is restored after each one (also after Riposte's counter: `50 -> 220`, next attack `0 -> 170`).
- [x] `learned-recipes` (a player's request, 2026-11-16; built 2026-11-17):
      learned recipes get a check mark on their icon and a tooltip line.
  - Learned = the recipe id is in `Party+0xb30` (count) / `+0xb38`
    (`String` array), saved as `unlocked_recipes`; only a successful
    mortar craft (0x1402228f0 → unlock 0x140189490) and the debug command
    `unlock_all_recipes` add to it. Recipe items' `recipe` (ItemParams
    +0x2f0, so `Item+0x410`) match the 25 `alchemy_recipes` ids 1:1.
  - Tooltip: detour of the item tooltip function 0x140248ed0 (wraps the
    builder 0x140249150; the builder lists ingredients only when its 9th
    argument is 0, the shop's item panel passes 1). After it, the mod
    appends `Text_Get` of `uk_qol_recipe_learned` / `_not_learned` with
    `String_Concat` / `String_Assign` / `String_Free`. The keys come from
    the mod's patches on `text/text_common_<lang>.txt` (7 languages);
    a missing key falls back to built-in English.
  - Icon: detour of the item grid's slot drawing 0x140199f80 (inventory
    panel 0x1401fc2c0 and both shop lists in 0x14019c920 go through it).
    After it, for each slot (grid+0x38, 0x30 bytes: rect +0x10, Item*
    +0x20) holding a learned recipe, `DrawSprite` 0x1400730f0 queues
    `hud_icon_quest_completed` (found by name in the sprite table
    0x140379440, count 0x1404426c4) on the HUD batch `**(ui+0x630)` at
    the icon square's top-right corner (`min(w, h)`: shop rows are wide).
    Rows scrolled out of a list are clipped like the icons.
  - Runtime: `savehook::party()` exposes the resolved `g_party`.
  - [x] Proton, 2026-11-17, game 1.0.5: a test save with Healing learned
    and Minor Mana not; inventory marks and both tooltip lines; Barlo's
    shop (opened through a test-only encounter patch, with two extra
    recipes) marks the merchant's Healing row and the party's list; the
    shop panel shows the line; nothing drawn for rows scrolled out.
    English only; other languages and chest panels not checked.
  - [x] The English fallback (mod turned on mid-session, keys missing) is
    untested: in every test the keys were there.
    2026-12-12 (night run, Proton, game 1.0.7): turned on in the F10 menu mid-session ("switched on in
    the menu: active"; its text patches not applied at start); Barlo's Potion of Healing recipe
    shows "Not learned yet" (the built-in English).
  - [ ] While an item is moving (bought, sold, moved: the list at
    0x1404412c8 / the grid's `bVar10` case) the game skips its icon; the
    mark doesn't check that, so a learned recipe's check may show on an
    empty slot for a moment. Cosmetic; not seen in tests.
    2026-12-12 (Proton, 1.0.7): not seen. A click picks a recipe up; its slot keeps the game's dimmed copy with
    the mark on it (not an empty slot); after the drop the mark is on the sorted slot only. Shop buy/sell not tried.
  - 2026-11-17, player report "one Heiltrank recipe checked, the other
    not": not a bug. Five potions have two recipe items with the same name
    and their own recipe ids (`item_recipe_healing` → `item_heal_potion`,
    flask + 2 Amberrose + Crimsonspire; `item_recipe_healing_dvojka` →
    `item_heal_potion_dvojka`, flask + 2 Minor Healing; likewise Mana,
    Endurance, Minor Mana, Cure Poison). Each is learned on its own. README
    says so. Possible follow-up (not decided): show the ingredients in the
    shop's item panel too, where the two look identical.
  - Game 1.0.7 (2026-12-11): `item_tooltip` missed (frame 0x10 bigger;
    now 0x14024a000, same arguments, builder call `Item+0x120` / `+0xd8`
    unchanged). The party's recipe list moved to `Party+0xb90` / `+0xb98`
    (party fields after the hero array +0x60; the `unlocked_recipes` loader
    0x14018aa60 uses +0xb90) and the recipe id to params +0x2f8. Grid
    slot drawing 0x14019b170: registers only; `g_ui` (+0x630), sprite table
    and count resolve unchanged.
    - [x] In game 1.0.7: a learned and an unlearned recipe in the inventory
      and in Barlo's shop (check marks and both tooltip lines).
      2026-12-12 (Proton, main c5bb38e, shop test recipe on save_2 with `unlocked_recipes` healing and
      mana): Barlo's list shows check marks on Potion of Healing and Potion of Mana, none on Potion of
      Stamina; the item panel says "Learned" (green, with mark) and "Not learned yet". In the inventory the
      Healing recipe has the mark and "Learned" under its ingredients, Minor Mana "Not learned yet". Log:
      `check mark is sprite 1846 of 5517`.
- [x] `shop-sort` (a player's request, 2026-11-18: "swords together, armor
      types together"): the merchant's list in shops stays sorted. User's
      choices: its own mod (not an inventory-sort setting), always on (no
      key), category → item type → weapon kind → buy price **low to high**
      → name, the party's side of the shop untouched.
  - Shop panel global 0x1404415c8 (byte +0 open). Open 0x14019c4f0 copies
    the stock list (+0x490, count +0x488, 0x20 each) into a temporary
    merchant `Inventory` at +0x160 (Inventory::Add 0x140198b90) shown by the
    grid at +0x188 (grid+0 = Inventory*, +0x100 changed flag, +0x10c
    selected slot = panel+0x294); close 0x14019c6f0 frees it. The party's
    grid is at +0x40 (on `g_partyInventory`).
  - Every grid's layout update 0x140199920 → layout 0x140199ad0 / 0x140199da0
    sorts the inventory's entries in place (0x140285440, comparator
    0x140199040: category 0x1400ed4f0(item_type), then entry seq) and lays
    out one slot per entry.
  - Buy 0x1401a0fd0 takes the selected slot's Item*, removes it from the
    temporary list by pointer and changes the stock by def name
    (0x14019f2e0); sell 0x1401a0b10 adds to the temporary list
    (0x140198d80), updates the grid, then finds the sold item's slot by
    pointer. So the temporary list's order is display only.
  - The mod detours 0x140199920; for the merchant grid with the changed
    flag set (never set by the mod) it renumbers the entries' seqs to its
    order (unique 0..n-1, next_seq raised to n) before the original runs.
    Sorting key: buy price `Item+0x42c`; weapon kind `Item+0x120` read only
    for item_type 1.
  - Game 1.0.7 (2026-12-11): `g_shop_panel` missed (the HUD field the
    shop-open command sets moved from +0xf54 to +0x1024); panel now
    0x140443800, +0x160 / +0x188 as before (each referenced once, as in
    1.0.6). Buy price moved to `Item+0x434` (params +0x314). Grid update
    0x14019ab10 and the category function 0x1400ee4a0 are the same code.
    - [x] In game 1.0.7: open a shop with mixed weapons and armor; the
      merchant list is grouped by kind, cheapest first; buy one item and
      sell one back.
      2026-12-12 (Proton, main c5bb38e, shop test recipe, 15 weapons/armor/recipes added in mixed order):
      Short Sword 18, Longsword 60, Dagger 8, Battle Axe 30, Great Axe 60, Mace 21, Flail 24, Maul 60, Staff
      of Ice Crystals 60; Buckler, Leather Helmet, Leather Boots 6, Froststep Boots 20, Scale Boots 20 (equal
      price by name); rings 20/20/40/40, amulet, belt; potions and recipes cheapest first. Bought the Great
      Axe from the middle of the axes: that item, 60 coins (3000 -> 2940); sold it back for 25 (-> 2965), it
      returned between Battle Axe and Mace.
  - [x] Proton, 2026-11-18, game 1.0.5: Barlo's shop (shop test recipe)
    with 16 extra weapons and armor pieces added in mixed order. Sorted on
    first open (before any trade): swords, dagger, axes 30 → 60, maces
    24 → 60, crossbow; shields 35 → 80, body armor 30 → 55, helmet, gloves,
    boots 6 → 20 → 50; potions cheapest first, equal prices by name. Bought
    Chain Armor from the middle of its group: exactly that item, 55 coins.
    Sold a Gravecleft Mace: it showed between Flail 24 and Maul 60 and the
    list scrolled to it; buying it back took 35 coins and that item. No
    errors in the log. Close and reopen not tried (the test encounter
    opens the shop once; the stock counts are the game's own code, by
    name).
- [x] `melee-accuracy` formulas (a player's request, 2026-11-17): setting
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
  - [x] Proton: `ranged_mirror` on forest rats (a hero with STR + DEX < 18
    gets a negative change), a broken custom formula shows the toast. No
    Paladin in the test party, so RS is untested in game.
    2026-12-12 (Proton, main 2673acc, vultures in Fangroot Forest): Flandall (Paladin, STR 11 DEX 3)
    `base 86 instead of 100 (melee bonus 0 -> -14)`, with Righteous Strike `RS 1 -> base 96`; the elk
    Warrior (STR 15 DEX 40) `base 270`. Custom formula `STR +` typed in the F10 menu: toast "Melee
    accuracy: custom formula error (unexpected end); using the game's hit chance" and the log line
    `custom formula "STR +": unexpected end; melee attacks use the game's chance`; back to
    `ranged_mirror` it logs the formula again.
  - 2026-12-12 (night run): `ranged_mirror` follows `ranged-balance`'s hit rule while that mod is on,
    and `pub unsafe fn base_hit_chance` gives `enemy-health` the base for its hit line (same
    `ranged_mirror` choice as the attack); done.md section 9 "Ranged, two parts".
- [x] `party-numbers` (a player's request, 2026-11-20: "display character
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
    wrong address until the core `HERO_SIZE` fix (section 2). The bar fields and
    class (+0x94, +0xec..+0x108) and the portrait bar drawing are unchanged.
    Not tried in game on 1.0.7.
  - [x] Proton: numbers line up with the bars; Zeal 0/5 -> 1/5 after a
    hit, mana 44 -> 37 after Void Mend, HP 32 -> 36/37 healed; shown during
    the Void Mend target pick and on the character sheet.
  - Proton, 2026-11-20, game 1.0.6, 3440x1440, Abandoned Caves autosave
    (Paladin, Voidcaller, two Rangers) and a Fallen Swordsman fight; the
    user also checked everything in game and found it fine.
    Not tried: 720p / 1080p (the transform is unit-tested), a dead hero.
- [x] `enemy-health` (a player's request, 2026-11-20: "an enemy hit point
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
  - 2026-12-12 (night run): details lines under each bar (hit chance, armor, evasion, resists; settings
    `details`, `hit_chance`, `details_size`): done.md section 9 "Ranged, two parts".
- [x] `item-cooldowns` (2026-11-21, a player's request: see a belt's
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
    - [x] In game 1.0.7: an item with an ability on cooldown in the
      inventory (turns left, one less after a turn), equipped, and in the
      other weapon set (Ready / turns); a shop item has no Ready.
      2026-12-12 (Proton, main c5bb38e, save_2): Belt of Second Wind (cooldown 100) cast from an extra
      slot, then equipped "Cooldown left 99" after a wait, unequipped (right-click) into the bag still 99,
      98 after one more wait (pad LT; a mouse click on the hourglass with the sheet open didn't pass a
      turn). Staff of Ice Crystals put into weapon set II: "Cooldown left: Ready" (green); cast (5), then
      swapped to set I, two waits, swapped back: 3, so the other set counts down. The game can't show an
      item of the inactive set (no tooltip on the set marker), so it is only seen after swapping back. Shop
      item: Barlo's Ring of Lightning Bolt (added by a test patch) has no Cooldown left / Ready line; long
      items (the staff) are cut off at the bottom of the shop's item panel by the game.
- [x] `hidden-stats` (2026-11-20, asked with party-numbers and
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
    - [x] In game: Archmage items on a Wizard or Voidcaller.
      2026-12-12 (night run, Proton, game 1.0.7, one launch): Slimethor made a Wizard by save edit (level 10,
      WIS 10, Archmage Hat in slot 0, the wizard skill list): "Spell Mana Cost -2". Done.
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
    - [x] In game 1.0.7: stats page of a Ranger (ranged hit, Damage to
      Undead with Ranger's Guard or a Gravebane/Corpsebane ring), a
      Wizard with an Archmage item (Spell Mana Cost), descriptions in the
      side panel, `show_zero` on; the game's own rows unchanged.
      2026-12-12 (Proton, main c5bb38e, save_2, `show_zero = true`): Raven (Ranger, DEX 12) with a Ring of
      Corpsebane: Ranged Hit Chance 123%, Damage to Undead +3, the zero rows shown (Armor Ignored, Damage to
      Animals, Void Resistance 0 ...); the game's own rows (Physical Damage, both crit chances,
      resistances) as before. Spell Mana Cost -2 with the Archmage Hat, on Slimethor (Voidcaller; no Wizard
      in the test party); clicking the row puts its description in the side panel. Not tried: a Wizard.
  - 2026-12-12 (night run, Proton): the Armor-worth line, the ranged-resistance text and the `armor_tooltips`
    rename of the item tooltips' protection lines were added for section 9; findings and evidence under
    done.md section 9 "Ranged, two parts" and "Melee/ranged protection is never explained".
- [x] `minimap-notes`: show the player's own map notes on the minimap as their marker only (the flag, no
  text), the way the minimap already shows its automatic icons (grave, portal, treasure, door). Request:
  fuzzlecutter on Discord (2026-12-12): "I add notes like 'trap', and then end up running into them later
  anyway"; marker only, since text would crowd the small minimap. Visual only, no save or file changes; on by
  default (user, 2026-12-12). Released in 1.1.2 (2026-12-12).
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
  - RE done 2026-12-12 (1.0.7, Ghidra copy `uk5-minimap`): the HUD's minimap frame 0x140213f10 (queues
    `hud_minimap`, sprite id at 0x14037a114, then calls the contents, then `hud_minimap_fg`) calls the minimap's
    contents 0x140212830 (MinimapState* m, float rect[4] x, y, w, h) at 0x140214282, its only caller. The
    contents push the minimap rect as the clip (0x140162d60), fill a 17 x 11 tile buffer around the party
    (0x140212400; party tile i32 x, y at 0x140441728; buffer at m+0x20 len, m+0x28 entries of 0x28 bytes, the
    party at column 8, row 5, world tile = party - (8, 5) + (column, row)), draw floor, walls, then the
    icons (entry +0x10 Sprite*, +0x18 kind 0..3: plain or rotated doors), then edge sprites (0x140212730), then
    the party arrow with DrawSprite 0x140073a80 at 0x140213eb8, and pop the clip in a tail jump (0x140162f60).
    Icons are drawn for columns 1..15, rows 1..9 (7 and 4 tiles from the party) when the entry's word +4 has
    bit 0x10 clear. The fill sets that bit when the tile's explored value (0x1401a6e20) is below 0.9, or always
    when the Automapping setting is 2 (it skips the lookup), so one test covers fog and Automapping. Icon
    position (pivot): `rect.x + rect.w/2 + m+0x14 - tile/2 + dx * tile`, y the same with `rect.y`, `rect.h`,
    `m+0x18` (f32 scroll offsets that slide the map while walking); tile size f32 0x14043ec78 (the full map
    uses the same global). A plain icon is a kind-10 GUI command identical to DrawSprite with rotation 0,
    scale 1, white, depth 0. The minimap is north-up; only the arrow turns.
  - The live notes of the current level: i32 count 0x140441708, array 0x140441710, 0x28 bytes a note (i32 x,
    y; i32 symbol; String text), filled from the save's `map_notes` by 0x1401a7a20 (`tile_pos`, `symbol`,
    `text`; saves have `symbol = ""`, read as the one symbol 0 by 0x1400d70a0). Same struct as the party tile
    (0x140441630 + 0xd8 / + 0xf8). The full map 0x140218fe0 draws each note with the sprite id at 0x14037a1e0
    (`mtile_symbol_default`, loaded by 0x1401ac9a0) as a kind-10 command, plus its text; it doesn't test fog for
    notes (the minimap's icons do, and the mod follows the minimap).
  - Built 2026-12-12 as mod `minimap-notes` (on by default, no settings): call-site hooks on 0x140214282 (keeps
    m and rect for the call) and 0x140213eb8 (draws the flags with the call's own target, DrawSprite, then the
    arrow). Patterns: `minimap_contents_call`, `minimap_arrow_call`, `sprite_table` (the `lea` before the
    arrow), `party_tile` and `tile_size` (the start of the contents), `map_notes` and `note_sprite_id` (the
    full map's note loop). `on_load` checks that both sites are `call rel32` and the arrow's call lies in the
    contents function. Flags go after the edge sprites and before the arrow, so under the arrow and
    `hud_minimap_fg`, clipped like the icons. Logs the counts (notes, drawn, on hidden tiles, out of view)
    when they change. Unit tests: the window, the transform, the site check, and the patterns on the
    installed exe (`UNDERKEEP_DIR`).
  - Awakened Evil: both call sites are far from every AE site (done.md section 2: GetDef, the text lookups,
    Game_LoadFromSlot, CanCastSkill, PaySkillCost, the sprite queue's caller 0x140152135, the melee attack);
    AE patches nothing in 0x140212830..0x140214300.
  - Size: S-M (one RE session, one build and test session). Check that it hooks nowhere Awakened Evil patches
    (done.md section 2, save hooks).
  - [x] In game 1.0.7 (Proton, 2026-12-12, branch build 944d46c; save_2 in Fangroot Forest, party (-22, -48)
    facing east, 7 notes added to the save before launch next to its 3 far ones): the log said "10 notes in
    the level: 4 on the minimap, 1 on hidden tiles, 5 out of its view", as planned. Flags at east 2, north 2
    and west 3 / south 1 on the minimap, the fourth (east 5 / north 3) on the top row, cut by the minimap's
    edge like an icon there would be; none on the unexplored tile (east 3 / south 2); none for the notes 6, 9
    and more tiles away. One step east: the flags moved one tile west with the map. Mod turned off in
    `config.toml` mid-session: no flags; on again: back. Not tried: Automapping set to disabled (the same
    fog bit, per the RE), a level change, the full-map flag position next to the minimap's (the pad opened
    the inventory and the character sheet, not the map).

## 7. Manager

- [x] Install discovery shared with Underkeeper (Steam, Flatpak, Proton,
      CrossOver/Whisky bottles).
  - `manager::paths`, adapted from Underkeeper's (also native Steam, Snap).
- [x] CLI: `detect`, `install`, `status`, `enable`, `disable`, `config`,
      `uninstall`, `report`.
  - Also `update` and `reset-safe-mode`. Uninstall always keeps sidecars.
- [x] GUI (egui): install/uninstall, mod switches and settings,
      compatibility panel, Linux launch-option copy button and check.
  - The launch option is also written to `localconfig.vdf` while Steam is closed.
- [x] Refuse to change files while the game runs.
  - `manager::process`; Steam's config only while Steam is closed too.
- [x] Self-update and mod/pattern updates from GitHub releases with
      SHA-256 checks.
  - `manager::update`: every download is checked against `SHA256SUMS`.
    Exercised against the 1.0.0 release (section 8 test matrix).

## 8. Release

- [x] Tagged release via CI: Windows, Linux, macOS manager builds +
      runtime zip + checksums.
  - Manual run (`workflow_dispatch`, 2026-11-14, run 43648018936): check
    (fmt, both clippys, tests), runtime, Windows and Linux managers passed;
    the DLL's imports are system DLLs only, the CI-built Linux manager runs
    (`update --check`: no release yet). The macOS job failed at once:
    `macos-14` images are retired; now `macos-15`, and the rerun (run
    43648802829) passed every job.
  - 2026-11-14: version 1.0.0 (workspace and every `mod.toml`), tag `v1.0.0`
    pushed for the first release.
  - 2026-11-14: release `v1.0.0` published (run 43656770879): both manager
    tarballs, the Windows manager, the runtime and patterns zips,
    `SHA256SUMS`.
  - Found in the 1.0.0 downloads: the Linux and macOS managers come out of
    their tarballs without the execute bit (`actions/upload-artifact` drops
    file modes). The workflow now runs `chmod 755` before `tar` (1.0.1).
    Self-update was never affected (`unpack` sets the mode).
  - 2026-11-14: version 1.0.1 (workspace and every `mod.toml`), tag
    `v1.0.1`: weapon-swap's icon and no notice gate, the hook write lock,
    the update fixes above, executable manager downloads.
  - 2026-11-15: version 1.0.2, tag `v1.0.2`: the new `item-highlight` mod,
    the `color` setting type and `bridge::request_setting`.
  - 2026-11-15: version 1.0.3, tag `v1.0.3`: extra-skill-slots' HUD
    buttons turn red while their skill is on cooldown (a player's request).
  - 2026-11-15: version 1.0.4, tag `v1.0.4`: weapon-swap takes quest
    weapons (a player couldn't put J'Axe in the slot).
  - 2026-11-16: version 1.0.5, tag `v1.0.5`: the new `melee-accuracy`
    mod (off by default).
  - 2026-11-17: version 1.0.6, tag `v1.0.6`: `melee-accuracy` formula
    choices (`stat_bonus`, `ranged_mirror`, `custom`), a player's request.
  - 2026-11-17: version 1.0.7, tag `v1.0.7`: the new `learned-recipes`
    mod (a player's request).
  - 2026-11-17: version 1.0.8, tag `v1.0.8`: weapon-swap's slot II shows
    the game's own item tooltip (a player's request); README explains the
    same-named recipe pairs (a player's learned-recipes report).
  - 2026-11-17: version 1.0.9, tag `v1.0.9`: weapon-swap's `messages`
    setting (`all` / `problems` / `none`) for its popups; a player's
    request (the swap report covered the character sheet).
  - 2026-11-17: version 1.0.10, tag `v1.0.10`: extra-skill-slots' buttons
    show the game's own skill tooltip (a player's request).
  - 2026-11-18: version 1.0.11, tag `v1.0.11`: the new `shop-sort` mod
    (a player's request).
  - 2026-11-19: version 1.0.12, tag `v1.0.12`: patterns for game 1.0.6
    (weapon-swap and bloodmage-cost were off on it); `ranged_mirror` follows
    the game's new ranged rule (DEX x 9).
  - 2026-11-20: version 1.0.13, tag `v1.0.13`: three new mods from player
    requests, `party-numbers`, `enemy-health` (off by default) and
    `hidden-stats`; runtime `Mod::hud_display_only`.
  - 2026-11-20: version 1.0.14, tag `v1.0.14`: running next to the
    Underkeep Mod Framework (its `version.dll`, analysed from its files, not
    run): the manager adds `winmm=n,b` to an existing `WINEDLLOVERRIDES`
    instead of refusing, `uk-qol report` lists other loaders' DLLs and
    folders, README "With other mod loaders"; `tools/pattern-diff.py` for
    game updates; CONTRIBUTING: data patches before code hooks.
  - 2026-11-21: version 1.0.15, tag `v1.0.15`: weapon-swap fixes from a
    player's report: a weapon in slot II counts its cooldown down (per turn
    and per rest step, like the inventory; detours `party_round_tick` and
    `hero_rest_step`), and slot II follows its hero when heroes switch
    places. Tested in game 1.0.6 with Proton.
  - 2026-11-21: version 1.0.16, tag `v1.0.16`: the new `item-cooldowns`
    mod (a player's request).
  - 2026-11-21: version 1.0.17, tag `v1.0.17`: hidden-stats shows the
    spell mana cost change (a player's report). Unit-tested only.
  - 2026-11-23: version 1.0.18, tag `v1.0.18`: item-highlight marks
    usable objects, breakables and (opt-in) torches and braziers (a
    player's request). Unit-tested only.
  - 2026-11-25: version 1.0.19, tag `v1.0.19`: item-highlight colors per
    group, apple trees with apples, dug graves, campfires and see-through
    items (a player's report). Tested in game 1.0.6 with Proton.
- [x] Test matrix: Windows, Linux Proton, Steam Deck; fresh install,
      update, uninstall, save loads without mods.
  - 2026-12-12: version 1.1.1, tag `v1.1.1`: runs next to the Underkeep Mod
    Framework's plugins (Awakened Evil): patterns from the exe file, hooks
    installed at the game's first winmm call, Game_LoadFromSlot hooked at
    its calls (section 2, save hooks). Player report on Discord, tested in
    game with framework 1.0.5 + AE 1.9.2.
  - Linux Proton, 2026-11-14, with the released 1.0.0 Linux manager (CLI):
    `detect`/`status` found the Flatpak install; a fresh `install` (no
    loader in the folder) downloaded the runtime zip, checked it against
    `SHA256SUMS` and wrote the release's `winmm.dll` byte for byte; the game
    loaded it (`uk-qol 1.0.0`, every pattern found). `update` with
    `UK_QOL_FAKE_VERSION=0.9.0`: refused while the game ran, then replaced
    the manager (executable, same hash) and wrote pattern files. `uninstall`
    removed everything it had added (`uk_qol/` gone). Without the loader,
    save 001 (made with mods) loaded and played; the load list showed only
    the game's saves.
  - Found and fixed (main): the update wrote every mod's pattern file
    next to a loader of the same release. A pattern file replaces a mod's
    built-in patterns whole, so after a later loader update these would
    shadow its newer patterns. Pattern files now go only to a loader of
    unknown version (`--dll` installs); every release's loader carries its
    patterns, and `install()` drops pattern files left by an earlier update
    (unless edited by hand). Also: `install` no longer asks to paste the
    launch option when it's set and the only other Steam account never ran
    the game.
  - Windows: not tested (no Windows machine; see the correction in section 1). Steam Deck: not tested; the user has
    no Deck (decided 2026-11-14: left to user reports).
- [x] README: replace "planned" with real install steps and screenshots.
  - 2026-11-14: *Installing* section (Windows, Linux, Deck, macOS, by hand,
    update, uninstall, safe mode), checked against the manager's labels.
    "(none published yet)" dropped for 1.0.0.
  - 2026-11-14: *Screenshots* section with `docs/screenshots/` (HUD widgets,
    slot II on the character sheet, the F10 menu, the manager). In-game
    shots are cropped and credited; the user decided they are the one
    exception to "no game material" (README and CONTRIBUTING say so). The
    manager shot is cropped to its right column (no home path or Steam
    account ids).
- [x] Process for game patches: pattern update turnaround, a pinned issue
      for "game updated, mod X off".
  - CONTRIBUTING, "When the game updates (maintainers)": a day or two,
    steps, and the pinned-issue text; the issue is opened at the first
    game update.
- [x] macOS: no native runtime (decided 2026-11-14). The game runs in a
      CrossOver/Whisky/Wine bottle, which loads the Windows `winmm.dll`; ship
      that plus the existing arm64 manager. Document the bottle's
      `winmm=n,b` override in README and try it once in a bottle.
  - 2026-11-14: README says how to set it (winecfg, *Libraries*, `winmm`,
    *Native then Builtin*). Tried in a fresh Wine 10 prefix (no Mac here)
    with a MinGW exe importing winmm next to the proxy: without the override
    Wine's builtin winmm is used and nothing loads; with the registry
    override (`HKCU\Software\Wine\DllOverrides`, `winmm` = `native,builtin`,
    what a bottle's winecfg writes) the proxy loads and forwards. A real
    CrossOver/Whisky bottle and the arm64 manager aren't tested: the user
    has no Mac (decided 2026-11-14: left to user reports).

## 9. Balance mods

Open section 9 items are in backlog.md section 9.

- [x] Groundwork found by the 1.0.7 check (2026-12-11; research.md, "Cross-cutting findings"), before the
      first mod that needs it: (1) shared hook callbacks in the runtime core where two mods want one address
      (Hero::RecalcStats for `ranged-balance` + `dex-crit`; PaySkillCost; the skill-slot right-click;
      OnMonsterKilled); (2) a select-skill-by-name op in the data-patch format (skills are addressed by
      position today); (3) the party-inventory lookup moved into the runtime (four mods resolve it apart);
      (4) for level patches (`forgetfulness-potion`): an expect/guard op so a changed level turns the mod off.
      **Done 2026-12-11** (static work and unit tests; nothing in game yet):
  - (2)+(4) `dft::patch`: a path step `[key=value]` selects the one list element whose field equals the value
    (string, or int when written bare; none or two is an error), so `skills[name=skill_quickshot].chance`;
    and an `expect` op (`expect = path`, optional `value`) that fails its patch file unless the entry
    matches. Checked on 1.0.7's `def/def_skill.txt` (`game_skills_select_by_name`: quickshot, stillstrike and
    scarlet_shackles are found by name at 0, 9, 44). Documented in CONTRIBUTING, "Data patches". Every section 9
    skill or level patch selects by name and starts with an `expect`.
  - (3) Core pattern `g_party_inventory` (0x140442450, weapon-swap's Unequip site); the core patterns are
    now published before the mods load (`corehooks::publish`, `corehooks::address`), so
    `savehook::party_inventory()` (and `party()`, `party_heroes()`) work in `on_load`;
    `savehook::inventory_items` reads the list. `inventory-sort`, `weapon-swap`, `item-cooldowns` and
    `bloodmage-cost` (count = inventory + 8) dropped their own patterns and use it.
    - [x] In game 1.0.7 (Proton, 2026-12-11, main 54c29cc): the four mods still work. `inventory-sort`: Z and
      the button (`sorted 96 entries`); `weapon-swap`: a seeded slot II sling came back on load; `item-cooldowns`:
      the Belt of Second Wind tooltip shows its cooldown line; `bloodmage-cost`: Blood Lance by Creaux (4th
      slot) in combat, bones mode `bones 125 -> 124`, health mode `hp 15 -> 9`. Not covered: merging split
      stacks (the game merges them on load, so `merged 0`). Crimson Renewal never costs a bone in 1.0.7 (game
      code), so test `bloodmage-cost` with Blood Lance.
  - (1) `runtime::shared`: the runtime owns a point's detour (installed on the first subscriber, left in as
    a pass-through) and runs the subscribed mods' callbacks as a chain, `fn(args, next) -> u64`, in load
    order, each in its mod's guard (a panic skips that callback; `next` never runs twice). Mods subscribe
    with `cx.hooks.shared(point, cb)` on their own `HookSet`, so the callbacks go live and away with the
    mod's hooks. Points: `RecalcStats` (`hero_recalc_stats`, 0x14017bf20, `(Hero*, bool)`: callers pass
    `dl = 1`, use unknown) and `MonsterKilled` (`on_monster_killed`, 0x140138320, `(Monster*)`); both
    signatures checked in Ghidra (uk5 copy). Up to four integer arguments, passed through as registers
    (eight since the follow-up below).
    Tested live under Wine (`hook::win_tests::shared_point_chains_two_sets`: two sets chained on one
    function, a plain detour there refused, the original back after both leave).
    Not done on purpose: PaySkillCost (`bloodmage-cost` wraps it around its own state), the skill slot
    (`extra-skill-slots`) and the melee attack (`melee-accuracy`) stay plain detours until a second mod
    needs one; that mod's change moves the owner onto a new point. (Built the same day after all: below.)
    - [x] In game 1.0.7 (Proton, 2026-12-11, main 9032d9c, with the debug probe): every point installs
      once (`shared hooks: … installed` x4) and turning a mod off and on adds none. RecalcStats: the probe's
      +5 armor shows on the sheet (Flandall 11, gear 6) and doesn't build up. MonsterKilled: once per kill, by
      melee and by damage over time (Blood Lance's bleed); a spell kill not seen then (seen 2026-12-12: a
      Fireball kill gave feel-the-flow's `+6 mana (kill): 313 -> 319`). Ranged shots don't go
      through the melee attack.
      Before any mod subscribes, the runtime's debug probe (`crates/runtime/src/probe.rs`) can check this:
      `[runtime] probe_shared = true` logs every point's calls, `probe_stat_bonus = N` adds N armor
      (`Hero+0x134`) after RecalcStats. Off by default, never for players.
  - [x] Shared points not built yet (deferred from the groundwork, 2026-12-11): PaySkillCost (`bloodmage-cost` owns
        it; needed by `feel-the-flow`'s spell-cost mode and a Bloodfall bone cost), the melee attack 0x140130e10
        (`melee-accuracy`; `feel-the-flow`'s mana-on-hit mode), the skill slot (`extra-skill-slots`; only if
        `skill-cycle` ends up hooking it). Each: add the point, move the owning mod onto it, re-test that mod in
        game.
        **Built (2026-12-11):** points take eight integer arguments now (four registers, four stack
        slots; safe for shorter functions, reasoning and disassembly check in the `runtime::shared` module doc);
        `PaySkillCost` (core pattern `pay_skill_cost`, 0x140185c80) and `MeleeAttack` (`melee_attack`,
        0x140130e10) added, both patterns moved from the mods into core.toml and checked on the 1.0.7 exe.
        `bloodmage-cost` (its PaySkillCost hook only) and `melee-accuracy` are callbacks on them, same behaviour.
        Wine tests: eight args through a point with a stack argument changed, and a one-argument point leaving
        its caller's stack slots alone.
        Skill slot: not needed (`skill-cycle` uses the wheel with no hook on the slot function, research.md
        "skill-cycle"), so no point. Mouse wheel events for mods (`InputEvent::Wheel`) added for it instead.
    - [x] In game 1.0.7 (same pass): `bloodmage-cost` on PaySkillCost (bones `125 -> 124`, health `hp 17 ->
      11`), `melee-accuracy` on MeleeAttack (one `base N instead of 100` line per melee attack, slots 1 and 2;
      off in the menu stops them, on brings them back). A wheel turn no mod takes still scrolls the inventory.
    - [x] 2026-12-12 (night run): `Point::CanCastSkill`, `Hero::CanCastSkill(Hero*, u64 skill_ref) -> int`
      0x140182300, core pattern `can_cast_skill` (moved from `bloodmage-cost`'s patterns.toml to core.toml,
      same bytes), appended at the end of `Point::ALL` (index 6, `detour_6`; `corehooks` name list and address
      test 0x182300 updated; no existing point changed). Decompiled: resolves the skill ref (low dword = index
      into the hero's skill list `+0x280`, 0x18-byte states; out of range: high dword = equipment slot, `+0x210
      + 8 x slot`, the item's skill state at `Item+0xd8` when `Item+0x5a0` != 0), then returns 2 (no skill), 3
      (silenced: status 0x18, or def+0x5b4), 4 (level < 1), 5 (hero level < def+0x34), 7 (item not usable),
      0x0c-0x15 (wrong weapon kind, def+0x30), 6 (cooldown), then the cost by class: cost = `def+0x40 +
      def+0x44 x (level - 1)` (when > 0); Blood Mage: any bone -> 0, else `hp <= cost` -> 8; Zeal (class 1) ->
      9; stamina classes (0, 2, 3) -> 10; mana classes (4, 5): +1 under status 0xa0, minus the equipped items'
      feature 9 values, raised to 1 if below 0, `mana (+0x104) < cost` -> 11. The cost is computed inside, not
      passed. PaySkillCost applies the same +1 / feature 9 / floor 1 to the cost it is given. `bloodmage-cost`
      moved onto the point (the runtime refuses two hooks on one address), same behaviour; `feel-the-flow`
      subscribes for `spell_cost` (done.md section 9 `feel-the-flow`).


Section 9 mods built 2026-12-11 (moved from backlog.md; each off by default, its own crate; groundwork for them: `Mod::settings_patches` + `runtime::patchtext`, the `replace` patch op, `runtime::formula` with `floor` and `levels`; tests apply every data mod's patches to the install with `UNDERKEEP_DIR`):

- [x] `provoking-shout` (Warrior): Provoking Shout redirects damage but isn't worth five skill points. Add
      immunity to critical hits while it lasts (complements Champion's Grip's stun immunity). RE: the Shout's
      effect and duration, and where a crit is rolled against a hero.
      **1.0.7 check (2026-12-11):** feasible, S, data patch: add `bonus: immunity_to_critical = 1` to the
      `provoking_shout` status (the flag Cloak of Ironveil sets, Hero+0x205; Champion's Grip feeds stun
      immunity the same way). The Shout redirects the whole attack (40-100% chance), not a damage split.
      Details: research.md.
      **User's decision (2026-12-11, walk-through):** keep.
      **Built 2026-12-11:** data patches from settings: `status_effects.provoking_shout` gets `bonus { immunity_to_critical = 1 }` (after an `expect` on its `combine`; the `add` fails if an update gives the status a bonus), and the English summary gets a sentence (`replace` on " rounds."). No settings.
      - [x] In game 1.0.7 (Proton, 2026-12-11, main b1b1f2e, all section 9 mods on): summary sentence and an "Immunity to critical damage" row on the tooltip; the Shout redirects the next attack.
      - [x] In game 1.0.7: the immunity itself in combat, with a Warrior who isn't immune already (the test Warrior was a slugman, immune by race). (Proton, 2026-12-12, main 2673acc, edited quicksave/autosave in Fangroot Forest: party Paladin Flandall, an elk Warrior, Ranger, Wizard; then Wizard, Warrior, Blood Mage, Ranger; enabled vultures placed in a line east of the party; test-only patch: vulture crit 100%, health 300): elk Warrior, before the Shout "Duskwither critically hits Slimethor for 24 damage!"; with the Shout up the combat log says "Slimethor is immune to critical damage!" and "Duskwither hits Slimethor for 4 damage"; after it ran out, crits again (on Flandall and Slimethor).
- [x] `riposte` (Warrior): Riposte overlaps Slice and Dice (both deal damage and ignore armor). (a) Replace its
      armor piercing with extra melee accuracy (setting, amount TBD after RE); (b) let it also trigger on dodged
      attacks, so Riposte builds don't have to lower Evasion (setting, author: "if possible"). RE: Riposte's proc
      site (hit vs. dodge branch in the enemy attack, 0x14012e170 on 1.0.6) and its pierce flag.
      **1.0.7 check (2026-12-11):** feasible, M, two detours. Riposte never fires on a dodge (counter
      0x14017def0 runs only after a hit), and its `ignore_armor` is dead data: the counter calls the melee
      attack with no skill, so (a) is really "add accuracy" (raise Hero+0x164 around the counter, compatible
      with `melee-accuracy`); (b) detour the enemy hit 0x14012f700 and call the game's own counter on a dodge.
      Open: does casting Riposte itself attack? Details: research.md.
      **User's decision (2026-12-11, walk-through):** keep both, each a setting: (a) extra accuracy on the counter, (b) the counter also fires on a dodge.
      **Built 2026-12-11** (two plain detours, `mods/riposte`): (a) `accuracy_per_level` (default 10): the counter 0x14017def0 `(hero, monster)` raises `Hero+0x164` by level x 10 for the call (restored only if unchanged; stacks with `melee-accuracy`, which runs inside it); (b) `on_dodge` (default on): after the enemy hit 0x14012f700 `(out, monster, hero, ranged, attack)` returns a dodge (`out+4 == 1`) and the game's guard passes (`*attack == 0`, `attack[0xc] <= 1`, signed, at 0x14013051e), the mod calls the counter at its address (so (a) applies too). No extra ranged guard (the game has none; the counter's adjacency check limits it).
      **Correction to research.md:** casting Riposte does attack (cast 0x140184e10, `skill_type` weapon_attack = SkillDef+0x28 == 1, calls the hero attack 0x1401328d0 with the skill state), and that swing pierces armor (`ignore_armor` from the 6th argument of the melee attack). Only the counter ignores it. So no `ignore_armor` patch: the tooltip line is true.
      - [x] In game 1.0.7 (Proton, 2026-12-11, main b1b1f2e, all section 9 mods on): after an enemy hit, `counter check: Riposte level 3, melee hit bonus 0 -> 30 for the call`, melee-accuracy then `30 -> 54`, the counter hit for 22.
      - [x] In game 1.0.7: a counter on a dodge (dodges came only while the stance was down). (Proton, 2026-12-12, main 2673acc, edited quicksave/autosave in Fangroot Forest: party Paladin Flandall, an elk Warrior, Ranger, Wizard; then Wizard, Warrior, Blood Mage, Ranger; enabled vultures placed in a line east of the party; test-only patch: vulture crit 100%, health 300): Warrior with DEX 40, Riposte 5: `riposte: 1:Slimethor dodged in the Riposte stance: calling the counter`, `melee hit bonus 0 -> 50 for the call`; combat log "Burrower misses Slimethor. Slimethor hits Burrower for 32 damage."
- [x] `divine-guard` (Paladin): practically a waste of points; Sacred Bulwark gives almost the same for the same
      cost. Duration grows with skill level; recasting refreshes, doesn't stack. Settings: duration per level.
      **1.0.7 check (2026-12-11):** feasible, S, data patch: it is a passive giving +level armor for 1 turn on
      every Zeal spend, refreshed not stacked; only the duration doesn't grow. Add `duration_step` (and
      `duration`) to `skill_divine_guard`'s status effect. Details: research.md.
      **User's decision (2026-12-11, walk-through):** keep.
      **Built 2026-12-11:** data patch: after `expect`s (status type, `duration` 1) set `duration` (setting, default 1) and add `duration_step` (default 1): 1..5 turns.
      - [x] In game 1.0.7 (Proton, 2026-12-11, main b1b1f2e, all section 9 mods on): level 3 tooltip Armor +3, Duration 3; a Zeal spend showed "Divine Guard 3" turns in Active Effects.
- [x] `flame-of-conviction` (Paladin): damage per Zeal scales with skill level, from 3 (vanilla) up to 7-8 at the
      top level (author's numbers; ~40 damage before resistances at full Zeal). Stun chance (55%) unchanged.
      Settings: damage per Zeal at each level.
      **1.0.7 check (2026-12-11):** feasible, M, one detour on 0x140186220: for a Paladin the damage formula
      uses Zeal spent where others use skill level, so it's 3 x Zeal at every level (level only raises stun
      15-55%). Detour swaps in a per-level per-Zeal value (default [3, 4, 5, 6, 8]); data-only fallback = one
      flat value. Tooltip shows vanilla unless text is patched. Details: research.md.
      **User's decision (2026-12-11, walk-through):** the detour, per-level damage per Zeal (default [3, 4, 5, 6, 8]); patch the tooltip text too.
      **Built 2026-12-11** (`mods/flame-of-conviction`): detour of the skill damage 0x140186220 (7 args; the 5th is the skill state, its def is used): for a Paladin (`Hero+0x94 == 1`) casting `skill_flame_of_conviction`, the def's damage and step (+0x54/+0x58/+0x5c/+0x60) hold `damage_per_zeal[level]` for the call, then the game's values come back (a nested call doesn't swap twice); guard: the Zeal rule at +0x100. Tooltip: detour of the skill text formatter 0x140246b00 (only caller: the skill tooltip 0x140247300; Flame has a hard-coded `{skill_damage}` case) with the same swap at the tooltip's level, so every language shows it; optional patterns, a miss leaves the game's 3. Setting `damage_per_zeal` default `3, 4, 5, 6, 8`, applies at once.
      - [x] In game 1.0.7 (Proton, 2026-12-11, main b1b1f2e, all section 9 mods on): level 3 tooltip 5 per Zeal (next level 6); log `level 3, 1 Zeal: 5 fire damage per Zeal`, the combat log 5 damage.
      - [x] In game 1.0.7: a cast at 5 Zeal (Zeal edited into a save doesn't survive loading). (Proton, 2026-12-12, main 2673acc, edited quicksave/autosave in Fangroot Forest: party Paladin Flandall, an elk Warrior, Ranger, Wizard; then Wizard, Warrior, Blood Mage, Ranger; enabled vultures placed in a line east of the party; test-only patch: vulture crit 100%, health 300): Zeal built by basic hits (Righteous Strike's extra Zeal on a hit), 5/5; log `Flame of Conviction level 5, 5 Zeal: 8 fire damage per Zeal`, combat log "Flandall hits Duskwither for 44 damage" (40 plus the game's spread) and a stun; Zeal back to 0/5.
- [x] `invisibility-cooldown` (Wizard): Invisibility has no cooldown and can be cast as the last action of every
      turn (author: 305 mana, 7 mana a cast with Archmage clothes = 43 casts). Give it a cooldown, setting with
      3 turns as default (author: 3 or 5). RE: the skill def's cooldown field (Arcane Lock has one).
      **1.0.7 check (2026-12-11):** feasible, S, data patch `cooldown = 3` on `skill_invisibility` (every
      skill's cooldown is the same def field). The abuse still works in 1.0.7: enemies skip invisible heroes;
      the Wizard's last cast hides the whole party each round. Cost 20->12 by level, 7 with Archmage items
      (matches the author). Details: research.md.
      **User's decision (2026-12-11, walk-through):** keep.
      **Built 2026-12-11:** data patch: `add` `cooldown` (setting, default 3) to `skill_invisibility`.
      - [x] In game 1.0.7 (Proton, 2026-12-11, main b1b1f2e, all section 9 mods on): tooltip Cooldown 3; a cast hid the party and the slot showed 3.
- [x] `feel-the-flow` (Wizard): only bonus max mana (60, now 55); not scalable, worthless late. Options from the
      author: (1) mana regen like the Grave Link mutation, not abusable like Aura of the Void: mana on kill, or
      on weapon hits; (2) lower spell costs. It should scale with skill level. **Decide after RE** (user,
      2026-12-11): which hooks exist (kill event, weapon-hit event, PaySkillCost 0x140184940 on 1.0.6).
      **1.0.7 check (2026-12-11):** feasible, S-M. 1.0.7: +11 max mana per level only. **Recommended: mana on
      kill** scaling with level (e.g. [2, 3, 4, 5, 6]), keeping the max-mana bonus: one detour on
      OnMonsterKilled 0x140138320 (every kill source; Gravemind Link already restores +5 mana there through
      RestoreMana 0x14017ea50; no mod hooks it). Mana on weapon hit needs three hooks, one clashing with
      `melee-accuracy`; lower spell cost clashes with `bloodmage-cost` and overlaps the Archmage items.
      Decision for the user at build time. Details: research.md.
      **User's choice (2026-12-11): all three, as a setting the player picks** (`mode = mana_on_kill |
      mana_on_hit | spell_cost`, default mana on kill, the recommended one). Kill: shared point `MonsterKilled`
      (exists). Weapon hit: shared point `MeleeAttack` (exists, `melee-accuracy` is on it), plus ranged and
      thrown attacks (no point yet). Spell cost: shared point `PaySkillCost` (exists, `bloodmage-cost` is on
      it). Each mode's amounts per level as settings.
      **Built 2026-12-11** (`mods/feel-the-flow`): setting `mode`; callbacks on five shared points, the inactive modes pass through. Kill: MonsterKilled, then the game's RestoreMana 0x14017ea50 with the event `on_mana_restored_no_print_no_sound` (a literal String over static bytes works). Hit: MeleeAttack, plus two new points: `RangedAttack` (one ranged shot 0x140134690, `(hero, int, target, weapon, a5, skill, a7)`, no result returned) and `AttackResult` (the combat log line 0x1401293a0 `(Result*, String* attacker_name, Monster* target)`, every attack's result passes it); the mod notes (hero, target) in the shot and reads the result at the log line. Result struct (melee, ranged, thrown): +4 int 0 landed / 1 missed / 2 out of reach, +8 byte no damage, +9 byte critical, +0xc damage; a hit = `+4 == 0 && +8 == 0`. Spell cost: PaySkillCost, cost - cut, min 1. Skill level from `Hero+0x278/+0x280` by def name. Defaults: kill `2, 3, 4, 5, 6`, hit `1, 1, 2, 2, 3`, cost cut `1, 1, 2, 2, 3`; an English summary sentence for the mode (next launch).
      **Correction to research.md:** 0x1401328d0 is the melee driver (Flurry Thrust; lane B's table is right), 0x140133ce0 the ranged driver, 0x140133760 the thrown attack `(out, item, target)` with no hero, so thrown items don't count.
      Known limit: in `spell_cost` mode CanCastSkill (0x140182300, a plain detour of `bloodmage-cost`) still asks for the full cost and the tooltip shows it; making CanCastSkill a shared point would fix it.
      - [x] In game 1.0.7 (Proton, 2026-12-11, main b1b1f2e, all section 9 mods on): mana_on_kill at level 2: three kills `+3 mana (kill): 60 -> 63`, `63 -> 66`, `41 -> 44`; the summary sentence shows.
      - [x] In game 1.0.7: modes mana_on_hit (melee and ranged) and spell_cost. (Proton, 2026-12-12, main 2673acc, edited quicksave/autosave in Fangroot Forest: party Paladin Flandall, an elk Warrior, Ranger, Wizard; then Wizard, Warrior, Blood Mage, Ranger; enabled vultures placed in a line east of the party; test-only patch: vulture crit 100%, health 300), level 5, mode changed in the F10 menu (applies at once): ranged (sling) `+3 mana (ranged hit): 400 -> 403`, melee (a wizard in front with a sword) `+3 mana (melee hit): 395 -> 398`, misses give nothing; spell_cost: Fire Spark `skill cost 8 -> 5 (level 5)`, mana 400 -> 395; mana_on_kill after a Fireball kill `+6 mana (kill)`.
      - [x] 2026-12-12 (night run), the known limit above fixed: a callback on the new shared point
        `CanCastSkill` (groundwork above): in `spell_cost` mode, for a party hero of a mana class with the
        skill, it computes the base cost as the game does (`def+0x40 + def+0x44 x (level - 1)`, the skill ref
        resolved like the game) and raises `Hero+0x104` (mana) by `base - cut_cost(base, cut)` for the call,
        then puts it back (only if it still holds the raised value): so `mana >= cost - cut`, exactly the cost
        PaySkillCost will take. The party check is pointer arithmetic on `g_party` (no reads; the HUD calls
        CanCastSkill every frame); no log line per call. The skill tooltip still shows the full cost (left as
        is: it would need the cost-line builder and a number written into a fresh String). In game 1.0.7
        (Proton, 2026-12-12): Creaux made a Wizard by save edit (the game drops a skill of another class on
        load, so the voidcaller couldn't hold Feel the Flow), Fire Spark 1 (cost 8), Feel the Flow 5 (cut 3),
        mana 6/100: the cast started, `skill cost 8 -> 5 (level 5)`, mana 6 -> 1, the tooltip still says 8.
        Before the change the same case said "Not enough mana!".
- [x] `alchemy-recipes`: recipes that turn two lesser potions into one stronger potion restore less than the two
      inputs. Change them to augment one lesser potion: e.g. Empty Flask + Potion of Minor Healing + Crimsonspire
      Berries -> Potion of Healing (same for mana and stamina). Mushroom Stew: make Hearty Mushroom Stew an
      upgrade of the small stew (e.g. add a mushroom + another berry) instead of the same food per mushroom.
      Numbers from the earlier post (1.0.5): Minor Mana 12-17 (avg 14.5), Mana 17-25 (avg 21), so two Minor
      Mana (29) crafted into one Mana (21) lose 8 and a flask; stews: 2 mushrooms -> 1 food, 4 -> 2 food.
      Alternative from that post: the big stew gives more food but is found later.
      Data patch of the recipe defs; check `learned-recipes` (learned state, `_dvojka` twins) and UKMF
      coexistence.
      **1.0.7 check (2026-12-11):** feasible, S, data patch. The three `_dvojka` recipes still lose value (two
      Minor Mana 29 -> Mana 21; Stamina loses 6; Healing breaks even minus the flask). Recipes are keyed by id
      in the game, the save and `learned-recipes`, so changing ingredients keeps learned state; matching is
      exact-set, no clashes. In game: a finished stew is accepted in the mortar. Details: research.md.
      **User's decision (2026-12-11, walk-through):** keep, potions and stews.
      **Built 2026-12-11:** data patches of `alchemy_recipes` in `def/def.txt`, recipes selected by id (`[recipe=…]`) with their old ingredients `expect`ed: the three `_dvojka` twins take flask + one lesser potion + Crimsonspire Berries (setting `potions`); the Hearty stew takes Minor Mushroom Stew + Mushroom + Crimsonspire Berries (setting `stew`); one patch file each. A test checks no two recipes share ingredients after patching.
      - [x] In game 1.0.7 (Proton, 2026-12-11, main b1b1f2e, all section 9 mods on): flask + Minor Healing + Berries crafted a Potion of Healing; a Minor Mushroom Stew is accepted in the mortar and stew + Mushroom + Berries crafted a Hearty Mushroom Stew.
- [x] `dex-crit`: crit chance from DEX is tiny (10 DEX = 1% melee crit, 14 DEX = 2% ranged). Raise it to
      DEX / 2 or DEX / 3 (setting; author's numbers), or a custom formula. Only against crit-susceptible
      enemies, as now. Check whether `hidden-stats` shows the DEX crit part; add a row if not.
      **1.0.7 check (2026-12-11):** feasible, S (with the shared RecalcStats hook) + text patch. 1.0.7: DEX /
      10 melee, DEX / 7 ranged, clamped 0-100. The game's stats page already shows both crit chances and
      states the formula in 7 languages, so patch that text and re-clamp; `hidden-stats` needs no row.
      Details: research.md.
      **User's decision (2026-12-11, walk-through):** keep.
      **Built 2026-12-11** (`mods/dex-crit`): RecalcStats callback: `+0x180 += f_melee(DEX) - DEX/10`, `+0x184 += f_ranged(DEX) - DEX/7` (DEX = effective `Hero+0x110`, floored at 0 as the game's clamp does), then ranged clamped 0..100 and melee 0..max(100, game value) so the +4 of status 0x6d (low health, inferred) survives; guard: the DEX block at RecalcStats+0x693. Presets `dex_div_3` (default), `dex_div_2`, `vanilla`, `custom` (runtime formula module, variables DEX STR END WIS). Stats-page descriptions patched in 7 languages (`replace` on the divisor; a custom formula replaces the word for Dexterity plus divisor).
      - [x] In game 1.0.7 (Proton, 2026-12-11, main b1b1f2e, all section 9 mods on): log `dex_div_3: melee crit from DEX / 3, ranged crit from DEX / 3`; DEX 12 shows 4% / 4%, DEX 3 1%; the description reads "Dexterity / 3".
- [x] `spell-impact` (cosmetic): Fireball and other area spells end with a few sparks; give them an explosion
      effect on impact. RE: the projectile/effect sprites and whether the game has an explosion effect to reuse.
      **1.0.7 check (2026-12-11):** needs in-game check, S-M, data: the "few sparks" is Fireball's projectile
      death effect, a particle def; reusable explosions exist (`fx_smoke_bomb_explosion`,
      `fx_swamp_boss_smoke_explosion`). The look can only be judged in game. Details: research.md.
      **User's decision (2026-12-11, walk-through):** keep, normal priority (with the other section 9 data mods).
      **Built 2026-12-11:** data patch of `fx_projectile_fireball_death` in `def/def_item.txt`: four particle layers appended (flash, flame burst of `anim_cloud_expand1`, fast sparks, optional smoke) and optionally the Smoke Bomb's sound; settings `size` (%), `smoke`, `sound` (off). Fireball only: it is the only projectile spell with area damage; other area spells' fx in `fx/def_fx.txt` unchanged.
      - [x] In game 1.0.7 (Proton, 2026-12-11, main b1b1f2e, all section 9 mods on): Fireball's hit shows a large soft yellow-white flash on the target at ~0.2 s and a smoke puff at ~0.8 s, gone by 1.4 s; no artefacts.
- [x] `quickshot` (Ranger): at max level only 40% chance to shoot twice; feels like 60% wasted stamina. Make
      the second shot guaranteed like Warrior's Flurry Thrust, or a higher chance (setting).
      **1.0.7 check (2026-12-11):** feasible, S, data: second-shot chance is a field (20% + 5%/level, 40% at
      max); 100 makes it certain. Flurry Thrust's second strike is certain but 35-55% damage; Quickshot's is
      full damage, no crit. Details: research.md.
      **User's decision (2026-12-11, walk-through):** second-shot chance as a setting, default 100 (certain).
      **Built 2026-12-11:** data patch: after `expect`s on 20/5, set `chance` (setting, default 100) and `chance_step` (default 0).
      - [x] In game 1.0.7 (Proton, 2026-12-11, main b1b1f2e, all section 9 mods on): tooltip 100%; one cast hit twice (8 and 9).
- [x] `ranger-unarmed` (Ranger): Rangers have 3 skills usable unarmed vs. the Thief's 5, and the Ranger's
      Cloak of Swiftness raises only ranged crit, not melee. Make it raise melee crit too (setting).
      **1.0.7 check (2026-12-11):** feasible, S, data: Cloak of Swiftness raises only ranged crit; add a
      `critical_chance` entry to its per-level bonuses (melee crit, which unarmed hits use). Details:
      research.md.
      **User's decision (2026-12-11, walk-through):** keep.
      **Built 2026-12-11:** data patch: `critical_chance` (setting, default 2) added to Cloak of Swiftness' `passive_bonus` and `passive_bonus_step`; the English summary mentions melee crit.
      - [x] In game 1.0.7 (Proton, 2026-12-11, main b1b1f2e, all section 9 mods on): level 3 tooltip Melee crit +6% (next +8%) and the summary.
- [x] `stillstrike` (Ranger): unlocked at level 4, 45% chance to paralyze for one turn, 3-turn cooldown, no
      other effect, useless in melee; Wizard's Arcane Lock is 100% paralyze plus stun, earlier. Raise the
      chance and/or duration (settings); maybe an extra effect.
      **1.0.7 check (2026-12-11):** feasible for the numbers, S, data: chance 25% + 5%/level, duration 1 (no
      step), cooldown 3. An extra effect (e.g. stun) needs more RE. In game: a 2-round paralyze really lasts
      two enemy turns. Details: research.md.
      **User's decision (2026-12-11, walk-through):** chance and duration as settings only; no extra effect.
      **Built 2026-12-11:** data patch of the paralyze: chance 50 (+10 per level), duration 2 (+0), each a setting; the English summary says "rounds" when it can last more than one. Defaults chosen by us (the backlog had no numbers): 50..90%, 2 rounds.
      - [x] In game 1.0.7 (Proton, 2026-12-11, main b1b1f2e, all section 9 mods on): level 2 tooltip "60% chance to Paralyze the target for 2 rounds".
      - [x] In game 1.0.7: a paralyze of 2 rounds in combat. (Proton, 2026-12-12, main 2673acc, edited quicksave/autosave in Fangroot Forest: party Paladin Flandall, an elk Warrior, Ranger, Wizard; then Wizard, Warrior, Blood Mage, Ranger; enabled vultures placed in a line east of the party; test-only patch: vulture crit 100%, health 300): level 5 (90%) on a vulture 3 tiles away: "Duskwither is paralyzed and cannot move!"; its tooltip still says Paralyzed after the first skipped round, gone after the second; it stayed on its tile both enemy turns and stepped closer on the third.
- [x] `scarlet-shackles` (Blood Mage): its paralyze is melee-only and wears off before the party can move away.
      The author later called it a minor side bonus (it also stops Burrowers burrowing; the 100% bleed is the
      point), so low priority: a longer paralyze (setting) at most.
      **1.0.7 check (2026-12-11):** feasible, S: the paralyze is a line in the skill's script whose command
      takes an optional duration; one-line script patch (default 2) plus the hardcoded "1" in the skill text
      (7 languages). Details: research.md.
      **User's decision (2026-12-11, walk-through):** keep, normal priority.
      **Built 2026-12-11:** data patches: `replace` appends ` 0 N` (setting, default 2) to the script's paralyze line (needs the new `replace` op so no whole game script is copied), and the stat_3 number in the 7 `text_skills_<lang>` tables.
      - [x] In game 1.0.7 (Proton, 2026-12-11, main b1b1f2e, all section 9 mods on): tooltip Paralyze duration 2.
      - [x] In game 1.0.7: the paralyze lasts 2 rounds in combat. (Proton, 2026-12-12, main 2673acc, edited quicksave/autosave in Fangroot Forest: party Paladin Flandall, an elk Warrior, Ranger, Wizard; then Wizard, Warrior, Blood Mage, Ranger; enabled vultures placed in a line east of the party; test-only patch: vulture crit 100%, health 300): Shackles level 5 rooted the two adjacent vultures; quicksaves (F5) read back: `paralyze` duration 2 right after the cast, 1 after one round, gone after two; the rooted ones stayed on their tile.
- [x] `blood-lance` (Blood Mage): Bloodfall beats Blood Lance: blood damage items add a flat bonus that
      Bloodfall applies three times per hit, and with bones it costs nothing. Options: a higher bone cost for
      Bloodfall, or Blood Lance pierces enemies on several tiles in a line (author's ideas). Note: Bloodfall is
      close range only, Blood Lance is ranged (trismegistus).
      **1.0.7 check (2026-12-11):** feasible except a true pierce. A cast always takes exactly one bone (no
      bone-cost field); Bloodfall hits three times per cast, hence item bonuses count thrice. Options:
      Bloodfall HP cost (data, S); Bloodfall bone cost as a `bloodmage-cost` setting (its two detours, M);
      Blood Lance area damage (data, S); a real line pierce is new code (L). Details: research.md.
      **User's decision (2026-12-11, walk-through):** build three options, each its own setting, off by default: Blood Lance area damage (data), a Bloodfall bone cost in `bloodmage-cost` (the PaySkillCost shared point, built), and a true line pierce for Blood Lance (new code, L). No Bloodfall HP cost.
      **Built 2026-12-11:** `mods/blood-lance` (both off by default): `area_damage` (data, next launch: `damage_area` 0 -> 1; it hits every live monster on the target's tile plus breakables there, target first; the damage is dealt in the cast, branch on SkillDef+0x68, lookups 0x140186c80 one target, 0x140186e90 group, 0x1401870d0 breakables; the projectile is only visual) and `pierce` (plain detour of the cast `Hero::UseSkill` 0x140184e10: before the cast it reads the target tile, after it walks on away from the party up to the lance's reach of 4 tiles, stopping at a tile with no map cell 0x1401a6a60 or blocked sight 0x1401255f0, and hits one monster per tile (all with area on) through the skill damage 0x140186220 called by address, so `flame-of-conviction`'s detour and AttackResult see it; its pattern anchors on the call site 0x140185705). `bloodmage-cost` got `bloodfall_bones` (1-5, default 1 = game): with N bones Bloodfall takes the game's one plus N-1 through the stack remover 0x140143420; with fewer, health and the bones are kept (CanCastSkill has no "not enough bones" result). No Bloodfall HP cost (user).
      - [x] In game 1.0.7 (Proton, 2026-12-11, main b1b1f2e, all section 9 mods on): `bloodfall_bones = 3`: `Bloodfall took 2 more bone(s)`, `bones 141 -> 138`; default bloodmage-cost unchanged (`bones 142 -> 141`); the area patch applies.
      - [x] In game 1.0.7: area_damage on a group, pierce on enemies behind the target (log `pierced N more`; walls stop it). Bloodfall's tooltip still says 1 bone with `bloodfall_bones` > 1. (Proton, 2026-12-12, main 2673acc, edited quicksave/autosave in Fangroot Forest: party Paladin Flandall, an elk Warrior, Ranger, Wizard; then Wizard, Warrior, Blood Mage, Ranger; enabled vultures placed in a line east of the party; test-only patch: vulture crit 100%, health 300), both settings on: one cast at three vultures on the tile in front and one each 2, 3, 4 and 5 tiles out: `blood-lance: pierced 3 more enemies behind (-21, -48)`; a quicksave read back shows all three on the front tile and those at 2-4 tiles damaged (281-290 of 300), the one at 5 tiles untouched (reach 4). `bloodfall_bones = 4` (menu): the tooltip still shows 1 bone (known), the cast `Bloodfall took 3 more bone(s)`, `bones 180 -> 176`.
      - [x] In game 1.0.7: walls stop the pierce. (Proton, 2026-12-12, main 50cbcbf, `pierce` on, `area_damage`
        off; quicksave edited before launch: party at (-22,-48) facing north, Creaux a level 10 Blood Mage
        with Blood Lance 3, enabled vultures at (-22,-49), (-22,-50) and (-22,-52); (-22,-51) is a
        `forest_trees3` wall tile, so the last vulture is behind the wall but within the reach of 4.) One
        cast gave `pierced 1 more enemies behind (-22, -49)`. An F5 quicksave read back: target 53 -> 36,
        the vulture at -50 53 -> 41, the one behind the wall untouched at 53.
      - [x] 2026-12-12 (night run): Bloodfall's tooltip shows `bloodfall_bones`. The "1 bone" is not
        Bloodfall's own text: the cost line is `skill_stat_bloodmage_cost` in `text/text_common_<lang>.txt`,
        shared by every Blood Mage skill (`{color_hp}Cost{a:right}{color_value}{sprite:hud_symbol_bone}1
        {color_hp} {sprite:hud_symbol_blood_magic}{skill_cost}`, the `1` literal in all 7 languages), so a text
        patch would change every Blood Mage skill. The builder 0x140244400 `(String* out, SkillDef* def,
        SkillState* state, a4) -> out` (two callers, both in the skill tooltip 0x140247300) picks the cost text
        by `def+0x24` (1 Zeal; 6 Blood Mage: `skill_stat_bloodmage_cost`, or `skill_stat_bloodmage_hp_cost` for
        `skill_crimson_renewal`; stamina; mana), substitutes `{skill_cost}` (0x140126630), then the cooldown and
        stat lines. `bloodmage-cost` got a plain detour on it (pattern `skill_cost_lines`, its prologue, unique,
        rva 0x244400 in a test): after the game's, for Bloodfall with `bloodfall_bones` 2-5, it writes the
        digit over the `1` of `hud_symbol_bone}1` in the finished String, in place, only when the buffer is the
        String's own (refcount 1 at `buf+0`, data at `buf+8`); otherwise it leaves the game's text and logs
        once. Same length, so no game allocator needed. In game 1.0.7 (Proton, 2026-12-12, `bloodfall_bones =
        2`, save 001, Brazkin Blood Mage with Bloodfall 1 by save edit): Bloodfall's skill panel shows "Cost
        [bone] 2 [blood] 12", Blood Lance beside it still "Cost [bone] 1 [blood] 6"; no "bone count not found"
        log line.
- [x] Larger potions and the two stews: merged into `alchemy-recipes` above.

Section 9 items built 2026-12-12 (night run) and moved from backlog.md (game 1.0.7, Proton; each new mod its own crate, `ranged-balance` off by default, the QoL ones on):

- [x] Ranged, two parts. The last two updates cut ranged accuracy (1.0.6: DEX x 9) and raised every enemy's
      ranged resistance; the author would rather the equipment bonuses or Ranger skills were cut, and says the
      character screen "lies" about ranged damage.
  - [x] QoL: show the real ranged numbers (damage after the target's ranged resistance, hit chance), probably
        in `hidden-stats` and/or the enemy-health / tooltip display. RE: where enemy ranged resistance is
        applied.
        **1.0.7 check (2026-12-11):** feasible, S-M, display only: `enemy-health` already has each enemy on
        its bar and can show armor, resists, evasion and the active hero's real hit chance; `hidden-stats`
        needs only a text tweak. Details: research.md.
        **User's decision (2026-12-11, walk-through):** keep both parts: enemy-health bars (armor, resists, evasion, the active hero's hit chance) and the hidden-stats text.
  - [x] `ranged-balance`: flexible control of the nerfs and their formulas, "as much as possible" (user):
        ranged hit formula (vanilla DEX x 9, old DEX x 10, custom formula via `src/formula.rs` like
        `melee-accuracy`), enemy ranged resistance (vanilla / minus / scale / custom), ranged damage scaling,
        maybe equipment ranged bonuses, early ranged weapon damage and the hidden per-level ranged damage
        bonus (the author's alternatives in the 1.0.7 patch-notes comments: 1.0.7 made every monster take
        20% less ranged damage). RE: what exactly changed in 1.0.6 and 1.0.7 (`tools/pattern-diff.py`,
        the uk4 Ghidra project vs. the 1.0.7 one).
        **1.0.7 check (2026-12-11):** feasible with caveats, M. What changed: 1.0.6 hit DEX x 10 -> x 9;
        1.0.7 per-enemy `ranged_physical_resist` (data only: 43 enemies 0->20, some to 30/40, a few less; so
        "pre-1.0.7" is not "minus 20"), and Aura of Blades no longer adds to ranged. Hidden per-level bonus
        (+1 flat per level above 1, all attack kinds) and gear unchanged. Hit formula, per-level bonus and
        ranged damage % via a RecalcStats detour (the formula language is in the runtime since 2026-12-11, `runtime::formula`); enemy
        ranged resist: **user's choice (2026-12-11): formula modes only, no table of old values**: `vanilla |
        minus N` (default 20: exact for the 43 enemies that went 0->20, close for most others; floored at 0) `|
        scale % | custom formula` on the current resist. These need a detour (Monster Init) or a computed
        patch op. `melee-accuracy`'s `ranged_mirror`
        hard-codes DEX x 9. Details: research.md.
      **RE, 2026-12-12 (night run; game 1.0.7 VAs, verified in code):**
      - Party `g_party` 0x140441728 (core pattern), hero 0 at 0x140441738, 0x2d0 each; `Hero+4` is the position
        (0, 1 front; 2, 3 back). The attack button uses **equipment slot 4** (`Hero+0x230`; the round action
        0x1401c7580 reads `0x140441968 + i x 0x2d0`): the ranged driver 0x140133ce0 when that weapon exists and
        `Item+0x120 == 5` (ItemParams' first field), else the melee driver 0x1401328d0 (also unarmed).
      - Melee hit (0x140130e10, at 0x140130f45): `100 + Hero+0x164 - Monster+0x134 - Monster+0x130` (-50 instead
        of the 100 while the hero has status 0x1000007, blind); hit if `rand(1..100) <= chance`. A back-row hero
        (position 2 or 3) whose front hero (struct 0 or 1) is valid with HP > 0 can't melee unless the weapon has
        reach (`Item+0x439`): "tutorial_out_of_reach".
      - Ranged hit (0x140134690): `Hero+0x168 - Monster+0x138 - Monster+0x130`, -50 blind; a miss is rolled again
        once if the hero has an equipped, usable item (slots 0..10, CanUseItem 0x14017cec0; check 0x1401804b0)
        whose features (`Item+0x444`, 3 x 0xc) include 0x11 (Lucky Farsight): `1 - (1 - p)^2`.
      - Monster fields (Init 0x1401df400): armor `+0x12c`, evasion `+0x130`, melee evasion `+0x134`, ranged
        evasion `+0x138`, resists fire `+0x13c`, ice `+0x140`, lightning `+0x144`, blood `+0x148`, poison `+0x14c`,
        void `+0x150`, melee physical `+0x154`, ranged physical `+0x158`; immunity bytes from `+0x15c` (critical).
      - Damage to a monster (TakeDamage 0x1401e5ee0): physical `dmg x (100 - min(100, res)) / 100` (rounded);
        `+0x158` is read only for element 0 with `is_ranged = 1`. Elements 1 fire, 2 ice, 3 poison (at least 1
        damage), 4 lightning, 5 blood, 6 void use the resist **plus** the status modifiers (0x1401e3e30: entries
        stride 0x2d0, count `Monster+0x2a8`, data `+0x2b0`; `base[i]` at entry `+0x290 + 4i` plus
        `(max(0, entry+0xc - 1) + entry+0x10) x inc[i]` at `+0x2b0 + 4i`; i = 2 fire, 3 ice, 4 lightning, 5
        blood, 6 poison, 7 void).
      - Monster armor comes off a hero's hit 1:1 (after the % bonuses), minus the hero's armor pierce (weapon
        `Item+0x14c` + skill + `Hero+0x178` melee / `+0x17c` ranged), floored at 0. Effective armor:
        `Monster::EffectiveArmor` 0x1401e3db0, `max(0, +0x12c - power of status 0x1000019 + [0x140442334])` (a
        pure leaf; `0x140442334` = `g_party + 0xc0c`, no direct writer in the code).
      **Built 2026-12-12 (night run), QoL part:**
      - `enemy-health` details (setting `details`, on; `hit_chance`, on; `details_size` 5; the mod stays off by
        default): in the status-row detour, per bar, armor through the game's `Monster::EffectiveArmor` (new
        optional pattern `monster_armor`, called by address), evasion and melee/ranged evasion, resists
        (physical melee/ranged; the six elements with the status modifiers mirrored from 0x1401e3e30) and the
        selected hero's hit (new optional pattern `selected_hero`, 0x140442284, as bloodmage-cost's). The hit
        mirrors the game: slot 4 weapon, ranged if `Item+0x120 == 5`; melee `base + Hero+0x164 - ev - melee ev`
        with base 100 or `melee-accuracy`'s; ranged `Hero+0x168 - ev - ranged ev`; -50 blind; Lucky Farsight
        `1-(1-p)^2`; clamped 0..100; "can't reach" for a back-row melee hero without reach; no line for a
        weapon the hero can't use. Up to three lines under the status icons (`bar.max.y + bar.h + 1`):
        `Raven: 33% to hit (ranged)`, `Armor 4  Evasion 10 (+5 melee, +20 ranged)`, `Resists ranged 20%, fire
        50%, poison -25%` (non-zero only). A missing optional pattern drops only the armor or the hit line.
      - `melee-accuracy`: `pub unsafe fn base_hit_chance(hero, weapon) -> Option<i32>`, its formula's base for a
        plain melee attack while the mod is loaded (`ACTIVE`, set in `on_load`, cleared in a new `on_unload`);
        `enemy-health` depends on the crate for the hit line.
      - `hidden-stats`: Ranged Hit Chance's description says the target's ranged resistance cuts a ranged hit's
        physical damage (most enemies have some since 1.0.7), that the game's Physical Damage row leaves it out,
        and that `enemy-health` shows it per enemy; Ranged Damage and Ranged Damage Bonus say armor and ranged
        resistance come off afterwards. No number hard-coded (`ranged-balance` may change the resists).
      **Coordinator changes at merge (2026-12-12, night run):** `enemy-health`'s resist line shows the ranged
      resistance `ranged-balance` actually applies (`ranged_balance::effective_ranged_resist(r, mr)`, `None`
      while that mod is off: the game's value), and `melee-accuracy`'s `base_hit_chance` (the hit line's melee
      base) follows the same `ranged_mirror` choice as the attack (ranged-balance's rule while it is on).
      - [x] In game: both merge changes. Final smoke test of merged main (01499aa, Proton, 2026-12-12,
        `ranged-balance` + `enemy-health` + `melee-accuracy` `ranged_mirror` on): a Burrower's bar read "Resists
        ranged 10%" (30 minus 20; Raven's shot logged `ranged resist 30 -> 10`), 30% with `ranged-balance`
        switched off in F10 and 10% again when on; "Flandall: 80% to hit (melee)" matching the logged
        `ranged_mirror (ranged-balance's rule) ... -> base 95` minus evasion 15. Log clean.
      - [x] In game 1.0.7 (Proton, 2026-12-12 02:55-03:05, one launch, enemy-health and melee-accuracy on): on a
        Burrower (def: armor 2, evasion 15, ranged 30, fire/ice/lightning/blood 10, poison 30), under the bar and
        its status icon: "Armor 2  Evasion 15", "Resists ranged 30%, fire 10%, ice 10%, lightning 10%, blood
        10%, poison 30%" (matches the def). Hit line by selected hero (right stick): Flandall "100% to hit
        (melee)" (melee-accuracy base 122 - 15, clamped), Slimethor "93% to hit (melee)" (logged base 108 - 15),
        Raven "can't reach (melee)" (dagger, back row; clicking her weapon gave the game's "Out of Reach"),
        Creaux "100% to hit (ranged)" (DEX 12, Lucky Farsight). Ranged Hit Chance's description shows the
        ranged-resistance paragraph. New optional patterns resolved (`monster_armor` 0x1e3db0, `selected_hero`
        0x442284); no pattern miss, no panic. Not tried: an enemy with several status icons, two enemies side
        by side, blindness.
      **`ranged-balance`, built 2026-12-12 (night run)** (`mods/ranged-balance`, off by default), as planned in
      research.md with one change. **Correction to research.md:** the enemy resist is set **around each ranged
      shot** (shared point `RangedAttack`), not at Monster Init: an Init-time write sticks to every monster
      already loaded (a settings change or turning the mod off would wait for a reload), and Init (0x1401df400,
      only caller InitEntityClass 0x1401f8f90 case 8) would be a new runtime point for one mod. The per-shot
      swap applies from the next shot and is the game's own when off.
      - Hero side, a `RecalcStats` subscriber (fields rebuilt from zero each call, no stacking):
        `hit_formula = vanilla | dex_x10 | custom` (`hit_custom`, vars DEX STR END WIS LEVEL): `Hero+0x168 += f -
        DEX x 9`. `level_bonus` (0-5, game 1): `Hero+0x150 += (level - 1) x (n - 1)` (level `Hero+0x98`; melee
        and unarmed keep the game's). `ranged_damage_pct` (-90..300, game 0): `Hero+0x174 += pct`.
        `aura_of_blades_ranged` (bool): the game's Aura of Blades value recomputed and added to `Hero+0x150`
        (from RecalcStats: over the four party heroes, `g_party+0x10`, 0x2d0 each, that pass the game's
        in-use/alive check with `Hero+0x294 == 0x13`, the first skill state of type 0x13 gives `level < 1 ? 0 : def+0x55c +
        def+0x560 x (level - 1)`; the max goes to `+0x14c` at 0x14017c4bd).
      - Guards (patterns.toml, checked at their offset from RecalcStats, not hooked): `dex_block` (+0x693, `lea
        eax,[rcx+rcx*8]; add [rbx+0x168],eax`), `level_bonus` (+0x1f4, `cmp ecx,1; jle; lea eax,[rcx-1]` added
        to 0x148/0x14c/0x150), `aura_melee_add` (+0x59d; a miss turns off only the aura knob).
      - Enemy side: `enemy_resist = vanilla | minus | scale | custom` (`resist_minus` 0-100, default 20, floored
        at 0; `resist_scale` 0-200 %; `resist_custom`, vars R (ranged resist) and MR (melee resist)); result
        0..100. Around each hero ranged shot the target's `Monster+0x158` holds the mod's value, the game's is
        put back after (only if unchanged meanwhile); ricochets and second shots are separate calls. Thrown
        items (0x140133760) and spells unchanged. `effective_ranged_resist(r, mr)` is public for displays.
      - Character sheet: `stats_dex_desc` (7 languages, Czech with `×`) says "Ranged Hit Chance = Dexterity x 9 -
        enemy evasion"; a text patch built from the setting (next game start) shows `x 10` or the custom
        formula; checked against the install in a test.
      - Logs: per hero when the numbers change (`ranged-balance: <hero>: ranged hit H, ranged flat damage F,
        ranged damage P%`); per shot (`<hero> shot at <monster>: hit chance C, ranged resist G -> M: <outcome>,
        damage D`, C before the blind -50).
      - Defaults, decided 2026-12-12 (night run): turned on, the mod undoes both nerfs (`dex_x10`, `minus` 20);
        every other knob at the game's rule (research suggested all vanilla; a mod that does nothing when
        switched on seemed wrong, and this item asks for the author's values as defaults).
      - Not built, decided 2026-12-12 (night run): equipment ranged bonuses and early ranged weapon damage
        (data patches on `def/def_item_weapon.txt` would work, research.md "Weapons and gear"; no rule was
        nerfed there and picking numbers is a balance call). No pre-1.0.7 resist table (the user's decision).
      - `melee-accuracy`'s `ranged_mirror`, decided 2026-12-12 (night run): it follows `ranged-balance`. While
        that mod is loaded, the mirror is its hit rule with DEX replaced by `S = (STR + DEX + 5) / 2` (other
        stats the hero's own, LEVEL from `Hero+0x98`) plus the Righteous Strike bonus; with it off, the old
        `(STR + DEX + 5) / 2 x 9 + RS x k`. `melee-accuracy` depends on the `uk-qol-mod-ranged-balance` crate
        and calls `ranged_hit_part(dex, [str, end, wis, level])` (`None` unless that mod is loaded); its log
        says `ranged_mirror (ranged-balance's rule)` when it follows.
      - [x] In game 1.0.7 (Proton, 2026-12-12 ~03:35-03:50, three launches; config edits picked up live):
        Fangroot Forest quicksave (Flandall paladin, Slimethor voidcaller, Raven and Creaux archers), vultures
        1619/1620 enabled at (-19,-48) by save edit, test-only patch `enemy_vulture.health = 400`, `evasion =
        0` (its `ranged_physical_resist` is 30 in 1.0.7). On load: `hit chance from DEX x 10; enemy ranged
        resistance minus 20`. Stats: Raven `ranged hit 135` (DEX 12 x 10 + 15 gear), Creaux 155; with `vanilla`
        + `ranged_damage_pct = 50` + `level_bonus = 0`: `Raven: ranged hit 123, ranged flat damage 1, ranged
        damage 50%` (12 x 9 + 15; flat 4 -> 1, the level-4 bonus of 3 removed). Shots (the combat log showed
        the same damage): minus 20 `ranged resist 30 -> 10: hit, damage 14` (Creaux 12); scale 50 `30 -> 15`,
        damage 10 / 11; custom `R - 25` `30 -> 5`, damage 11, Creaux `critical hit, damage 23`; vanilla (+50%
        damage) `ranged resist 30 (game's): hit, damage 11`. `ranged_mirror` at `dex_x10`: Flandall `STR 11 DEX
        3 ... -> base 95 instead of 100` ((11 + 3 + 5) / 2 x 10; the old rule 86). No pattern miss, no panic.
        Not seen in game: `aura_of_blades_ranged` (no hero met `Hero+0x294 == 0x13`, apparently "aura active";
        unit-tested only); `ranged_damage_pct` shot by shot (only in the stats line).
- [x] Melee/ranged protection is never explained (QoL). `hidden-stats` already shows armor vs melee
      (0x134 + 0x140) and vs ranged (0x134 + 0x144); check the rows' descriptions say that protection adds to
      armor against that attack kind, and consider a line in the item tooltip.
      **1.0.7 check (2026-12-11):** feasible, S, mostly done: `hidden-stats` descriptions already say
      protection adds to Armor against that attack kind; missing is what an Armor point is worth (60% of a
      damage point). Tooltip lines could be renamed by text patch. Details: research.md.
      **User's decision (2026-12-11, walk-through):** add the Armor-worth line (60% of a damage point) to hidden-stats **and** rename the protection lines in item tooltips by text patch (7 languages).
      **Built 2026-12-12 (night run), in `hidden-stats`:**
      - Armor worth: the enemy hit 0x14012f700 takes `ceil(armor x hero_armor_damage_reduction / 100)` off the
        hit; `global_params.hero_armor_damage_reduction = 60` in 1.0.7's `def/def.txt` (code default 60), so a
        point of a hero's Armor is worth 0.6 damage, rounded up over the total. Monsters' armor is not scaled
        (1:1, see "Ranged, two parts"). The Armor vs Melee / Ranged / Animals descriptions now say: "Each point
        of armor takes 0.6 damage off a hit: the hit loses 60% of this armor, rounded up over the total (8
        armor: 5 less damage)."
      - Tooltip rename, setting `armor_tooltips` (default on, next launch): `item_info_part_blunt_protection` and
        `item_info_part_ranged_protection` in `text_common_<lang>`, one patch per language
        (`armor_tooltips_<lang>.toml`, built by `settings_patches`), each an `expect` of the game's line then a
        `set`, separate from the rows' text patches. Each language swaps its protection word for its own word
        for the stats page's Armor (`stats_armor`) and keeps the rest of the phrase; none fell back:

        | lang | melee (game -> ours) | ranged (game -> ours) |
        | --- | --- | --- |
        | en | Melee protection -> Armor vs melee | Ranged protection -> Armor vs ranged |
        | de | Nahkampf-Schadensreduktion -> Rüstung gegen Nahkampf | Fernkampf-Schadensreduktion -> Rüstung gegen Fernkampf |
        | fr | Protection contre les dégâts de mêlée -> Armure en mêlée | Protection à distance -> Armure à distance |
        | es | Protección cuerpo a cuerpo -> Armadura cuerpo a cuerpo | Protección a distancia -> Armadura a distancia |
        | pl | Ochrona przed bronią białą -> Obrona przed bronią białą | Ochrona przed atakami dystansowymi -> Obrona przed atakami dystansowymi |
        | cs | Ochrana proti útokům zblízka -> Zbroj proti útokům zblízka | Ochrana proti útokům na dálku -> Zbroj proti útokům na dálku |
        | ru | Защита в ближнем бою -> Броня в ближнем бою | Защита от дальних атак -> Броня от дальних атак |

        A test applies the patches to the installed 1.0.7 text tables (`UNDERKEEP_DIR`).
      - [x] In game 1.0.7 (Proton, 2026-12-12 02:55-03:05, one launch): Armor vs Melee's description shows the
        Armor-worth sentence. Data patches "applied 4 of 4" for each of the 7 `text_common_<lang>` tables.
        English: Gravemantle Cloak "Armor vs melee +2", Buckler "Armor vs ranged +1"; language switched live in
        Game Settings (no restart needed): German "Rüstung gegen Nahkampf +2" / "Rüstung gegen Fernkampf +1",
        French "Armure en mêlée +2" / "Armure à distance +1", no overflow. Not looked at: es, pl, cs, ru (the
        log and the install test cover their text).
- [x] `no-starting-skill` (QoL): character creation forces a skill pick (an unarmed Thief must take a
      dagger/sword skill). Allow finishing a character with the point unspent. Known workaround: change the
      class in the editor and skip the skill (Neo007 in the thread), so the game already handles a hero with
      no skill.
      **1.0.7 check (2026-12-11):** feasible, S: the creation screen's Next button stays disabled until
      `skill_points == 0`; a 4-byte patch at 0x1401b9423 enables it and the hero keeps the point. In-game
      check needed. Details: research.md.
      **User's decision (2026-12-11, walk-through):** keep, QoL, on by default.
      **Built 2026-12-12 (night run)** (`mods/no-starting-skill`, QoL, on by default, no settings): pattern
      `next_enabled` (research's; match + 37 = `setz r8b` `41 0F 94 C0` at 0x1401b9423); `on_load` checks those
      four bytes, then patches them to `mov r8b, 1; nop` (`41 B0 01 90`). Confirmed statically: the button
      helper 0x1401be150 stores `!enabled` at button+0x18 (its third argument is "enabled"), so the patch enables
      Next; the party overview's Next/Start (0x1401bc2f0) only checks that all four slots hold a hero, never
      skill points.
      - [x] In game 1.0.7 (Proton, 2026-12-12, one launch, ~13 min): Next was enabled on "Choose Starting Skill"
        with "Skill Points: 1" and nothing picked, for all four heroes; the party started; portraits and the
        Skills tab showed the unspent point; Unlock spent it (Flurry Thrust, "Skill Points: 0"), kept over F5/F9
        (save: skill_points 0 for that hero, 1 for the three others). No pattern miss, no panic. Not tried: the
        mod turned off in the overlay.
- [x] `bone-count` (QoL, on by default): show the party's bone count in the HUD, in the empty space under a
      Blood Mage's HP bar (where others have mana/stamina). Bones = Item type 16, count +0xd0 (bloodmage-cost
      already scans them); fits next to the `bloodmage-cost` badge or `party-numbers`. The author also asked
      the developers (2026-11-19) whether it's possible.
      **1.0.7 check (2026-12-11):** feasible, S, needs a screenshot check: a Blood Mage has an empty second
      bar under the portrait; bone scan from `bloodmage-cost`, bar position logic from `party-numbers`. Move
      the party-inventory lookup into the runtime first. Details: research.md.
      **User's decision (2026-12-11, walk-through):** keep.
      **Built 2026-12-12 (night run)** (`mods/bone-count`, QoL, on by default; display only, no patterns of its
      own): for each living Blood Mage (class 6), the party's bones (`savehook::party_bones()`) centred on the
      empty second bar (`hud::hero_bar_centre(i, 1)`): `N bones` / `1 bone`, red at 0. With max mana > 0 (gear),
      `with_mana = beside` (default) puts it just right of the bar, `hide` skips that hero. Settings: `shown`,
      `toggle_key`, `toggle_pad`, `with_mana`, `text_size` (6).
      - Runtime (additive): the party-inventory lookup was already in (section 9 groundwork (3)); added the typed
        scan in `savehook`: `ITEM_STACK_COUNT` (0xd0), `ITEM_TYPE` (0x100), `ITEM_TYPE_BONE` (16),
        `inventory_stacks_of_type(inv, ty)`, `inventory_count_of_type(inv, ty)`, `party_bones()` (negative
        stacks count 0). `bloodmage-cost` (`bones()`, `first_bone_stack()`) uses them, same behaviour;
        `inventory-sort`, `weapon-swap` and `item-cooldowns` only test membership or need their own error
        paths, so they keep theirs. `hud`: `bar_geometry()` (the `hud_hero_hpbar` sprite), `bar_centre()`,
        `hero_bar_centre(i, n)` and `outlined_text()`, moved out of `party-numbers` (which now calls them).
      - [x] In game 1.0.7 (Proton, 2026-12-12 02:55-03:05, one launch; Raven made a level 10 Blood Mage by save
        edit, +10 `item_bones01`): "132 bones" centred on Raven's empty second bar, legible at 3440x1440. Blood
        Lance cast: `2:Raven cast (bones mode, cost 6): hp 20 -> 20, bones 132 -> 131`, HUD "131 bones"; again
        `131 -> 130`, "130 bones" (also `bloodmage-cost` on the runtime scan). `party-numbers` on the moved hud
        helpers: numbers on all four portraits as before. Not tried: 0 bones (red), `with_mana`.

- [x] `forgetfulness-potion`: move the last Potion of Forgetfulness out of the Tower (point of no return, <30 min
      before the end). **User's choice (2026-12-11): duplicate it, one copy in Soulforge and one in The
      Furnace**; the Tower copy goes (user, 2026-12-11: "the Tower potion does not stay"). RE first: how map
      pickups are placed and whether the save records them (an existing save must not lose or double the
      potions; may only work for areas not yet visited).
      **1.0.7 check (2026-12-11):** feasible with caveats, S (M with the extras): level data patches (levels
      go through the same patch hook; no level patch tried in game yet). The game merges each level with the
      save by entity id: an id above the save's stored maximum spawns into existing saves once and never
      again, so no potion is lost. The Tower copy is in a chest on Tower Level 4, read from the level file
      while unopened. Needs a guard that turns the mod off if an update raises the level's own max id (crash
      otherwise; the `expect` op is in, 2026-12-11). Saves that already opened the Tower chest get two extra
      potions (decided below). Details: research.md.
      **Soulforge level: Outer Halls** (`level_West_Dungeon_1`; the user left the pick to us, 2026-12-11): the
      first Soulforge level entered and a dungeon like The Furnace, so the potion can't be skipped by taking
      the other garden.
      **User's decision (2026-12-11, walk-through):** accept the two extra potions on saves that already opened the Tower chest; say so in the mod's description (no skip code).
  - Built 2026-12-12 (night run): mod `forgetfulness-potion`, **off by default** (it adds a potion: two copies where
    the game had one; decided 2026-12-12 (night run)), no settings. Three level data patches, the first level patches
    applied in game (names `level/West_Dungeon_1.level`, `level/West_Dungeon_3.level`, `level/Tower_Level4.level`):
    Outer Halls `expect last_static_entity_id = 357`, add entity 358 `item_respec_potion` at (-23, -72) (corridor by
    the west stairs), last id 358; The Furnace `expect = 208`, entity 209 at (-14, -62), last id 209; Tower Level 4
    `expect entities[id=34].def = chest_mausoleum1`, then `replace` cuts ` item_respec_potion` out of
    `entities[id=34].props.loot`.
  - Cross-file guard: an `expect` only guards its own file and levels parse one by one, so `on_load` dry-runs all
    three patches against the install's `base/level_*.rfile`; if any fails the mod is "failed" with the reason and
    the host skips all its patches. Merge rule (MergeLevelEntitiesWithSavedEntities 0x14014d0e0, from 0x14014f3f0):
    a level entity missing from the save spawns when the save's `levels.<L>.last_static_entity_id` < its id, else it
    is deleted as picked up; the save stores the patched id, so the potion spawns once.
  - [x] In game 1.0.7 (Proton, 2026-12-12, saves patched before launch, restored after): unvisited Outer Halls and
    Furnace (save edits): the potion lies there, tooltip "Potion of Forgetfulness", picked up. Tower Level 4 chest
    dropped Mega Healing and the green pile, no Forgetfulness. Visited Furnace and Outer Halls (quicksave edited back
    to a pre-mod visit): game_log "Merging level with saved state (level last static id 209, save 208)" ... "will be
    spawned"; after pick-up, F5, F9: "(209, save 209)" ... "will be deleted", potion in the bag, none on the floor.
    Guard: a one-off DLL with the Furnace `expect` at 207 logged the mismatch, status failed, 3 patches fewer, and
    the Tower chest dropped the potion (vanilla). No pattern miss, no panic. Not tried: a new game walked to
    Soulforge; turning the mod off on a save holding the raised ids.

## 10. Players' feature requests

Open section 10 items are in backlog.md section 10.

- [x] **Saves and new defs (research first; decides `new-equipment`, `new-races`, `new-classes`).** Mods
      never alter saves, but the game itself writes a new item in a bag, or a hero of a new race or class, into
      the save. Find out: how a save refers to items, races, classes and skills (def name like
      `item_battle_axe`, or an index into a def list, where an added record could shift others); what the game
      does on load with a reference it can't resolve (crash, skip, default); whether the save copies item stats
      or rereads the def. Then design the fallback for a save made with the mod and loaded without it (e.g. map
      an unknown item to its `parent` def on load, or refuse cleanly with a message). Saves are DfT like the defs
      (`save_1`, `save_auto` reach DefTable_Parse, section 3), so the `dft` crate can read them. Also check how levels
      refer to entities (`last_static_entity_id`; the save likely records opened chests and dead enemies by
      entity id), which matters for the map editor too.
      **1.0.7 check (2026-12-11):** done (research): saves name everything by string; item stats re-read from
      defs; hero base stats stored, not re-checked. Unknown names on load: bag/equipped item silently dropped;
      an unknown entity in a saved level (floor item, loot in an opened chest) = "Fatal Error" and exit;
      skill/status skipped; face blank; race/class fall back to a default and that is saved back. Levels: full
      entity snapshots merged by id; map-editor additions need ids above the old `last_static_entity_id`.
      Details: research.md.
- [x] `new-races` (CatPrince, Romegotti): a race as data: stat ranges, traits, portrait set. New combinations of
      existing traits are a data patch; new portraits share the problem of `custom-portraits` (original art or
      runtime recolors). Pairs with `stat-allocation` (per-race min/max) and `race-traits`. Was blocked by the save
      research (done.md section 10).
      **1.0.7 check (2026-12-11):** not feasible as asked (L+): races are a fixed list of 6 compiled into the
      game, not defs. Realistic version: rebalance existing races (`race-traits`, `stat-allocation`). Details:
      research.md.
      **Dropped (user, 2026-12-11):** not feasible; rebalancing existing races is `race-traits` and `stat-allocation`.
- [x] `new-classes` (CatPrince, e.g. a warrior-mage who enchants a sword with fire or lightning): the hardest:
      a skill tree, skill defs, class screen layout, text and skill behaviour. Skills built from existing
      effects may be data; new behaviour needs combat hooks. Several mods' worth of RE; maybe start with one
      new skill for an existing class. Was blocked by the save research (done.md section 10).
      **1.0.7 check (2026-12-11):** a new class is not feasible (fixed list of 7 in code). New skills for
      existing classes are feasible as data where they reuse an existing skill behaviour (S-M each); an
      unknown skill in a save is skipped. Details: research.md.
      **Dropped (user, 2026-12-11):** not feasible, and no reshaping into new skills for existing classes.
- [x] `tavern-crow` (GeusedBetel): an option to kill the crow in the tavern. Low value, likely a joke; RE only
      if it turns out cheap (is the crow an NPC or a decoration?).
      **1.0.7 check (2026-12-11):** the crow is part of the tavern encounter picture, not an entity: a
      dialogue choice plus muting its taunt is a cheap data patch (S); the bird stays visible. Details:
      research.md.
      **Dropped (user, 2026-12-11):** low value; the crow can't disappear.

Section 10 items built 2026-12-12 (night run) and moved from backlog.md (game 1.0.7, Proton):

- [x] `new-equipment` (CatPrince: "more equipment, as much variety as possible"): new items as data patches. An
      item def inherits from a `parent` and names its picture in `icon` (done.md, `weapon-swap` icons), so a
      new item can be a copy of an existing one with its own name, stats, requirements and an existing icon.
      Effects the game already has (element damage, stat bonuses, procs) are fields; a new kind of effect needs
      code. Where they appear: shop stock, loot tables, or placed in levels. Text through `text_*_en` patches.
      Original icons possible later (no game art in the repo). Was blocked by the save research (done.md section 10).
      **1.0.7 check (2026-12-11):** feasible with caveats, S-M: data patches; with the runtime installed, map
      an unknown item to its `parent` def on load to avoid losses. Uninstalled: bag items vanish, a new item
      on a floor or in an opened chest makes the save unloadable, so keep new items out of level placement and
      document the risk. Details: research.md.
      **User's decision (2026-12-11, walk-through):** keep, new items in shops and loot only, never placed in levels; document the uninstall risk. At build time check how loot spawns: if drops land on the floor as level entities (same uninstall risk as placed items), new items go to shops only.
      **RE, 2026-12-12 (night run):** enemy kill loot is `engine_enemy`'s `on_kill: drop_loot $loot` (script
      command ids drop_loot 0x9e, drop_loot2 0x9f, registration 0x1400eb9f1; entity script executor
      0x1400dcbc0, case 0x9e at 0x1400e35c9). drop_loot calls `SpawnLoot` 0x140147920 (thunk to 0x140147730)
      `(String* loot, int2 tile, int2 tile, float2* offset, int a5, String* a6)` with the entity's `+0x34` tile
      (twice), `&(+0x48)`, `+0x40` and an empty String; it splits the loot on spaces, each token to 0x1401469d0
      (rolls `%chance`, expands drop lists and `GRAVE_LOOT`), which spawns items through 0x140144fe0 as **floor
      entities**. So the user's condition applies: new items go to **shops only**. `GetDef(const String&,
      DefType)` 0x140104150 logs "Unknown object def %1." and returns null for an unknown name; the item factory
      0x140142450 `(String* name) -> Item*` calls `GetDef(name, 3)` and creates the entity with the asked-for
      name (0x1401d5d60). Shops: `shop_*` records in `def/def.txt`, `items = ["item_x:count", ...]` (-1 =
      unlimited); Shop::SaveState 0x14019fb30 / RestoreState 0x14019fe00 keep `{item, balance}` per shop, and a
      positive balance for an item not in stock (sold by the player) is added to the stock.
      **Built 2026-12-12 (night run)** (`mods/new-equipment`, off by default, decided 2026-12-12 (night run):
      it is content, the player opts in; no patterns of its own). 11 items, prefix `item_qol_`, each a def with
      a game item as `parent` (picture inherited or an existing `icon`): Knight's Sword (item_sword: 5-8, str
      6), Hunter's Spear (item_spear: 4-7, dex 5, +2 vs animals), War Pick (item_flail: 7, pierce 4, str 7),
      Recurve Bow (item_longbow: 3-9, ranged crit 3), Brigandine (item_scale_armor: armor 3, evasion -3, ranged
      protection 1), Studded Gloves (item_miners_gloves: armor 1, evasion -1, str 3), Scout's Helmet
      (item_chain_helmet: armor 1, evasion -1, ranged protection 1), Tower Shield (item_iron_shield: armor 4,
      evasion -8, ranged protection 4), Rings of the Bear (str +1, hp +3), Fox (dex +1, crit 2) and Owl (wis +1,
      mana +3) on `template_item_ring`. One each: Ronan (armorer) the sword, spear, bow, brigandine, gloves,
      helmet; Brenna the pick, shield, Bear ring; Barlo the Fox and Owl rings. Patches: one per item on its def
      document (`exists <parent>.parent`, then the record field by field, `parent` first), one per shop on
      `def/def.txt` (`exists <shop>.items`, append), one per language (`text_items_<lang>`, name + `_desc`;
      English plus cs/de/es/fr/pl/ru).
      - Runtime (additive, `runtime::itemmap`): core pattern `get_def` 0x140104150. Detour: when the game's
        lookup of an object def (type 3) returns null and the name is in the fallback table, it returns the
        fallback's def; the factory passes the asked-for name on to the entity (`Entity+0x78`), so the next
        save still writes the new name and the item is whole again when the mod is back. The table is filled at
        startup from every built-in mod's `Mod::item_fallbacks()` (a defaulted trait method, read whether the
        mod is on or off, so it works on a second machine where the mod was never on: saves travel through
        Steam Cloud), plus `uk_qol/item_fallbacks.toml` (`[items] name = "fallback"`), which
        `itemmap::remember` adds to from a mod's `on_load` and never prunes. `new-equipment` gives its 11 items
        both ways. If an item's def patch failed while its shop line applied, the shop line shows as the
        fallback game item.
      - **Uninstall risk** (in the mod description and README): with uk-qol removed, new items in a bag or
        equipped vanish (logged "Unknown object def"); a new item lying on a visited level's floor (dropped,
        thrown: the sword and spear can be thrown, or left in an alcove) makes that save fail to load
        (SpawnSavedEntity's fatal error); an item sold to a merchant lives on in the shop's save state, but
        Shop::Open 0x14019d670 creates each stock line through the factory and skips a null item, so the line
        is silently left out (harmless).
      - [x] In game 1.0.7 (Proton, 2026-12-12, five launches; save_2 patched: coins 500, the welcome encounter
        opens Barlo's shop by test-only patch): patches def_item 3/3, def_item_weapon 4/4, def_item_armor 4/4,
        def.txt 7/7, all text documents. Barlo's list shows the Rings of the Fox and Owl at 75 gold with
        pictures; the Fox's panel "Dexterity +1, Melee critical hit chance +2%, Required dexterity 5" and its
        description, the Owl's "Wisdom +1, Mana +3, Required wisdom 5". Bought the Fox (500 -> 425), F5, F9: in
        the bag's Apparel section; the quicksave holds `def_name = "item_qol_ring_of_the_fox"` and the shop
        balance line. Mod off, runtime on: `item fallbacks: unknown def item_qol_ring_of_the_fox: using
        item_ring_of_whisper`, the Whispering Ring picture in the bag, no new rings at Barlo's. As on a second
        machine (mod off, **no** `item_fallbacks.toml`, built-in `Mod::item_fallbacks` only), save_2 with the
        Fox ring in the bag and a War Pick lying on the floor: loads without the fatal error (`unknown def
        item_qol_war_pick: using item_flail`, ring as before); the ring's tooltip shows the raw key as its name
        with the Whispering Ring's stats; F5 still writes both new names. Mod on again: no fallback lines, the
        Ring of the Fox is whole. Not tried: the other 9 items in game (all defs applied; only Barlo's shop
        opened); uk-qol removed entirely (from code only, including the fatal floor case).
- [x] `stat-allocation` (character creation; the most asked-for: Burnsie, seconded by TZODnmr2K5 and CatPrince):
      replace the stat reroll with point allocation. Burnsie: the reroll cycles through 25 points for some races
      and 24 for others; make it 25 for all, with racial minimums and maximums, and let players spend them.
      CatPrince adds bonuses, penalties or limits by race and class. Settings: total points (25), per-race
      min/max (defaults from the game's roll ranges), maybe "keep the reroll button too". RE: the creation
      screen's roll function and the race stat ranges; how 1.0.6's respec (Patch 1.0.6 "Character Respec Is
      Here!") treats base stats; the screen needs +/- controls (overlay, or reuse the game's widgets).
      **1.0.7 check (2026-12-11):** feasible. 24 vs 25 confirmed, pure data: `stats_range` human/elk 22-24,
      dwarf/Stoneborn/slugman 23-25, raven 22-25; 25 for all is a one-line patch (S). Real point-buy needs an
      overlay panel on the creation screen (L). 1.0.6 respec = Potion of Forgetfulness, skill points only.
      Details: research.md.
      **User's decision (2026-12-11, walk-through):** both now: 25 points for every race (data) and true point-buy with racial min/max (overlay panel on the creation screen, L).
      **RE, 2026-12-12 (night run):** `Creator::Update(this, dt)` 0x1401b90a0 switches on `*this`: 1 party
      overview, 2 difficulty, 3 class, 4 race, 5 face, 6 name, 7 skill; a new hero goes 3, 4, 7, 5, 6, back to 1;
      0 = not in the creator (the update runs every frame, menu and play too; game_state 6 in the creator, 4 in
      play). In every state but 2 (and 1 with an empty slot) it draws the current hero's quick info at
      `party_creator_hero_quick_info_position` (20, 20); state-enter (UI set-up) 0x1401b9520. The hero being made
      is party hero `[0x140442284]` (`movsxd rbx, [idx]` at 0x1401b93e6). Base stats `+0xb0/+0xb4/+0xb8/+0xbc`
      (STR/DEX/END/WIS), race `+0x90`, class `+0x94`, skill points `+0x290`. Race enum (0x1400ba830): 0 human, 1
      dwarf, 2 elk, 3 horemount (Stoneborn), 4 raven, 5 slugman; class enum (0x1400bb060): 0 warrior, 1 paladin,
      2 thief, 3 archer, 4 voidcaller, 5 wizard, 6 bloodmage. Rolls (`Hero::RollBaseStatsFromClassAndRace2`
      0x140174820) come from the new-hero functions 0x140172230 / 0x140172430 / 0x140172500 and the creator's set
      race 0x14028b470 / set class 0x14028b590; each caller then runs the racial traits (0x140173db0), sets skill
      points to 1, resets skills (0x140176ee0), runs RecalcStats(hero, 0) and fills HP/stamina/mana
      (`+0xfc..+0x104 = +0xec..+0xf4`). The roll: STR/DEX/END/WIS uniform in the race ranges; the class's primary
      stat = race `<stat>_mod` + class range (paladin STR 7-9, every other class 8-10); then random non-primary
      stats nudged by 1 inside their race range until the total is in the race's `stats_range`; no fit = a fresh
      roll, up to 100, then "Can't reroll" and the last roll stays. Every race and class can make a total of 24
      to 28 for some primary roll (dwarf thief/archer not below 24, slugman bloodmage not above 28). Reroll:
      `party_creator_reroll_rect` is read by no code, but the race step has a dice button on the picked race (a
      list-item widget); picking a class or race also re-rolls.
      **Built 2026-12-12 (night run) as two mods** (decided 2026-12-12 (night run): the data part and the panel
      are separate mods):
      - `stat-total` (QoL, on by default, no code): a settings patch on `def/def.txt`, `expect`s on each race's
        `global_params.base_stats_<race>.stats_range` (1.0.7 values), then both ends set to `total` (default 25,
        24..28, what every race and class can roll).
      - `stat-allocation` (QoL, on by default: it only adds buttons, stats stay inside the game's limits and
        total, the save stays vanilla): a - and + button right of STR/DEX/END/WIS in the creator's hero panel
        and "Points left: n" under them, on the race, skill, face and name steps. Settings: `total` (default 25,
        20..30) and `<race>_limits` for the six races (`human`, `dwarf`, `elk`, `horemount`, `raven`,
        `slugman`; empty = the game's limits, else four ranges "3-8, 4-9, 3-8, 4-9" in STR/DEX/END/WIS order).
        Limits per race **and class**: the race's roll ranges, the class's main stat from the class range + the
        race modifier (horemount warrior STR 12-14, not 8-11); read at load from the install's
        `base/def_def.txt.rfile`, fallback the 1.0.7 table in `rules.rs` (a test checks they agree). Detour of
        Creator::Update (pattern `creator_update`; no overlap with `no-starting-skill`'s byte patch in the same
        function): each creator frame it records the step and the hero (`creator_hero_index` 0x140442284), then
        applies the queued clicks: writes `+0xb0..+0xbc`, calls RecalcStats(hero, 0) (pattern
        `hero_recalc_stats`, the core bytes), copies `+0xec..+0xf4` to `+0xfc..+0x104`, as the game does after
        a roll; nothing is written outside the creator. Mouse only (HUD widgets have no pad focus); the game's
        pad controls are untouched. Runtime (additive): `Mod::hud_anywhere()` (default false; test
        `hud_anywhere_runs_off_the_hud`).
      - No reroll-button setting, decided 2026-12-12 (night run): "keep the reroll button too" needs nothing; the
        game's dice keeps working with the panel (a re-roll is the new starting point), and hiding it would
        need another hook for no gain.
      - [x] In game 1.0.7 (Proton, 2026-12-12, one launch, ~13 min; four heroes made with the pad, the panel with
        the mouse): `stat-total` 25: every roll seen added up to 25 (human warrior 8/5/7/5, dwarf warrior
        11/4/7/3 and after the dice 12/3/7/3, elk thief 4/11/3/7, raven wizard 4/8/4/9, slugman warrior
        9/3/7/6, Stoneborn Blood Mage 10/2/10/3; vanilla human/elk can't exceed 24); `def/def.txt: applied 1 of
        1`. `stat-allocation`: human warrior END - (7 to 6, Health 20 to 19, "Points left: 1" green), STR + (8
        to 9, Stamina 17 to 18, every + greyed at 0); dwarf warrior END 7 and WIS 3 at the race minimum had -
        greyed, after the dice STR 12 (the maximum) had + greyed; raven wizard: the second WIS + did nothing at
        0 left, Mana 30 to 33; Stoneborn Blood Mage END 11 = maximum, + greyed. The heroes kept the values on
        the party screen, the character sheet, over F5/F9 and in `save_quick` (base stats 11/4/7/3, 9/3/7/6,
        9/2/11/3, 4/7/4/10). The game's rows show stats with race bonuses (a mutation showed DEX 1 above the
        base); the limits apply to the base stats. Not tried: non-default `total` or `<race>_limits`
        (unit-tested), the mods turned off in the overlay.
      - [x] In game: after that launch the panel was taken off the class step (no stat rows there) and the
        creator logging cut to step changes; that build was not relaunched. Check: no buttons on the class
        step, buttons as before on the race step. Final smoke test (merged main 01499aa, Proton, 2026-12-12):
        class step shows help text and no buttons; race step - and + with "Points left" (STR 9 -> 8, "Points
        left: 1"; DEX 6 -> 7, back to 0); the buttons also on the skill and face steps, as the code intends.
- [x] `skill-cycle` (Aldin): right-click a hero's skill slot to cycle through their learned active skills, in
      the spirit of 1.0.7's right-click weapon swap. Check against `extra-skill-slots`, whose right-click on its
      own slots opens the skill panel: same gesture, different slot, so no clash, but the two should feel
      consistent. Gamepad: maybe a modifier binding.
      **1.0.7 check (2026-12-11):** feasible, M, but right-click on a hero's skill slot already opens the
      game's skill picker: use Shift+right-click or the mouse wheel. Same game function `extra-skill-slots`
      hooks, so one owner or a shared hook. Details: research.md.
      **User's choice (2026-12-11): mouse wheel over a hero's skill slot cycles, as a setting; right-click keeps
      the game's skill picker.** The wheel probably needs no hook on the slot function (mouse input over the
      slot's HUD rect; to check), so no clash with `extra-skill-slots`; check whether its own slots should cycle the same way.
      **Runtime (2026-12-11):** mods now get the wheel: `InputEvent::Wheel { steps, x, y }` in `on_input`, the
      pointer in overlay points (test with `hud::rect(&hud::skill_slot_name(i))` and `hud::shown()`), true swallows it.
      **Groundwork RE (2026-12-11):** no hook on the slot function: the selected skill is the pair at Hero+0x288,
      written directly like the game's picker does (no setter; nothing caches it). Gate like `extra-skill-slots`'
      keys. Details and addresses: research.md "skill-cycle".
      **Built 2026-12-12 (night run)** (`mods/skill-cycle`, QoL, on by default; no hooks): the wheel over a
      hero's skill slot (`face_hand_slot_2`, 4, 6, 8) switches the selected skill to the next (down) or previous
      (up) one in the order of the game's picker: learned active class skills, then the skills of items in
      equipment slots 0..10 (passives skipped). The wheel event over the slot is swallowed. Settings: `reverse`
      (off: wheel down = next), `sound` (on).
      - Gate, the game's own for opening the picker (slot function 0x14021eae0, UI event 0x1a on right-click):
        `can_queue_hero_action(2)` (0x140141c50) **or** the HUD's input check (not `HudInputBlocked`
        0x1400545b0, game state 0x14043eb50 != 3, menu state 0x140440780 == 0, HUD modal 0x1404435bc == 0, HUD
        mode 0x140442598 in 1..3, 6..9 or 10), and interaction mode 0x140444ee4 == 0; plus game state 4. So in or
        out of combat, never during a target pick or with the skill panel open. (Left alone: `extra-skill-slots`'
        `g_interaction_mode` pattern and the runtime's core one resolve to 0x1404435bc, the dword inventory-sort
        calls `hud_modal`; it behaves as an interaction mode: 1 target pick, 4 skill panel, 5 shop.)
      - The write is the 8-byte pair at `Hero+0x288`, (state index, -1) or (-1, equipment slot), as the picker
        0x140209070 writes it; the current pair is read as the game reads it. An unknown pair (nothing selected,
        or a passive) starts at the first choice forward, the last backward; one skill: no change. The game's
        `ui_slot_selected` sound (0x140136c20, `void ()`, optional pattern `slot_selected_sound`) plays on each
        switch from the frame hook. Patterns: `can_queue_hero_action` (as extra-skill-slots), `input_blocked`
        and `hud_modal` (as inventory-sort); heroes via `savehook::party_heroes()`, states via `hud::state()`.
      - With `extra-skill-slots`: its round-action swap of `Hero+0x288` runs inside one detour call and its
        target-pick swap only while interaction mode is 1, when skill-cycle is gated off. A wheel turn in the
        0.5 s after a target pick (extra-skill-slots' settle window) changes the pair, so extra-skill-slots
        leaves it (it restores only its own pair): the player's pick wins.
      - Consistency, decided 2026-12-12 (night run): `extra-skill-slots` takes the wheel too (new setting
        `wheel_cycle`, on): the wheel over an extra slot's button assigns that slot the hero's next/previous
        skill from `assignable_skills` (the game picker's list), same direction. The wheel reaches `on_input`
        over egui buttons. Each mod works with the other off.
      - [x] In game 1.0.7 (Proton, 2026-12-12, one launch, ~10 min; Fangroot Forest quicksave): Flandall: Stun
        Undead -> Lay on Hands -> Righteous Strike -> the Runeguard Tunic's item skill (pair (-1, 3)) -> wraps;
        wheel up goes back; 4 choices = the game's picker (right-click afterwards: same four, current one
        highlighted). Slimethor: 3 choices (Void Mend, belt slot 8, Ring of Lightning Bolt slot 10; auras
        skipped). Raven, Creaux (one active skill): "nothing to switch to (1 choices)". Right-click still opens
        the picker in and out of combat; the wheel with the picker open does nothing. Combat (Burrower): wheel
        to the ring's Lightning, a click cast it ("Slimethor hits Burrower for 11 [lightning] damage", 20-round
        cooldown); a turn sent while the round was resolving did nothing, after it worked. Void Mend's target
        pick open: the wheel did nothing. `wheel_cycle`: Flandall's extra slot 1 Lay on Hands -> Righteous
        strike -> the Runeguard item skill (log `slot 1 = ... (wheel)`, label SB); his own slot unchanged.
        `slot_selected_sound` resolved (0x136c20). Not checked by ear: the sound.
- [x] `inventory-sort` pinned items (Skinner): sort "manually or automatically", with bones first so their
      count shows at a glance, and the Mortar & Pestle near the front. Extension of the existing mod: a setting
      listing item types or names to put first (default: none, or bones + Mortar & Pestle). Ties in with section 9
      `bone-count` (bones in the HUD), which answers the same wish.
      **1.0.7 check (2026-12-11):** feasible: the game always groups by category, so pins work within a
      section (bones first in "other", S). First in the whole inventory means detouring the sort comparator
      near `shop-sort`'s detour (M, needs in-game check). Mortar & Pestle's section unconfirmed. Details:
      research.md.
      **User's decision (2026-12-11, walk-through):** both: pins within a section and pins ahead of every category (sort comparator detour).
      **Groundwork RE (2026-12-11):** the comparator 0x14019a230 clashes with nothing (`shop-sort` detours the grid
      update, `learned-recipes` slot drawing): a plain detour, passing through entries outside the party
      inventory. Details: research.md "inventory-sort pinned items".
      **Built 2026-12-12 (night run)** (extension of `inventory-sort`): settings `pinned` (string, default
      `"bone, mortar"`, decided 2026-12-12 (night run); comma-separated item type names of the game's
      `ItemTypeFromString` 0x1400bb260 (weapon 1, shield 2, ring 3, amulet 4, armor 5, belt 6, helmet 7, gloves
      8, boots 9, cloak 10, potion 11, food 12, coins 13, book 14, mortar 15, bone 16, consumable 17, key 18,
      recipe 19; a plural `s` accepted) or the start of a def name (`item_bones`); empty = no pins) and
      `pin_place` (`top` default, or `section`). **Correction to research.md:** Mortar and Pestle's section is
      verified now: type `mortar` 15, category 7 ("everything else"), the same section as bones (16).
      - `section`: the mod's sort orders (category, pin rank, item type, price, name, count, seq): pins lead
        their section when the player sorts. No hook.
      - `top`: plain detour of the grid comparator 0x14019a230 (`bool (Entry*, Entry*)`, pattern `grid_compare`):
        for the party inventory only, pin rank first, then the game's (category, seq). The sort is MSVC
        `std::sort` (0x140286a40), whose insertion sort compares a stack copy against array elements, so a call
        counts as party inventory when **either** argument lies in the party inventory's entry array; shops,
        chests and other grids pass through. Every layout rebuild sorts, so pins stay on top without a Sort.
        The mod's own sort uses (pin rank, category, ...) in this mode, so the game's detoured sort keeps
        exactly the mod's order (test `game_sort_agrees_after_renumbering`). Pins empty, or `section`: the
        detour calls the original at once.
      - Both layouts 0x14019acc0 / 0x14019af90 draw a section header whenever the category differs from the
        last header's, so with pins on top the pinned items get a header of their category at the top and that
        header shows again further down.
      - A change of `pinned` / `pin_place`, loading and unloading flag the inventory listeners
        (`InventoryView+0x100`) so the panels re-sort at once. The 1.0.7 sort-on-every-sheet-tab fix is
        untouched.
      - [x] In game 1.0.7 (Proton, 2026-12-12, one launch; `save_quick`, 95 entries incl. item_bones01..06 and
        item_mortar): default: right after loading, an "Other" section on top with the six bone stacks and the
        Mortar and Pestle, then Weapons; a second "Other" header after Food. Z: "sorted 95 entries" (0-5 bones,
        6 mortar, 7.. weapons by price); Z again and the Sort button: "already sorted". `pin_place = "section"`
        (live reload): re-sorted at once, Weapons on top; Z: Other starts with the bones and the mortar; Sort
        button "already sorted". `pinned = ""`: Other by item type as before (scrolls 14, mortar 15, bones 16);
        with `top`: game order, "already sorted". Not tried: a shop or chest grid with pins on top
        (unit-tested with a fake second inventory), the gamepad sort binding.
- [x] `race-traits` (Pysassin): race choice feels meaningless (Slug's fire weakness never mattered, Raven traits
      never felt like anything). A balance mod (off by default) that scales racial traits up; settings per race.
      RE: where race traits live (race defs, data patch first). Ties in with CatPrince's request for bigger
      race and class differences.
      **1.0.7 check (2026-12-11):** feasible: traits are status effects; Deep Sight resists, Fast Learner XP,
      Beastwarden and Eye Stalks crit immunity are data (S); Stonebound, Eye Stalks' double fire damage and
      Twisted Blood are code (M each). Details: research.md.
      **User's decision (2026-12-11, walk-through):** all traits now, the data ones and the three code ones (Stonebound, Eye Stalks' double fire damage, Twisted Blood).
      **RE, 2026-12-12 (night run):** StatusEffectType ids (to-string 0x1400bd740): trait_armor_vs_animals 0x46
      (Beastwarden), trait_more_exp 0x47 (Fast Learner), trait_deep_sight 0x48, trait_infravision 0x49,
      trait_eye_stalks 0x4a, trait_stonebound 0x4b, trait_twisted_blood 0x4c; mutations 0x64..0x7b (positive),
      0x96..0xa4, 0xaa, 0xab (negative). Hero effects: count `Hero+0x2b0`, array `+0x2b8`, 0x2d0 each, type at
      +0; race `Hero+0x90` (human 0, dwarf 1, elk 2, Stoneborn 3, raven 4, slugman 5), class `+0x94`, level
      `+0x98`, HP `+0xfc`, armor `+0x134`. `Hero::InitRaceTraits` 0x140173db0 `(Hero*)` removes a fixed list of
      types (table at 0x14033f260: 0x46..0x4c, 0x64..0x7b, 0x96..0xa4, 0xaa, 0xab), then adds by race: human
      Fast Learner, dwarf Deep Sight + Infravision, elk Beastwarden, Stoneborn Stonebound, raven Twisted Blood,
      slugman Eye Stalks; for a raven it then calls the stable mutation roller 0x1401740d0 `(Hero*, bool)` (a
      random positive mutation the hero doesn't have yet) and the unstable one 0x140174420. Callers: hero
      constructors 0x140172230 / 0x140172430 / 0x140172500 and the creator's race and class pickers 0x14028b470
      / 0x14028b590; not called on load (traits come back from the save's `status_effects`). Stonebound, in
      RecalcStats 0x14017bf20 (0x14017c1cf): `armor += (level - 1) / 4 + 1` for level >= 1 (+1 at 1, 5, 9, 13).
      Eye Stalks, in `Hero::TakeDamage` 0x14017d060 `(Hero*, int amount, int element, int a4) -> int`: for
      element 1 (fire; resist `Hero+0x188`) the post-resist amount is doubled with 0x4a, and again with 0x97
      (Molting Season); shields (0x4000020/21, party shields) absorb before resist and multiplier.
      **Built 2026-12-12 (night run)** (`mods/race-traits`, balance, off by default): patterns
      `init_race_traits` 0x140173db0, `stable_mutation` 0x1401740d0 (the call in InitRaceTraits' raven tail),
      `hero_take_damage` 0x14017d060; shared point `RecalcStats`. Settings (game -> default):
      `fast_learner_xp` 10 -> 20, `deep_sight_resist` 3 -> 8, `beastwarden_armor` 1 -> 3, `stonebound_armor`
      per step 1 -> 2, `eye_stalks_hit_chance` none -> 5 (melee and ranged), `eye_stalks_fire_damage` 200 ->
      300 (%), `twisted_blood_stable` 1 -> 2.
      - Data: one patch per trait on `def/def.txt` `status_effects.trait_*.bonus`, each with an `expect` on the
        game's value. Eye Stalks' own bonus is `immunity_to_critical = 1` (all or nothing), so decided
        2026-12-12 (night run): its scaling is an added hit chance (in the trait's bonus block, the "Nothing
        escapes your sight" line) plus the bigger fire weakness Pysassin asked for.
      - Code: Stonebound adds `(per_step - 1) x steps` armor after RecalcStats (steps = the game's `(level - 1) /
        4 + 1`), logged once per hero/level/armor change. Eye Stalks scales the incoming fire amount by `percent
        / 200` before the game's x2 (with a shield up the absorbed part is scaled too; Molting Season's x2 stacks
        as in the game). Twisted Blood calls the stable roller `stable - 1` more times after InitRaceTraits for
        a raven; InitRaceTraits first removes every trait and mutation, so re-picking the race doesn't pile
        mutations up. New heroes only.
      - Texts: Stonebound "+1" -> "+N" in all 7 languages (a patch each); English only: Eye Stalks "Take double
        Fire damage" -> "triple"/"N%", Twisted Blood "Start with one stable" -> "two" (other languages keep the
        game's wording for those two).
      - [x] In game 1.0.7 (Proton, 2026-12-12, five launches; save_2 patched: Creaux Stoneborn with
        `trait_stonebound`, two vultures with a test-only fire attack): Stonebound `level 4: armor 1 -> 2 (+1)`;
        Eye Stalks: the fire vulture hit Slimethor (slugman) `takes fire 9 -> 14` / `10 -> 15 before the game's
        x2 (300% in all)`, combat log 22 fire damage; Deep Sight: Flandall (dwarf, WIS 5) fire/ice/lightning/
        poison resistance 18, blood 14, a random dwarf wizard (WIS 6) 20 and 14, both "2 x wisdom + 8" for the
        four elements if the base is 2 x wisdom (base formula not traced; inferred); Twisted Blood: Random Party
        `Raven hero ...: rolled 1 extra stable mutation(s); stable mutations 1 -> 2`. Not tried: Fast Learner's
        experience and Beastwarden's armor read off a sheet, the Eye Stalks hit chance, the patched trait texts
        on screen (patches applied, "3 of 3" etc.), the Char-tab trait tooltips.
- [x] `ranger-hunting` (Xenos): Rangers can get food from hunting when broke, for class identity. Possible
      shape: Ranger kills of beasts drop meat (loot-table data patch or a kill hook), or a Ranger skill that
      makes food. A pet (Xenos's alternative) is content.
      **1.0.7 check (2026-12-11):** feasible: meat in the loot of the 33 animal enemies is a data patch for
      every party (S); Ranger-only drops need a loot hook (M). Details: research.md.
      **User's decision (2026-12-11, walk-through):** both, as a setting: Ranger-only meat drops (loot hook) by default, or meat for any party (data).
      **RE, 2026-12-12 (night run):** loot spawns through `SpawnLoot` 0x140147920 (see `new-equipment`).
      `Monster+8` is its Entity (`Entity+0x34` tile, as Riposte's counter 0x14017def0 reads it); `Monster+0x163
      /+0x164/+0x165` bytes are undead / demon / animal (monster info effects 0x1401e6e50). **Correction to
      research.md:** the game has 34 `animal = 1` defs (research counted 33), some of them test/demo/placeholder
      defs. 31 placed animals have their own level `loot` (all 12 mine worms, which already drop worm meat; some
      burrowers, vultures, giant rats, apple critters, a cave rat with a key, the Basilisk boss with a ring); a
      def patch doesn't reach those.
      **Built 2026-12-12 (night run)** (`mods/ranger-hunting`, balance, off by default): pattern `spawn_loot`
      0x140147920; shared points `AttackResult`, `MonsterKilled`. Settings: `mode` = `ranger` (default) |
      `any_party`; `chance` 1..100, default 30.
      - `ranger`: the AttackResult callback records (target, attacker name's byte pointer) for the last 16 landed
        hits (outcome `+4 == 0`); on MonsterKilled, if the last landed hit on that monster came from a living
        party hero of class 3 whose name String shares that pointer, the monster's animal byte (`+0x165`) is set
        and its entity's def name (`Entity+0x78`) is in the beast list, the mod calls SpawnLoot as `drop_loot`
        does (`item_food_ham%<chance>`, the entity's tile twice, `&Entity+0x48`, `Entity+0x40`, empty String).
        Melee, ranged and skill damage pass AttackResult with the hero's name; a thrown item passes its own, so
        thrown kills don't count. Damage over time passes no AttackResult, so a beast bled or poisoned to death
        counts for whoever last landed a hit.
      - `any_party`: one patch per beast on `def/def_enemy.txt`: `expect` + `set` where the def has its own loot
        (snake, wolf, Caerlin wolf), else `exists <def>.animal` + `add <def>.loot`. Ranger mode adds no data
        patch, so no double drops. Placed beasts with their own level `loot` keep it.
      - Beast list (19): giant/Barlo/angry/cave rats, rat queen, snake, wolf, Caerlin wolf, mine worm, burrower,
        Caerlin and vampire burrowers, giant frogs (2), vulture, basilisk, basilisk boss, wyvern, hypogryph. Left
        out although flagged `animal`: bee, apple critter, vampire beetle, the spiders, mushroom, swamp tentacle,
        and demo/test/placeholder defs.
      - [x] In game 1.0.7 (Proton, 2026-12-12; save_2, vultures at 5 health by test-only patch): `ranger`, chance
        100: Raven (archer) shot a vulture: `2:Raven (Ranger) killed enemy_vulture at tile (-19, -48): rolling
        item_food_ham`, the next quicksave has a dynamic `item_food_ham` entity at (-19,-48); Flandall (paladin)
        killed the other: no line, no drop. `any_party` (next launch): def_enemy.txt "applied 20 of 20" (19
        beasts + the test patch); Flandall killed a vulture: no mod line, the quicksave holds a dynamic
        `item_food_ham`.
- [x] `custom-portraits` (CatPrince; Romegotti asks for a race "not disgusting to look at"): more character
      portraits, or a portrait editor. Moddable part: load extra portrait images from a folder next to the mod
      and offer them at creation (and maybe on an existing hero). RE: how portraits are stored per hero (index
      into a list, or a texture name) and whether the save can hold a non-vanilla one; mods never alter saves,
      so a custom portrait must fall back cleanly when the mod is off. No game art in the repo.
      **1.0.7 check (2026-12-11):** any face for any race is a trivial data patch on `hero_faces` (95 faces
      with race filters, S). New images need runtime texture loading, which the runtime lacks (L). An unknown
      face draws blank. Details: research.md.
      **User's decision (2026-12-11, walk-through):** both now: any face for any race (data) and new portrait images from a folder (runtime texture loading, L).
      **RE, 2026-12-12 (night run):** `HeroFaceDef` (0x40 bytes), table pointer `0x140444608`, count
      `0x140444600`, filled by `LoadHeroFaceDefs` 0x140171160 from `def_def.txt` `hero_faces`: +0x00 String
      sprite name; +0x18 sprite resource id (`Resource_Get(9, name, 1)`); +0x1c blink id (`<name>_blink`); +0x24
      female; +0x25 special; +0x26 demo; +0x28 race mask; +0x2c primary race (first token of `race`); +0x30 dlc
      (1 supporter pack). `GetFace(String)` 0x140170530: linear search after alias mapping 0x1401700b0; unknown
      -> "Can't find hero face %1." and an empty def. Hero: +0x30 String `face_name`, +0x48 HeroFaceDef copy
      (sprite id +0x60, blink +0x64); +0x48 is re-resolved from +0x30 on load (0x140178e80), in the mushroom-face
      restore (0x1401733b0) and in the creator (0x1401c2b20 face pick, 0x140187730 random face, 0x140172500).
      The hero writer 0x14017a950 `(hero, writer)` is the only save write of `face_name`; 0x140149320 is the
      save-slot preview reader. Face list for a race 0x140171890 `(list*, race)`: faces with that primary race,
      then those whose mask has it; skips `special` and unowned DLC faces; sorted; callers the creator's grid
      0x1401c12d0 and the random face 0x140187730. Engine: `Resource_Get(type, String*, bool)` 0x1400a8ef0 ->
      proxy id (an unknown name gets an empty proxy); proxy table RVA 0x37b540 (0x28 each: +0x00 object, +0x08
      name, +0x20 type; 6 texture, 9 sprite, table 0x140307d28). Sprite (loader 0x140083db0): +0x00 texture
      proxy id, +0x04 w, +0x08 h, +0x0c/+0x10 pivot, +0x14.. colour, +0x28..+0x48 corners, +0x48..+0x68 UVs,
      +0x68 indices, pool links +0x78. `RenderDevice_CreateTexture` 0x14007f470 `(_, _, setup*)`: object +0x00..
      +0x0c sizes, +0x10 GL name, +0x14 target, +0x18/+0x1c formats; `setup` = {TextureImage*, u8 srgb, ...,
      +0x18 filter (1 nearest), +0x1c wrap (0 repeat, 1 clamp)}; TextureImage (0x918 bytes): +0x04 format (4 =
      RGBA8), +0x08 mips, +0x10 w, +0x14 h, +0x18 size, +0x20 pixels; PNGs load straight (not premultiplied).
      Faces are 60x70 sprites in `atlas1.atlas_0` (nearest, srgb, repeat).
      **(a) any face for any race: dropped, decided 2026-12-12 (night run): vanilla 1.0.7 already does it.**
      **Correction to research.md** ("a data patch on `hero_faces`"): the creator's face screen has race
      categories with arrows under the grid ("Humans", "Dwarfs", ...); its grid builder 0x1401c12d0 `(grid,
      category)` takes categories 0..5 = races (the list for *that* race, not the hero's), 6 = every face
      (0x140171ad0, DLC-gated), 7 = supporter-pack faces, and the pick handler 0x1401c2b20 copies the face with
      no race check. Proven in game (2026-12-12, no face mod on): a human Warrior took a dwarf face from
      "Dwarfs"; a Dwarf Wizard took `face_601` (`race = "slugman"` only) from Slugmen, the autosave holds
      `face_name = "face_601"`, `race = "dwarf"`, the HUD shows the slug face. A data-patch mod (`any-race-faces`)
      was built and worked (every category listed all 95 faces) but only blurred the categories, so it was
      removed (branch commits b59fb97..ba84f01).
      **(b) built 2026-12-12 (night run)** (`mods/custom-portraits`, on by default: looks only, nothing without
      pictures; no settings). Save-safe by one invariant: a picture's name never reaches a save file.
      - Folder `uk_qol/portraits/*.png`, read at start (`settings_patches`): each valid picture becomes a
        `hero_faces` entry `qol_portrait_<stem>` (every race; first race human, so it sits among the human
        faces under Humans and at the end elsewhere). `<stem>_blink.png` is its blink (else no blink); a stem
        ending in `_f` marks it female. Names: letters, digits, `_`, `-` (lower-cased); at most 200 pictures; up
        to 2048 px a side; drawn in the 60x70 box (nearest), so 60x70 or an exact multiple looks best.
      - `LoadHeroFaceDefs` makes empty sprite proxies for these names. On the first frames (`on_frame`, render
        thread, GL context current, outside the overlay's GL save) `runtime::texture` makes each picture a game
        texture with the game's `RenderDevice_CreateTexture` (forged `TextureImage`, RGBA8, one level, nearest,
        clamp) in a new texture proxy, copies a loaded game face sprite (size, pivot, colour, quad), points it at
        the texture with UVs over all of it, and fills the face's sprite and blink proxies.
      - Hero writer detour 0x14017a950: if hero+0x30 is a picture's name, the String is swapped for a literal of
        a game face for the call and put back after: the sidecar's `fallback` if still a game face, else the
        first plain face (not special, no DLC) of the hero's race. Sidecar
        `[mods.custom-portraits.heroes."<id>:<name>"]`: `portrait = "<stem>"`, `fallback = "<face>"`;
        `on_load_save` gives the hero the picture's face again (name + HeroFaceDef copy, references added like
        the game's String copy); a missing picture is logged and the entry kept. New game: nothing touched.
        `on_unload` gives heroes with a picture their game face. The save-slot preview shows the game face.
      - Random faces (race change, "Random Party") never pick a picture: optional detours of the random face
        0x140187730 (flag) and the face list 0x140171890 (while flagged, pictures dropped if a game face is
        left); without these patterns the rest works.
      - Menu: the folder and the skipped files (read-only). A per-hero picker for existing heroes was written
        but not shipped, decided 2026-12-12 (night run): it couldn't be tried in game (the F10 menu wouldn't
        scroll to the mod with uinput wheel, drag or Tab); its code is in commit d292b77.
      - Runtime (additive): `runtime::texture` (`load_png`, `Image`, `spread_uvs`, `static_string`, `Resources {
        resource_get, proxies, create_texture }` with `id`, `object`, `set_object`, `upload`,
        `register_texture`, `sprite_from`, `register_sprite`); `sprite::decode_png` is `pub(crate)`.
      - [x] In game 1.0.7 (Proton, 3440x1440, 2026-12-12, five launches; test pictures made for the test, not
        committed: a 60x70 smiley with a blink picture, a 120x140 `big_f.png`): both pictures became faces
        ~1.4 s after start; in the creator at the end of every category's grid (among the human faces in
        Humans), the 120x140 one scaled into the box; picked, the smiley shows in the hero box, party grid, HUD
        portrait and character sheet, the blink for a frame now and then. The autosave and an F5 quicksave hold
        `face_name = "face_300"`; `qol_portrait` occurs 0 times in `save_auto`, `save_quick`,
        `player_profile`; sidecar `fallback = "face_300", portrait = "qol_smiley"`; F9 brings the smiley back.
        Picture removed: the game face `face_300` on the load preview and HUD (no blank), the sidecar entry
        kept. Mod off in config.toml: loads with `face_300`. 10 x "Random Party" = 40 heroes, none with a
        picture (pixel check). No pattern miss, no panic. Not tried: turning the mod off mid-session from the
        menu (`on_unload`), a GL context change (textures would need re-uploading; never seen in the logs).

- [x] `post-game` (lilBugger): keep exploring after the ending, e.g. to hunt missed enemies for the level-15
      achievement, without a new run or an old save. RE: what the ending does (credits, back to the menu, the
      save it writes) and whether the party can be put back in the dungeon afterwards. Probably hard; check
      feasibility before deciding.
      **1.0.7 check (2026-12-11):** a true post-game is not feasible: the ending tears the game down into
      cinematic, credits and menu. A "save just before the ending" hook is feasible with caveats (M). Details:
      research.md.
      **User's decision (2026-12-11, walk-through):** build the pre-ending save (a separate save copy kept just before the ending; the game's own saves untouched). No true post-game.
  - Built 2026-12-12 (night run) as mod **`pre-ending-save`** (named for what it does; no true post-game), **on by
    default** (QoL). Two extra saves, never the game's own slots, quick save or autosave; each holds the mods'
    sidecar too. Settings: `save_name` ("Before the ending"), `pnr_save` (on), `pnr_name` ("Before the Tower").
    Second copy added on the coordinator's decision (night run, 2026-12-12): a Tower ending's copy can't walk back out
    (below), and the request was to hunt missed enemies.
  - Ending copy: detours GameEnd 0x1402586a0 `(const String* ending)` (only caller the script runner 0x1400dcbc0,
    `game_end` op 4; it tears the game down first, 0x140257e90), and before it calls SaveState_Build 0x140149c70 and
    SaveGame_Write 0x1401c5d60 (core `savegame_write`, through `corehooks::address`, so the runtime's save hook
    writes the sidecar). File `save_before_ending`: the save list 0x1401c3970 lists every `save_*` file, the slot
    counter 0x1401c5eb0 reads 0 from it, so no numbered slot is touched; the list cache flag (table + 0x20) is
    cleared after writing. Patterns `game_end`, `save_state_build`, `g_save_table`.
  - Point-of-no-return copy: the global `open_underkeep_main_door` (set only by `encounter_wizard_first_contact`,
    Tower Level 5, states `wizard_help` / `wizard_hostile`, and by `encounter_wizard_defeat` `wizard_open_path`)
    makes Tower Level 1's door 236 at (3, -2) close on spawn and door 84 open to the Undertower, whose only exits
    are portals. `set_global_int` (ExecuteCommand case 0x7f, 0x1401ca5f0) calls DefTable_SetInt 0x1400fb250 on the
    global table (0x140443d70 + 8). The mod detours it (`deftable_set_int`, with `deftable_get_int` 0x1400f9d70)
    and writes `save_before_point_of_no_return` before the value is stored when the table is the global one, the
    key is that global, the value non-zero and the global still unset. If either pattern misses only this copy is
    off. It is taken inside the wizard's dialogue, which is used up, so it is for exploring, not finishing.
  - [x] In game 1.0.7 (Proton, 2026-12-12): ending copy via a test-only patch (pressure plate script
    `game_end tower_explode`, and a second time from inside an auto-started encounter, as the real endings run):
    "pre-ending-save: ending tower_explode: saved ...", game_log "Save: Writing file save_before_ending", ending and
    credits as usual, only that file and its sidecar new; listed first in Load Game, loaded, party moved, the ending
    did not fire again; a second ending replaced it. Point-of-no-return copy: save edit to Tower Level 5 (3, -6),
    the meeting, "Ask what must be done": copy written, the dialogue finished normally; the copy has no
    `open_underkeep_main_door`, a quicksave right after has it = 1. Both saves moved by edit before door 236: with
    the quicksave the door stayed shut; with "Before the Tower" it was open and five steps south led to Underkeep
    Surroundings. Copies deleted with the game's Delete (sidecars removed too). No pattern miss, no panic. Not tried:
    the hostile and guardian-killed paths, a real ending from a full playthrough.

Final smoke test before v1.1.0 (2026-12-12, merged main 01499aa, game 1.0.7, Proton, two launches): at defaults the
19 on-by-default mods loaded and active, the other 22 off, no pattern miss, panic or failed mod, all data patches
applied, clean exit. Seen working: `inventory-sort` pins (bones and Mortar on top; Z and the Sort button),
`skill-cycle` (wheel; right-click still opens the picker), `hidden-stats` ranged and armor texts and
`armor_tooltips`, `bone-count` with `bloodmage-cost` after the merge (122 -> 121 bones on a Blood Lance cast, logged
and on the HUD; Bloodfall's cost 1 bone), `stat-allocation`, `no-starting-skill`; `pre-ending-save` and
`custom-portraits` loaded clean. Not tried: `bone-count` red at 0 bones, `with_mana`, pad input on the stat buttons.
