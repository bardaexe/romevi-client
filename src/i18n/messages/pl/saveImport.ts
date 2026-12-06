import type en from "../en/saveImport"
import type { Translation } from "../../types"

export default {
  menu: {
    zip: "ZIP z zapisem…",
    folder: "Folder zapisów Xbox…",
    backups: "Kopie zapasowe",
  },
  pick: "Wybierz folder zapisów Xbox",
  title: "Importuj z folderu zapisów Xbox",
  description: "Wybierz sloty do skopiowania do zapisu tej kompilacji. VILauncher tylko czyta wybrany folder. Niczego nie pobiera ani nie odszyfrowuje.",
  reading: "Czytanie folderu",
  empty: "W tym folderze nie ma slotów, które da się zaimportować.",
  slots: "Sloty",
  replaces: "Zastąpi slot tej kompilacji",
  skipped: {"one": "Nie można zaimportować {count} slotu", "few": "Nie można zaimportować {count} slotów", "many": "Nie można zaimportować {count} slotów", "other": "Nie można zaimportować {count} slotu"},
  reasons: {
    missing: "Jego plików nie ma na tym PC. Może być tylko w chmurze: uruchom grę raz w aplikacji Xbox, aby go pobrać.",
    damaged: "Jego pliki są uszkodzone.",
    unsupported: "Jego nazwy nie da się użyć w zapisie tej kompilacji.",
  },
  choose: {"one": "Importuj {count} slot", "few": "Importuj {count} sloty", "many": "Importuj {count} slotów", "other": "Importuj {count} slotu"},
  confirm: "Najpierw VILauncher zachowa obecny zapis tej kompilacji jako kopię zapasową „{backup}”. Możesz go przywrócić w każdej chwili w Kopiach zapasowych.",
  confirmNone: "Ta kompilacja nie ma jeszcze zapisu, więc nie ma czego zabezpieczać.",
  replacing: {"one": "{count} slot o tej samej nazwie zostanie zastąpiony.", "few": "{count} sloty o tej samej nazwie zostaną zastąpione.", "many": "{count} slotów o tej samej nazwie zostanie zastąpionych.", "other": "{count} slotu o tej samej nazwie zostanie zastąpione."},
  importNow: "Importuj",
  imported: {"one": "Zaimportowano {count} slot", "few": "Zaimportowano {count} sloty", "many": "Zaimportowano {count} slotów", "other": "Zaimportowano {count} slotu"},
  kept: "Twój wcześniejszy zapis jest zachowany jako „{backup}”.",
  restore: "Przywróć",
  backupName: {
    import: "Przed importem, {time}",
    restore: "Przed przywróceniem, {time}",
  },
  backups: {
    title: "Kopie zapasowe zapisów",
    description: "Kopie zapisu tej kompilacji, zrobione zanim import lub przywrócenie go zastąpiły.",
    empty: "Nie ma jeszcze kopii. VILauncher robi ją, zanim cokolwiek zastąpi zapis tej kompilacji.",
    confirm: "Przywrócić „{name}” jako zapis tej kompilacji? Twój obecny zapis zostanie najpierw zachowany jako kopia zapasowa.",
    restored: "Przywrócono kopię zapasową",
  },
} satisfies Translation<typeof en>
