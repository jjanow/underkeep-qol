# Windows checks (PLAN "Next" item 5)

Everything here already passes on Linux/Proton (done.md and backlog.md have the evidence). What's left is
the same checks on a real Windows install. Nobody but the user has a Windows machine (no VM here), so this
is the user's list. Tick an item here and in the mod's `- [ ] Windows.` line (backlog.md or done.md) once it
passes, or note what went wrong under the mod.

**Build.** Current main, not the v1.0.20 release: the section 9 mods and the `inventory-sort` fix are
unreleased. Cross-build on Linux with `cargo build --release --target x86_64-pc-windows-gnu -p uk-qol-proxy`,
then copy `target/x86_64-pc-windows-gnu/release/winmm.dll` over the `winmm.dll` in the game folder, which
v1.0.20 installed. The first line of `uk_qol/uk_qol.log` names the build's commit. Settings are in the F10
menu. Turn on the mods that are off by default first.

**Each check:** play a few minutes, then look for `error`, `panic` or `failed` in `uk_qol/uk_qol.log`. Send
the log if anything looks wrong.

- [ ] `melee-accuracy` (off by default): turn it on and have a melee hero attack a few times; the log shows
  the bonus. Then switch Formula to `ranged_mirror` and to `custom`; a broken custom formula (`STR +`) shows a
  toast and falls back to the game's own chance.
- [ ] `party-numbers`: numbers on the portrait bars (`30/55`); the second bar (mana, stamina, Zeal); the
  toggle once a key is set.
- [ ] `enemy-health` (off by default): numbers on the enemy's health bar in a fight; the Position setting.
- [ ] `hidden-stats`: the character sheet's Char tab lists the extra stats (crit, evasion and the like).
- [ ] `item-cooldowns`: after a belt or ring skill is used, its tooltip shows "Cooldown left" and later
  "Ready".
- [ ] `item-highlight`: floor items glow; **H** toggles it.
- [ ] `learned-recipes`: a learned recipe in the inventory shows a check mark and the "Learned" tooltip line.
- [ ] `shop-sort`: Barlo's shop lists swords together, then the other weapons, armor and potions, cheapest
  first in each group.

Proton-only leftovers that need a particular spot in the game, not Windows: `item-highlight` closed chest,
lever, keyhole, boulder, tree hole, berry bushes, barrels, dug grave, braziers, and the mid-session fallback
look (done.md); the `learned-recipes` English fallback (done.md).
