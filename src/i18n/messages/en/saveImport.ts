// Importing saves from an Xbox save folder, and save backups (src/features/dialogs/save-import.tsx).
export default {
  /** The Saves dialog's Import menu. */
  menu: {
    zip: "Save ZIP…",
    folder: "Xbox save folder…",
    backups: "Backups",
  },
  /** The folder picker's title. */
  pick: "Choose an Xbox save folder",
  title: "Import from an Xbox save folder",
  description: "Choose the slots to copy into this build's save. VILauncher only reads the folder you picked. It never downloads or unlocks anything.",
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
  confirm: "First, VILauncher keeps this build's current save as the backup “{backup}”. You can put it back from Backups at any time.",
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
  },
  backups: {
    title: "Save backups",
    description: "Copies of this build's save, kept before an import or a restore replaced it.",
    empty: "No backups yet. VILauncher makes one before anything replaces this build's save.",
    confirm: "Put “{name}” back as this build's save? The save you have now is kept as a backup first.",
    restored: "Backup restored",
  },
} as const
