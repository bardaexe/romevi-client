// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// The legal notice and the responsibility warnings (notice-dialog.tsx, src/features/shared/responsibility.tsx).
export default {
  /**
   * The legal notice (src-tauri/src/settings/saved.rs NOTICE_VERSION: a change of meaning raises it, and a point
   * whose meaning changes gets a new key, so an older translation falls back to English). The
   * English notice governs; translations say so in `translationNote`.
   * The bold lead of each point is its first sentence.
   */
  notice: {
    title: "Before you start",
    summary: "ROME VI (Runtime Online Modding Engine VI) is a multiplayer mod. This launcher installs and updates ROME VI's own builds for your account and starts them with your own copy of the game.",
    points: {
      game: "<b>You must provide the game.</b> ROME VI does not include, download, host or distribute any game, game build, game executable, game files or other copyrighted game content. It works only with a copy of a game that you own and supply yourself, from a folder on your own PC. Without one, it cannot run any project that needs that game.",
      buildsLicense: "<b>Use ROME VI's builds as their licenses allow.</b> The game client and framework the launcher downloads are made by the ROME VI team and come only from ROME VI's servers, for your own use with your ROME VI account. Their ROME VI parts are under the ROME VI Source-Available License, which does not allow sharing, selling or republishing them. Their free-software parts (the game runtime, from VODKA and larp, and the key prompts) are under the GNU General Public License, which lets you share them with their source code, as it says.",
      devCode: "<b>Developer mode runs other code.</b> With Developer mode on, the launcher can also import, build and run other projects from a repo or ZIP. Their build scripts and programs can read and change files you can access, use the network and use your hardware. ROME VI does not review them: you decide what you import and run, and you are responsible for doing so. The launcher warns you before the first import, before an update and before an AI agent may act.",
      asIs: "<b>No warranty.</b> ROME VI is provided \"as is\", without warranty of any kind, express or implied. As far as the law allows, the ROME VI team is not liable for any damage or loss arising from its use.",
      affiliation: "<b>Not affiliated.</b> ROME VI and its team are not affiliated with, endorsed by or connected to Rockstar Games, Take-Two Interactive, or any other game publisher or developer, including the publisher of the game these community projects target. Game titles, names and marks belong to their owners. Project names and descriptions belong to their authors.",
      licenses: "<b>Free software and source-available.</b> This launcher began as a fork of VILauncher by the VIPortLive team, itself a fork of Mandyhub by Zettrox, and has been heavily changed since. Those parts, like the game runtime, stay under the GNU General Public License version 3 or later, with their copyright and credits kept. The code written for ROME VI is source-available under the ROME VI Source-Available License: you may read and build it, but not redistribute it. The source code of each version of the launcher and the game client is published at the tag of that version: Settings › About › Licenses and the Licenses page on the ROME VI portal say where, and list every license. Third-party parts keep their own licenses.",
      takedowns: "<b>Takedowns.</b> When a project is taken down, VIPortLive marks it, and ROME VI hides it by default. The player can show it, but it then opens VIPortLive's page and cannot be installed or updated from the launcher. A copy the player already installed stays on their PC: it stays listed and can still be played, and the launcher no longer checks its repo for updates or fetches from it. ROME VI does not host any project's code, so takedown requests should be sent to the host where the code lives, and to VIPortLive for the list.",
      yourData: "<b>Your data.</b> Settings, saves and builds are stored on your PC. When you finish playing a ROME VI build, the launcher sends that session's numbers to ROME VI's community benchmark under your account: frame rate, memory, how it ended, the game settings, and your graphics card, processor, memory and system version. The portal publishes them without names, and Settings › Privacy turns sending off. The problem-report button builds text on your PC and shows it to you first; only when you press Send does it go to ROME VI support, as a ticket in your account's name. Names and your folders are removed from both before they are sent. While you play on a ROME VI server, the game also records gameplay telemetry: your position and heading, your actions, where you aim and every shot you fire, what you hit, the damage you give and take, your deaths, and the server's decisions on them. It is linked to your ROME VI account and used to detect and prevent cheating, including building ROME VI's anti-cheat. The game sends it directly to ROME VI, not through the server, and a server's owner cannot read it. It is on unless you turn it off in Settings › Privacy or the server's owner turns it off for their server; when it is off, nothing is recorded or sent, and you can still join any server. It is kept for 90 days, and deleting your account deletes it. The privacy page on the ROME VI portal says more.",
    },
    closing: "By using ROME VI you confirm that you have read and agree to this notice.",
    /** Shown under a translated notice only (not in English). */
    translationNote: "This translation is for convenience only. If it differs from the English notice, the English notice applies.",
    agree: "I understand and agree",
    quit: "Quit",
  },
  /** Settings › About › Licenses (licenses-dialog.tsx): the license texts are shown as they are, in English. */
  licenses: {
    title: "Licenses",
    summary: "This launcher began as a fork of VILauncher by the VIPortLive team, itself a fork of Mandyhub by Zettrox. The files that come from them are free software under the GNU General Public License, version 3 or later; the files written for ROME VI are source-available under the ROME VI Source-Available License. Fonts and libraries keep their own licenses.",
    source: "The complete source code of this version ({version}) is in the launcher's repository at the tag v{version}. The Licenses page on the ROME VI portal says where to get it, with the source of the game client.",
    openPage: "Open the Licenses page",
    notices: "Credits and notices",
    libraries: "Libraries",
    librariesMissing: "This build has no list of its libraries (a build made on a PC, not a release). The list of each release is on the Licenses page.",
    gpl: "GNU General Public License, version 3",
    additional: "Additional terms for ROME VI's changes",
    romevi: "ROME VI Source-Available License 1.0",
  },
  /** The warning before each risky step (ResponsibilityId). Keep every risk listed. */
  responsibility: {
    risks: "What could happen",
    accept: "I understand, and I take responsibility for what this does on my PC.",
    importRepo: {
      title: "Before you import this project",
      body: "Importing a repo downloads its code and runs it on this PC. Its build scripts and the programs it builds can read and change files you can access, use the network, and use your graphics card. ROME VI checks the repo's game files and verified project list but cannot make unknown code safe. Only import repos you trust, and read the code if you can.",
      risks: {
        build: "It runs build scripts and compiles the code.",
        download: "It may download more code and tools.",
        write: "It can write to folders your user account can write to.",
        saves: "The saves ROME VI keeps are separate and an import does not touch them, but the project's own code might.",
      },
    },
    agentAccess: {
      title: "Let AI agents help with builds?",
      body: "Turning this on lets AI agents (for example Claude Code or opencode) read this launcher's logs and projects, and, when you confirm each step, apply a patch to a project's source and run its build. An agent can make mistakes, and its patch runs on this PC.",
      risks: {
        read: "Agents read logs and folder names. Your user name is removed from what is shown.",
        scope: "Patches only touch a project's own source folder.",
        confirm: "Every change needs your confirmation. Nothing is committed or pushed.",
        off: "You can turn this off at any time.",
      },
    },
    devMode: {
      title: "Turn on Developer mode?",
      body: "Developer mode is for people who build, test and debug projects. It changes how builds are made and logged, and lets you install developer tools and connect AI agents. It is not needed to play, and what it does can break a build.",
      risks: {
        builds: "Diagnostics and verbose builds are slower, use more disk, and can behave differently from what players get.",
        logs: "Logs get much longer. Names and folders are removed from them, but read a log before you share it.",
        tools: "Tools you install from here are installed for your whole account, by their own installers.",
        agents: "Agents you connect act on this PC. They can be wrong, and what they change is your responsibility.",
      },
    },
    agentPatch: {
      title: "Apply this patch?",
      body: "This patch will change the project's source and run its build on this PC. Saves are not touched. The patch is written by an agent and has not been reviewed by the project's authors.",
    },
    agentAutoApprove: {
      title: "Approve every step automatically?",
      body: "The agent runner will stop asking you before the agent applies a patch, rebuilds, runs tests or starts a build. Each step runs as soon as the agent asks for it.",
      risks: {
        unasked: "The agent can change a project's source and run builds and tests without asking you.",
        wrong: "It can misread the task and break a build.",
        logged: "Every step is still recorded in logs/agent-actions.log and in the run's transcript.",
        off: "You can turn this off at any time, and Stop ends a run at once.",
      },
    },
  },
} as const
