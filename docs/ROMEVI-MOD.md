# ROME VI in a game another launcher started

ROME VI also runs as a mod in other game runtimes (romevi-server `docs/design/ROMEVI-MOD.md`). The
game is then started by another launcher, and still needs a ROME VI launcher: for the player's
account, friends and messages, the server list and joining. This page is the launcher's side.

- **An open launcher answers such a game itself.** Nothing else is started, and the launcher works
  as it always does.
- **Without one, ROME VI in the game starts `romevi.exe social --game <pid>`**: the same program
  without its window (`src-tauri/src/window/companion.rs`). It shows an icon near the clock and ends
  20 seconds after the game. It looks at no builds, installs nothing and changes nothing of them.
- In single player ROME VI changes nothing. The player's overlay is there, and its Game page says what
  runs and which other mods are in the game.

## How the game asks

One line of JSON on the pipe `\\.\pipe\romevi-launcher-<SID>`, `<SID>` being the Windows user's
(`S-1-5-21-...`), and one line back; then the connection closes. The pipe is open to that user alone;
one ROME VI program has it at a time. Not there: no ROME VI runs, so start one and ask again for up
to 60 seconds.

```json
{"op": "attach", "v": 1,
 "version": "0.2.0",
 "runtime": {"name": "VODKA 0.9.2", "known": true},
 "switches": {"mods_folder": "NAME", "only_folder": "NAME", "data_folder": "NAME"},
 "mods_folders": ["C:\\game\\mods"],
 "settings": {"file": "C:\\saves\\title\\settings.ini", "place": "title/settings.ini"},
 "carry": [{"file": "C:\\saves\\container", "place": "container"}],
 "start": {"command_line": "...", "folder": "...", "environment": {"NAME": "value"}},
 "link": null}
```

| Field | What |
| --- | --- |
| `version` | The version of ROME VI in the game: its folder in `%LOCALAPPDATA%\ROME VI\mod\versions` (or `ROMEVI_MOD_HOME`) |
| `runtime` | Its name with its version, for the player; `known`: this very release was read. The launcher has no list of runtimes and refuses none: several share a program's name and switches, so it is only ever what the game says |
| `switches` | The names of the runtime's own variables, left out where it has none: a folder it loads mods from before its own, that it loads that folder alone, and the folder of its saves |
| `mods_folders` | The folders it loads mods from in this run, whole |
| `settings` | The runtime's settings file, whole, and its place in a folder of saves (with `/`). Left out without one |
| `carry` | What else of the player's settings a server's run starts with, each `{"file", "place"}` like `settings`, a file or a folder: the game's own settings, with the answers the player gave on its setup and legal pages. Never a story. One the player does not have is left out, and the game asks them itself; more than 4 MB is not settings and is left out too |
| `start` | The whole command line, the working folder and the environment, all as they were before ROME VI set anything: what starts the game the same way again. At most 1 MiB with the rest of the line. The launcher keeps it in memory and writes it nowhere |
| `link` | The secret of the link the game already has, when it started itself again; else `null` |

Answered `{"ok": true, "value": {"pipe": "...", "secret": "..."}}`: the game's link, the two values a
game of this launcher gets as `ROMEVI_LAUNCHER_PIPE` and `ROMEVI_LAUNCHER_SECRET`; or
`{"ok": false, "error": "..."}`, with words for the player, when it cannot be.

Which process asks is what Windows says of the pipe's other end, never what the line says. One game at
a time: a second is refused while the first runs.

## On the link

The requests are those of a game this launcher started. In single player:

- `social` is answered as always. The overlay's program is `framework\nui\romevi-nui.exe` of the version
  in the game, started only when it is as that version's signed `manifest.jws` says.
- `self-check` tells what else is in the game: `loaders`, other mods and loaders by their files' names,
  and `vise`; `viper` names those of the `loaders` that are VIper's. The launcher shows them. Tell it once the link is there, and again when it changes: until
  then no server can be joined.
- `join` is refused until the player chose a server.
- `switch` is asked once a second in single player too: the way to a server begins there.

## To a server and back

The player presses Join in the overlay. What the launcher then does, in this order:

