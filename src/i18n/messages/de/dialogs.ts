import type en from "../en/dialogs"
import type { Translation } from "../../types"

export default {
  "import": {
    "title": "Projekt importieren",
    "description": "Füge ein Rust-Projekt per Git-Link oder einen fertigen Windows-Build aus einer ZIP-Datei hinzu.",
    "what": "Was möchtest du importieren?",
    "link": "Git-Link",
    "zip": "Build-ZIP",
    "add": "Zur Bibliothek hinzufügen",
    "added": "Zu deiner Bibliothek hinzugefügt",
    "chooseZip": "ZIP auswählen…",
    "pickZip": "Build-ZIP importieren",
    "hosts": "GitHub, GitLab, Codeberg, Gitea oder dein eigener Server.",
    "zipHint": "Eine ZIP-Datei mit einem Windows-Programm und seinen Dateien. VIctory-Builds (victory.exe) starten mit deinen Spieldateien; andere Programme starten eigenständig.",
    "trust": "VILauncher kompiliert diesen Code und führt ihn auf deinem PC aus. Füge nur Projekte von Personen hinzu, denen du vertraust: Es gibt gefälschte Repositories mit Schadsoftware."
  },
  "uninstall": {
    "title": "{name} deinstallieren?",
    "titleUnknown": "Dieses Projekt deinstallieren?",
    "description": "Löscht den heruntergeladenen Quellcode, den Build und seinen Shader-Cache. Deine Spielstände bleiben erhalten. Du kannst das Projekt später erneut installieren."
  },
  "move": {
    "title": "Installierte Projekte verschieben?",
    "description": "Deine Projekte und ihre Spielstände liegen im alten Ordner. Das Verschieben auf ein anderes Laufwerk kann eine Weile dauern.",
    "move": "Verschieben",
    "keep": "Nicht verschieben",
    "from": "Von",
    "to": "Nach"
  },
  "importError": "Der Build konnte nicht importiert werden",
  "setup": {
    "titlePlay": "Alles für den Spielstart einrichten",
    "titleInstall": "Alles für die Installation einrichten",
    "ready": "Alles ist bereit.",
    "needed": "Zuerst werden noch ein paar Dinge benötigt. VILauncher kann das meiste davon für dich einrichten.",
    "notNow": "Nicht jetzt",
    "tools": {
      "title": "Build-Werkzeuge",
      "checking": "Git, Rust und die C++-Build-Werkzeuge werden überprüft…",
      "ready": "Git, Rust und die C++-Build-Werkzeuge sind bereit.",
      "missing": "Es fehlt: {tools}. Installation über winget; Windows fragt nach deiner Erlaubnis.",
      "installing": "Wird installiert"
    },
    "files": {
      "title": "Deine Spieldateien",
      "found": "In deinem Spielordner gefunden.",
      "unplugged": "Das Laufwerk mit deinen Spieldateien ist nicht verbunden. Schließe es an oder wähle den Ordner erneut aus.",
      "missing": "Es fehlt: {files}",
      "hint": "Der Ordner mit game_scarlett_master.exe aus deiner eigenen Spielkopie.",
      "pick": "Der Ordner mit deinen Spieldateien"
    }
  },
  "presets": {
    "title": "Wie soll das Projekt starten?",
    "description": "Wähle einmal aus: VILauncher merkt sich die Auswahl für dieses Projekt.",
    "current": "Aktuelle Einstellungen",
    "currentDetail": "Startargumente und Umgebungsvariablen dieses Projekts beibehalten."
  },
  "saves": {
    "title": "Spielstand auswählen",
    "description": "Neue Spiele und Kopien erhalten deinen bisherigen Fortschritt.",
    "tabs": {
      "label": "Spielstände",
      "thisBuild": "Dieser Build",
      "otherBuilds": "Andere Builds",
      "favorites": "Favoriten"
    },
    "looking": "Spielstände werden gesucht",
    "emptyOther": "Spielstände aus anderen Builds erscheinen hier, sobald du dort gespeichert hast.",
    "emptyFavorites": "Wähle einen Spielstand und „Zu Favoriten hinzufügen“, um einen Checkpoint aufzubewahren.",
    "example": "Beispielspielstand {n}",
    "fresh": "Neues Spiel starten",
    "copy": "Mit einer Kopie spielen",
    "favorite": "Zu Favoriten hinzufügen",
    "favorited": "Zu Favoriten hinzugefügt",
    "checkpointName": "Name des Checkpoints",
    "checkpointExample": "z. B. Intro abgeschlossen",
    "checkpointRule": "Bis zu 60 Zeichen: Buchstaben, Zahlen, Leerzeichen, Binde- und Unterstriche.",
    "saveCheckpoint": "Checkpoint speichern",
    "confirmDelete": "„{name}“ löschen? Die Dateien werden in den Ordner für gelöschte Spielstände von VILauncher verschoben.",
    "deleteSave": "Spielstand löschen",
    "keep": "Behalten",
    "deleted": "Nach deleted-saves verschoben",
    "importZip": "Spielstand-ZIP importieren",
    "importType": "VIctory-Spielstand-ZIP",
    "imported": "„{name}“ in die Favoriten importiert",
    "exportTitle": "Diesen Spielstand exportieren",
    "exportType": "ZIP-Archiv",
    "exported": "Spielstand exportiert",
    "needFiles": "Wähle deine Spieldateien in den Einstellungen aus, um zu spielen."
  },
  "trust": {
    "title": "Vertraust du diesem Projekt?",
    "body": "Bei der Installation wird der Quellcode dieses Projekts von {source} heruntergeladen, kompiliert und auf deinem PC mit den Berechtigungen deines Benutzerkontos ausgeführt. VILauncher überprüft keine Projekte und übernimmt keine Gewähr für sie.",
    "openSource": "Quellcode lesen",
    "before": "Vor der Installation",
    "points": {
      "check": "Prüfe, ob es wirklich das gewünschte Projekt ist: Vergleiche Autor und Link mit der ursprünglichen Ankündigung.",
      "changes": "Der Autor kann den Code jederzeit ändern. Jedes Update übernimmt diese Änderungen. Ein Projekt, dem du heute vertraust, kann morgen anders sein.",
      "fixes": "Führe niemals ein Programm oder eine ZIP-Datei aus Kommentaren oder Issues als vermeintliche „Reparatur“ aus. VILauncher kompiliert aus dem Quellcode und benötigt so etwas nicht.",
      "unsure": "Wenn du unsicher bist, lies den Code oder warte vor der Installation auf Erfahrungsberichte anderer."
    },
    "accept": "Ich vertraue dem Autor dieses Projekts und möchte seinen Code kompilieren und ausführen."
  }
} satisfies Translation<typeof en>
