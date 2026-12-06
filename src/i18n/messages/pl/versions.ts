import type en from "../en/versions"
import type { Translation } from "../../types"

export default {
  title: "Wersje",
  intro: "Zainstaluj starszą lub nowszą wersję tego projektu, na przykład by wrócić do takiej, która działała.",
  introRelease: "Wydania tego projektu z plikiem do pobrania dla tego komputera.",
  show: "Pokaż wersje",
  loading: "Wczytywanie wersji…",
  empty: "Brak wersji do pokazania.",
  installed: "Zainstalowana",
  install: "Zainstaluj tę wersję",
  commit: "Commit {commit}",
  prerelease: "Wersja przedpremierowa",
  showAll: "Pokaż wszystkie ({count})",
  retry: "Spróbuj ponownie",
  error: {
    rateLimit: "GitHub ogranicza żądania z tej sieci. Spróbuj ponownie za kilka minut.",
    unavailable: "Nie można wyświetlić wersji tego projektu.",
    error: "Nie udało się wczytać wersji.",
  },
  confirm: {
    title: "Zainstalować {version}?",
    kept: "Obecna kompilacja zostanie zachowana jako poprzednia, więc możesz ją przywrócić w tej karcie.",
    replaced: "To zastąpi wersję, którą masz teraz.",
    action: "Zainstaluj",
  },
} satisfies Translation<typeof en>
