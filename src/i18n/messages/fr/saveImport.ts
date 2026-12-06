import type en from "../en/saveImport"
import type { Translation } from "../../types"

export default {
  menu: {
    zip: "ZIP de sauvegarde…",
    folder: "Dossier de sauvegarde Xbox…",
    backups: "Copies de secours",
  },
  pick: "Choisir un dossier de sauvegarde Xbox",
  title: "Importer depuis un dossier de sauvegarde Xbox",
  description: "Choisissez les emplacements à copier dans la sauvegarde de ce build. VILauncher lit seulement le dossier choisi. Il ne télécharge et ne déchiffre jamais rien.",
  reading: "Lecture du dossier",
  empty: "Ce dossier n’a aucun emplacement importable.",
  slots: "Emplacements",
  replaces: "Remplace l’emplacement de ce build",
  skipped: {"one": "{count} emplacement ne peut pas être importé", "other": "{count} emplacements ne peuvent pas être importés"},
  reasons: {
    missing: "Ses fichiers ne sont pas sur ce PC. Il est peut-être seulement dans le cloud : lancez le jeu une fois dans l’app Xbox pour le télécharger.",
    damaged: "Ses fichiers sont endommagés.",
    unsupported: "Son nom ne peut pas être utilisé dans la sauvegarde de ce build.",
  },
  choose: {"one": "Importer {count} emplacement", "other": "Importer {count} emplacements"},
  confirm: "D’abord, VILauncher garde la sauvegarde actuelle de ce build comme copie de secours « {backup} ». Vous pourrez la remettre à tout moment depuis Copies de secours.",
  confirmNone: "Ce build n’a pas encore de sauvegarde, il n’y a donc rien à mettre de côté.",
  replacing: {"one": "{count} emplacement du même nom sera remplacé.", "other": "{count} emplacements du même nom seront remplacés."},
  importNow: "Importer",
  imported: {"one": "{count} emplacement importé", "other": "{count} emplacements importés"},
  kept: "Votre sauvegarde précédente est gardée comme « {backup} ».",
  restore: "Restaurer",
  backupName: {
    import: "Avant l’import, {time}",
    restore: "Avant la restauration, {time}",
  },
  backups: {
    title: "Copies de secours",
    description: "Copies de la sauvegarde de ce build, gardées avant qu’un import ou une restauration ne la remplace.",
    empty: "Aucune copie de secours pour l’instant. VILauncher en fait une avant que quoi que ce soit ne remplace la sauvegarde de ce build.",
    confirm: "Remettre « {name} » comme sauvegarde de ce build ? Votre sauvegarde actuelle est d’abord gardée comme copie de secours.",
    restored: "Copie de secours restaurée",
  },
} satisfies Translation<typeof en>
