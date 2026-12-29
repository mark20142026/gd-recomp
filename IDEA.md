# IDEA — Geometry Dash recomp (Mark, 2026-12-27, near his words)

## Why
- For his little brother, who really wants to play it. Cadence (his Rust remake, `~/cadence`) already helped him.
- Recompile the real game instead of rebuilding it: "that throws away most of the issues".
- With Cadence there were "so many piles of bugs" that he couldn't name them all, and he had to describe feel vaguely.
  This time the errors are Claude's to find and fix. He should not have to explain or list bugs.

## What
- Geometry Dash 2.2091, his own Steam copy on this Mac. Use the new version. Geode has the name mappings.
- Two versions: a Rust version on his Mac, and a WebGPU version in the browser for his brother and his other devices.
- Private site at gd.lomira.top behind a password, so he can play on different devices without a full copy of the files.
- Online too (accounts, levels, everything the game does), like Cadence.
- May read the earlier Antigravity work.

## Agreed limits (2026-12-27)
- Password checked on the server before any game file is sent; for Mark and his brother. Friends use their own copy.
- Anything public contains no game files or converted game code.
- Normal game requests only: no faked stats or likes. Passwords are typed by the players, never logged.
- Mark plays it when every main level runs start to finish and the comparisons are clean.
- **Mark's rule (2026-12-27):** Rust for everything we write (converter, runtime, window, graphics, sound, saves, online). Only the
  automatically generated game code is C / C++. Exceptions: a little assembly, and a few lines of C++ to throw and catch the game's errors.
