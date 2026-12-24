# phasmo

Offline Phasmophobia companion in Rust. Every value comes from your own installed game files, nothing is guessed.

It only reads files on disk. It never touches the running game or its memory.

## Status

Early. Right now there is only the game file reader and a `dump` tool that packs the small pieces needed to work out the ghost data.

    phasmo.exe "D:\SteamLibrary\steamapps\common\Phasmophobia"

This writes a `phasmo-dump` folder inside the game folder. It is safe to delete.

Builds run on GitHub Actions. Not affiliated with Kinetic Games.
