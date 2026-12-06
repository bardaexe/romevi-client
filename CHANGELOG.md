# Changelog

The release notes for each tag are taken from the section for that version.

## Unreleased

### New
- **Progress for long jobs:** Install, Update, the build and the shader warm-up show how far they are, as a thin bar and a count ("Building · 120 of 340", "Downloading · 42%"), read from git's, Cargo's and the warm-up's own output. When a tool gives no total the bar keeps moving with the count alone. The parsers are adapted from XSEmu (zortos293/XSEmu v0.5.3, GPL-3.0-or-later), launcher/src/core/ProgressParsers.cpp.
- **larp (CNF) starts the way its own launch script starts it:** a launch profile chosen by the program's name (`larp.exe`) clears every `LARP_` variable but its own, keeps its cache and data in the launcher's folders so they outlive updates, and passes the console, frame rate, a lower stream budget and Skip intro videos, which its Graphics tab offers. The first run says it holds the game at its menu while it makes about 58,000 pipelines; a new version empties only the caches it cannot reuse. Versions known broken are refused with Update offered. When the source build makes no compiled replacement shaders, they are taken from the author's own ready-made package: downloaded from the third party that hosts it (never from VILauncher), checked against its SHA-256, and only its `shader-replace` folder unpacked; the Play log says what is downloaded and from where. Adapted from XSEmu's larp runner (zortos293/XSEmu v0.5.3).
- **Laptops start the game on their fast graphics chip (#381, #384, #386):** on a PC with more than one graphics chip, Play sets Windows' graphics choice for the build's program to High performance, unless you chose one yourself.

### Fixed
- **No replacement shaders (#375, #376, #381, #382, #383, #385, #386, #388, #389):** what a build script writes into the source's own `target` folder (CNF's compiled replacement shaders) is now put where the program looks for it. A build that still has none takes them from the author's package (above); if that download or its checksum fails, Play stops with a plain explanation of what is missing.
- **Shader code that does not compile (#377):** the error says it is the project's own `.hlsl` code, which the launcher cannot change.
- **"Warm-up failed: …." no longer ends with two full stops.**
- **Install any version:** the Changes tab lists a project's recent commits (named by their tags), or for a project installed from its release, its releases with a download for this PC. Install this version builds or installs the one you pick; for a build, the one you had is kept as the previous build, so Restore previous build swaps back. Adapted from XSEmu (zortos293/XSEmu v0.5.3, GPL-3.0-or-later).
- **Graphics features a build needs:** for builds known to need mesh shaders or Direct3D 12 GPU upload heaps (SandBar, VIctory-LITE, Foxhound), the launcher asks Direct3D 12 what your card offers and says in plain words what is missing before you install or play, such as *Needs Windows 11 24H2 and Resizable BAR*. It shows on the project's Overview and as the warning by its name in the list. Adapted from XSEmu (zortos293/XSEmu v0.5.3, GPL-3.0-or-later), HardwareInfo.cpp and Runner.cpp.
- **In-game bar (Windows):** a thin bar at the top of the game's screen while it plays, with the build, the time played, *Show launcher* and *Stop* (which closes the game the same polite way as the launcher's Stop). It shows only while the game is in front, never takes the keyboard from it, and Ctrl+Shift+H hides or shows it. Off by default: turn it on in Settings › Shaders and launch. Adapted from XSEmu (zortos293/XSEmu v0.5.3, GPL-3.0-or-later), FloatingBar.cpp and NativeWindow.cpp.
- **Import saves from an Xbox save folder:** the Saves dialog's *Import* menu has *Xbox save folder…*. Choose a copy of an Xbox connected-storage folder you already have on this PC, and the launcher lists its slots (name, time, size) to copy into this build's save. It only reads the folder you chose: nothing is downloaded or decrypted, and a slot whose files are only in the cloud is listed as skipped. Adapted from XSEmu (zortos293/XSEmu v0.5.3, GPL-3.0-or-later), `SaveWgs.cpp` and `SaveImport.cpp`.
- **Save backups:** before an import or a restore replaces a build's save, the launcher keeps a checked copy of it, named by its time. The import's notification has *Restore*, and *Import → Backups* lists every backup to put back. Adapted from XSEmu (zortos293/XSEmu v0.5.3, GPL-3.0-or-later), `SaveTransfer.cpp`.

## 2.2.1

Hello, this is v2.2.1. The Mods page now lists the mods of the GTA VI mod catalog, projects taken down on GitHub can install from a mirror their listing names, and it fixes the problems behind the reports you sent since 2.2.0: release installs (AnyXboxSeries, scarlett-layer, FurrVI), PercyScarlett's build and Visual Studio Installer errors in Fix and verify.

### New
- **More mods (#355):** the Mods page also reads the GTA VI mod catalog's feed. It shows verified mods for PC graded A to D, with their grade (how checkable a mod is, not whether it is safe), a cover picture when the catalog has one and the author's GitHub picture. Ports, launchers, guides and anything already on the Builds page are left out. The list is kept for use offline and refreshed at most once an hour.
- **Mirrors for taken-down projects (#354):** when the project list gives a project a mirror on another git host, Install, Update and the repository button use it, and the sidebar row says *Mirror*. VILauncher does not host these copies; installing one is your choice. An installed copy keeps GitHub as its origin, so it goes back to GitHub if the mirror is dropped.

### Fixed
- **A release with programs not named like the project (#349, #351):** AnyXboxSeries' release has `wsx_bootstrap.exe` and `wsx_graphics_probe.exe`, and Install refused to guess. The launcher now reads (never runs) the release's own `.cmd` or `.bat` start script to find the program it starts, and DLLs no longer count as programs. Failing that, it takes the one program that shares a word with the project's name.
- **Projects with only pre-releases (#350):** scarlett-layer publishes pre-releases only, and the launcher said it had no release. It now installs the newest pre-release when there is no full one.
- **An out-of-date Cargo.lock (#352):** PercyScarlett 1.0.1 ships a Cargo.lock for 0.9.0, so the locked build refused to start. When Cargo refuses for that reason, the launcher builds once more without the lock check and says so in the log.
- **GitHub's request limit (#346):** without a login GitHub's API answers 60 requests an hour per network, and when they ran out Install from a release failed (FurrVI). The launcher now reads the release from github.com's own pages meanwhile, checks each download against GitHub's SHA-256, and keeps answers for ten minutes.
- **Visual Studio Installer errors (#342):** when the installer stopped (code 5007, "blocked: this PC does not meet a requirement"), Fix and verify only said winget was missing. It now says what the installer's code means and what to do (for 5007: restart Windows, then Modify in the Visual Studio Installer). It picks the Windows SDK from what Visual Studio reports rather than its folder name, and uses an SDK already installed when Visual Studio chose one without its libraries.
- **The Agility SDK fix again and again (#344):** when the Agility SDK files were in place and checked but the driver refused shader model 6.6 heaps ("root signature refused"), the launcher kept copying the same files. It now says the driver or Windows refused the feature and opens the driver page.
- **Problem reports name the system** (Windows, macOS or Linux), so a build error from the wrong system is clear at once (#345).

## 2.2.0

Hello, this is v2.2.0. Install and Update now take turns in a queue, the launcher can start your last game when it opens, it speaks Turkish and Persian, and it fixes the problems behind the reports you sent since 2.1.1: FurrVI and other programs that need administrator rights, Vesper, full drives, broken Rust installs, missing build tools and the crash advice after a game stops. Developer mode is new for people who build or test projects.

### New
- **A project's own launcher:** some projects ship their own app beside the game program, with their performance overlay, a cutscene skip or more graphics settings (Vesper's VesperLauncher, XSEmu's XSEmuLauncher). The project's ••• menu now offers *Open VesperLauncher*. When it is not on this PC yet, *Get and open* downloads it from the project's latest release, checks it against GitHub's checksum and puts it beside the game program, where it expects to be.
- **A queue for installs and updates (#334):** pressing Install or Update while another project builds no longer starts a second build beside it. The project waits in the queue on the card in the corner, marked *Queued* on its page; move it up or down, or take it out, from there. Update all and Install selected join the same queue. A project that downloads a ready-made program, with nothing to build, still starts right away.
- **Play when the launcher opens (#313):** a new switch under *Settings → Shaders and launch*, off by default. With it on, opening the launcher starts the game you played last (or the only one installed) after a five-second countdown in a notification, with Cancel. It does nothing when the launcher restarts after updating itself, or when it was started for something else.
- **Turkish:** the window now speaks Türkçe, chosen from the system language or under *Settings → Appearance → Language*. Any `tr` system language uses it (#279). The translation is machine-written; corrections from Turkish players are welcome.
- **Persian:** the window now speaks فارسی, chosen from the system language or under *Settings → Appearance → Language*. Any `fa` system language uses it; the window reads right to left while the sidebar and window controls keep their places, numbers and dates use Latin digits and the Gregorian calendar, and the launcher's own messages are translated too. The translation is machine-written; corrections from Persian players are welcome.
- **Developer mode:** *Settings → AI agents* becomes *Settings → Developer*, behind a warning and off by default. It has a log for every job and verbose builds with backtraces, *Run in console* (starts a build as Play does and writes its output live to `logs/devrun`), a runtime check for each system, an agent kit in `<workspace>/agent` (the agent tool, an MCP server, a CLI shim and a guide), `VILauncher cli <command>`, an agent runner in the window for Claude Code, Codex and Gemini CLI where every step that changes something waits for Approve or Deny, a test harness with boot, smoke and soak scenarios, and installs of recommended developer tools. A strip names each chosen folder on a disconnected drive, and jobs refuse to start until it is back.

### Fixed
- **Two builds at once ended in build errors (#334):** builds side by side share Rust's toolchain folder, which rustup does not lock. VIctory forks pin the same Rust version, so when it was new, both builds had rustup install it into the same folder at the same time, and one could find it half-installed and repair it (uninstall, install again) under the other build's compiler. Two release builds at once also need twice the memory. Builds now take turns: a build that would start while another compiles waits, saying *Waiting for the other build to finish*; downloads still run side by side.
- **FurrVI: Play failed with "requires elevation (os error 740)"** (#316, #317, #331, #333): the program FurrVI's release installs asks for administrator rights, which a plain start cannot give. Play now starts it through Windows' administrator prompt, in its own folder, and still records the session's playtime and exit code; its output is not shown in the log. Answering No says so instead of failing with an error code. A project's own launcher that asks for administrator rights goes the same way, and a No there is now reported too instead of nothing happening.
- **Install or Update failed with "git.exe ended with exit code: 128"** (#323): with the launcher's folder on a drive that records no file owner (exFAT or FAT32, as on many USB drives, or some network shares), or made by another Windows account, git refused to work in it ("detected dubious ownership"). The launcher's git commands now trust the launcher's own folders.
- **A drive that drops out froze the window:** with the install folder on an external drive that stopped answering mid-build, the window went "Not Responding" until Windows gave up on the drive, and the build ended in pages of Cargo errors. The window now asks the launcher off its own thread, so it stays usable, and the build (or an Install that cannot make its folders) says the drive stopped responding or was disconnected, and what to do.
- **Uninstall took minutes:** a build's folder holds tens of thousands of files, and each was visited twice while the window waited. Uninstall now moves the project's folders aside at once and deletes them in the background (anything left when the launcher closes is deleted at its next start), and a delete only clears read-only flags when a plain delete is refused.
- **C++ build tools not found (#303):** the launcher said they were missing without saying what, and Install missing tools did nothing when Visual Studio was already there. It now names the missing part (the x64 compiler and linker, their C runtime libraries, or a Windows SDK), finds a Windows SDK installed on another drive and preview Visual Studio installs, and asks Visual Studio 2026 for the SDK it offers.
- **VIctory-NVIDIA stopping some seconds into play on Series X with DLSS on:** this release keeps the game's memory in an address range that can fill up while playing, and Series X with DLSS upscaling asks the most of it. The problem report named it only when the reservation itself was refused; when the commit failed instead (the game stopping on 0xe06d7363) it blamed the launch switches. It now names both, and says what avoids it until a release fixes it: Console profile set to Series S, DLSS off in the F1 menu, or Restore previous build.
- **Crash advice after a game stopped:** the advice read only the game's last 400 lines while the session's telemetry read all of it, so a ReVIctory player whose RAM and page file ran short early was offered only the graphics-memory fix (#328). It now reads the problems named anywhere in the session, and the commit-memory fix wins when Windows ran short. An unhandled exception that follows running out of memory or a lost graphics device no longer says to clear the launch switches (#329), nor does one with the switches of the project's own play script, which says to send the report to the project instead. Leonida Continued's breakpoint stops (0x80000003) are now named too (#318, #332).
- **Vesper with an incomplete game copy (#327):** when the title's own DLLs (XboxBvhBuilder.dll, Bink2Scarlett.dll and others) are not next to its program, Vesper stops at once. The problem report now says the game copy is incomplete, names the missing files, and says to copy every file of the game package into the game folder.
- **Taken-down projects:** an installed build of a project whose repository was taken down disappeared from the launcher, and *Show taken-down projects* showed nothing. The list left out every project whose repository GitHub no longer serves, and every taken-down one is among them. They now stay in the list marked Down: an installed copy keeps playing (it just can't be updated), and the switch lists the others.
- **A full drive was called a damaged Rust (#310):** when rustup could not unpack the Rust version a project pins because the disk was full ("not enough space on the disk", os error 112, or "No space left on device"), Install said Rust's toolchain was damaged and suggested reinstalling it. It now says the drive with Rust's folder is full, names the folder and how much space is left there, and asks for at least 5 GB. A build that fills the drive says so too.
- **A pinned Rust version without its cargo (#321):** VIctory-Neo pins Rust 1.98.1, and an install of it that was cut short left it without cargo ("the 'cargo.exe' binary … is not applicable to the '1.98.1-…' toolchain"), so Install stopped. The launcher now checks cargo as well as rustc before building, removes and reinstalls that toolchain, and goes on. If that fails, it names the commands for that toolchain rather than for `stable`.
- **dbghelp.lib not found (#311):** a build that failed with LNK1181 for `dbghelp.lib` (Vesper's serde build script) got no explanation, because only `kernel32.lib` was recognised. Every Windows SDK library Rust links is now recognised, the message says the SDK is missing or incomplete, and Fix and verify counts an SDK without `dbghelp.lib` as missing, so it adds the SDK in the Visual Studio Installer.
- **A game program the build cannot open (#320):** Vesper stopped at once with "reading …game_scarlett_master.exe" and exit code 1. When the game's program is in the game folder but cannot be opened, Play now stops before starting and says so (a game installed by the Xbox app or the Microsoft Store keeps its files closed to other programs). When a build reports it cannot find the game's program, Fix and verify lists it and searches the drives for the game folder.
- **Vesper with the wrong Agility SDK** (#269, #275, #281, #284, #289, #294): the Agility fix always installed 1.620.2, but D3D12 loads only the exact version a program asks for, and Vesper asks for 1.614. The launcher now reads the version from the program itself and installs Microsoft's matching package, checked against its known hashes. Play also checks the game files for programs started with VIctory's `run` command, which it skipped before (#285, #292, #293).
- **Taken-down repositories** (#254, #282): a clone or update of a repository GitHub blocked for a DMCA notice ended in a raw exit code. It now says the repository was taken down; the project is marked Down and an installed copy stays playable.
- **Release installs:** a release ZIP with many programs picks the game's own one, leaving out tests, updaters and setups (#287). When a project's source needs files only its release has and the release can't be found, the launcher says why instead of running a build that can only fail (#262, #286, #291).
- **Build tools:** the C++ tools count as installed only with their C runtime libraries, and the repair adds them and a Windows SDK in the Visual Studio Installer (#268). MinGW `gcc` and `dlltool` failures get a clear message (#277). VIctory projects are refused before building on Linux and macOS, where they cannot run (#255, #263). Freeing disk space in Fix and verify skips locked caches and those of running games (#256).
- **Linux AppImage on older and newer systems:** the AppImage is built on Ubuntu 22.04, so it starts on systems with an older glibc, and it bundles WebKitGTK again with its helper processes pointed at the bundled copy, which ends the white window on Arch, CachyOS and Fedora without needing WebKitGTK installed.

## 2.1.1

Hello, this is v2.1.1. It fixes the problems behind the 100+ reports you sent in the last day, and the launcher's own updates on Windows.

### Fixed
- **Launcher updates on Windows:** since 2.0.0 the launcher grew past the 64 MB its updater accepted, so no Windows launcher could update itself. The pictures are now WebP (the launcher is about 52 MB again, so older launchers can update to this one), the updater accepts larger downloads, and a release check keeps it under the old limit. The current version now shows next to the Updates heading.
- **Projects the launcher cannot build install from their release.** FurrVI is a Tauri app whose bundle takes files that only come with its maker's setup, so Install failed in its build script. When a project has no Rust source, or is a Tauri app missing what `tauri build` makes, or its build fails that way, Install now takes the download for this PC from the repo's latest GitHub release: a ZIP or program is unpacked as an imported build is, and a Windows setup (NSIS, Inno Setup or MSI) runs quietly into the project's folder. The build's details say *Installed from: GitHub release*, Update follows new releases, and Uninstall runs the setup's own uninstaller.
- **Projects that ship their program in the repo install too** (RAZDA4A-XEN): with no Rust source and no release, Install uses a program for this PC from the repo's own files, named like the project, leaving out runtimes' installers and uninstallers.
- **Builds that quit at once with exit code 2** (AnyXboxX, Leonida Continued, vesper): their program has another name than VIctory's, so it was started with no arguments. The launcher now reads the build's own options and starts it the way it expects.
- **Builds that stopped at once on Series S with the Fast or Balanced preset** (victory-amd and other VIctory forks, #237): those presets set the output to your screen's size, and the game crashed setting up its display with it on Series S. On Series S the launcher now leaves the game its own output size, and the presets no longer set one.
- **miranda:** the DLSS preset "auto" is sent as `default`, which it accepts.
- **A VILauncher folder inside the game folder:** the build's cache now goes outside it, so the build no longer refuses to start. Native play also finds NVIDIA's files downloaded by the launcher.
- **Benchmark with native play** reported the wrong DLSS, frame generation and console profile: it now reads them from the start options and the F1 menu.
- **Rust:** a missing or damaged toolchain (`missing manifest`, `no default is configured`) is repaired before the build and by Fix and verify; a project's pinned Rust version is followed through rustup; a MinGW Rust builds with Visual C++ instead of failing on `-lgcc`; a `.cargo` folder Windows won't let Cargo write falls back to the launcher's own.
- **Linux** no longer says it installs Rust with winget, and uses the system's rustup when there is one.
- **Smart App Control** blocking a build (os error 4551) is explained, with what you can do.
- **Downloads** from GitHub or Codeberg retry after a server or network error before giving up.
- **Updating a project** no longer stops when one of its files can't be read for the patch of your changes.
- **Fix and verify** says which game files are missing, and keeps looking past a folder that has only some of them.

### Changed
- **Your PC, in one panel:** a plain verdict ("Your PC can run this", "…but slowly") from the author's report and other players' numbers, with the frame rate on cards like yours, then your hardware at a glance. The rest is under *Details*.
- **Very light memory saver keeps title buffers off 8 GB cards:** it now also sets `VICTORY_CARD_WINDOWS_MB=0`, so VIctory-based builds keep about 630 MB more free on an 8 GB card. A value of your own still wins.

### New
- **German**, thanks to neocromicon.
- **Add a build takes download links.** Paste a public link to a ZIP, a program or a setup (a direct link, a GitHub release or its asset, a repo's archive ZIP, Google Drive, Dropbox, a folder listing, or a download manifest such as `index.json`) and the launcher looks at it first: it shows the file, its size, and for several files which one fits your graphics card and why (NVIDIA DLSS files inside it, its crates, its notes, its name), without downloading them. *Download and add* downloads it with progress, checks its SHA-256 when the link gives one, and installs it: a program is ready to play, source is built. Update asks the link again for a newer version, and Details says where it was installed from (*Installed from: files.example.com download*). Links in All projects that point to a download install the same way. Links to this PC or a private network, MEGA, and 7-Zip or RAR files are refused with a reason.

## 2.1.0

Hello, this is v2.1.0 of the launcher. It's mostly a redesign of the redesign: while merging, some conflicts broke things and removed parts of the demo released last night, so I went back and fixed them.

### New
- **Settings, Rockstar style:** the sidebar unfolds into the list of settings sections (General, Appearance, Library background, Game and tools, Graphics, Shaders and launch, Controllers, Mods, Network, Storage, AI agents, About), and each section is a flat list of rows with its control on the right.
- **Mods tab:** lists the mods in the community catalog, [ViL-mods](https://github.com/dazacode/ViL-mods), with the builds that load each one and a link to its author's page. It keeps the last list for when you are offline. The catalog is empty for now; *Made a mod? Add it to the catalog* explains how to add one.
- **Launcher updates in their own window:** *Update* now opens a small window with the VILauncher logo, the download's progress in MB, then installs and restarts. *Not now* brings the launcher back while the download goes on.
- **The game's splash:** when Play starts a game, its own splash picture covers the screen until the game's window is up (Windows). A click lets it go at once.
- **Join the community:** the orb in the bottom-right corner of the library opens the Fluxer server.

### Changed
- **What's new** for a build update reads as one line per change, the first few shown and *Show all* for the rest; the library's main button does the updating.
- **Session reports** leave out what the build did not measure, put the trouble counters on one line when none went off, and explain an unrecorded build on hover.
- The folded library panel lines its icons up on one grid, and the top menu marks the current page by brightness alone.
- While a check runs, the main button says *Checking* instead of the whole stage.

### Fixed
- **"Download limit" when updating the launcher:** the update check no longer uses GitHub's API, which allows 60 requests an hour per network (shared by everyone on it). It reads `latest.json` from the release instead, and the launcher's other GitHub requests ask only for what changed. If GitHub still limits your network, the launcher says when to try again and offers the releases page. Players on 2.0.2 or older who hit the limit can download this version from the [releases page](https://github.com/dazacode/vilauncher/releases).
- **Updating on a Mac:** the launcher's own update copied the new app over the running one, so it failed and could remove the app. It now unpacks beside the app and swaps them, asking for an administrator's password when the folder needs it. **Mac players on 2.0.x: download the `.dmg` from the releases page for this update** instead of using *Update*.
- **Linux learns about new versions:** the update check now runs on Linux too, and *Update* opens the new release's page to download the AppImage or `.deb`.
- The release's `latest.json` lists every download (installer, `.exe`, `.dmg`, the macOS app, AppImage and `.deb`) with its size and SHA-256.

## 2.0.2

### Fixed
- **Projects from the list on Codeberg and other sites:** a project the list keeps outside GitHub (such as Whiplash, on Codeberg) was downloaded from a GitHub address that does not exist, and its install failed with `repository ... not found`. It now downloads from its own site, and Whiplash builds the NVIDIA or AMD version for this PC's card.

## 2.0.1

### Fixed
- **Repo links from any Git site:** *Add a build* now takes a page of a repo's website, not only its clone link: Codeberg, Gitea and Forgejo (`/src/branch/<branch>/...`), GitLab (`/-/tree/...`), GitHub and GitHub Enterprise (`/tree/...`), Bitbucket and SourceHut. The branch in the link is used, and a link to one folder of a repo builds that folder alone. A repo with one version per graphics card maker (such as `Whiplash-NVIDIA` and `Whiplash-AMD` side by side) builds the one for this PC's card.

## 2.0.0

VILauncher 2 puts the library over GTA VI's art, with themes of your own and a foldable library. It adds the community benchmark (session reports, *Share this session…* and *Players with a card like yours*), a trust notice before a project's first install, the *Changes* tab and *What's new?* for updates, save protection, an HTTP proxy, favourites and watched projects, actions on several projects at once, PS4 and PS5 controllers as Xbox pads, and Polish, Hungarian and Brazilian Portuguese. Problem reports and saved logs now keep your folders and names private, and a preset name you typed stays out of session records.

### New
- **A new look:** the library shows the selected build over official GTA VI artwork and screenshots from Rockstar Games, with its one main button, its status and its details right under it. *Settings → Appearance* picks the library background (or shuffles one at each launch) and makes up to three looks of your own (base, accent, background, glass and roundness), shared with a code. The library panel folds to its icons, *Mods* has a page of its own, and *Disk space* lists what each project takes, largest first, with what can be freed. The README is also in Traditional and Simplified Chinese.
- **Polish:** the window now speaks Polski, chosen from the system language or under *Settings → Appearance → Language*. Any `pl` system language uses it (#81, requested by @Matartos).
- **Build telemetry for the community benchmark:** while a game plays, the launcher reads the build's own output for a few numbers: seconds to the first frame, pipelines made and loaded from the cache, pipeline-library rejections, pipelines refused for memory (`0x8007000E`), memory-guard put-offs, device losses and frame-rate dips, plus the time spent preparing shaders before Play, the known problems the output named, the fixes applied before it, the Agility SDK version beside the program and how many switches the launcher set. Only counts and fixed ids are kept, never a line, path or name, and nothing is sent anywhere by this.
- **Measured sessions kept:** each Play now leaves a structured record (frame rate after the warm-up with its lows, bands and measured reading interval, length, how it ended, the build, the PC and the launch configuration). The last 20 per project are kept with the launcher's settings, never with the saves. One Play counts as one session across the F1 menu's restarts. The session summary in the log reads as before. A ZIP imported from now on is identified by its SHA-256.
- **Peak memory of a session:** the game's peak RAM is now measured (Windows: its peak working set; Linux: its peak resident set), and on Windows its video memory is sampled about every 2 seconds from the GPU process memory counters (approximate), with whether it reached about the card's limit. Not measured on a Mac, where the game runs inside a runner.
- **Session reports** (*Activity* tab): each recent Play has its own report on this PC: frame rate with its lows and bands, length and how it ended, peak memory, what the build reported (time to first frame, shader prep, pipeline cache hit rate, refused pipelines, memory-guard warnings, driver resets, dips) and the known problems and fixes. When the build changed, *This build vs your last one* puts the two side by side. Nothing leaves the PC.
- **Share this session…** (community benchmark): a report can be shared as a public GitHub issue in [dazacode/vilauncher-bench](https://github.com/dazacode/vilauncher-bench). The dialog shows the exact payload and what is in it, says the issue is public and tied to your GitHub account, and can save your last job log (names, folders, addresses and serial-like values removed) to drag into the issue. The launcher only opens GitHub's form; you press Submit. When a session ends it can ask once; *Settings → Privacy → Never ask to share sessions* turns that off.
- **Players with a card like yours** (*Overview*, next to *Your PC*): what players with the same graphics card class (or, while there are too few, its speed tier) measured on this project with the settings you last played: median frame rate and its middle half, 1 % low of readings, crashes per hour, memory, time to first frame, pipeline cache hit rate, and the commits it covers, with *Enough data*, *Early data* or *Not enough data yet*. Other cards are one click away, and builds are compared side by side once two have data. Imported builds match by commit or ZIP fingerprint. The tracker's numbers stay as they are, and nothing is sorted by these. Read from the benchmark's public page at most every 6 hours.
- **PS4 and PS5 controllers as Xbox pads** (*Settings → Mods & controls*, Windows, off by default): DualShock 4, DualSense and DualSense Edge, over USB or Bluetooth, play as Xbox pads in every project, with analog sticks and triggers and rumble, and no Steam Input or DS4Windows. At each Play the launcher puts its own `xinput1_4.dll` beside a 64-bit program it installed; a project's own `xinput1_4.dll` is never replaced, and turning the setting off or removing a project takes the launcher's copy away (#105, thanks @donpolloasd).
- **HTTP proxy** (*Settings → Network*): for places where GitHub is hard to reach, a local HTTP proxy such as `http://127.0.0.1:7890` is used for the project list, Git downloads, Rust packages, release notes and the launcher's own updates, from the next start. It takes no user name or password, and a proxy is left out of problem reports and saved logs (#77, thanks @ySKELLETONX).
- **Several projects at once:** Ctrl+click (Cmd+click on a Mac) projects in the sidebar, or *Select* in their right-click menu, and the bar under the list installs, updates, warms up or uninstalls them; a right click on one of them offers the same, plus favourites and watched for all. *Update all* shows over the list when more than one installed project has an update. Each action first lists the projects, with Back and Confirm, and any can be taken off the list; installing projects never installed asks whether you trust their authors. They run one after another; one that fails or cannot be done is noted, its log kept, and the others go on (#89, thanks @ySKELLETONX).
- **Favourites and watched projects:** right-click a project in the sidebar for its menu (the same as *...* on its page, plus Update), with *Add to favourites* and *Watch*. Favourites and watched projects get their own groups at the top of the list, and are kept with the launcher's settings (#90, thanks @ySKELLETONX).
- **Brazilian Portuguese and Hungarian:** the window now speaks Português (Brasil) and Magyar, chosen from the system language or under *Settings → Appearance → Language*. Any `pt` system language uses Brazilian Portuguese (#91, thanks @ySKELLETONX; #93, thanks @akosd127).
- **Mods for VIctory-NVIDIA** (*Settings → Mods & controls*, Windows): VIctory-NVIDIA v2026.11.29.01 loads every DLL in `%LOCALAPPDATA%ictorymods` at each start (its PR #1892). The launcher lists them, adds a DLL, turns one off (renamed to `.dll.off`, which the game skips) or on again, removes one, and opens the folder. It never downloads or runs a mod itself, and never overwrites one. Screenshot mode hides the folder's path.
- **Memory saver on VIctory-NVIDIA:** most of its switches are KLBF Lab's, which this build does not read. On a `victory play` start it now also sends the ones the build does read for the same need, from its docs/windows-memory.md: two pipeline workers (Light and up), and a smaller VRAM reserve for later render targets, given back once they settle (Very light). A value of your own always wins.
- **Short of Windows memory, told apart:** when the game's memory guard reports the commit limit (RAM and page file) and the driver refuses pipelines with `0x8007000E`, Fix and verify says the PC is short, not the card, and how to let Windows manage the page file. Its fix turns on Series S and the memory saver, and leaves the render scale and output alone. For VIctory-NVIDIA on 16 GB of RAM, two pipeline workers is offered as a possible setting when a start does not already send it.
- **Start-up reservation crash of VIctory-NVIDIA v2026.11.29.01 named:** `XMemVirtualAlloc refused … (os error 8)` followed by a stop is a problem of that release on some PCs, not of RAM or switches. The launcher says so and points to *Restore previous build*.
- **Changes tab:** each project has a *Changes* tab with the installed commit, the available update and the previous build, links to compare them and to the releases on GitHub, and *Restore previous build* (#86, thanks @Matartos).
- **Save protection** (*Settings → Storage*, off by default): when on, the launcher makes a verified checkpoint of the active save before an update or a rollback, and stops before changing the build if the backup fails (#85, thanks @Matartos).
- **What's new in an update:** under a project's update notice, an expandable *What's new?* lists the commits between your build and the update, tells repository maintenance apart from other changes, hides merge commits unless you ask, and links to the exact comparison on GitHub. Read only from GitHub's public API, and hidden in screenshot mode (#102, #103, thanks @neocromicon).
- **Do you trust this project?** Before a project's first install, the launcher says where its code comes from (with a link to read it), that VILauncher does not review or vouch for any project, that an author can change the code with any update, and never to run a "fix" program or ZIP posted in comments. Install starts once you tick that you trust the project's author; it is asked once per project. Suggested by [GTA SIX Whispers](https://x.com/GTA6Whisper).
- **Screens that are not 16:9:** VIctory-NVIDIA v2026.11.29.01 sizes its picture after the screen's shape, and players on 21:9, 32:9 and 16:10 screens report it stopping at the start. On such a screen the launcher asks for 2560x1440, the size before, unless you set `VICTORY_NATIVE_SIZE` yourself or in the F1 menu.

### Changed
- **One rule for the main graphics card:** the launcher, the fit check and session records now all take the same card: a card before graphics built into the processor, then the most video memory, then NVIDIA, AMD, Intel. On Linux the card's model name is read from the PCI id list when the system has one (no more "NVIDIA graphics card 0x2786"), and NVIDIA's driver version and the kernel release are recorded; on Windows the driver version and OS version are.
- **Keyboard keys for the controller skip builds with their own mouse and keyboard:** VIctory-NVIDIA from v2026.11.29.01 has mouse and keyboard controls of its own (F1, MOUSE AND KEYBOARD; keys in `bindings.ini`), so the launcher's keys leave it alone and are never remapped twice. Every other fork still reads the fixed keyboard table, and keeps the launcher's keys. The launcher tells the builds apart from the program itself.

### Fixed
- **Saved job logs keep your folders private:** `logs\<slug>.log` left out your name and home folder but not the game folder, the shader cache and saves folders, a custom install folder or a local program's folder, which problem reports already hid. Logs, problem reports and the diagnostic summary now share one list, match folders and names in any letter case, and also hide MAC addresses and Steam IDs.
- **Launcher update:** pressing Update no longer makes the update card disappear with nothing happening. The card now stays through the download and shows **Restart now** when the new version is ready; before, the window lost the version's name once the download started, so that button never appeared. A failed download says why and offers Try again and the download page.
- **F1 menu on VIctory-NVIDIA:** the launcher no longer closes the game whenever the F1 menu saves a choice. That build applies its choices and restarts itself for those that need it; the launcher's own watcher closed it even for choices applied at once.
- **Fewer `--help` runs:** the launcher asks a build what it offers once per program file, not before every check and start (seconds each through Wine or CrossOver).
- **Agent tool:** `status` said a VIctory-NVIDIA build was not installed. The project has a `diag` profile, and the tool looked for the program there; the launcher builds `release`, as the tool now does too.
- **VIctory builds whose program has another name:** a fork whose `victory` package builds a program under its own name (SlaktarnVI's `valhalla`) is now built, recorded and played as a VIctory build. Before, Play said it was not installed and Fix and verify blamed antivirus (#69, #88; #92, thanks @ySKELLETONX).

### Thanks
- **@ySKELLETONX**: the Brazilian Portuguese translation (#91), playing VIctory builds whose program has another name (#92), the HTTP proxy setting (#77), favourites and watched projects (#90), and bulk actions (#89).
- **@akosd127**: the Hungarian translation (#93).
- **@Matartos**: the Changes tab (#86), save protection (#85), and asking for Polish (#81).
- **@neocromicon**: *What's new?* for project updates (#103).
- **@donpolloasd**: PS4 and PS5 controllers as Xbox pads (#105).
- **[GTA SIX Whispers](https://x.com/GTA6Whisper)**: safety feedback, and the trust notice before a project's first install.

## 1.2.2

### New
- **Spanish and Russian:** the window now speaks Español and Русский, chosen from the system language or under *Settings → Appearance → Language*.
- **Shaders prepared before Play:** on builds that offer it, Play first translates the game's shaders (`victory shaders`) once per build, keyed on the build's shader translator (`victory shader-fingerprint`) so a build with the same translator is not translated again. It then makes the pipelines earlier runs wrote down (`victory warm`), and only when runs wrote down new ones. The game no longer compiles them while it plays. A step that fails is logged and Play goes on; Stop stops it. The same preparation KLBF Lab's own launcher does.
- **KLBF Lab's own switches:** `KLBF_*` lines in Launch options (frame-rate cap, DirectStorage cache, memory stack and the rest of its LAUNCH-OPTIONS.md) now reach the game, and are read from a project's launch scripts and listed in problem reports. VILauncher never sets `KLBF_LAUNCHER`.
- **Graphics presets are whole setups now** (after KLBF Lab's Console S, Console X and Low spec). Each one sets the console profile, render scale, output and memory saver together, and fits the output to the screen. **Fast** is Series S at half scale with the memory saver, for 8 GB cards or 16 GB of RAM. **Balanced** is Series S at three quarters. **Best quality** is Series X at full resolution. The Graphics tab says which one suits this PC.
- **Memory saver** (Graphics): Normal, Light (16 GB of RAM) or Very light (softer textures, for 8 GB cards). It gives idle memory back to the system sooner, against out-of-memory crashes, and doesn't raise the frame rate. Its switches come from vix0e0e's VIctory-LITE (GPL-3.0), as KLBF Lab carries them, and are set under both their `VICTORY_` and `KLBF_` names. After an out-of-memory crash, Fix and verify turns it on.
- **Fit screen (16:9) output:** the game's output at the main display's height, no wider than it (a 3440x1440 screen gets 2560x1440). Windows reads the display; elsewhere it is 1920x1080.
- **Frame-rate report after each session** (in the log), after KLBF Lab's shared measurement method: average, median, 5 % and 1 % lows, and the share of time spent at 60+, 30-60, 20-30, 10-20, 5-10 and under 5 fps. The first two minutes, while shaders compile, are left out.

### Fixed
- **F1 menu settings on VIctory NVIDIA builds:** DLSS, frame generation and the other F1 choices now apply at the next start, and "Save and restart" restarts the game. The launcher starts such a build through its own `play` whenever the build offers it, also for a ZIP or a build next to the game, and whatever output is chosen. Before, it often started the game another way, in which saved F1 choices were ignored. When a launch argument keeps it from doing so, the log says which (#56).
- **A project's play.ps1 defaults:** only what the script sets when run with no arguments is used. Before, both sides of an `if ($Safe) { ... } else { ... }` were applied together. A value the script fills from a variable (`VICTORY_GAME_DIR = $Game`) was passed on as that text, and replaced the game folder.
- **Builds that start only from their own launcher:** when a build refuses to start from another launcher (KLBF Lab since v26.11.9), the log now says so and names the launcher to use, instead of only showing the failure.
- **Fix and verify after a rebuild:** when the build finishes but its program is missing, the launcher says where it expected it and suggests checking antivirus, instead of telling you to press Install.
- **Linux builds of Windows-only games:** a build that fails because the project uses Windows-only libraries now says so in the log, instead of only showing the compiler's error.

### Thanks
- **@0xSAW**: the Spanish translation (#72).
- **@Le-Maxime**: the Russian translation (#71).

## 1.2.1

### Fixed
- **Linux AppImage:** the window no longer stays white or black on some distributions (CachyOS, Fedora and others). The AppImage now uses the system's WebKitGTK, as the .deb does, instead of bundling a copy that its helper processes could not match (#55, #60, #62).
- **Windows builds:** with Visual Studio installed, a build no longer fails with "linker `link.exe` not found". The launcher gives cargo the Visual Studio developer environment (#61).

## 1.2.0

### New
- **macOS:** the launcher runs natively on Apple silicon and Intel, as one universal app with a `.dmg` on each release. It finds the tools when started from Finder, installs Xcode Command Line Tools, Git (with Homebrew) and Rust, keeps its folders in Application Support, has the standard app menu (Cmd+C, Cmd+V, Cmd+Q), clears the quarantine flag on unpacked builds and offers Fix and verify when Gatekeeper still blocks one, and updates itself by replacing the whole app. See [docs/MACOS.md](docs/MACOS.md).
- **One place for what differs between systems:** opening links and folders, stopping programs, free space, finding the game on other drives and volumes, and the build tools now live in `src-tauri/src/platform/`, with Linux's code beside Windows' and macOS's.
- The agent tool (`pnpm agent`) finds the launcher's settings and builds on macOS and Linux.
- **Storage folders:** Settings can put the shader cache in another folder, and keep one saves folder shared by every build. Saves moved out of a build are kept under `deleted-saves`, never deleted.
- **Windows builds on a Mac, through Metal:** Settings › Windows builds on this Mac picks a compatibility runner, CrossOver (a bottle) or a Wine build such as Apple's Game Porting Toolkit (a prefix folder). Play, the shader warm-up and Stop then go through it, and its D3DMetal turns the builds' DirectX 12 into Metal. **DLSS through MetalFX** lets a game's DLSS upscaling run on Apple's MetalFX (CrossOver's per-bottle DLSS setting), with NVIDIA's Streamline files from the player's own folder. Frame generation stays off. See [docs/MACOS.md](docs/MACOS.md#windows-builds-and-metal).

### Thanks
- **@yasserxb**: the French translation.
- **@Dolo22**: the macOS port (Dolo22/vilauncher-for-MAC-OS).
- **@Sym3d**: the storage folders, the F1 menu switches that are left to the menu, and building a source ZIP whose only script is a git hook (Sym3d/vilauncher).

## 1.1.0

### New
- **Controller keys (keyboard as controller):** the 24 controls VIctory reads from the keyboard can each get another key, set in Settings. Off by default. A low-level keyboard hook sends the layer's own key only while `victory.exe` is in front. Windows only.
- **Add-ons:** optional features for forks, described by a JSON manifest. The memory stack ships as the first one. Turning one on puts its patches on a `vilauncher/<id>` branch of the project, and turning it off restores the branch and the player's own settings.
- **Linux downloads:** AppImage and .deb are attached to each release, and the launcher runs natively on Linux.
- **Clearer messages:** a repo with no Rust source says so; a game file that is not a Windows program is caught before Play; an unhandled game exception points at the extra switches; shader model 6.6 refusals point at the Agility SDK.

### Fixed
- Install and update fetch a project's git submodules (AnyXboxX's `third_party/tombox`).
- Winget's "already installed" result no longer stops the tool install, and a failed winget step is retried once after a source reset. A manual install page is named when it still fails.
- Listed projects whose programs are not called `victory` (AnyXboxX) install by workspace instead of `cargo build -p victory`.
- The shader cache is no longer deleted after every run (a benign log line was read as a failure).
- Agility SDK files are accepted when the project names both the package hash and the file hash.
- The default output resolution is kept when saved.
- On Linux, the AppImage's own libraries no longer leak into git and cargo, and the CPU and GPU are detected.
- The updater and the Source link point at `dazacode/vilauncher` again.

### Thanks
- **@karrot0**: running the launcher on Linux (#9).
- **@Louisreed**: the Agility hash fix (#11) and the shader cache fix (#15).
- **@arno721**: Traditional and Simplified Chinese (#18), and the updater link fix (#27).
- **@TheInfamous404**: the saved default output resolution (#18).
- **Estevan (PalmVI)**: the shout-out, and for sending players our way.
- **Reports and debugging:** @Enrico-Signore (Linux support, #1), @VertofChest (the Agility export check, #3), @berat-c (AnyXboxX submodules, #5), @106399353 and @pthrdc0re (winget, #6 and #8), @Anxwiety (the Agility hash, #12), @miaohaixiang1-netizen (listing request, #7), @WolfIsTough (AnyXboxX install, #22), and @MujoraCS (the malformed-image report).

### Known limits
- The games are still Windows-only; the Linux build runs the launcher.
- Controller keys need a real game session to confirm; the translation logic is tested, the live hook is not yet.
- Add-ons only apply where the patches fit the project's code; otherwise the launcher says so and changes nothing.
