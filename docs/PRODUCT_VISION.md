# DroiDDS: the product

**DroiDDS is an Android app that plays 3DS games as native code.** The owner
adds a game ROM, the app recompiles the game's code for the device's own
processor, and the game is launched from the app's library.

This is the authoritative definition, confirmed by the owner on 2026-11-28.
It replaces two earlier readings: a pipeline that compiled games on a PC, and
a builder that produced a separate APK per game.

## How it is used

1. **Add a game.** Pick a ROM through Android's file picker. The app reads it
   where it is, checks what it is, and shows it in the library. The ROM is
   not copied unless it has to be.
2. **Recompile.** The app finds the game's code, turns it into ARM64 machine
   code, and keeps the result in its own storage. Progress is shown. It can be
   cancelled, and it survives the app being closed. This takes on the order
   of a minute, once per game.
3. **Play.** Press Play in the library. The game runs from the recompiled
   code. Saves are kept per game.
4. **Later.** Launching again reuses the recompiled code. An app update that
   changes the recompiler recompiles on next launch. Saves are never touched
   by either.

Everything happens on the device. No computer, no account, no network.

## What it must get right

| Area | Requirement |
| --- | --- |
| One app | One installed app, updated in place. Games are entries in its library, not apps. |
| On the device | ROM in, playable game out, with nothing done on another machine. |
| Honest progress | A stopped or failed recompile is never shown as ready. |
| Correct first | Code that cannot be recompiled falls back to the interpreter rather than being skipped. Wrong pictures are not traded for speed. |
| Saves | Kept per game, apart from recompiled code, and never deleted by a cache clear or an update. |
| Storage | Small. One copy of each ROM, one compact file of recompiled code per game, no logs piling up. |
| Speed | The goal is full speed at increased resolution on the Thor. That is a goal, not a current result. |

## What it is not

- Not a per-game APK builder. A game can perhaps be exported as its own
  home-screen app one day; that is an extra and is not being built now.
- Not a JIT emulator. Code is recompiled ahead of time, whole game at once.
- Not a way to obtain games. It runs dumps of games the owner owns.

## Reference

[Peanuts Native](https://github.com/igawa6/peanuts-native) does the same job
for Switch games: an Android app that prepares a game on the phone and runs
it natively. DroiDDS follows its shape: preparation as a resumable background
job, game code loaded as data, a library of prepared games. A 3DS game is
harder in one way, since its ARMv6 code has to be translated rather than
patched, and easier in another, since it is far smaller. Peanuts Native is
GPL-3.0-or-later, so its ideas are used and its code is not. See
[the review](research/peanuts-native-2026-11.md).

## Devices and games

The AYN Thor is the reference device. Luigi's Mansion: Dark Moon is the first
game to get right, then Xenoblade Chronicles 3D and Sonic & All-Stars Racing
Transformed. One game working says nothing about the others.
