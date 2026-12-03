import type en from "../en/format"
import type { Translation } from "../../types"

export default {
  "stage": {
    update_failed: "Update fehlgeschlagen",
    failed: "Fehlgeschlagen",
    "downloading": "Download…",
    "building": "Kompilierung…",
    "warming": "Vorbereitung…",
    "installing_tools": "Installation…",
    "uninstalling": "Deinstallation…",
    "moving": "Verschieben…",
    "importing": "Import…",
    "checking": "Prüfung…",
    "queued": "In Warteschlange",
    "playing": "Spiel läuft"
  },
  "mode": {
    "fast": {
      "label": "Schnell",
      "detail": "Series S mit halber Auflösung und Speichersparmodus: für 8-GB-Grafikkarten oder 16 GB RAM"
    },
    "balanced": {
      "label": "Ausgewogen",
      "detail": "Series S mit drei Vierteln der Auflösung, an deinen Bildschirm angepasst"
    },
    "best": {
      "label": "Beste Qualität",
      "detail": "Series X mit voller Auflösung, an deinen Bildschirm angepasst"
    }
  },
  "output": {
    "default": "Spielstandard",
    "screen": "An Bildschirm anpassen (16:9)"
  },
  "memory": {
    "Normal": "Normal",
    "Light": "Sparsam (16 GB RAM)",
    "VeryLight": "Sehr sparsam (unschärfere Texturen)"
  },
  "theme": {
    "dark": "Dunkel",
    "light": "Hell",
    "calm": "Ruhig",
    "paws": "Pfoten"
  },
  "sort": {
    "personalFps": "Eigene FPS",
    "listing": "VIPortLive-Reihenfolge",
    "name": "Name",
    "fps": "Bildrate",
    "stars": "Sterne",
    "commits": "Neueste Commits"
  },
  "compat": {
    "gpu": "Grafikkarte",
    "ram": "Arbeitsspeicher",
    "vram": "Grafikspeicher",
    "commit": "Commit-Limit",
    "noCommitUsage": "Der Autor hat keinen Spitzenwert für den zugesicherten virtuellen Speicher angegeben",
    "commitUnknown": "Das Commit-Limit dieses PCs für zugesicherten virtuellen Speicher konnte nicht ermittelt werden",
    "commitAbove": "Über dem vom Autor gemeldeten Spitzenwert von {amount}, mit ausreichend Reserve",
    "commitBelow": "Unter dem vom Autor gemeldeten Spitzenwert von {amount} zuzüglich Sicherheitsreserve",
    "madeForYours": "Für {vendor}-Grafikkarten wie deine ausgelegt",
    "madeFor": "Für {cards}-Grafikkarten ausgelegt",
    "noCards": "Der Autor hat keine unterstützten Grafikkarten angegeben",
    "noUsage": "Kein Speicherbedarf angegeben",
    "reported": "Der Autor hat etwa {amount} angegeben",
    "above": "Über den vom Autor angegebenen {amount}",
    "close": "Nahe an den vom Autor angegebenen {amount}",
    "below": "Unter den vom Autor angegebenen {amount}",
    "headline": {
      "card": "Für {cards} ausgelegt: Mit deiner Grafikkarte startet der Build möglicherweise nicht oder läuft langsam.",
      "memory": "Auf deinem PC läuft der Build möglicherweise langsam: Auf dem PC des Autors benötigte er mehr Speicher.",
      "close": "Nahe an der Ausstattung deines PCs: Der Build läuft möglicherweise etwas langsamer als beim Autor.",
      "good": "Laut den Angaben des Autors passt der Build gut zu deinem PC.",
      "unknown": "Es fehlen noch Angaben für einen Vergleich mit deinem PC."
    },
    "warning": {
      "card": "Für {cards}-Grafikkarten ausgelegt, nicht für {vendor}",
      "ram": "Benötigte auf dem PC des Autors {used} Arbeitsspeicher; dein PC hat {have}",
      "vram": "Benötigte auf dem PC des Autors {used} Grafikspeicher; dein PC hat {have}",
      "commit": "Spitzenwert des zugesicherten virtuellen Speichers: {used}; das Commit-Limit dieses PCs beträgt {have}",
      "close": "Nahe an den Grenzen deines PCs: Der Build läuft möglicherweise etwas langsamer"
    }
  }
} satisfies Translation<typeof en>
