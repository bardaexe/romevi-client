// Okna dialogowe (src/features/dialogs).
export default {
  import: {
    title: "Importuj projekt",
    description: "Dodaj projekt w Rust przez jego link Git albo gotową kompilację dla Windows z pliku ZIP.",
    what: "Co zaimportować",
    link: "Link Git",
    /** Karta oraz typ pliku w oknie wyboru pliku. */
    zip: "ZIP z kompilacją",
    add: "Dodaj do biblioteki",
    added: "Dodano do biblioteki",
    chooseZip: "Wybierz ZIP…",
    /** Tytuł okna wyboru pliku. */
    pickZip: "Importuj ZIP z kompilacją",
    hosts: "GitHub, GitLab, Codeberg, Gitea albo własny serwer.",
    zipHint: "ZIP z programem dla Windows i jego plikami. Kompilacje VIctory (victory.exe) uruchamiają się z twoimi plikami gry; wszystko inne uruchamia się samodzielnie.",
    trust: "VILauncher kompiluje i uruchamia ten kod na twoim PC. Dodawaj tylko projekty od osób, którym ufasz: istnieją fałszywe repozytoria ze złośliwym oprogramowaniem.",
  },
  uninstall: {
    title: "Odinstalować {name}?",
    titleUnknown: "Odinstalować ten projekt?",
    description: "Zostaną usunięte pobrane pliki, kompilacja i pamięć podręczna shaderów. Twoje zapisy gry zostaną, a projekt możesz później zainstalować ponownie.",
  },
  move: {
    title: "Przenieść zainstalowane projekty?",
    description: "Twoje projekty i ich zapisy gry są w starym folderze. Przeniesienie ich na inny dysk może chwilę potrwać.",
    move: "Przenieś",
    keep: "Nie przenoś",
    from: "Skąd",
    to: "Dokąd",
  },
  importError: "Nie udało się zaimportować kompilacji",
  setup: {
    titlePlay: "Przygotowanie do gry",
    titleInstall: "Przygotowanie do instalacji",
    ready: "Wszystko jest gotowe.",
    needed: "Najpierw potrzeba kilku rzeczy. VILauncher może przygotować większość z nich za ciebie.",
    notNow: "Nie teraz",
    tools: {
      title: "Narzędzia kompilacji",
      checking: "Sprawdzanie Git, Rust i narzędzi kompilacji C++…",
      ready: "Git, Rust i narzędzia kompilacji C++ są gotowe.",
      missing: "Brakuje: {tools}. Instalacja przez winget; Windows poprosi o pozwolenie.",
      missingMac: "Brakuje: {tools}. VILauncher instaluje Xcode Command Line Tools i Rust (rustup).",
      missingLinux: "Brakuje: {tools}. VILauncher konfiguruje Rust przez rustup; Git i kompilator C instaluje się menedżerem pakietów systemu.",
      installing: "Instalowanie",
    },
    files: {
      title: "Twoje pliki gry",
      found: "Znaleziono w folderze gry.",
      unplugged: "Dysk z plikami gry nie jest podłączony. Podłącz go albo wybierz folder ponownie.",
      missing: "Brakuje: {files}",
      hint: "Folder z plikiem game_scarlett_master.exe z twojej własnej kopii gry.",
      /** Tytuł okna wyboru folderu. */
      pick: "Folder z plikami gry",
    },
  },
  presets: {
    title: "Jak uruchomić?",
    description: "Wybierz raz: VILauncher zapamięta wybór dla tego projektu.",
    current: "Obecne ustawienia",
    currentDetail: "Zachowaj argumenty i przełączniki tego projektu.",
  },
  saves: {
    title: "Wybierz zapis gry",
    description: "Nowe gry i kopie zachowują twoje wcześniejsze postępy.",
    tabs: {
      label: "Zapisy gry",
      thisBuild: "Ta kompilacja",
      otherBuilds: "Inne kompilacje",
      favorites: "Ulubione",
    },
    looking: "Szukanie zapisów gry",
    emptyOther: "Tu pojawią się zapisy z innych kompilacji, gdy coś w nich zapiszesz.",
    emptyFavorites: "Aby zachować punkt przywracania, wybierz zapis i kliknij Dodaj do ulubionych.",
    /** Nazwa zapisu w trybie zrzutów ekranu. */
    example: "Przykładowy zapis {n}",
    fresh: "Zacznij nową grę",
    copy: "Graj z kopii",
    favorite: "Dodaj do ulubionych",
    favorited: "Dodano do ulubionych",
    checkpointName: "Nazwa punktu przywracania",
    /** Launcher przyjmuje tylko te znaki (litery ASCII i cyfry), więc przykład nie ma polskich znaków. */
    checkpointExample: "np. Koniec intro",
    checkpointRule: "Litery, cyfry, spacje, myślniki i podkreślenia, do 60 znaków.",
    saveCheckpoint: "Zapisz punkt przywracania",
    confirmDelete: "Usunąć „{name}”? Pliki trafią do folderu usuniętych zapisów VILaunchera.",
    deleteSave: "Usuń zapis",
    keep: "Zachowaj",
    deleted: "Przeniesiono do usuniętych zapisów",
    /** Tytuł okna wyboru pliku i typ pliku. */
    importZip: "Importuj ZIP z zapisem",
    importType: "ZIP z zapisem VIctory",
    imported: "Zaimportowano „{name}” do ulubionych",
    /** Tytuł okna zapisu i typ pliku. */
    exportTitle: "Eksportuj ten zapis",
    exportType: "Archiwum ZIP",
    exported: "Wyeksportowano zapis",
    needFiles: "Aby grać, wybierz pliki gry w Ustawieniach.",
  },
  /** Przed pierwszą instalacją projektu: czy gracz mu ufa (trust-dialog.tsx). */
  trust: {
    title: "Czy ufasz temu projektowi?",
    body: "Instalacja pobiera kod źródłowy tego projektu z {source}, kompiluje go i uruchamia na twoim PC z uprawnieniami twojego konta. VILauncher nie sprawdza żadnego projektu ani za niego nie ręczy.",
    openSource: "Przeczytaj jego kod",
    before: "Zanim zainstalujesz",
    points: {
      check: "Upewnij się, że to projekt, o który ci chodziło: porównaj autora i link z miejscem, w którym go ogłoszono.",
      changes: "Autor może w każdej chwili zmienić kod, a każda aktualizacja wprowadza te zmiany. Projekt, któremu ufasz dziś, jutro może się zmienić.",
      fixes: "Nigdy nie uruchamiaj programu ani ZIP-a wrzuconego w komentarzach lub zgłoszeniach jako „poprawka”. VILauncher kompiluje z kodu źródłowego i nigdy go nie potrzebuje.",
      unsure: "Jeśli nie masz pewności, przeczytaj kod albo poczekaj, aż inni napiszą o nim opinie, zanim go zainstalujesz.",
    },
    accept: "Ufam autorowi tego projektu i chcę kompilować i uruchamiać jego kod.",
  },
  /** Przed działaniem na wielu projektach (bulk-dialog.tsx). */
  bulk: {
    title: {
      install: "Zainstalować te projekty?",
      update: "Zaktualizować te projekty?",
      warm: "Przygotować shadery tych projektów?",
      uninstall: "Odinstalować te projekty?",
    },
    description: {
      install: "Po kolei każdy jest pobierany i kompilowany: jego skrypty kompilacji i kod działają na tym PC, a każda kompilacja trwa kilka minut. Jeśli jeden się nie powiedzie, pozostałe będą kontynuowane.",
      update: "Po kolei każdy jest ponownie pobierany i kompilowany: jego skrypty kompilacji i kod działają na tym PC, a każda kompilacja trwa kilka minut. Każda poprzednia kompilacja zostaje zachowana, więc można ją raz przywrócić. Niezatwierdzone zmiany w folderze projektu są najpierw zapisywane jako plik łatki. Twoje zapisy gry pozostają nietknięte. Jeśli jeden się nie powiedzie, pozostałe będą kontynuowane.",
      warm: "Po kolei każdy projekt tłumaczy shadery gry do swojej pamięci podręcznej. Za pierwszym razem zajmuje to kilka minut na projekt, a z włączonymi potokami GPU nawet godziny.",
      uninstall: "Zostaną usunięte pobrane pliki, kompilacja i pamięć podręczna shaderów każdego projektu. Twoje zapisy gry zostaną, a projekty możesz później zainstalować ponownie.",
    },
    remove: "Usuń {name} z listy",
    back: "Wstecz",
    trust: {
      body: "Niektóre z nich nigdy nie były instalowane. Instalacja pobiera kod źródłowy każdego z nich, kompiluje go i uruchamia na twoim PC z uprawnieniami twojego konta. VILauncher nie sprawdza żadnego projektu ani za niego nie ręczy.",
      accept: "Ufam autorom tych projektów i chcę kompilować i uruchamiać ich kod.",
    },
  },
} as const
