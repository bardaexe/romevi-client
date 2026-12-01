import type en from "../en/bench"
import type { Translation } from "../../types"

export default {
  "unit": {
    "fps": "{value} FPS",
    "gb": "{value} GB",
    "seconds": "{value} s",
    "minutes": "{value} min",
    "hoursMinutes": "{hours} h {minutes} min",
    "percent": "{value} %",
    "yes": "Ja",
    "no": "Nein",
    "unknown": "Unbekannt"
  },
  "report": {
    "title": "Letzte Sitzungen",
    "intro": "Die Messwerte werden lokal anhand der Ausgaben des Builds erfasst. Diese Daten verlassen den PC nur, wenn du eine Sitzung teilst.",
    "empty": "Noch keine Sitzungen vorhanden. Nach jeder Spielsitzung mit diesem Build erscheint hier ein Bericht.",
    "build": "Build {build}",
    "buildUnknown": "Build nicht aufgezeichnet",
    "length": "Dauer",
    "exit": {
      "ok": "Regulär geschlossen",
      "crash": "Abgestürzt",
      "stopped": "Im Launcher gestoppt",
      "killed": "Vom System beendet",
      "unknown": "Art der Beendigung unbekannt"
    },
    "more": "Details",
    "less": "Details ausblenden",
    "fps": {
      "avg": "Durchschnitt",
      "med": "Median",
      "p5": "5-%-Low",
      "p1": "1-%-Low",
      "readings": {
        "one": "{count} Messwert, nach den ersten 2 Minuten",
        "other": "{count} Messwerte, nach den ersten 2 Minuten"
      },
      "notMeasured": "Bildrate nicht gemessen: Dieser Build gibt keine Bildraten-Messwerte aus.",
      "lowsNote": "Die Low-Werte basieren auf Renderer-Messwerten, die jeweils mehrere Frames mitteln. Sie sind daher glatter als Werte eines Frametime-Werkzeugs.",
      "bands": "Zeit je FPS-Bereich",
      "band": {
        "b60": "Ab 60",
        "b30": "30 bis 60",
        "b20": "20 bis 30",
        "b10": "10 bis 20",
        "b5": "5 bis 10",
        "b0": "Unter 5 (Standbilder)"
      }
    },
    "memory": {
      "title": "Speicher",
      "ram": "RAM-Spitzenwert des Spiels",
      "vram": "Grafikspeicher-Spitzenwert",
      "vramNote": "Stichprobenmessung, ungefähr",
      "limit": "Limit der Grafikkarte erreicht"
    },
    "tel": {
      "title": "Angaben des Builds",
      "none": "Dieser Build meldet keine dieser Angaben.",
      "rv": "Renderer",
      "ttff": "Zeit bis zum ersten Frame",
      "shp": "Shader-Vorbereitung vor dem Spielen",
      "pcache": "Pipeline-Cache-Trefferquote",
      "pcacheDetail": "{loaded} von {total} Pipelines aus dem Cache",
      "prefused": "Abgelehnte Pipelines (Speichermangel)",
      "prej": "Zurückgewiesene Pipeline-Cache-Einträge",
      "mguard": "Warnungen der Speicherüberwachung",
      "devrm": "Treiber-Resets",
      "dips": "Einbrüche unter die Hälfte des Medians",
      "clean": "Keine abgelehnten Pipelines, zurückgewiesenen Cache-Einträge, Speicherwarnungen oder Treiber-Resets."
    },
    "diag": {
      "title": "Diagnose",
      "kp": "Aufgetretene bekannte Probleme",
      "kpNone": "Keine bekannten Probleme aufgetreten.",
      "fix": "Angewendete Korrekturen",
      "agi": "Agility SDK",
      "switches": {
        "one": "{count} vom Launcher gesetzte Umgebungsvariable",
        "other": "{count} vom Launcher gesetzte Umgebungsvariablen"
      }
    },
    "compare": {
      "title": "Dieser Build im Vergleich zum vorherigen",
      "intro": "Deine letzte Sitzung mit {previous} im Vergleich zu dieser Sitzung mit {current}.",
      "metric": "Messgröße",
      "before": "Vorheriger Build",
      "after": "Dieser Build",
      "ending": "Art der Beendigung"
    },
    "share": "Diese Sitzung teilen…",
    "shareNoBuild": "Der Build dieser Sitzung wurde nicht aufgezeichnet, zum Beispiel bei einem älteren ZIP-Import. Die Sitzung kann deshalb nicht geteilt werden."
  },
  "share": {
    "title": "Diese Sitzung teilen",
    "intro": "Öffnet ein neues GitHub-Issue mit den Daten dieser Sitzung. Es wird erst etwas übermittelt, wenn du das Formular dort absendest.",
    "publicTitle": "Das Issue ist öffentlich und mit deinem GitHub-Konto verknüpft",
    "publicBody": "Alle können es lesen und sehen deinen GitHub-Namen daneben. Ergebnisse werden erst nach Berichten mehrerer Spieler veröffentlicht. Das dient der Verlässlichkeit und ist keine Anonymisierung.",
    "contains": "Enthaltene Daten",
    "items": {
      "build": "Das Projekt und der Build-Commit oder ZIP-Fingerabdruck (ein privates Repository nur als Hash)",
      "pc": "Deine Grafikkarte, dein Prozessor, RAM und Grafikspeicher in ganzen GB sowie Betriebssystem und Version",
      "cfg": "Die Einstellungen, mit denen der Launcher den Build gestartet hat",
      "fps": "Die Bildratenwerte und FPS-Bereiche aus dem Bericht",
      "run": "Sitzungsdauer, Art der Beendigung, Speicherspitzen, Angaben des Builds und bekannte Probleme"
    },
    "notIn": "Keine Namen, Ordner, Seriennummern oder Spielstände. Namen und Ordner auf diesem PC werden entfernt, bevor etwas angezeigt wird.",
    "payload": "Der genaue Text",
    "hidden": "Im Screenshot-Modus ausgeblendet",
    "copy": "Kopieren",
    "copied": "Kopiert",
    "clipboardNote": "Dieser Text wird auch in die Zwischenablage kopiert. Er ist diesmal zu lang für den Link. Füge ihn deshalb in das erste Feld des Formulars ein.",
    "log": "Auch mein Log zum Anhängen speichern",
    "logHint": "Speichert die letzten 2.000 Zeilen des Sitzungs-Logs ohne Namen und Ordnerpfade, damit du es in das Issue ziehen kannst.",
    "logOlder": "Nur das Log der neuesten Sitzung bleibt erhalten. Jeder Spielstart ersetzt es; das Log dieser Sitzung ist nicht mehr vorhanden.",
    "logSaved": "Log gespeichert. Ziehe es in das Issue:",
    "open": "Auf GitHub öffnen",
    "opened": "Das Issue-Formular ist im Browser geöffnet, der Text liegt in deiner Zwischenablage."
  },
  "prompt": {
    "title": "Diese Sitzung mit anderen Spielern teilen?",
    "body": "{name}: Dein Bericht steht im Tab „Aktivität“. Beim Teilen öffnet sich ein öffentliches GitHub-Issue, das du zuerst lesen kannst.",
    "never": "Nie fragen",
    "neverDone": "Du wirst nicht erneut gefragt. Du kannst Sitzungen weiterhin über den jeweiligen Bericht teilen."
  },
  "settings": {
    "neverAsk": "Nicht nach dem Teilen von Sitzungen fragen",
    "neverAskHint": "Nach einer Sitzung kann VILauncher fragen, ob du sie teilen möchtest. Du entscheidest selbst im Sitzungsbericht, ob du eine Sitzung teilen möchtest. Es werden keine Daten automatisch übermittelt."
  },
  "community": {
    "title": "Spieler mit ähnlicher Grafikkarte",
    "loading": "Geteilte Ergebnisse werden gesucht",
    "missing": "Geteilte Ergebnisse wurden noch nicht heruntergeladen. Sie stammen von der öffentlichen Benchmark-Seite und werden alle 6 Stunden aktualisiert.",
    "noCard": "Auf diesem PC wurde keine Grafikkarte zum Abgleich gefunden.",
    "noBuckets": "Für dieses Projekt hat noch niemand eine Sitzung geteilt.",
    "yourClass": "Deine Grafikkarte: {gpu}",
    "tierNote": "Für dein genaues Grafikkartenmodell liegen noch zu wenige Ergebnisse vor. Deshalb werden hier Werte ähnlich leistungsfähiger Grafikkarten angezeigt.",
    "level": {
      "full": "Ausreichende Daten",
      "early": {
        "one": "Vorläufige Daten: {count} Spieler",
        "other": "Vorläufige Daten: {count} Spieler"
      },
      "none": "Noch nicht genügend Daten"
    },
    "levelNote": {
      "full": "{players} Spieler auf {pcs} PCs.",
      "early": "Erste Ergebnisse ab {early} Spielern, vollständige Ergebnisse ab {accounts} Spielern auf {pcs} PCs.",
      "none": "Bisher {players} von {accounts} Spielern."
    },
    "median": "Median der Bildrate",
    "iqr": "Mittlere 50 %: {low} bis {high} FPS",
    "p1": "1-%-Low der Messwerte",
    "crashes": "Abstürze pro Stunde",
    "hours": {
      "one": "über {count} Stunde",
      "other": "über {count} Stunden"
    },
    "ram": "RAM-Verbrauch (Median)",
    "vram": "VRAM-Verbrauch (Median)",
    "vramLimit": "{value} % erreichten das Limit der Grafikkarte",
    "ttff": "Zeit bis zum ersten Frame",
    "pcache": "Pipeline-Cache-Trefferquote",
    "commits": "Berücksichtigte Commits",
    "yourBuild": "dein Build",
    "notYourBuild": "Diese Werte stammen von {build}, nicht von deinem installierten Build.",
    "otherClasses": "Andere Grafikkarten",
    "compare": "Build-Vergleich",
    "build": "Build",
    "players": "Spieler",
    "cfg": "Einstellungen: {cfg}",
    "cfgFg": "Frame Generation",
    "cfgRt": "Raytracing",
    "cfgNative": "Kein Upscaler",
    "cfgUpUnknown": "Upscaler unbekannt",
    "trackerNote": "Die Bildrate in der Projektübersicht stammt vom Projekt-Tracker. Die hier angezeigten Werte wurden von den Launchern der Spieler gemessen.",
    "readingsNote": "Der 1%-Low-Wert basiert hier auf den Messwerten des Renderers, nicht auf einzelnen Frames.",
    "updated": "Aktualisiert: {date}"
  }
} satisfies Translation<typeof en>
