# The anti-cheat and the launcher

ROME VI's anti-cheat on a player's PC is a program of its own, `romevi-guard.exe`. It has a license of
its own, its source is not public, and nothing of it is in this repository or linked into the launcher
or the game. This page is the launcher's side: how it gets the program, starts it and speaks with it.

The program is an ordinary one: no driver, no service, nothing that starts with Windows, no
administrator rights. It is started before an online game joins its server, and it ends when the game
closes, when the launcher closes, or when the Play is over.

## With and without it

The game starts either way; which servers take a player without it is the portal's and the server's to
say. The launcher runs without it, and says so in the start's log and, where it has a key for it, on the
server list and in Settings › About:

- in a launcher without a key for it (`GUARD_KEYS` in `src-tauri/src/core/brand.rs`), as every launcher
  built from this source is;
- in Developer mode, and for a developer's own build;
- in single player, which has no server.

No setting, argument or variable turns it off or makes the launcher claim that it runs.

## The download

A signed-in launcher asks the portal for the newest one (`GET /launcher/guard/program`); it is not among
the Downloads. It is a ZIP with two files: the program (`romevi-guard.exe`) and `romevi-guard.manifest`,
a release manifest (`src-tauri/src/net/release_manifest.rs`) that
names the program, its size and its SHA-256. It is used only when one of `GUARD_KEYS` signed that
manifest; there is no "not confirmed" for it. Each version has a folder in `anti-cheat` in the install
folder. The program is checked again before each start and can't be changed between the check and the
start. A newer version is fetched before a join, never while the program runs.

## The PC check

Servers can ask for a PC with Secure Boot and a TPM 2.0. When the anti-cheat has checked that, the launcher shows
how it ended in Settings › About, with what the player can do, and a line on the server list while something is left
to do (`src-tauri/src/online/pc_check.rs`, texts under `servers.pcCheck`). The launcher only shows it: what a server
takes is the server's and the portal's to say. A join waits for the check, with the session 12 seconds at most, and
is sent again a few times while the portal answers `guard_checking`. When the portal lets a PC in for some days all
the same, its answer to the join says until when (`guard_pass_until`).

The anti-cheat can ask the launcher to keep a mark: one short text in `anti-cheat-mark.txt` in the launcher's data
folder (`%APPDATA%\romevi`). The launcher gives it back at the next start and never makes one up. Uninstalling the
launcher removes it.

## The game

The game answers the anti-cheat on a pipe between the two (`crates/romevi-guard-api` in the server repository has
every message). The launcher makes up its name for each Play, gives it to the anti-cheat in its first line and to the game
as `ROMEVI_GUARD_PIPE`, and hears nothing of what is said there. The game runs the same without it.

## ReShade

ReShade may run beside the anti-cheat without access to the game's depth buffer. Before such a start the
launcher adds `Generic Depth` to `DisabledAddons` in `[ADDON]` of its ReShade.ini
(`src-tauri/src/mods/reshade_depth.rs`), and takes it out again before a start without the anti-cheat. A
player who switched it off in ReShade keeps it off.

## The lines

The launcher speaks with it over its standard input and output: one JSON object a line, in UTF-8. Each
side passes over lines it does not know. `src-tauri/src/play/guard.rs` is the launcher's side.

The launcher says:

| Line | When |
| --- | --- |
| `{"say": "start", "interface": 1, "package", "manifest", "continues", "mark", "pipe"}` | First: the build's folder, the build's signed manifest or null, the session to go on for after a restart or null, the kept mark when there is one, and the name of the pipe on which the game answers it |
| `{"say": "game", "root"}` | The game was started: the id of the process the launcher started |
| `{"say": "answer", "id", "status", "body"}` | The portal's answer to `ask`: its HTTP status (0: not reached) and its body in base64 |
| `{"say": "end"}` | The Play is over |

The program says:

| Line | Meaning |
| --- | --- |
| `{"say": "ready", "interface", "version"}` | First. With another `interface` than the launcher's nothing follows |
| `{"say": "ask", "id", "about", "body"}` | Send `body` (base64) to the portal as it is: `about` is `session` (`POST /launcher/guard/session`) or `report` (`POST /launcher/guard/reports`) |
| `{"say": "state", "state", "session", "checking"}` | How it is (`opening`, `ready`, `watching`, `offline`, `refused`, `outdated`), and its session's id or null. `checking` is true while the PC is being checked, and otherwise left out |
| `{"say": "pc", "level", "reason", "memory_integrity"}` | How the check of the PC ended: `attested`, `attested-virtual` or `unattested`, why not, and whether Windows' memory integrity is on (null: unknown) |
| `{"say": "mark", "mark"}` | Keep this mark instead of any earlier one |

The program has no connection of its own: the launcher sends its messages with the player's sign-in,
which the program never gets, and can't read them. A join names the session to the portal
(`guard_session`). When the program ends while the game still runs, it is started again, twice at
most. The launcher never stops it by force.
