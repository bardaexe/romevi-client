import type en from "../en/saveImport"
import type { Translation } from "../../types"

export default {
  menu: {
    zip: "Spielstand-ZIP…",
    folder: "Xbox-Spielstandordner…",
    backups: "Sicherungen",
  },
  pick: "Xbox-Spielstandordner auswählen",
  title: "Aus einem Xbox-Spielstandordner importieren",
  description: "Wähle die Slots, die in den Spielstand dieses Builds kopiert werden. VILauncher liest nur den Ordner, den du ausgewählt hast. Es lädt nichts herunter und entschlüsselt nichts.",
  reading: "Ordner wird gelesen",
  empty: "Dieser Ordner hat keine Slots, die sich importieren lassen.",
  slots: "Slots",
  replaces: "Ersetzt den Slot dieses Builds",
  skipped: {"one": "{count} Slot kann nicht importiert werden", "other": "{count} Slots können nicht importiert werden"},
  reasons: {
    missing: "Seine Dateien sind nicht auf diesem PC. Vielleicht liegt er nur in der Cloud: Starte das Spiel einmal in der Xbox-App, um ihn herunterzuladen.",
    damaged: "Seine Dateien sind beschädigt.",
    unsupported: "Sein Name passt nicht in den Spielstand dieses Builds.",
  },
  choose: {"one": "{count} Slot importieren", "other": "{count} Slots importieren"},
  confirm: "Zuerst behält VILauncher den aktuellen Spielstand dieses Builds als Sicherung „{backup}“. Unter Sicherungen kannst du ihn jederzeit zurückholen.",
  confirmNone: "Dieser Build hat noch keinen Spielstand, also gibt es nichts zu sichern.",
  replacing: {"one": "{count} Slot mit demselben Namen wird ersetzt.", "other": "{count} Slots mit demselben Namen werden ersetzt."},
  importNow: "Importieren",
  imported: {"one": "{count} Slot importiert", "other": "{count} Slots importiert"},
  kept: "Dein bisheriger Spielstand ist als „{backup}“ gesichert.",
  restore: "Wiederherstellen",
  backupName: {
    import: "Vor dem Import, {time}",
    restore: "Vor der Wiederherstellung, {time}",
  },
  backups: {
    title: "Spielstand-Sicherungen",
    description: "Kopien des Spielstands dieses Builds, angelegt bevor ein Import oder eine Wiederherstellung ihn ersetzt hat.",
    empty: "Noch keine Sicherungen. VILauncher legt eine an, bevor etwas den Spielstand dieses Builds ersetzt.",
    confirm: "„{name}“ als Spielstand dieses Builds zurückholen? Dein jetziger Spielstand wird vorher gesichert.",
    restored: "Sicherung wiederhergestellt",
  },
} satisfies Translation<typeof en>
