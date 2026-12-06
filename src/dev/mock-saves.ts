// The browser mock's Xbox save folder import and save backups (save_wgs.rs, saves.rs).
import type { SaveBackup, WgsScan } from "@/lib/types"

const now = () => Math.floor(Date.now() / 1000)

const backups: SaveBackup[] = [{ id: "1764590400-import", at: 1764590400, reason: "import", bytes: 2_310_144 }]

/** `?wgs=empty` shows a folder with nothing to import. */
export function mockWgsScan(folder: string): WgsScan {
  if (new URLSearchParams(location.search).get("wgs") === "empty") return { folder, slots: [], skipped: [] }
  return {
    folder,
    slots: [
      { name: "Slot01", display: "Leonida Keys", modified: now() - 3_600 * 5, bytes: 1_843_200, replaces: true },
      { name: "Slot02", display: "Vice City", modified: now() - 86_400 * 3, bytes: 1_712_128, replaces: false },
      { name: "Autosave", display: "Autosave", modified: now() - 86_400 * 9, bytes: 1_650_688, replaces: false },
    ],
    skipped: [{ name: "Slot03", reason: "missing" }],
  }
}

export function mockWgsImport(names: string[], at?: number) {
  const time = at ?? now()
  const backup = { id: `${time}-import`, at: time, reason: "import" as const, bytes: 2_310_144 }
  backups.unshift(backup)
  return { backup: backup.id, imported: names.length }
}

export function mockSaveBackups(): SaveBackup[] {
  return backups
}

export function mockSaveRestore(id: string, at?: number) {
  if (!backups.some((b) => b.id === id)) throw new Error("Could not restore the save backup: This save backup is missing.")
  const time = at ?? now()
  const kept = { id: `${time}-restore`, at: time, reason: "restore" as const, bytes: 2_310_144 }
  backups.unshift(kept)
  return { backup: kept.id }
}
