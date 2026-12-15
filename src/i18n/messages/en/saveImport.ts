// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

// Importing saves from an Xbox save folder or another launcher, this build's slots, and save backups (src/features/dialogs/save-import.tsx, save-transfer.tsx).
export default {
  /** The Saves dialog's Import menu. */
  menu: {
    zip: "Save ZIP…",
    folder: "Xbox save folder…",
    transfer: "From another launcher…",
    backups: "Backups",
  },
  /** The folder picker's title. */
  pick: "Choose an Xbox save folder",
  title: "Import from an Xbox save folder",
  description: "Choose the slots to copy into this build's save. ROME VI only reads the folder you picked. It never downloads or unlocks anything.",
  reading: "Reading the folder",
  empty: "This folder has no slots that can be imported.",
  slots: "Slots",
  replaces: "Replaces this build's slot",
  skipped: { one: "{count} slot can't be imported", other: "{count} slots can't be imported" },
  /** Why a slot can't be imported. */
  reasons: {
    missing: "Its files aren't on this PC. It may be only in the cloud: start the game once in the Xbox app to download it.",
    damaged: "Its files are damaged.",
    unsupported: "Its name can't be used in this build's save.",
  },
  choose: { one: "Import {count} slot", other: "Import {count} slots" },
  confirm: "First, ROME VI keeps this build's current save as the backup “{backup}”. You can put it back from Backups at any time.",
  confirmNone: "This build has no save yet, so there is nothing to back up.",
  replacing: { one: "{count} slot with the same name will be replaced.", other: "{count} slots with the same name will be replaced." },
  importNow: "Import",
  imported: { one: "Imported {count} slot", other: "Imported {count} slots" },
  kept: "Your earlier save is kept as “{backup}”.",
  restore: "Restore",
  /** A backup's name: what it was made before, and when. */
  backupName: {
    import: "Before import, {time}",
    restore: "Before restore, {time}",
    rename: "Before rename, {time}",
    modded: "Modded saves, {time}",
  },
  /** Saves from another launcher: larp on its own, Ignition, a larp fork or a folder (save-transfer.tsx). */
  transfer: {
    title: "Import from another launcher",
    description: "Copies the saves another launcher keeps into this build's save. ROME VI only reads that launcher's folder and never changes it.",
    sources: "Launchers with saves",
    /** The launchers' names: kept as they are, except where your language writes them otherwise. */
    kinds: {
      larp: "larp",
      larp_env: "larp (LARP_DATA_DIR)",
      ignition: "Ignition",
    },
    count: { one: "{count} save", other: "{count} saves" },
    newest: "newest {time}",
    empty: "No saves from other launchers were found in the usual places. Choose the other launcher's folder.",
    hint: "Not listed? Choose its folder. For Ignition, that's the folder with Ignition.exe.",
    pick: "Choose a folder…",
    /** The folder picker's title. */
    pickTitle: "Choose the other launcher's folder",
    choose: { one: "Import {count} save", other: "Import {count} saves" },
    replacing: { one: "{count} save with the same name will be replaced.", other: "{count} saves with the same name will be replaced." },
    storage: "Its storage folder comes too. Its settings and temporary files stay behind, because they make the game crash.",
    left: "Its settings and temporary files stay behind, because they make the game crash.",
    imported: { one: "Imported {count} save", other: "Imported {count} saves" },
  },
  /** The slots of this build's save, as the game lists them (save-transfer.tsx). */
  slotList: {
    open: "Slots",
    title: "Slots in this save",
    description: "The saves the game lists. Renaming one changes only the name the game shows. ROME VI backs up this build's save first.",
    empty: "No slots yet. They show here once the game has saved.",
    rename: "Rename",
    name: "Slot name",
    rule: "Up to 200 characters.",
    save: "Save name",
    renamed: "Slot renamed",
    closeGame: "Close the game first: it may write the save while it runs.",
    /** The picture a slot keeps, for screen readers. */
    picture: "Picture kept in this slot",
  },
  backups: {
    title: "Save backups",
    description: "Copies of this build's save, kept before an import or a restore replaced it.",
    empty: "No backups yet. ROME VI makes one before anything replaces this build's save.",
    confirm: "Put “{name}” back as this build's save? The save you have now is kept as a backup first.",
    restored: "Backup restored",
  },
} as const
