import type en from "../en/shell"
import type { Translation } from "../../types"

export default {
  "unlocked": "Ein neues Design ist freigeschaltet. Du findest es in den Einstellungen unter Erscheinungsbild.",
  "notifications": "Benachrichtigungen",
  "nav": {
    "label": "Seiten",
    "library": "Bibliothek",
    "settings": "Einstellungen"
  },
  "search": "Bibliothek durchsuchen",
  "list": {
    "label": "Projekte",
    "loadFailed": "Die Projektliste konnte nicht geladen werden.",
    "noMatch": "Kein Projekt passt zu „{query}“.",
    "noneForCard": "Für diese Grafikkarte gibt es noch keine Projekte.",
    "clearSearch": "Suche zurücksetzen",
    "showAllCards": "Alle Grafikkarten anzeigen",
    "import": "Repository oder Build importieren",
    "sections": {
      "custom": "Deine Repositories",
      "installed": "Installiert",
      "all": "Alle Projekte"
    }
  },
  "filter": {
    "button": "Filtern und sortieren",
    "buttonOn": {
      "one": "Filtern und sortieren, {count} aktiv",
      "other": "Filtern und sortieren, {count} aktiv"
    },
    "showTakenDown": "Zurückgezogene Projekte anzeigen",
    "sort": "Sortieren",
    "tier": "Kategorie",
    "tiers": {
      "all": "Alle",
      "tracked": "Beobachtet",
      "watchlist": "Merkliste"
    },
    "cards": "Grafikkarten",
    "allCards": "Alle",
    "advanced": "Erweitert: nach PC-Ausstattung",
    "reset": "Filter zurücksetzen",
    "specHint": "Builds werden anhand dieser Werte eingeschätzt. Lass ein Feld leer, um den erkannten Wert zu verwenden.",
    "ram": "Arbeitsspeicher (GB)",
    "vram": "Grafikspeicher (GB)"
  },
  "row": {
    "takenDown": "Zurückgezogen · auf VIPortLive öffnen",
    "keptCopy": "Zurückgezogen · installierte Kopie behalten",
    "update": "Update verfügbar",
    "imported": "Importierter Build",
    "installedByLink": "Installiert · per Link hinzugefügt",
    "byLink": "Per Link hinzugefügt",
    "notMeasured": "Noch nicht gemessen",
    "verified": "Verifiziert"
  },
  "job": {
    "log": "Build-Log",
    "dismiss": "Ausblenden"
  },
  "window": {
    "minimise": "Minimieren",
    "maximise": "Maximieren",
    "restore": "Wiederherstellen"
  },
  "update": {
    "out": "VILauncher {tag} ist verfügbar",
    "outHint": "Jetzt aktualisieren oder später über die Seitenleiste.",
    "notes": "Hinweise",
    "downloading": "{tag} wird heruntergeladen",
    "ready": "{tag} ist bereit",
    "restart": "Jetzt neu starten",
    "failed": "Update auf {tag} fehlgeschlagen",
    "page": "Downloadseite"
  }
} satisfies Translation<typeof en>
