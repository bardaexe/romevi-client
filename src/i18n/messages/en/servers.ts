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
    viper: "VIper is off while you are on the server. It is on again when you leave.",
    back: "No file of theirs is changed. When you leave the server, the game starts with them again. What your story has not saved is lost when the game restarts.",
  },
  /** The same without other mods (other-mods.tsx). */
  restart: {
    title: "Restart the game to join {server}?",
    text: "The game restarts. What your story has not saved is lost.",
    confirm: "Restart and join",
  },
  /** The same when the running game can join (other-mods.tsx). */
  leaveStory: {
    title: "Join {server}?",
    text: "Your story stays at its last save. What it has not saved is lost.",
    confirm: "Join",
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
  /** Direct connect: a server joined by its address or link (direct-connect.tsx). */
  direct: {
    title: "Direct connect",
    text: "Join a server by its address, or paste its link.",
    field: "Address or link of the server",
    /** Under the field, while nothing was typed or failed. */
    port: "localhost, an IP address or a name all work. Without a port, 46060 is used.",
    leaves: "You leave {from} when you join.",
    looking: "Looking for the server…",
    recent: "Joined before",
    forget: "Forget {address}",
    /** In "Switching to {name}…" when only the server's link is known. */
    server: "the server",
    fingerprint: "Fingerprint",
    before: "Fingerprint before",
    now: "Fingerprint now",
    compare: "To be sure, ask the owner: \"romevi-server server-key\" shows the server's key, which begins with this fingerprint.",
    joinAnyway: "Join anyway",
    unknown: {
      title: "ROME VI can't check who runs this server",
      text: "It does not name a page on the ROME VI portal. Join only if you got this address from somebody you trust. The launcher remembers the server and warns you if it changes.",
    },
    changed: {
      title: "This server's identity changed",
      text: "It is not the server you joined at this address before. The owner may have set it up anew, or somebody else is answering there. Ask the owner before you join.",
      noPortal: "It no longer names its page on the ROME VI portal, so ROME VI can't check who runs it. Ask the owner before you join.",
    },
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
  permissions: {
    eyebrow: "Before you join",
    title: "{server} asks for the following",
    titleRestart: "Restart to join {server}",
    lead: "What is set to Allow is allowed once you join. You can join without allowing any of it, and you can change every answer later in Settings › General › Privacy.",
    serverSays: "The server says",
    more: { one: "and {count} more resource", other: "and {count} more resources" },
    refuse: "Don't allow",
    visit: "Only this time",
    allow: "Allow for this server",
    cancel: "Cancel",
    join: "Join",
    restartJoin: "Restart and join",
    allowJoin: "Allow and join",
    allowRestartJoin: "Allow, restart and join",
    restart: "The game has to restart to join this server. What your story has not saved is lost.",
    failed: "Your answer did not reach the launcher: {error}",
    files: "Download its files",
    filesDownload: "To download",
    filesSize: "{size} (files: {files})",
    filesTotal: "This server's files in all",
    filesFree: "Free on this drive",
    filesChecked: "Textures, models and map files. Every file is checked before the game uses it, and none of them is a program. Without them, you see the game's own things where the server uses its own.",
    filesNoRoom: "This drive does not have room for them. Free some space, or join without them.",
    filesWithout: "Join without them",
    filesOnce: "Download this time",
    filesAlways: "Always download for this server",
    microphone: "Record your microphone",
    microphoneMeans: "The server can record what your microphone hears while you play there, and your voice can be in recordings of other players' games.",
    screen: "Record your game's picture and sound",
    screenMeans: "The server can record what your game shows and plays while you play there.",
    recordWarns: "Nothing in the game shows that it records. The launcher lists it, and you can end it there.",
    screenshots: "Take screenshots of your game",
    screenshotsMeans: "The server can take pictures of your game while you play there.",
    screenshotsWarns: "Nothing in the game shows it. The launcher says when the server last took one.",
    email: "Your email address",
    emailMeans: "The portal gives the server your confirmed email address.",
    emailWarns: "With it, the server's owner can reach you outside the game. What the server got cannot be taken back.",
    emailUnconfirmed: "Confirm your email address on the portal first.",
    about: "Your about text",
    aboutMeans: "The portal gives the server what you wrote about yourself.",
    lateFiles: "Download files while you play",
    lateFilesMeans: "Files the server adds while you play are downloaded at once, up to {limit} a visit. Otherwise they wait for your next join.",
    sites: { one: "Sites on the web ({count})", other: "Sites on the web ({count})" },
    sitesMeans: "The server's pages and radio may reach these sites. Each site sees your IP address and what the pages send it.",
    sitesShow: "Show the sites",
    sitesHide: "Hide the sites",
  },
  /** The mods a server picks for everybody on it (mods-block.tsx): allowed all together, or no join. */
  mods: {
    name: { one: "This server's mod ({count})", other: "This server's mods ({count})" },
    lead: "Without its mods you can't join. Everything else below you can leave out: what is set to Allow is allowed once you join. You can change every answer later in Settings › General › Privacy.",
    together: "Everybody plays with the same mods here. You allow all of them together, or you don't join. Nothing is downloaded before you allow it.",
    programs: "Programs",
    programsWarn: "Programs run on your PC with all your rights: they can read, change or send your files, passwords and accounts. ROME VI cannot check that they are safe.",
    files: "Files for the game",
    filesMeans: "Models, textures and map files, each checked before the game uses it. New versions of them come without asking you again.",
    own: "from the server's owner",
    new: "New",
    changed: "Changed since your last visit",
    page: "Its page",
    report: "Report this mod",
    download: "To download: {size}",
    free: "Free on this drive: {size}",
    noRoom: "This drive does not have room for them. Free some space first.",
    join: "Allow all and join",
    joinRisky: "Allow all and join (Risky)",
    needed: "This server needs its mods.",
    crashed: "The game closed right after {name} was loaded. Try again?",
    again: "Try again",
  },
  /** The step before a join that needs a mod from Vice Mods VI, and its form in Settings (vice-mods-token.tsx). */
  viceMods: {
    title: "{server} has mods from Vice Mods VI",
    why: "Vice Mods VI gives its files only to people with an account there. ROME VI downloads them with a token that you create once.",
    how: "Sign in there, open Settings › Creator tools and create a token with only projects:read ticked, and a lifetime you choose. Vice Mods may ask you to accept its terms first. Then paste the token here.",
    warn: "Tick nothing else: a token with versions:write could also change mods you publish there. The token stays on this PC and goes only to Vice Mods VI.",
    ended: "Vice Mods does not accept your last token any more: it has expired or was revoked. Create a new one.",
    inGame: "Do this in ROME VI's launcher window, not over the game: what you type over the game goes through the game.",
    field: "Your token",
    open: "Open Vice Mods VI",
    save: "Check and save",
    saved: "Token saved.",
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
    title: "What ROME VI records and checks",
    summary: "While you play on a ROME VI server, the game records what happens in it, and ROME VI checks the game and your PC. This is part of the terms of playing on servers, and there is no setting that turns it off. Please read it before you play.",
    points: {
      what: "<b>What is recorded.</b> Where your player is and which way it faces, ten times a second. What you do: shooting, aiming, melee, reloading, changing weapons, jumping, climbing, falling, getting in and out of vehicles, picking things up, using doors, and explosions and fires you cause. Where each of your shots starts and its direction. What you hit, with which weapon, where on the body and from how far. The damage you give and take, and your deaths. What the server decided about these. Each record is kept with the time, the server and your game's version, and names the ROME VI accounts of other players it involves.",
      notPart: "<b>What is not.</b> Your chat, what you type and your voice are not part of it, and neither is anything from when you are not on a server.",
      pcCheck: "<b>Your PC.</b> When you start the game to play on servers, ROME VI's anti-cheat runs beside it. It checks that the game is as ROME VI made it and that your PC started securely (Secure Boot and the TPM). The results are kept for 30 days.",
      pcRecognised: "<b>Recognising your PC.</b> Identifiers of your PC's hardware and of your Windows installation are kept as scrambled values only, to recognise a PC that was banned: for 12 months after you last played. A ban can hold for a PC, not only for an account. The privacy page says more, and how to appeal.",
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
