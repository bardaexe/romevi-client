import type en from "../en/saveImport"
import type { Translation } from "../../types"

export default {
  menu: {
    zip: "Mentés ZIP…",
    folder: "Xbox mentésmappa…",
    backups: "Biztonsági mentések",
  },
  pick: "Válassz egy Xbox mentésmappát",
  title: "Importálás Xbox mentésmappából",
  description: "Válaszd ki a slotokat, amelyeket ennek a verziónak a mentésébe másolsz. A VILauncher csak a kiválasztott mappát olvassa. Soha nem tölt le és nem fejt vissza semmit.",
  reading: "A mappa olvasása",
  empty: "Ebben a mappában nincs importálható slot.",
  slots: "Slotok",
  replaces: "Lecseréli ennek a verziónak a slotját",
  skipped: {"one": "{count} slot nem importálható", "other": "{count} slot nem importálható"},
  reasons: {
    missing: "A fájljai nincsenek ezen a gépen. Lehet, hogy csak a felhőben van: indítsd el egyszer a játékot az Xbox alkalmazásban a letöltéséhez.",
    damaged: "A fájljai sérültek.",
    unsupported: "A neve nem használható ennek a verziónak a mentésében.",
  },
  choose: {"one": "{count} slot importálása", "other": "{count} slot importálása"},
  confirm: "Először a VILauncher megtartja ennek a verziónak a jelenlegi mentését „{backup}” nevű biztonsági mentésként. Bármikor visszaállíthatod a Biztonsági mentések között.",
  confirmNone: "Ennek a verziónak még nincs mentése, így nincs mit biztonsági mentésbe tenni.",
  replacing: {"one": "{count} azonos nevű slot lecserélődik.", "other": "{count} azonos nevű slot lecserélődik."},
  importNow: "Importálás",
  imported: {"one": "{count} slot importálva", "other": "{count} slot importálva"},
  kept: "A korábbi mentésed „{backup}” néven megmaradt.",
  restore: "Visszaállítás",
  backupName: {
    import: "Importálás előtt, {time}",
    restore: "Visszaállítás előtt, {time}",
  },
  backups: {
    title: "Mentések biztonsági másolatai",
    description: "Ennek a verziónak a mentéséről készült másolatok, mielőtt egy importálás vagy visszaállítás lecserélte volna.",
    empty: "Még nincs biztonsági mentés. A VILauncher készít egyet, mielőtt bármi lecserélné ennek a verziónak a mentését.",
    confirm: "Visszaállítod a(z) „{name}” mentést ennek a verziónak a mentéseként? A mostani mentésed előbb biztonsági mentésbe kerül.",
    restored: "Biztonsági mentés visszaállítva",
  },
} satisfies Translation<typeof en>
