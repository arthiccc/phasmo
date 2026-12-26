find the ghost, offline. evidence, ghosts, maps, items, timers and speech. reads ur own game files. free, open source, no account.

| | |
|---|---|
| **file** | [phasmo.exe](https://github.com/arthiccc/phasmo/releases/download/0.27.3/phasmo.exe) |
| **runs on** | windows 10 or 11, 64-bit (x64). no arm, 32-bit, mac or linux build |
| **size** | @SIZE@ |
| **type** | the app itself, not an installer or a zip |
| **signed** | no, so windows will warn u (see below) |
| **built by** | [github actions](https://github.com/arthiccc/phasmo/actions/workflows/build.yml), from [this code](https://github.com/arthiccc/phasmo/tree/0.27.3) |
| **sha256** | `@SHA256@` |

to check ur copy, run `Get-FileHash phasmo.exe` in powershell. it should give the same sha256.

**1.** download the exe, put it anywhere
**2.** open it. if it doesn't find the game, paste the folder's path in the box
**3.** pick ur difficulty + map, then click the evidence u find

> **windows says "windows protected your pc"?** that's cuz the exe isn't signed (certificates cost money). click **more info**, then **run anyway**. rather not? the code is all here, build it urself w/ `cargo build --release`

**needs:** phasmophobia on the same pc. if windows says `VCRUNTIME140.dll` is missing, install microsoft's [visual c++ x64 runtime](https://aka.ms/vs/17/release/vc_redist.x64.exe). it only reads files on disk, never the running game or its memory.

![the tier 1 thermometer zooming in while the room gets colder, the red line stops just above 0 at 0.9](https://raw.githubusercontent.com/arthiccc/phasmo/main/docs/0.27.3.gif)

## new in 0.27.3

**[ thermometer ]**
- the zoom on the reading is smooth now
- first version w/ its own release page, so no github login needed to download

## from 0.27.2

**[ thermometer ]**
- fixed the red line on tier 1. it uses the game's own scale now, -10 to 45 degrees
- freezing is anything **below 1.0**. on tier 1 that's the red line at the 0 mark

**[ can it see me? ]**
- the player model crouches as low as in the game

## from 0.27.1

**[ thermometer ]**
- all 3 tiers zoom in on 0.9, so u can see what freezing looks like

## from 0.27.0

**[ can it see me? ]**
- new page in the team guide: the game's own player model w/ its hitbox and the 8 points the ghost looks at. drag urself behind furniture or a wall
- it sees u when all 4 head points or all 4 body points are free. it has no blind spot behind it

**[ ghosts ]**
- right click strikes a ghost through and it stays where it is. right click again = back
- "what do u want" answers are on the ghost pages too
- the emf sound switches right away when u pick another tier

## from 0.26.0

- **try it**: use a ghost's ability, or start a hunt and run from it, w/ the game's real speeds

## from 0.25.0

- all 22 items as the game's own 3d models, in every tier. the emf readers move and beep like in the game

## good to know

- the numbers that are compiled into the game are from version 0.21.1.0. other version? the app warns u
- tips in the team guide are advice built on those numbers, not tested in matches
- ghost abilities run in a small house i made up. the speeds, ranges and chances are the game's

**something broken?** [open an issue](https://github.com/arthiccc/phasmo/issues/new) w/ a screenshot.

**like it?** i'm [arthic09 on steam](https://steamcommunity.com/id/arthic09) and **weeplmns** on discord. just a ty is fine, makes my day.

built w/ Claude. AGPL-3.0. not affiliated w/ Kinetic Games.
