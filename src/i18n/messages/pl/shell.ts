// Powłoka: pasek boczny, karta zadania, przyciski okna, powiadomienie o aktualizacji launchera (src/components, src/features/shared/launcher-update.tsx).
export default {
  /** Ukryty motyw, który odblokowuje siedem kliknięć w logo. */
  unlocked: "Odblokowano nowy motyw. Znajdziesz go w Ustawieniach, w sekcji Wygląd.",
  /** Obszar powiadomień, dla czytników ekranu. */
  notifications: "Powiadomienia",
  nav: {
    label: "Strony",
    library: "Biblioteka",
    settings: "Ustawienia",
  },
  search: "Szukaj w bibliotece",
  list: {
    label: "Projekty",
    loadFailed: "Nie udało się wczytać listy projektów.",
    noMatch: "Żaden projekt nie pasuje do „{query}”.",
    noneForCard: "Brak projektów dla tej karty.",
    clearSearch: "Wyczyść wyszukiwanie",
    showAllCards: "Pokaż wszystkie karty",
    import: "Importuj repozytorium lub kompilację",
    sections: {
      favorites: "Ulubione",
      watched: "Śledzone",
      custom: "Twoje repozytoria",
      installed: "Zainstalowane",
      all: "Wszystkie projekty",
    },
  },
  filter: {
    button: "Filtruj i sortuj",
    buttonOn: {
      one: "Filtruj i sortuj, {count} aktywny",
      few: "Filtruj i sortuj, {count} aktywne",
      many: "Filtruj i sortuj, {count} aktywnych",
      other: "Filtruj i sortuj, {count} aktywnego",
    },
    showTakenDown: "Pokaż usunięte projekty",
    sort: "Sortuj",
    tier: "Poziom",
    tiers: {
      all: "Wszystkie",
      tracked: "Obserwowane",
      watchlist: "Na liście",
    },
    cards: "Karty graficzne",
    allCards: "Wszystkie",
    advanced: "Zaawansowane: wg parametrów PC",
    reset: "Resetuj filtry",
    specHint: "Kompilacje są oceniane według tych liczb. Zostaw pole puste, aby użyć wartości wykrytych przez launcher.",
    ram: "Pamięć systemowa (GB)",
    vram: "Pamięć wideo (GB)",
  },
  /** Druga linia wiersza projektu na pasku bocznym. */
  row: {
    takenDown: "Usunięty · otwórz w VIPortLive",
    keptCopy: "Usunięty · zainstalowana kopia zachowana",
    update: "Dostępna aktualizacja",
    imported: "Zaimportowana kompilacja",
    installedByLink: "Zainstalowany · dodany przez link",
    byLink: "Dodany przez link",
    notMeasured: "Jeszcze nie zmierzono",
    verified: "Zweryfikowany",
  },
  job: {
    log: "Dziennik kompilacji",
    dismiss: "Odrzuć",
  },
  window: {
    minimise: "Minimalizuj",
    maximise: "Maksymalizuj",
    restore: "Przywróć",
  },
  /** Nowe wydanie samego VILaunchera. */
  update: {
    out: "Dostępny jest VILauncher {tag}",
    outHint: "Zaktualizuj teraz albo później z paska bocznego.",
    notes: "Informacje o wydaniu",
    downloading: "Pobieranie {tag}",
    ready: "{tag} jest gotowy",
    restart: "Uruchom ponownie",
    failed: "Nie udało się zaktualizować do {tag}",
    page: "Strona pobierania",
  },
} as const
