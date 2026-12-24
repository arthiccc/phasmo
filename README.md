# phasmo

Offline Phasmophobia companion in Rust. Every value comes from your own installed game files, nothing is guessed.

It only reads files on disk. It never touches the running game or its memory.

## What it does

- Narrows down the ghost from evidence, including difficulties that hide some of it
- Lists the signature abilities of each ghost, with the real numbers
- Shows speed, hunt sanity, smudge and cooldown times and the journal text for each ghost
- Rules ghosts out by hand, and greys out evidence that no remaining ghost can have
- The game's own maps, floor by floor, with every possible breaker and cursed item spot, hiding spots, closets, keys, sinks, light switches and room names. Restricted contracts show each part that can be open.
- Setup, smudge, hunt, cursed hunt and cooldown timers for the chosen difficulty and map, with beeps you can mute
- Footstep counter that shows m/s after you calibrate it once, and can play steps at a chosen speed to compare
- Money for photos, videos and sounds by equipment tier
- Random map and item picker
- Small always-on-top window for playing in borderless mode

Hotkeys: F5 setup start, F6 smudged, F7 hunt start, F8 hunt end, F9 footstep, F10 reset, F11 cursed hunt.

## Where the numbers come from

- Ghost evidence, difficulty presets, maps, marker positions, money and texts are read from your install when the app starts.
- Abilities, speeds, hunt sanity and timers are compiled into the game, so they were read once from the game code (0.21.1.0) and stored in `src/rules.rs`. The app warns you when your game has another version.

After a game update, `phasmo.exe dump "<game folder>"` packs what is needed to check them again into a `phasmo-dump` folder.

`phasmo.exe check "<game folder>" > check.txt` tries every map and writes down which ones could not be read.

Builds run on GitHub Actions. Not affiliated with Kinetic Games.
