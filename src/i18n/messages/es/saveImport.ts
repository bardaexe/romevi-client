import type en from "../en/saveImport"
import type { Translation } from "../../types"

export default {
  menu: {
    zip: "ZIP de partida…",
    folder: "Carpeta de partidas de Xbox…",
    backups: "Copias de seguridad",
  },
  pick: "Elige una carpeta de partidas de Xbox",
  title: "Importar desde una carpeta de partidas de Xbox",
  description: "Elige las ranuras que se copian a la partida de esta compilación. VILauncher solo lee la carpeta que elegiste. Nunca descarga ni descifra nada.",
  reading: "Leyendo la carpeta",
  empty: "Esta carpeta no tiene ranuras que se puedan importar.",
  slots: "Ranuras",
  replaces: "Reemplaza la ranura de esta compilación",
  skipped: {"one": "{count} ranura no se puede importar", "other": "{count} ranuras no se pueden importar"},
  reasons: {
    missing: "Sus archivos no están en este PC. Quizá solo esté en la nube: abre el juego una vez en la app de Xbox para descargarla.",
    damaged: "Sus archivos están dañados.",
    unsupported: "Su nombre no se puede usar en la partida de esta compilación.",
  },
  choose: {"one": "Importar {count} ranura", "other": "Importar {count} ranuras"},
  confirm: "Primero, VILauncher guarda la partida actual de esta compilación como la copia de seguridad «{backup}». Puedes recuperarla desde Copias de seguridad cuando quieras.",
  confirmNone: "Esta compilación aún no tiene partida, así que no hay nada que respaldar.",
  replacing: {"one": "Se reemplazará {count} ranura con el mismo nombre.", "other": "Se reemplazarán {count} ranuras con el mismo nombre."},
  importNow: "Importar",
  imported: {"one": "{count} ranura importada", "other": "{count} ranuras importadas"},
  kept: "Tu partida anterior se guarda como «{backup}».",
  restore: "Restaurar",
  backupName: {
    import: "Antes de importar, {time}",
    restore: "Antes de restaurar, {time}",
  },
  backups: {
    title: "Copias de seguridad de partidas",
    description: "Copias de la partida de esta compilación, guardadas antes de que una importación o una restauración la reemplazara.",
    empty: "Aún no hay copias. VILauncher hace una antes de que algo reemplace la partida de esta compilación.",
    confirm: "¿Recuperar «{name}» como partida de esta compilación? Tu partida actual se guarda antes como copia de seguridad.",
    restored: "Copia de seguridad restaurada",
  },
} satisfies Translation<typeof en>
