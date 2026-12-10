import type en from "../en/shell"
import type { Translation } from "../../types"

export default {
  "unlocked": "Ein neues Design ist freigeschaltet. Du findest es in den Einstellungen unter Erscheinungsbild.",
  "notifications": "Benachrichtigungen",
  "nav": {
    "builds": "Builds",
    "mods": "Mods",
    "label": "Seiten",
    "library": "Bibliothek",
    "settings": "Einstellungen"
  },
  "search": "Bibliothek durchsuchen",
  "list": {
    "title": "Meine Bibliothek",
    "fold": "Bibliothek einklappen",
    "unfold": "Bibliothek anzeigen",
    "label": "Projekte",
    "loadFailed": "Die Projektliste konnte nicht geladen werden.",
    "noMatch": "Kein Projekt passt zu „{query}“.",
    "noneForCard": "Für diese Grafikkarte gibt es noch keine Projekte.",
    "clearSearch": "Suche zurücksetzen",
    "showAllCards": "Alle Grafikkarten anzeigen",
    "import": "Build hinzufügen",
    "sections": {
      "favorites": "Favoriten",
      "watched": "Beobachtet",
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
    "advanced": "Erweiterte Hardware-Filter",
    "reset": "Filter zurücksetzen",
    "specHint": "Die Eignung der Builds wird anhand dieser Werte bewertet. Lass ein Feld leer, um den automatisch erkannten Wert zu verwenden.",
    "ram": "Arbeitsspeicher (GB)",
    "vram": "Grafikspeicher (GB)"
  },
  "support": {
    "title": "Gefällt dir VILauncher?",
    "open": "Spendier mir einen Kaffee",
    "never": "Nicht mehr anzeigen"
  },
  "row": {
    "mayNotRun": "Läuft auf diesem PC möglicherweise nicht gut",
    "badgeDown": "ZURÜCKGEZOGEN",
    "badgeUpdate": "UPDATE",
    "takenDown": "Zurückgezogen · auf VIPortLive öffnen",
    "keptCopy": "Zurückgezogen · installierte Kopie behalten",
    "update": "Update verfügbar",
    "imported": "Importierter Build",
    "installedByLink": "Installiert · per Link hinzugefügt",
    "byLink": "Per Link hinzugefügt",
    "notMeasured": "Noch nicht gemessen",
    "verified": "Verifiziert",
    "mirror": "Spiegel",
    "otherSystem": "Für {system}"
  },
  "bulk": {
    "updateAll": "Alle aktualisieren ({count})",
    "toolbar": "Ausgewählte Projekte",
    "picked": {
      "one": "{count} ausgewählt",
      "other": "{count} ausgewählt"
    },
    "clear": "Auswahl aufheben",
    "pick": "Auswählen",
    "unpick": "Abwählen",
    "action": {
      "install": "Installieren",
      "update": "Aktualisieren",
      "warm": "Shader vorbereiten",
      "uninstall": "Deinstallieren"
    },
    "selected": {
      "install": "Auswahl installieren ({count})",
      "update": "Auswahl aktualisieren ({count})",
      "warm": "Shader vorbereiten ({count})",
      "uninstall": "Auswahl deinstallieren ({count})"
    },
    "favoriteAll": "Alle zu Favoriten hinzufügen",
    "unfavoriteAll": "Alle aus Favoriten entfernen",
    "watchAll": "Alle beobachten",
    "unwatchAll": "Keines mehr beobachten",
    "running": {
      "install": "Installation {at} von {total}",
      "update": "Update {at} von {total}",
      "warm": "Vorbereitung {at} von {total}",
      "uninstall": "Deinstallation {at} von {total}"
    },
    "finished": "Abgeschlossen: {done} von {total}",
    "failed": "{name}: fehlgeschlagen, siehe Projekt-Log",
    "notStarted": "{name}: {reason}",
    "stopRest": "Noch wartende Vorgänge stoppen",
    "moveUp": "Nach oben",
    "moveDown": "Nach unten",
    "remove": "Aus der Warteschlange nehmen"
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
    "page": "Downloadseite",
    "limited": "GitHub begrenzt derzeit Anfragen aus deinem Netzwerk. Versuche es nach {time} erneut oder lade das Update von der Release-Seite herunter.",
    "preparing": "Update wird vorbereitet…",
    "fetching": "Update wird heruntergeladen…",
    "installing": "Update wird installiert…",
    "restarting": "Neustart läuft…",
    "unfinished": "Das Update wurde nicht abgeschlossen",
    "progress": "{got} von {total}",
    "notNow": "Nicht jetzt"
  },
  "offline": {
    "title": "{drives} ist nicht verbunden.",
    "body": "Es enthält {folders}. Installationen, Updates, Spielen und Spielstände, die sie nutzen, funktionieren erst wieder, wenn du es wieder anschließt oder andere Ordner wählst.",
    "change": "Ordner ändern",
    "folders": {
      "install": "deinen Installationsordner",
      "cache": "deinen Shader-Cache-Ordner",
      "saves": "deinen Spielstandordner",
      "game": "deine Spieldateien"
    }
  }
} satisfies Translation<typeof en>
