// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The server list page (src/features/servers/servers-view.tsx) and a server's page
// (server-page.tsx): listed servers online now, from the portal, as the portal shows them.
export default {
  title: "Server list",
  description: "Every listed server that is online now.",
  stats: {
    servers: "Servers",
    players: "Players",
  },
  /** Joining from a game another launcher started, with other mods in it (other-mods.tsx). */
  otherMods: {
    title: "Other mods are in the game",
    text: "On servers ROME VI is the only mod. The game can start again without these:",
    restart: "Restart without them and join {server}",
    back: "No file of theirs is changed. When you leave the server, the game starts with them again. What your story has not saved is lost when the game restarts.",
  },
  /** The same without other mods (other-mods.tsx). */
  restart: {
    title: "Restart the game to join {server}?",
    text: "The game restarts. What your story has not saved is lost.",
    confirm: "Restart and join",
  },
  /** The anti-cheat, on the list and in Settings › About (src/features/shared/anti-cheat.tsx). */
  antiCheat: {
    title: "Anti-cheat",
    none: "This launcher comes without the anti-cheat. Everything else works as usual, only protected servers can't be joined.",
    off: "Developer mode is on, so the game runs without the anti-cheat. That's normal, and only protected servers can't be joined.",
    installed: "The anti-cheat starts with the game and ends with it.",
    opening: "The anti-cheat is starting.",
    ready: "The anti-cheat is ready. The game is starting.",
    watching: "The anti-cheat is running beside the game. It ends when the game closes.",
    offline: "The anti-cheat can't reach the portal right now. It keeps trying.",
    refused: "Your account can't join protected servers right now. Your account page on the portal says why.",
    outdated: "The anti-cheat is out of date. It updates the next time you join a server.",
    stopped: "The anti-cheat stopped. It starts again the next time you join a server.",
  },
  /** How the check of this PC ended, and what the player can do. */
  pcCheck: {
    /** Over the server list; `title` is one of the titles below. */
    notice: "{title}. Protected servers can ask for this. Settings > About says what to do.",
    pass: "Your PC can still join protected servers until {date}.",
    firmware: "To open the firmware settings from Windows: Settings > System > Recovery > Advanced startup > Restart now, then Troubleshoot > Advanced options > UEFI Firmware Settings.",
    memoryIntegrity: "Recommended: switch on Memory integrity in Windows Security > Device security. It is not needed to play.",
    ready: {
      title: "Your PC is ready",
      text: "Secure Boot and the TPM are on. There is nothing to do.",
    },
    secure_boot_off: {
      title: "Secure Boot is switched off",
      text: "Protected servers need it. Open your PC's firmware settings, look for \"Secure Boot\" (often under Boot or Security) and switch it on, then save and restart. If it can't be switched on, choose \"Restore factory keys\" there first. If you use BitLocker, have your recovery key at hand.",
    },
    legacy_boot: {
      title: "Windows starts the old way",
      text: "Your Windows starts in \"Legacy\" or \"CSM\" mode, which has no Secure Boot. Microsoft's tool MBR2GPT changes the disk without deleting your files; make a backup first and follow Microsoft's guide. Then switch the firmware to UEFI and Secure Boot on.",
    },
    tpm_missing: {
      title: "No TPM found",
      text: "Most PCs since 2018 have one that is only switched off. Look in your PC's firmware settings for \"TPM\", \"Security Device\", \"Intel PTT\" or \"AMD fTPM\" and switch it on, then save and restart. If you use BitLocker, have your recovery key at hand.",
    },
    tpm_old: {
      title: "The TPM is too old",
      text: "Protected servers need TPM 2.0, and this one is older. Some PCs can switch between 1.2 and 2.0 in the firmware settings or get 2.0 with an update from the PC's maker.",
    },
    virtual_machine: {
      title: "This is a virtual machine",
      text: "Protected servers need Windows on a real PC. Using virtual machines, WSL or Docker on your PC is fine.",
    },
    linux: {
      title: "You play on Linux",
      text: "You can join the servers that allow Linux.",
    },
    other_loader: {
      title: "Windows was started by another boot loader",
      text: "Your PC started Windows through another system's menu. Choose \"Windows Boot Manager\" in your PC's own boot menu, or put it first in the firmware settings. Your other system stays as it is.",
    },
    boot_keys: {
      title: "Your PC uses its own Secure Boot keys",
      text: "Something started with a key we don't know. Choose \"Restore factory keys\" for Secure Boot in the firmware settings. If you never changed them, write to support: it may be your PC's maker, and then it is for us to fix.",
    },
    not_confirmed: {
      title: "We could not confirm your PC",
      text: "Everything may be switched on, and your PC could still not prove it. Install the updates of Windows and of your PC's firmware, restart, and try again. If it stays, write to support: this can be ours to fix.",
    },
    restart: {
      title: "Please restart your PC",
      text: "The check did not finish. Choose Restart, not Shut down, and try again.",
    },
  },
  search: "Search servers",
  by: "by {owner}",
  players: "{players}/{max}",
  copyAddress: "Copy address",
  copyFailed: "Copying failed. Select the text and copy it yourself.",
  empty: {
    title: "No servers online",
    body: "Servers appear here while they run with a license key.",
  },
  noMatch: {
    title: "No match",
    body: "Try another search or tag.",
  },
  failed: "The server list could not load.",
  retry: "Try again",
  join: "Join",
  full: "Full",
  joining: "Starting ROME VI…",
  /** Join of another server while the game plays on one. */
  switch: "Switch",
  /** Join of the server the game plays on now. */
  playing: "Playing",
  /** The same place while the game is on its way to that server. */
  connecting: "Connecting",
  /** The same place while the game lost that server and tries to get back. */
  lost: "Connection lost",
  /** Join pressed in Discord for the server the game just lost. */
  lostHere: "Your game lost {name} and is trying to get back on it.",
  /** Join pressed in Discord for the server the game plays on now. */
  alreadyHere: "You are already playing on {name}.",
  /** Join pressed in Discord for a server with no free slot. */
  fullNow: "{name} is full right now. Try again in a moment.",
  switching: "Switching to {name}…",
  switchAsk: {
    title: "Leave {from} and join {to}?",
    body: "You leave this server and join the other one. Some switches restart the game.",
    dontAsk: "Don't ask again",
  },
  local: {
    title: "On this PC",
    line: "Running on this PC",
  },
  lan: {
    title: "On this network",
    line: "On your home network",
  },
  pickServer: "ROME VI plays online: pick a server and press Join.",
  page: {
    back: "Server list",
    online: "Online",
    offline: "Offline",
    about: "About",
    noAbout: "The owner has not written a description.",
    details: "Details",
    players: "Players",
    peak: "24-hour peak",
    upvotes: "Upvotes",
    region: "Region",
    onlineFor: "Online",
    copyLink: "Copy link",
    copied: "Copied",
    openPortal: "Open in browser",
    notFound: {
      title: "Server not found",
      body: "It may be unlisted or deleted.",
    },
  },
  // A server asks for some of the player's ROME VI profile (profile-prompt.tsx); the game shows the same.
  profile: {
    eyebrow: "Also shown in the game",
    title: "Share your ROME VI profile?",
    asks: "<b>{server}</b> asks to see:",
    fields: {
      avatar: "Your picture",
      username: "Your username",
      nickname: "Your nickname",
      email: "Your email address",
      about: "About you",
      screenshots: "Screenshots of your game",
    },
    always: "Always shared",
    screenshotsWarning: "Screenshots let the server take pictures of your game's screen while you play, without asking each time.",
    emailWarning: "Your email address lets the server's owner contact you outside the game. Share it only with a server you trust.",
    neverAsk: "Don't ask again for this server",
    later: "You can change this at any time on the ROME VI portal.",
    timeLeft: "{seconds} s left",
    share: "Share",
    refuse: "Don't share",
    failed: "Your answer did not reach the ROME VI portal: {error}",
  },
  assets: {
    eyebrow: "Before you join",
    eyebrowGame: "Also shown in the game",
    title: "Download this server's files?",
    server: "<b>{server}</b> streams its own files to your game.",
    download: "To download",
    downloadValue: "{size} (files: {files})",
    total: "This server's files in all",
    free: "Free on this drive",
    noRoom: "This drive does not have room for them. Free some space, or join without them.",
    what: "They are textures, models and map files. Every file is checked before the game uses it, and no server can send programs.",
    choices: "Allow for this server downloads without asking again until its files grow. Without them, you see the game's own things where the server uses its own.",
    once: "Allow once",
    remember: "Allow for this server",
    without: "Join without them",
    notNow: "Not now",
    cancel: "Cancel",
    failed: "Your answer did not reach the launcher: {error}",
  },
  link: {
    eyebrow: "Server link",
    title: "Join {name}?",
    body: "A link from the website asked to open this server. Nothing starts until you press Join.",
    by: "by {owner}",
    offline: "This server is not running right now.",
    loading: "Looking up the server…",
    cancel: "Not now",
  },
  /**
   * What ROME VI records on servers, accepted before the first join (telemetry-notice.tsx). Only
   * what is true today: a change of meaning raises TELEMETRY_NOTICE_VERSION
   * (src-tauri/src/settings/saved.rs), and a point whose meaning changes gets a new key, so an
   * older translation falls back to English.
   */
  records: {
    title: "What ROME VI records on servers",
    summary: "While you play on a ROME VI server, the game records what happens in it. This is part of the terms of playing on servers, and there is no setting that turns it off. Please read it before you play.",
    points: {
      what: "<b>What is recorded.</b> Where your player is and which way it faces, ten times a second. What you do: shooting, aiming, melee, reloading, changing weapons, jumping, climbing, falling, getting in and out of vehicles, picking things up, using doors, and explosions and fires you cause. Where each of your shots starts and its direction. What you hit, with which weapon, where on the body and from how far. The damage you give and take, and your deaths. What the server decided about these. Each record is kept with the time, the server and your game's version, and names the ROME VI accounts of other players it involves.",
      notPart: "<b>What is not.</b> Your chat, what you type and your voice are not part of it, and neither is anything from when you are not on a server.",
      why: "<b>What it is for.</b> To detect and prevent cheating, including building ROME VI's anti-cheat, which needs to know what real play looks like.",
      how: "<b>How it travels.</b> The game sends it straight to ROME VI about once a minute, linked to your ROME VI account. It does not pass through the server you play on.",
      kept: "<b>How long it is kept.</b> 90 days, then it is deleted automatically. Deleting your ROME VI account deletes it too.",
      who: "<b>Who sees it.</b> The ROME VI team. It is stored for us by Cloudflare. A server's owner cannot read it, and it is never sold.",
      decline: "<b>If you do not accept.</b> With Not now you cannot play on servers, and nothing is recorded. You can accept later, the next time you join. The rest of the launcher works as before. If this text changes, you are asked again before your next join.",
    },
    developer: "Developer mode is on: while it is, nothing of this is recorded.",
    accept: "Accept and continue",
    notNow: "Not now",
    privacyPage: "Privacy page",
  },
} as const
