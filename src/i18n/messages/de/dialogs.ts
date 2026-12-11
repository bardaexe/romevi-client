import type en from "../en/dialogs"
import type { Translation } from "../../types"

export default {
  /** Add a build › On this PC (found-builds.tsx). */
  found: {
    tab: "Auf diesem PC",
    hint: "Wähle einen Ordner mit Builds, die du schon hast, etwa Downloads. VILauncher sucht zwei Ordner tief nach Builds der Projekte aus seiner Liste und nutzt sie dort, wo sie sind: Nichts wird kopiert oder verschoben.",
    scanning: "Suche nach Builds…",
    none: "In diesem Ordner sind keine Builds der Projekte aus der Liste.",
    inPlace: "Angehakte Builds werden dort genutzt, wo sie sind. Entfernst du später einen, verschwindet er nur aus VILauncher; der Ordner bleibt.",
    checkout: "Git-Checkout, noch nicht gebaut",
    checkoutBuilt: "Git-Checkout mit Build",
    program: "Programmordner",
    guess: "Am Ordnernamen erkannt, prüfe, ob es dieses Projekt ist",
    installed: "Schon installiert",
    duplicate: "Auch in einem anderen Ordner gefunden",
    added: {"one": "{count} Build hinzugefügt", "other": "{count} Builds hinzugefügt"},
    add: {"one": "{count} Build hinzufügen", "other": "{count} Builds hinzufügen"},
    choose: "Ordner wählen…",
    another: "Anderer Ordner…",
    pick: "Builds in einem Ordner finden",
  },
  "import": {
    "title": "Projekt importieren",
    "description": "Füge ein Projekt per Git-Link oder Download-Link hinzu, oder einen fertigen Windows-Build aus einer ZIP-Datei.",
    "what": "Was möchtest du importieren?",
    "link": "Link",
    "zip": "Build-ZIP",
    "add": "Zur Bibliothek hinzufügen",
    "added": "Zu deiner Bibliothek hinzugefügt",
    "chooseZip": "ZIP auswählen…",
    "pickZip": "Build-ZIP importieren",
    "hosts": "Ein Git-Repository (GitHub, GitLab, Codeberg, Gitea oder dein eigener Server) oder ein öffentlicher Download: eine ZIP-Datei, ein Programm oder Setup, ein GitHub-Release, Google Drive, Dropbox oder ein Download-Manifest.",
    "zipHint": "Eine ZIP-Datei mit einem Windows-Programm und seinen Dateien. VIctory-Builds (victory.exe) starten mit deinen Spieldateien; andere Programme starten eigenständig.",
    "trust": "VILauncher kompiliert diesen Code und führt ihn auf deinem PC aus. Füge nur Projekte von Personen hinzu, denen du vertraust: Es gibt gefälschte Repositories mit Schadsoftware.",
    "checking": "Link wird geprüft…",
    "download": "Herunterladen und hinzufügen",
    "downloading": "{name} wird heruntergeladen",
    "files": "Dateien unter diesem Link",
    "from": "{host} · Version {version}",
    "matched": "Für deine {maker}-Grafikkarte ausgewählt.",
    "neutral": "Keine davon ist für deine Grafikkarte gemacht, daher wurde die ausgewählt, die an keinen Hersteller gebunden ist.",
    "unsure": "Es ließ sich nicht erkennen, welche Datei zu deiner Grafikkarte passt. Wähle eine aus.",
    "system": "Der Build für die Windows-Version und den Prozessor dieses PCs wurde ausgewählt.",
    "offVendor": "Für {maker}-Karten gemacht; dieser PC hat eine {pc}-Karte.",
    "helper": "Gehört zum Build (ein Launcher oder Skripte)",
    "noMaker": "An keinen Kartenhersteller gebunden",
    "severalMakers": "Nennt mehr als einen Kartenhersteller",
    "size": "{mb} MB",
    "why": {
      "dll": "Enthält {maker}-Dateien ({detail})",
      "program": "Sein Programm nutzt {maker}-Dateien ({detail})",
      "cargo": "Mit {maker}-Unterstützung gebaut ({detail})",
      "name": "Nach {maker} benannt ({detail})",
      "key": "Für {maker} aufgeführt ({detail})",
      "text": "Die Hinweise nennen {maker} ({detail})"
    },
    "format": {
      "zip": "ZIP",
      "program": "Programm",
      "setup": "Setup",
      "msi": "Installer"
    },
    "makers": {
      "nvidia": "NVIDIA",
      "amd": "AMD",
      "intel": "Intel"
    }
  },
  "uninstall": {
    "title": "{name} deinstallieren?",
    "titleUnknown": "Dieses Projekt deinstallieren?",
    "description": "Löscht den heruntergeladenen Quellcode, den Build und seinen Shader-Cache. Deine Spielstände bleiben erhalten. Du kannst das Projekt später erneut installieren."
  },
  "bulk": {
    "title": {
      "install": "Diese Projekte installieren?",
      "update": "Diese Projekte aktualisieren?",
      "warm": "Shader dieser Projekte vorbereiten?",
      "uninstall": "Diese Projekte deinstallieren?"
    },
    "description": {
      "install": "Die Projekte werden nacheinander heruntergeladen und kompiliert. Ihre Build-Skripte und ihr Code werden auf diesem PC ausgeführt. Jeder Build dauert mehrere Minuten. Schlägt einer fehl, geht es mit den übrigen weiter.",
      "update": "Die Projekte werden nacheinander erneut heruntergeladen und kompiliert. Ihre Build-Skripte und ihr Code werden auf diesem PC ausgeführt. Jeder Build dauert mehrere Minuten. Der jeweils vorherige Build wird für eine einmalige Wiederherstellung aufbewahrt. Noch nicht in einem Git-Commit gespeicherte Änderungen im Projektordner werden zuerst als Patch-Datei gesichert. Deine Spielstände werden nicht verändert. Schlägt ein Build fehl, geht es mit den übrigen weiter.",
      "warm": "Die Projekte übersetzen nacheinander die Shader des Spiels in ihren Cache. Beim ersten Mal dauert das mehrere Minuten pro Projekt, mit aktivierten GPU-Pipelines mehrere Stunden.",
      "uninstall": "Löscht für jedes Projekt den heruntergeladenen Quellcode, den Build und den Shader-Cache. Deine Spielstände bleiben erhalten. Du kannst die Projekte später erneut installieren."
    },
    "remove": "{name} aus der Liste entfernen",
    "back": "Zurück",
    "trust": {
      "body": "Einige dieser Projekte wurden noch nie installiert. Bei der Installation wird ihr Quellcode heruntergeladen, kompiliert und auf deinem PC mit den Berechtigungen deines Benutzerkontos ausgeführt. VILauncher überprüft keine Projekte und übernimmt keine Gewähr für sie.",
      "accept": "Ich vertraue den Autoren dieser Projekte und möchte ihren Code kompilieren und ausführen."
    }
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
    "needed": "Vor dem Spielstart sind noch einige Vorbereitungen nötig. VILauncher kann das meiste davon für dich einrichten.",
    "notNow": "Nicht jetzt",
    "tools": {
      "title": "Build-Werkzeuge",
      "checking": "Git, Rust und die C++-Build-Werkzeuge werden überprüft…",
      "ready": "Git, Rust und die C++-Build-Werkzeuge sind bereit.",
      "missing": "Es fehlt: {tools}. Installation über winget; Windows fragt nach deiner Erlaubnis.",
      "installing": "Wird installiert",
      "missingMac": "Es fehlt: {tools}. VILauncher installiert die Xcode Command Line Tools und Rust (rustup).",
      "missingLinux": "Es fehlt: {tools}. VILauncher richtet Rust mit rustup ein; Git und ein C-Compiler kommen aus der Paketverwaltung des Systems."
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
    "title": "Wie möchtest du das Projekt starten?",
    "description": "Wähle einmal aus: VILauncher merkt sich die Auswahl für dieses Projekt.",
    "current": "Aktuelle Einstellungen",
    "currentDetail": "Startargumente und Umgebungsvariablen beibehalten."
  },
  "saves": {
    "where": {
      "continue": "Dein Spielstand liegt in",
      "fresh": "Ein neues Speicherprofil kommt nach",
      "copy": "Startet mit einer Kopie von",
    },
    "title": "Spielstand auswählen",
    "description": "Neue Spiele und Spielstandkopien überschreiben deinen bisherigen Fortschritt nicht.",
    "tabs": {
      "label": "Spielstände",
      "thisBuild": "Dieser Build",
      "otherBuilds": "Andere Builds",
      "favorites": "Favoriten"
    },
    "looking": "Spielstände werden gesucht",
    "emptyOther": "Hier erscheinen Spielstände aus anderen Builds, sobald du mit ihnen einen Spielstand erstellt hast.",
    "emptyFavorites": "Wähle einen Spielstand aus und füge ihn zu den Favoriten hinzu, um einen Checkpoint zu sichern.",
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