1. **Other mods.** Online ROME VI is the only mod. With others in the game the launcher asks: "Restart
   without them and join", when every one of them is a file of `mods_folders` and the runtime has
   `mods_folder` and `only_folder`. A runtime without `only_folder` always loads its own mods folder: the
   player then reads which files to move, each with its folder. A file that loads with the game itself is
   named too. VIper is left out on every runtime, wherever its file lies: step 5 switches it off, and the
   question says that it is off while the player is on the server. No file of another mod is ever changed,
   moved or removed.
   Without other mods it asks as well when the game is in single player, as the join ends the story that
   runs: "Join" when the game last said that it can join in place (`in_place`), else "Restart and join",
   with one sentence when the player can do something about it (`why`: `mission`, `starting`). It is one
   question either way, a yes counts for one join and for what was asked, and from one server to another
   nothing is asked here.
   A launcher that would end with the game (both in a Windows job that ends everything in it,
   `platform::ends_with`) refuses the join here and says what helps: nobody would start the game again.
   The framework starts it outside such a job where it can (romevi-server `selfhost/companion/job.rs`).
2. **The server**, as before any start: the ticket, the protocol, the server's key, the one window with
   everything the player is asked, its streamed assets. A refusal leaves the game where it is. A server says
   when it has something a game takes in only while it starts (`needs_start` on its lease: many archetype
   files, text in the game's fonts). For a game that was started into single player (`started_alone`) the
   window then says so, and its button is "Restart and join".
3. **In place**, when the game says it can: `switch` is answered with the server and `way: in-place`, and
   the game tells how far it got. `done`: it is on the server, in the same run. `refused`, with a reason:
   the player is back in their story, which was not touched, and reads why. `failed`, or a stage it stays at
   for two minutes: the launcher goes on by a restart, as below.
4. **By a restart**, else: `switch` is answered with `way: restart`. The game covers its screen and tells
   `covered`; then, or after 5 seconds, the launcher closes it.
5. **The same program starts again** with the same arguments, folder and variables (`start`), but for:

   | Variable | What |
   | --- | --- |
   | `ROMEVI_SERVER` and the others of a game this launcher starts | The server, and this run's own link: the game asks for no launcher |
   | `mods_folder`, `only_folder` (only when the runtime has both) | `only\` in ROME VI's home, with a copy of the player's `romevi.dll` and nothing else; and `1` |
   | `VIPER_OFF` | `1`, always: VIper's own switch, with which its file loads nothing in this start. The game still looks whether VIper's core is loaded, and does not join then. The start back to single player does not set it |
   | `data_folder` | `data\saves\<world>\` in ROME VI's home, emptied first, with a copy of the player's `settings` and `carry` |

   Other variables that start with `ROMEVI_` are left out, but for `ROMEVI_MOD_HOME`. If this start
   fails, the player's own game is started again.

**The player's own launcher** started the first run and waits for that one alone, so to it the game is
over once it restarts. VODKA's launcher locks its installation while its game or an update runs
(`.vodka-install.lock` beside the program) and lets go then. While a run started here lasts, the
launcher holds that lock (`play/install_lock.rs`): VODKA then refuses an update or a second game with
its own words. The file is only opened. Windows takes the lock back when the game or the launcher
ends, however it ends, and a lock somebody else has is never waited for longer than 20 seconds. The
time played and the Stop button of the player's launcher still end with the first run.

**The connection.** On a server `switch` also says how the game is connected: `connection`
(`connecting`, `connected` or `lost`) and, while it is lost, `seconds_left` until the game gives up.
Home, the server list and Discord go by that, by the server's lease (it ends when the server does)
and by the game's silence (10 s), never by an older word (`online/connection.rs`).

**A lost server.** A game that is not on its server any more, for good (60 s without it, a kick, a
ban), covers its screen with the reason and asks `server-lost` with that `reason`. The launcher then
does what Leave does, and the overlay says the reason once more in single player. Only the game
another launcher started is taken home so: any other is refused, and closes.

**Leave** goes the same way: `leave` with `way: restart`, the game closes, and it starts exactly as the
player's launcher started it, with its mods and saves, and with a link to this launcher
(`ROMEVI_LAUNCHER_PIPE`, `ROMEVI_LAUNCHER_SECRET`, no `ROMEVI_SERVER`).

## Discord

Only one of ROME VI's launchers on a PC speaks to Discord (`integrations/discord/floor.rs`); beside a
game it is the one that answers the game. In single player it shows nothing, as the runtime may show a
presence of its own. On a server it shows what it shows for ROME VI's own builds, by the player's same
settings: the game has no part in it. A runtime that can switch its own presence off says how in
`switches`: `"presence_off": {"name": "NAME", "value": "0"}`, which is set for a start into a server
alone.

A Join the player presses in Discord while the game is in single player goes on in the game. The answer
to `social` has `open`, a number: when it is greater than the last one the game saw on this link, the
game opens the overlay once, as if the player had pressed its key. The first answer on a link only sets
it. It grows on the player's own Join and nothing else, never for a server.

A launcher that runs as administrator answers only games that do: what is asked on this pipe makes it
start a program.

## New versions and repair

ROME VI's files for such games come from the portal: product `mod`, platform `windows`, channel
`release` or `dev`, one ZIP `romevi-mod-windows.zip` per version (`src-tauri/src/online/mod_feed.rs`).

- **The ZIP** holds one version's folder as it lies in the home (`framework\` and what else belongs to
  it) and `SHA256SUMS` at its root, from which the portal lists the files in the signed manifest. The
  manifest is `manifest.jws` in the version's folder.
- **`launcher\romevi.exe` is in it**: the launcher that runs beside the game
  is signed, updated and repaired with the rest. ROME VI in a game starts the one of the version it
  loaded, and only when it is as the manifest says; with no version it may load, that of the newest
  version whose manifest is signed and whose `romevi.exe` is as it says. Nothing unsigned may lie beside
  it, or it is not started; a repair removes what does.
- **What is taken.** Only a package whose manifest is signed with a key this launcher carries, is of
  exactly this download, channel and version, names `framework/romevi-client.dll` and
  `framework/romevi-lua.dll`, and names every file in the ZIP with its SHA-256. Anything else is refused
  before a file of it is laid; without a good manifest it is not even downloaded. A launcher without a
  key takes nothing. An older version than the installed one is never laid.
- **`mods\romevi.dll` and `mods\known.sha256`** are the first DLL of that version, the one file that
  lies in the mods folder of the player's runtime, and the SHA-256 of every first DLL ROME VI ever gave
  out, a line each. Once the game has ended the launcher looks at `romevi.dll` in each of `mods_folders`:
  a plain file whose SHA-256 is in that list and is not the new one's is swapped for the new one, whole
  (`romevi.dll.new` beside it, read back, renamed over it). The name alone says nothing: any other file
  is left alone, and so is a link. When anything fails the old one stays, which must go on working with
  newer versions.
- **When.** Always, and no setting turns it off: once each time a game asks for a launcher (at the
  game's start), and after a failure again every five minutes, five tries in all, for the channel its version
  is of. Nothing looks for a version later in the game. A download that
  still goes on when the game ends is brought to its end: the program beside the game stays for it, at most an
  hour. A version made on
  this PC (channel `local`) follows none. The new version is made aside, put among the others whole, and
  used at the game's next start, one this launcher makes for a server included. Which version that is
  is one rule in two places: `src-tauri/tests/next-version.json` is romevi-server's
  `crates/romevi-mod/tests/next-version.json`, and a change goes into both. The Game page of the
  overlay says so. The two newest versions stay.
- **Repair.** Changed or missing files of the newest version are put back in place from the portal's
  package, in a folder the game may be running from too; files that are right are not touched.
  **`romevi.exe social --repair`** does this and nothing else, without a window: exit code 0 when the home
  is right, 1 when it could not be (why is on the error output). ROME VI in a game starts it when it finds
  no version it may load; that game goes on without ROME VI.

`src-tauri/tests/companion.rs` goes the whole way with a stand-in game, overlay, portal and server.

## Without an updater: the build for a package

A site that brings new versions itself gets a package of ROME VI with everything in it (romevi-server
`docs/design/ROMEVI-MOD.md`, "The build for Vice Mods"). Its `romevi.exe` is this launcher without the cargo
feature `updater`:

```sh
ROMEVI_PACKAGED=1 pnpm tauri build --no-bundle -- --no-default-features
```

- **It is only the program beside a game.** It has no window and no command line; opened by itself it says
  so. `ROMEVI_PACKAGED=1` leaves the window's page out of it.
- **What is not compiled in:** `selfupdate`, `online/mod_feed.rs` (new versions, repair, `social --repair`,
  the first DLL renewed), and every action but those the overlay may ask (`api/actions/beside.rs`), and with
  them the builds, the tools and the anti-cheat program's download.
- **Where the version lies:** in the folder above its own (`<version>\launcher\romevi.exe`). `--list <SHA-256>`
  names the packed `SHA256SUMS`; the overlay's program starts only when it is as that list says
  (`online/mod_packed.rs`).
- **Starts:** `mods_folder` is `<version>\mods`, which holds `romevi.dll` alone, with no copy made. It is also set on
  the way back to single player when ROME VI is in none of the runtime's own `mods_folders`: another loader
  brought it then, and a start by this launcher does not go through that loader.
- **A server on a newer protocol:** the player reads that the update comes from Vice Mods.
