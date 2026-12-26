<a href="https://github.com/arthiccc/phasmo/releases/latest/download/phasmo.exe"><img align="right" src="docs/download.png" width="310" alt="phasmo.exe, for windows 10 or 11, 64-bit (x64), 11 MB"></a>
<img src="assets/logo.svg" width="96" alt="phasmo logo, a ghost drawn with a marker">

# phasmo

no installer, just the exe. needs phasmophobia on the same pc. sha256 and what's new are on the [latest release](https://github.com/arthiccc/phasmo/releases/latest), and it's built by github actions from the code here.

[![build](https://github.com/arthiccc/phasmo/actions/workflows/build.yml/badge.svg)](https://github.com/arthiccc/phasmo/actions/workflows/build.yml)

**find the ghost. offline. one exe.**

every number comes from ur own game files, nothing from a wiki. the tips in the team guide are advice built on those numbers. no server, no account, works w/o internet. it only reads files on disk, it never touches the running game or its memory.

same idea as [blitzkit-rust](https://github.com/arthiccc/blitzkit-rust) and [bg3](https://github.com/arthiccc/bg3). built w/ Claude.

![all 30 ghosts in a list, the picked one explained on the right](docs/ghosts.png)

![the 3 objectives from the board, what to bring and in which order](docs/objectives.png)

- **ghosts:** click an evidence (or press its key) and the list shrinks, also on difficulties that hide some. right click or the cross = its not that one. right click a ghost to strike it through, it stays where it is. the small number = ghosts left if u find it
- **one page per ghost:** in plain words, what to find and how, how to spot it, what it does in a hunt, how to stay safe, and how to recognise it w/ 0 evidence. the exact numbers + journal text fold out below
- **a moving drawing for every ghost:** what gives it away next to what other ghosts do, with the real speeds and meters. like Myling goes silent after 12 m, others after 20 m, or how a Deogen, Oni and Phantom blink
- **try it:** a small house on every ghost's page. press its ability (Yurei door, Wraith teleport, Jinn sanity zap, Obake fingers) or start a hunt and run. real speeds, blinks, hearing range, sprint and incense from the game code, only the house is mine
- **can it see me? (team guide):** the game's own player model standing + crouched, w/ the hitbox and the 8 points the ghost looks at. drag urself behind furniture or a wall and see which points it sees. it needs all 4 of the head or all 4 of the body
- **every evidence with pics:** EMF 5 on all 3 readers, Spirit Box answers u can play, all kinds of UV prints + where to look, all 3 writing books
- **ghost events:** when they start, how close is too close, and how to ask for one
- **true or false:** common myths checked in the game code (like "only Yurei doors click", nope)
- **ghost sounds:** play the Banshee scream (all 21 of them) + the Deogen breathing, next to a normal ghost so u hear the difference. for Yurei the door click, rattle, creak and slam. straight from ur game files
- **big table:** speed, hunt sanity, if it speeds up when it sees u, incense time, and 1 thing to remember per ghost. wider window = more columns
- **objectives:** looks like the corkboard in the van. pin ur 3, each gets a note w/ what to bring + how. tick them off there or on the side
- **store:** big pics of all 3 tiers, what each item is for in easy words, little moving drawings of how it works, the real sounds (EMF beeps, Spirit Box answers, ghost voices). type ur level to see what's next
- **pics of the clues:** Obake's six finger prints next to normal ones, example photos of the evidence. from ur game files, nothing extra to download
- **careful:** clues that are luck say so. six fingers is only 1 in 6 prints
- **search everything:** `Ctrl+F`, the box at the top. ghosts, items, objectives, maps, team guide, myths, speech, media, collection, shortcuts. `silent` finds Myling, `gwb` = Ghost Writing Book, `crucfix` still works. up / down / enter to open, and it points at the line it found
- **ghost search:** type whatever u know. `wrath` finds Wraith, `2.5` or `>2` = speed, `60%` = who hunts that early, `orb dots` or `box no emf` = evidence, `salt` or `candle` = clue. mix them, typos are ok, best match first
- **hunt sanity:** it hunted at 65%? everything that can't is gone
- **maps:** the game's own maps, floor by floor, w/ every possible breaker + cursed item spot, hiding spots, closets, keys, sinks, light switches, room names. restricted contracts too
- **where to put stuff:** the best D.O.T.S, tripod, book + crucifix spot for every room + hallway. it plays out how the ghost walks, w/ the game's own movement rules, real walls, furniture and item ranges, and shows how often each spot catches it. D.O.T.S on walls or on the floor, plus one spot that covers two rooms when there is one
- **ranges to scale:** put any item's range under ur mouse on the map
- **timers:** setup, smudge, hunt, cursed hunt, cooldown, for ur difficulty and map. click one to start it, right click to clear it. they beep, u can mute it
- **footsteps:** tap along to get the m/s, or play steps at any speed to compare. calibrate it once first
- **media money:** what each photo, video and sound pays by tier
- **random:** picks a map or items for u
- **speech:** what to say to the spirit box, ouija board, monkey paw + ghost, one line per question type. the other wordings get the same answer, so they're folded away. each type shows what the answer tells u and how much sanity it costs, and the useless ones are hidden
- **3d equipment:** store + ghost pages show the game's own model of all 22 items in every tier, drag to turn. the emf readers run a small scene: touch = 2, throw = 3, ghost event = 4, evidence = 5. real needle angles, lights, screen + beeps. nothing is copied into this repo, its read from ur install
- **my results (speech tab):** it counts every try. `first try` = use that one. shows what works for u, what keeps missing + another wording w/ the same answer, and which words get lost. it swaps in ur best wording by itself, or turn that off
- **voice practice:** turn on the mic and just talk. it runs the game's own voice recogniser (vosk) + english model from ur game folder, offline, and shows what the game would hear, which words didnt come across, and if its accepted. accepted lines get a tick and it moves to the next one. also how to say each word, w/ indonesian spelling + the usual accent mistakes. or switch to windows speech if thats what u use in game
- **collection:** every id card, badge, achievement, charm, event trophy + lobby piece in ur game version as a picture gallery, w/ how to get it (where the game says so) and whether its tied to an event. tick what u have, the app can't see ur account. filter to only what u miss, or hide events, streams + staff stuff
- **collection pictures:** loaded from ur own game files, none are in this repo. click one to see it large. trophies + lobby pieces are drawn from the game's 3d models, drag to turn them. foil cards also show their shiny layer
- **team guide:** a page for each topic (W / S), search in it, and a plan for solo to squad (A / D). what to grab each trip w/ 3 slots, solo to squad, so u walk less. also how the ghost decides things, evidence chances and a zero evidence list. plus how long ur sanity lasts on the map u picked. also [here to read](docs/guide.md)

![running from a Deogen: fast from far away, nearly stops up close](docs/try.gif)

![the player behind a counter, crouched and hidden, then the counter gets lower](docs/sight.gif)

![narrowed down to a few ghosts w/ the timers running](docs/narrow.png)

![best d.o.t.s spot in every room, green is one spot that covers two rooms](docs/placement.png)

(drawn from the level data on a test copy. w/ ur install it's on the game's own map picture)

![ouija board questions by type, w/ sanity cost and the mic check](docs/speech.png)

![team guide for solo](docs/guide.png)

## shortcuts

everything is under ur left hand on WASD. the first group works while the game has focus, so u never have to alt-tab. press `Esc` in the app for the list.

| anywhere, also in game | |
|---|---|
| `F1` / `Ctrl+F1` | hunt / cursed hunt start |
| `F2` | hunt end |
| `F3` | smudged |
| `F4` | tap a footstep |
| `Ctrl+F2` | setup start |
| `Ctrl+F3` | reset all |
| `Ctrl+Alt` + `1` `2` `3` `Q` `E` `Z` `` ` `` | evidence: found, no, clear |

the F keys also work while u hold shift to run. they dont clash w/ the game's default keys, but other programs dont get them while the app is open.

| in the app | |
|---|---|
| `1` `2` `3` `Q` `E` `Z` `` ` `` | evidence: found, no, clear |
| `Shift` + the same | evidence: no |
| `Tab` / `Shift+Tab` | next / previous tab |
| `W` `S` | pick a ghost, or change floor on the map |
| `D` or right click | rule the ghost out |
| `A` | undo, even after a reset (evidence, not timers) |
| `A` `D` on the map | what to place |
| `Shift+A` `Shift+D` on the map | tier, then d.o.t.s 3 on the floor |
| `Ctrl+A` `Ctrl+D` | previous / next map |
| `Ctrl+S` `Ctrl+W` | easier / harder difficulty |
| `Ctrl+F` | search everything |
| `X` | search ghosts: names, speed, evidence, clues. enter picks the first |
| `C` | small window on top |
| `W` `S` `F` `R` on speech | pick a line, mic on/off, hear it |
| `Esc` | close the large picture, clear the search, or show the shortcuts |
| `Ctrl +` `Ctrl -` | bigger / smaller text |

evidence order: EMF 5, Spirit Box, Ultraviolet, Ghost Orb, Writing, Freezing, D.O.T.S

## small window

stays on top of the game. play in borderless or windowed.

![small always on top window](docs/small.png)

## where the numbers come from

- evidence, difficulties, maps, marker spots, money, texts and the collection are read from ur install every time the app opens. pictures load when u scroll to them
- abilities, speeds, hunt sanity and timers are compiled into the game, so they were read once from its code (0.21.1.0) and live in `src/rules.rs` and `src/ask.rs` (question types). other version? the app warns u

after a game update:
- `phasmo.exe check "<game folder>" > check.txt` tries every map and collection picture and writes down which ones it couldn't read
- `phasmo.exe dump "<game folder>"` packs what's needed to check the numbers again into a `phasmo-dump` folder
- `phasmo.exe player "<game folder>"` packs only the player model + the points the ghost looks at + the tier 1 thermometer, about 80 mb

## run it

open the exe. windows may say it "protected your pc" cuz the exe isn't signed: click **more info**, then **run anyway**.

if it doesn't find the game, paste the folder's path in the box.

build urself: `cargo build --release`. or don't, github actions builds the exe on every push.

## say hi

when u give something away, u mostly don't find out if it worked. people tell u when it breaks. when it helps they just keep playing, which is what they should do, but from here it looks the same as nobody using it.

so if this app helped u in any way, tell me. i'm [arthic09 on steam](https://steamcommunity.com/id/arthic09) and `weeplmns` on discord. it doesn't have to be long. a "ty" makes my day.

## license

[AGPL-3.0](LICENSE). use it, change it, share it. if u share ur version or run it online for others, share its code under the same license too. only my code and drawings, not the game's stuff.

not affiliated w/ Kinetic Games. the game's data, text, maps, pictures and models are theirs, and are read from ur own copy.

sound decoding: [lewton](https://github.com/RustAudio/lewton) (MIT/Apache), vorbis headers made with libvorbis (BSD) from the settings list in [python-fsb5](https://github.com/HearthSim/python-fsb5) (MIT)
