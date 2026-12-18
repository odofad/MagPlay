# MagPlay Design Philosophy

MagPlay is built around a few hard principles. Everything else follows from them. They follow Magvault's (`docs/design-philosophy.md` in `odofad/magvault`), narrowed to a player.

## 1. It is a player, not an editor
MagPlay shows one clip, exactly. It never changes, renames or writes the media it plays. No library, no playlists, no in and out points, no exports. The host program can build those.

## 2. The host decides
The program that starts MagPlay decides what to play and when. MagPlay knows nothing about mags, projects or clips. It reports what the person is looking at and the keys it does not use, and leaves the meaning to the host.

## 3. Exact frames, at the exact rate
The frame shown is the frame named. Frame N is found by its presentation time, never by counting. The clip plays at its own rate, kept as a rational number (`30000/1001`), with no conversion and no dropped or repeated frames when the machine keeps up. A logger should never wonder which frame they are on.

## 4. Every channel, never downmixed
Every audio channel of every stream is listed and can be heard on its own. This is Magvault's proxy rule carried through to playback: channels are never collapsed on the way in. Mixing is only what the person or the host chose to hear.

## 5. The protocol is a contract
Other programs depend on `magplay/1`. Within it, things are only added. Nothing is removed and nothing changes meaning. A change that breaks that is `magplay/2`, and that is the owner's decision. Error codes, exit codes and log lines are part of the contract too.

## 6. Keyboard-driven, keys shared with the host
MagPlay's own keys are few. The host can turn any of them off. A key MagPlay does not use goes back to the host, so a logger can work from either window. Every key does what a protocol command does (`docs/key-command-parity.md`).

## 7. Light by default
A 320p proxy plays on one CPU core with room to spare. The GPU draws the picture and converts its colours. MagPlay runs on the same modest machines as Magvault's clients.

## 8. Everything is plain text
The protocol is JSON Lines: one object per line, readable by a person. The log is plain lines, on standard error and in daily files, in Magvault's format. MagPlay's only state (where its window was) is a small plain-text file with a version line. You can read all of it with `cat`.

## 9. Fail soft, never hang
A file that will not open is an `error` event, and MagPlay waits for the next `open`. A broken frame is skipped, logged and counted. If the host dies (standard input closes), MagPlay goes too. The host is never left waiting without an answer.

## 10. Milestone by milestone, always usable
Each milestone (PLAN §7) leaves a player that builds, passes its tests and does what that milestone promises. Nothing is half-built and left broken. Tests on real hardware are part of the process, not an afterthought.

## 11. Ubuntu only
The target is Ubuntu 26.04 LTS, as for the whole Magvault suite, and nothing else: no Mac build, no Windows build. The parts chosen happen to run elsewhere, and the code keeps the cheap habits that leave that door open (coding rulebook §24), but no work goes into other platforms.

That is the philosophy: a small, exact, keyboard-driven player that another program drives, that plays every frame and every channel as recorded, and that never touches the media.
