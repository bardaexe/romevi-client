import type en from "../en/legal"
import type { Translation } from "../../types"

export default {
  "notice": {
    "title": "Bevor du beginnst",
    "intro": "VILauncher ist eine Projektverwaltung. Er bündelt Community-Projekte und lädt sie herunter, kompiliert und startet sie, damit du das nicht von Hand erledigen musst. Das ist sein einziger Zweck.",
    "points": {
      "game": "<b>Du musst das Spiel selbst bereitstellen.</b> VILauncher enthält, lädt, hostet oder verbreitet keine Spiele, Spiel-Builds, ausführbaren Spieldateien, Spieldaten oder sonstigen urheberrechtlich geschützten Spielinhalte. Er funktioniert nur mit einer Spielkopie, die dir gehört und die du selbst aus einem Ordner auf deinem PC bereitstellst. Ohne diese Kopie kann er kein Projekt ausführen, das dieses Spiel benötigt.",
      "responsibility": "<b>Du trägst die Verantwortung.</b> Die verwalteten Projekte sind Drittsoftware von anderen Personen. VILauncher lädt ihren Quellcode von den Veröffentlichungsorten ihrer Autoren, kompiliert ihn und führt ihn auf deinen Wunsch auf deinem PC aus. Er prüft, zertifiziert oder garantiert kein Projekt. Du allein entscheidest, was du hinzufügst, installierst, kompilierst und ausführst. Dafür und für alle Folgen trägst du allein die Verantwortung, auch hinsichtlich deines PCs, deiner Daten, deiner Konten und der Rechte anderer. Dazu gehört, dass du zur Nutzung der bereitgestellten Spieldateien berechtigt bist und die für dich geltenden Gesetze, Lizenzen und Bedingungen einhältst.",
      "code": "<b>Ausführen von Code.</b> Beim Kompilieren eines Projekts werden dessen Build-Skripte ausgeführt und sein Code übersetzt. Beim Starten wird sein Programm ausgeführt. Beides kann Dateien lesen und ändern, auf die du Zugriff hast, das Netzwerk und deine Hardware nutzen. VILauncher zeigt diese Warnungen vor dem ersten Import eines Repositories oder einer ZIP-Datei, vor einem Update und bevor ein KI-Agent handeln darf. Ob du eine Warnung akzeptierst, ist deine Entscheidung und deine Verantwortung.",
      "warranty": "<b>Keine Gewährleistung.</b> VILauncher ist freie Software und wird ohne jegliche ausdrückliche oder stillschweigende Gewährleistung „wie besehen“ bereitgestellt, wie in den Abschnitten 15 und 16 der GNU General Public License Version 3 festgelegt. Seine Autoren und Mitwirkenden haften nicht für Schäden oder Verluste durch die Nutzung von VILauncher oder der von ihm verwalteten Projekte.",
      "affiliation": "<b>Keine Verbindung zu Spieleherstellern.</b> VILauncher und das VIPortLive-Team sind weder mit Rockstar Games, Take-Two Interactive noch mit anderen Spieleherausgebern oder -entwicklern verbunden oder von ihnen unterstützt. Dies gilt auch für den Herausgeber des Spiels, auf das diese Community-Projekte abzielen. Spieltitel, Namen und Marken gehören ihren jeweiligen Inhabern. Projektnamen und Beschreibungen gehören ihren Autoren.",
      "licence": "<b>Lizenz und Forks.</b> VILauncher steht unter der GNU General Public License Version 3 oder neuer (siehe LICENSE). Du darfst ihn unter dieser Lizenz forken, ändern und weitergeben. Jede weitergegebene Version muss unter der GPL bleiben, den Quellcode enthalten, Urheberrechts- und Lizenzhinweise beibehalten, die Autoren nennen und Änderungen kennzeichnen. VILauncher ist ein Fork von Mandyhub; die Urheberrechts- und Mitwirkendenhinweise von Mandyhub bleiben erhalten.",
      "takedowns": "<b>Zurückgezogene Projekte.</b> Wenn ein Projekt zurückgezogen wird, kennzeichnet VIPortLive es und VILauncher blendet es standardmäßig aus. Du kannst es einblenden; es öffnet dann jedoch die VIPortLive-Seite und kann im Launcher weder installiert noch aktualisiert werden. Eine bereits installierte Kopie bleibt auf deinem PC: Sie wird weiterhin angezeigt und kann gespielt werden. Der Launcher prüft ihr Repository nicht mehr auf Updates und lädt nichts mehr daraus. VILauncher hostet keinen Projektcode. Anfragen zur Entfernung von Code sind deshalb an dessen Hoster zu richten, Anfragen zur Projektliste an VIPortLive.",
      "data": "<b>Deine Daten.</b> Einstellungen, Spielstände und Projekte liegen auf deinem PC in den in der README genannten Ordnern. VILauncher übermittelt keine personenbezogenen Daten. Die Schaltfläche für Fehlerberichte erstellt den Text auf deinem PC und öffnet eine GitHub-Issue-Seite. Du entscheidest, ob du den Bericht absendest, und kannst ihn vorher lesen. Namen und deine Ordnerpfade werden vor der Anzeige aus den Berichten entfernt."
    },
    "closing": "Mit der Nutzung von VILauncher bestätigst du, dass du diese Hinweise gelesen hast und ihnen zustimmst.",
    "translationNote": "Diese Übersetzung dient nur der Verständlichkeit. Bei Abweichungen ist die englische Fassung maßgeblich.",
    "agree": "Verstanden und einverstanden",
    "quit": "Beenden"
  },
  "responsibility": {
    "risks": "Mögliche Folgen",
    "accept": "Ich verstehe die Folgen und übernehme die Verantwortung für diesen Vorgang auf meinem PC.",
    "importRepo": {
      "title": "Bevor du dieses Projekt importierst",
      "body": "Beim Importieren eines Repositories wird dessen Code auf diesen PC heruntergeladen und ausgeführt. Seine Build-Skripte und die erstellten Programme können Dateien lesen und ändern, auf die du Zugriff hast, das Netzwerk und deine Grafikkarte nutzen. VILauncher prüft die Spieldateien des Repositories und die Liste verifizierter Projekte, kann unbekannten Code aber nicht sicher machen. Importiere nur Repositories, denen du vertraust, und lies den Code, wenn du kannst.",
      "risks": {
        "build": "Build-Skripte werden ausgeführt und der Code wird kompiliert.",
        "download": "Weiterer Code und zusätzliche Werkzeuge können heruntergeladen werden.",
        "write": "Es kann in alle Ordner geschrieben werden, für die dein Benutzerkonto Schreibrechte hat.",
        "saves": "Die von VILauncher verwalteten Spielstände liegen getrennt und werden beim Import nicht verändert. Der Code des Projekts selbst könnte sie jedoch verändern."
      }
    },
    "agentAccess": {
      "title": "KI-Unterstützung für Builds zulassen?",
      "body": "Wenn du dies aktivierst, dürfen KI-Agenten wie Claude Code oder opencode Logs und Projekte dieses Launchers lesen. Mit deiner Bestätigung für jeden Schritt dürfen sie außerdem Patches auf den Quellcode eines Projekts anwenden und seinen Build ausführen. Ein Agent kann Fehler machen; sein Patch wird auf diesem PC ausgeführt.",
      "risks": {
        "read": "Agenten lesen Logs und Ordnernamen. Dein Benutzername wird aus den angezeigten Informationen entfernt.",
        "scope": "Patches betreffen nur den eigenen Quellcodeordner eines Projekts.",
        "confirm": "Jede Änderung braucht deine Bestätigung. Es wird nichts committet oder gepusht.",
        "off": "Du kannst diese Funktion jederzeit ausschalten."
      }
    },
    "devMode": {
      "title": "Entwicklermodus einschalten?",
      "body": "Der Entwicklermodus ist für alle, die Projekte bauen, testen und debuggen. Er ändert, wie Builds erstellt und protokolliert werden, und lässt dich Entwicklerwerkzeuge installieren und KI-Agenten verbinden. Zum Spielen ist er nicht nötig, und was er tut, kann einen Build kaputt machen.",
      "risks": {
        "builds": "Diagnose- und ausführliche Builds sind langsamer, brauchen mehr Speicherplatz und können sich anders verhalten als das, was Spieler bekommen.",
        "logs": "Logs werden deutlich länger. Namen und Ordner werden daraus entfernt, aber lies ein Log, bevor du es teilst.",
        "tools": "Werkzeuge, die du von hier installierst, werden von ihren eigenen Installationsprogrammen für dein ganzes Konto installiert.",
        "agents": "Agenten, die du verbindest, handeln auf diesem PC. Sie können sich irren, und was sie ändern, liegt in deiner Verantwortung."
      }
    },
    "agentPatch": {
      "title": "Diesen Patch anwenden?",
      "body": "Dieser Patch ändert den Quellcode des Projekts und führt dessen Build auf diesem PC aus. Spielstände werden nicht verändert. Der Patch stammt von einem Agenten und wurde von den Projektautoren nicht überprüft."
    },
    "agentAutoApprove": {
      "title": "Jeden Schritt automatisch zulassen?",
      "body": "Der Agenten-Runner fragt dich nicht mehr, bevor der Agent einen Patch anwendet, neu baut, Tests ausführt oder einen Build startet. Jeder Schritt läuft, sobald der Agent ihn anfordert.",
      "risks": {
        "unasked": "Der Agent kann den Quellcode eines Projekts ändern und Builds und Tests ausführen, ohne dich zu fragen.",
        "wrong": "Er kann die Aufgabe falsch verstehen und einen Build kaputt machen.",
        "logged": "Jeder Schritt wird weiterhin in logs/agent-actions.log und im Transkript des Laufs festgehalten.",
        "off": "Du kannst dies jederzeit ausschalten, und Stoppen beendet einen Lauf sofort."
      }
    }
  }
} satisfies Translation<typeof en>
