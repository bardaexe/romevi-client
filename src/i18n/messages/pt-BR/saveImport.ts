import type en from "../en/saveImport"
import type { Translation } from "../../types"

export default {
  menu: {
    zip: "ZIP de save…",
    folder: "Pasta de saves do Xbox…",
    backups: "Backups",
  },
  pick: "Escolha uma pasta de saves do Xbox",
  title: "Importar de uma pasta de saves do Xbox",
  description: "Escolha os slots para copiar para o save desta compilação. O VILauncher só lê a pasta que você escolheu. Ele nunca baixa nem descriptografa nada.",
  reading: "Lendo a pasta",
  empty: "Esta pasta não tem slots que possam ser importados.",
  slots: "Slots",
  replaces: "Substitui o slot desta compilação",
  skipped: {"one": "{count} slot não pode ser importado", "many": "{count} slots não podem ser importados", "other": "{count} slots não podem ser importados"},
  reasons: {
    missing: "Os arquivos dele não estão neste PC. Talvez ele esteja só na nuvem: abra o jogo uma vez no app Xbox para baixá-lo.",
    damaged: "Os arquivos dele estão danificados.",
    unsupported: "O nome dele não pode ser usado no save desta compilação.",
  },
  choose: {"one": "Importar {count} slot", "many": "Importar {count} slots", "other": "Importar {count} slots"},
  confirm: "Primeiro, o VILauncher guarda o save atual desta compilação como o backup “{backup}”. Você pode recuperá-lo em Backups a qualquer momento.",
  confirmNone: "Esta compilação ainda não tem save, então não há nada para guardar.",
  replacing: {"one": "{count} slot com o mesmo nome será substituído.", "many": "{count} slots com o mesmo nome serão substituídos.", "other": "{count} slots com o mesmo nome serão substituídos."},
  importNow: "Importar",
  imported: {"one": "{count} slot importado", "many": "{count} slots importados", "other": "{count} slots importados"},
  kept: "Seu save anterior foi guardado como “{backup}”.",
  restore: "Restaurar",
  backupName: {
    import: "Antes da importação, {time}",
    restore: "Antes da restauração, {time}",
  },
  backups: {
    title: "Backups de saves",
    description: "Cópias do save desta compilação, guardadas antes que uma importação ou restauração o substituísse.",
    empty: "Ainda não há backups. O VILauncher faz um antes que algo substitua o save desta compilação.",
    confirm: "Recuperar “{name}” como o save desta compilação? Seu save atual é guardado como backup antes.",
    restored: "Backup restaurado",
  },
} satisfies Translation<typeof en>
