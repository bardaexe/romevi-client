import type en from "../en/versions"
import type { Translation } from "../../types"

export default {
  title: "Versionen",
  intro: "Installiere eine ältere oder neuere Version dieses Projekts, etwa um zu einer zurückzukehren, die funktioniert hat.",
  introRelease: "Releases dieses Projekts mit einem Download für diesen PC.",
  show: "Versionen anzeigen",
  loading: "Versionen werden geladen…",
  empty: "Keine Versionen vorhanden.",
  installed: "Installiert",
  install: "Diese Version installieren",
  commit: "Commit {commit}",
  prerelease: "Vorabversion",
  showAll: "Alle {count} anzeigen",
  retry: "Erneut versuchen",
  error: {
    rateLimit: "GitHub begrenzt Anfragen aus diesem Netzwerk. Versuche es in ein paar Minuten erneut.",
    unavailable: "Die Versionen dieses Projekts können nicht aufgelistet werden.",
    error: "Die Versionen konnten nicht geladen werden.",
  },
  confirm: {
    title: "{version} installieren?",
    kept: "Der jetzige Build wird als vorheriger Build behalten, du kannst ihn in diesem Tab wiederherstellen.",
    replaced: "Dies ersetzt die Version, die du jetzt hast.",
    action: "Installieren",
  },
} satisfies Translation<typeof en>
