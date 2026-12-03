// Informacja prawna i ostrzeżenia o odpowiedzialności (notice-dialog.tsx, src/features/shared/responsibility.tsx).
export default {
  /**
   * Informacja z LEGAL.md, słowo w słowo: trzymaj obie w zgodzie. Wiążąca jest wersja angielska;
   * tłumaczenia mówią o tym w `translationNote`. Pogrubiony początek każdego punktu to jego pierwsze zdanie.
   */
  notice: {
    title: "Zanim zaczniesz",
    intro: "VILauncher to menedżer projektów. Trzyma projekty społeczności w jednym miejscu, pobiera je, kompiluje i uruchamia, żebyś nie musiał robić tego ręcznie. To wszystko, co robi.",
    points: {
      game: "<b>Grę musisz zapewnić sam.</b> VILauncher nie zawiera, nie pobiera, nie udostępnia ani nie rozpowszechnia żadnej gry, kompilacji gry, pliku wykonywalnego gry, plików gry ani innych treści gry chronionych prawem autorskim. Działa wyłącznie z kopią gry, którą posiadasz i którą sam dostarczasz, z folderu na własnym PC. Bez niej nie uruchomi żadnego projektu, który tej gry wymaga.",
      responsibility: "<b>Odpowiadasz za to, co się dzieje.</b> Projekty, którymi zarządza, to oprogramowanie firm trzecich tworzone przez inne osoby. VILauncher pobiera ich kod źródłowy z miejsc, w których publikują go autorzy, kompiluje go i uruchamia na twoim PC na twoje żądanie. Nie sprawdza, nie certyfikuje ani nie gwarantuje żadnego projektu. Tylko ty decydujesz, co dodajesz, instalujesz, kompilujesz i uruchamiasz, i tylko ty ponosisz za to odpowiedzialność, a także za wszelkie skutki, w tym dla twojego PC, twoich danych, twoich kont i praw innych osób. Obejmuje to posiadanie prawa do używania dostarczanych plików gry oraz przestrzeganie przepisów, licencji i warunków, które cię obowiązują.",
      code: "<b>Uruchamianie kodu.</b> Kompilacja projektu uruchamia jego skrypty kompilacji i kompiluje jego kod. Uruchomienie projektu uruchamia jego program. Oba mogą odczytywać i zmieniać pliki, do których masz dostęp, korzystać z sieci i z twojego sprzętu. VILauncher pokazuje te ostrzeżenia przed pierwszym importem repozytorium lub ZIP-a, przed aktualizacją i zanim agent AI będzie mógł działać. Zaakceptowanie ostrzeżenia to twoja decyzja i twoja odpowiedzialność.",
      warranty: "<b>Brak gwarancji.</b> VILauncher jest wolnym oprogramowaniem, udostępnianym „tak jak jest”, bez jakiejkolwiek gwarancji, wyraźnej ani dorozumianej, zgodnie z sekcjami 15 i 16 Powszechnej Licencji Publicznej GNU w wersji 3. Jego autorzy i współtwórcy nie odpowiadają za żadne szkody ani straty wynikające z jego używania ani z używania jakiegokolwiek projektu, którym zarządza.",
      affiliation: "<b>Brak powiązań.</b> VILauncher i zespół VIPortLive nie są powiązani z Rockstar Games, Take-Two Interactive ani żadnym innym wydawcą lub twórcą gier, nie są przez nich wspierani ani z nimi związani, w tym z wydawcą gry, na którą powstają te projekty społeczności. Tytuły, nazwy i znaki gier należą do ich właścicieli. Nazwy i opisy projektów należą do ich autorów.",
      licence: "<b>Licencja i forki.</b> VILauncher jest udostępniany na licencji GNU General Public License w wersji 3 lub nowszej (zob. LICENSE). Możesz go forkować, zmieniać i rozpowszechniać na warunkach tej licencji. Każda rozpowszechniana przez ciebie wersja musi pozostać na licencji GPL, zawierać kod źródłowy, zachować informacje o prawach autorskich i licencji, wymieniać autorów i opisywać, co zmieniono. Jest forkiem Mandyhub, a prawa autorskie i podziękowania Mandyhub zostały zachowane.",
      takedowns: "<b>Usunięcia.</b> Gdy projekt zostanie usunięty, VIPortLive go oznacza, a VILauncher domyślnie go ukrywa. Gracz może go pokazać, ale wtedy otwiera on stronę VIPortLive i nie można go zainstalować ani zaktualizować z launchera. Kopia, którą gracz już zainstalował, zostaje na jego PC: pozostaje na liście i nadal można w nią grać, a launcher nie sprawdza już aktualizacji w jej repozytorium ani nic z niego nie pobiera. VILauncher nie przechowuje kodu żadnego projektu, więc żądania usunięcia należy kierować do serwisu, w którym znajduje się kod, oraz do VIPortLive w sprawie listy.",
      data: "<b>Twoje dane.</b> Ustawienia, zapisy gry i projekty są przechowywane na twoim PC w folderach wymienionych w README. VILauncher nigdzie nie wysyła danych osobowych. Jego przycisk zgłaszania problemów tworzy tekst na twoim PC i otwiera dla ciebie stronę zgłoszenia na GitHubie; to ty decydujesz, czy je wysłać, i możesz je najpierw przeczytać. Nazwy i twoje foldery są usuwane ze zgłoszeń, zanim je zobaczysz.",
    },
    closing: "Korzystając z VILaunchera, potwierdzasz, że przeczytałeś tę informację i ją akceptujesz.",
    /** Pokazywane tylko pod przetłumaczoną informacją (nie po angielsku). */
    translationNote: "To tłumaczenie ma wyłącznie charakter pomocniczy. Jeśli różni się od angielskiej wersji, obowiązuje wersja angielska.",
    agree: "Rozumiem i akceptuję",
    quit: "Zakończ",
  },
  /** Ostrzeżenie przed każdym ryzykownym krokiem (ResponsibilityId). Wymień każde ryzyko. */
  responsibility: {
    risks: "Co może się stać",
    accept: "Rozumiem i biorę odpowiedzialność za to, co to zrobi na moim PC.",
    importRepo: {
      title: "Zanim zaimportujesz ten projekt",
      body: "Import repozytorium pobiera jego kod i uruchamia go na tym PC. Jego skrypty kompilacji i programy, które kompiluje, mogą odczytywać i zmieniać pliki, do których masz dostęp, korzystać z sieci i z twojej karty graficznej. VILauncher sprawdza pliki gry repozytorium i listę zweryfikowanych projektów, ale nie sprawi, że nieznany kod będzie bezpieczny. Importuj tylko repozytoria, którym ufasz, i jeśli możesz, przeczytaj kod.",
      risks: {
        build: "Uruchamia skrypty kompilacji i kompiluje kod.",
        download: "Może pobrać więcej kodu i narzędzi.",
        write: "Może zapisywać w folderach, do których twoje konto użytkownika ma prawo zapisu.",
        saves: "Zapisy gry przechowywane przez VILauncher są osobno i import ich nie dotyka, ale własny kod projektu może.",
      },
    },
    agentAccess: {
      title: "Pozwolić agentom AI pomagać przy kompilacjach?",
      body: "Włączenie tej opcji pozwala agentom AI (na przykład Claude Code albo opencode) odczytywać dzienniki i projekty tego launchera, a po potwierdzeniu każdego kroku nakładać łatkę na kod źródłowy projektu i uruchamiać jego kompilację. Agent może popełniać błędy, a jego łatka działa na tym PC.",
      risks: {
        read: "Agenci odczytują dzienniki i nazwy folderów. Twoja nazwa użytkownika jest usuwana z tego, co jest pokazywane.",
        scope: "Łatki zmieniają tylko własny folder źródłowy projektu.",
        confirm: "Każda zmiana wymaga twojego potwierdzenia. Nic nie jest commitowane ani wypychane.",
        off: "Możesz to wyłączyć w dowolnej chwili.",
      },
    },
    devMode: {
      title: "Włączyć tryb programisty?",
      body: "Tryb programisty jest dla osób, które kompilują, testują i debugują projekty. Zmienia sposób tworzenia i zapisywania w dziennikach kompilacji oraz pozwala instalować narzędzia programistyczne i łączyć agentów AI. Nie jest potrzebny do grania, a to, co robi, może zepsuć kompilację.",
      risks: {
        builds: "Kompilacje diagnostyczne i szczegółowe są wolniejsze, zajmują więcej miejsca na dysku i mogą działać inaczej niż to, co dostają gracze.",
        logs: "Dzienniki robią się dużo dłuższe. Nazwy i foldery są z nich usuwane, ale przeczytaj dziennik, zanim go udostępnisz.",
        tools: "Narzędzia instalowane stąd są instalowane dla całego twojego konta, przez ich własne instalatory.",
        agents: "Połączeni agenci działają na tym PC. Mogą się mylić, a za to, co zmienią, odpowiadasz ty.",
      },
    },
    agentPatch: {
      title: "Nałożyć tę łatkę?",
      body: "Ta łatka zmieni kod źródłowy projektu i uruchomi jego kompilację na tym PC. Zapisy gry pozostaną nietknięte. Łatkę napisał agent i nie sprawdzili jej autorzy projektu.",
    },
    agentAutoApprove: {
      title: "Zatwierdzać każdy krok automatycznie?",
      body: "Uruchamianie agenta przestanie cię pytać, zanim agent nałoży łatkę, ponownie skompiluje, uruchomi testy lub uruchomi kompilację. Każdy krok zostanie wykonany, gdy tylko agent o niego poprosi.",
      risks: {
        unasked: "Agent może zmieniać kod źródłowy projektu oraz uruchamiać kompilacje i testy bez pytania cię o zgodę.",
        wrong: "Może źle zrozumieć zadanie i zepsuć kompilację.",
        logged: "Każdy krok jest nadal zapisywany w logs/agent-actions.log i w zapisie przebiegu.",
        off: "Możesz to wyłączyć w dowolnej chwili, a Zatrzymaj od razu kończy przebieg.",
      },
    },
  },
} as const
