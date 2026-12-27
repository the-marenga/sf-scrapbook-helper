# Common
common-done = Gotowe
common-cancel = Anuluj
common-apply = Zastosuj
common-back = Wstecz
common-retry = Spróbuj ponownie
common-accounts = Konta
common-logging-in = Logowanie...
common-logging-in-again = Ponowne logowanie...
common-error = Błąd: { $error }

# App shell
app-window-title = Scrapbook Helper v{ $version }
app-update-available = Dostępna jest nowa wersja!
app-download = Pobierz
app-ignore = Ignoruj

# Widgets
widgets-class-tooltip = Klasa: { $class }
widgets-class-unavailable = Klasa niedostępna

# Character classes
class-warrior = Wojownik
class-mage = Mag
class-scout = Zwiadowca
class-assassin = Zabójca
class-battle-mage = Mag bojowy
class-berserker = Berserk
class-demon-hunter = Łowca demonów
class-druid = Druid
class-bard = Bard
class-necromancer = Nekromanta
class-paladin = Paladyn
class-plague-doctor = Doktor Zarazy
class-blood-weaver = Władca Krwi

# Shared table headers
table-col-class = Klasa
table-col-class-hint = Klasa postaci
table-col-level = Poziom
table-col-level-hint = Poziom postaci
table-col-name = Nazwa
table-col-name-hint = Nazwa postaci

# Settings
settings-title = Ustawienia globalne
settings-language-label = Język
settings-language-hint = Język interfejsu. „Domyślny systemowy” podąża za systemem operacyjnym.
settings-language-system = Domyślny systemowy
settings-theme-label = Motyw
settings-theme-hint = Zmienia motyw kolorystyczny aplikacji.
settings-auto-fetch-label = Automatycznie pobieraj nowszą kopię Sali Chwały
settings-auto-fetch-hint = Przy logowaniu sprawdza udostępnioną kopię Sali Chwały w chmurze i pobiera ją, jeśli jest nowsza niż twoja lokalna kopia.
settings-auto-poll-label = Utrzymuj połączenie postaci
settings-auto-poll-hint = Okresowo odpytuje zalogowane postacie, aby ich sesje pozostawały aktywne, a dane aktualne.
settings-simulation-label = Iteracje symulacji
settings-simulation-hint = Liczba symulowanych walk na cel przy szacowaniu szansy na zwycięstwo. Wyższe wartości są dokładniejsze, ale trwają dłużej.
settings-blacklist-label = Próg czarnej listy
settings-blacklist-hint = Ukrywa graczy w rankingach celów ataku, gdy pokonają cię tyle razy.

# Crawler
crawling-waiting = Crawler w oczekiwaniu
crawling-restoring = Ładowanie danych serwera...
crawling-failed = Crawling nie powiódł się
crawling-complete = Sala Chwały ukończona · { $crawled }
crawling-fetched = Pobrano { $crawled }/{ $total }
crawling-settings-tooltip = Ustawienia crawlera
crawling-settings-title = Ustawienia crawlera
crawling-progress = Postęp crawlera
crawling-progress-value = { $crawled } / { $total } · { $percent } %
crawling-order-label = Kolejność crawlingu
crawling-order-hint = Kolejność używana do pobierania stron Sali Chwały podczas crawlingu.
crawling-min-level-label = Min. poziom
crawling-min-level-hint = Uwzględniaj tylko graczy na tym poziomie lub wyższym.
crawling-max-level-label = Maks. poziom
crawling-max-level-hint = Uwzględniaj tylko graczy na tym poziomie lub niższym.
crawling-only-guild-label = Tylko gracze w gildii
crawling-only-guild-hint = Uwzględniaj tylko graczy będących obecnie w gildii.
crawling-clear-hof = Wyczyść Salę Chwały
crawling-clear-hof-hint = Odrzuć lokalny postęp crawlingu i zacznij od nowa z listy graczy serwera.
crawling-save-hof = Zapisz Salę Chwały
crawling-save-hof-hint = Zapisz bieżący postęp crawlingu w lokalnej kopii Sali Chwały.
crawling-waiting-data = Crawler czeka na dane graczy.
crawling-order-random = Losowo
crawling-order-top-down = Od góry do dołu
crawling-order-bottom-up = Od dołu do góry

# Account view
account-status-logging-in = Logowanie
account-status-logging-in-again = Ponowne logowanie
account-status-busy = Zajęty
account-status-error = Błąd
account-tab-scrapbook = Klaser
account-tab-underworld = Podziemia
account-config-tooltip = Konfiguracja konta
account-config-title = Konfiguracja konta
account-config-empty = To konto nie ma zapisanej konfiguracji.
account-option-auto-login = Automatyczne logowanie
account-option-auto-login-hint = Loguje się automatycznie przy starcie pomocnika.
account-option-auto-battle = Automatyczna walka
account-option-auto-battle-hint = Włącza automatyczną walkę dla przyszłych logowań i od razu dla kont online.
account-option-auto-lure = Automatyczne zwabianie
account-option-auto-lure-hint = Włącza automatyczne zwabianie dla przyszłych logowań i od razu dla kont online.

# Scrapbook
scrapbook-missing = To konto nie ma klasera.
scrapbook-ready = Gotowe
scrapbook-stat-mushrooms = Grzybki
scrapbook-stat-items = Znalezione przedmioty
scrapbook-stat-attributes = Łączne cechy
scrapbook-stat-level = Poziom
scrapbook-stat-next-fight = Następna wolna walka
scrapbook-target-filters = Filtry celów
scrapbook-max-level = Maks. poziom
scrapbook-max-level-hint = Uwzględniaj tylko cele, których poziom wynosi co najwyżej tę wartość.
scrapbook-max-attributes = Maks. cechy
scrapbook-max-attributes-hint = Uwzględniaj tylko cele, których łączne cechy wynoszą co najwyżej tę wartość.
scrapbook-min-winrate = Min. szansa na zwycięstwo %
scrapbook-min-winrate-hint = Pokazuj i automatycznie atakuj tylko cele z co najmniej tą szansą na zwycięstwo.
scrapbook-auto-battle = Automatyczna walka
scrapbook-auto-battle-hint = Automatycznie atakuje nowy cel z listy, gdy twoja walka na arenie jest gotowa.
scrapbook-copy-battle-order = Kopiuj optymalną kolejność
scrapbook-copy-battle-order-hint = Kopiuje do schowka uporządkowaną listę celów klasera.
scrapbook-recent-attacks = Ostatnie ataki
scrapbook-no-targets = Żaden cel nie pasuje do bieżących filtrów.
scrapbook-col-missing = Brakuje
scrapbook-col-missing-hint = Przedmioty klasera, których brakuje temu celowi
scrapbook-col-attributes = Cechy
scrapbook-col-attributes-hint = Łączne cechy celu
scrapbook-col-winrate = Zwycięstwo
scrapbook-col-winrate-hint = Szacowana szansa na wygranie walki na arenie w { $count } symulowanych walkach.
scrapbook-attack-confirm = Zaatakować teraz? To zużyje grzybek.
scrapbook-attack = Atakuj
scrapbook-winrate-tooltip = Szacowana szansa na zwycięstwo: { $value } % w { $count } symulowanych walkach.
scrapbook-simulating = Symulowanie walk...
scrapbook-no-combat-data = Dane bojowe celu nie są jeszcze dostępne.
scrapbook-winrate-pending = Szansa na zwycięstwo nie została jeszcze zasymulowana.
scrapbook-attack-gain = (+{ $missing })

# Underworld
underworld-not-unlocked = Podziemia nie są odblokowane dla tego konta.
underworld-stat-lured = Dziś zwabiono
underworld-stat-souls = Wypełnione dusze
underworld-stat-avg-level = Śr. poziom jednostki
underworld-lure-filter = Filtr zwabiania
underworld-max-level = Maks. poziom
underworld-max-level-hint = Uwzględniaj tylko cele do zwabienia, których poziom wynosi co najwyżej tę wartość.
underworld-auto-lure = Automatyczne zwabianie
underworld-auto-lure-hint = Automatycznie zwabia nowy cel z listy, dopóki pozostały dzienne zwabienia.
underworld-copy-best-lures = Kopiuj najlepsze cele
underworld-copy-best-lures-hint = Kopiuje do schowka uporządkowaną listę celów do zwabienia.
underworld-recent-lures = Ostatnie zwabienia
underworld-no-targets = Brak celów do zwabienia.
underworld-col-items = Przedmioty
underworld-col-items-hint = Ekwipunek noszony przez cel
underworld-daily-limit = Dzienny limit zwabień wyczerpany
underworld-lure = Zwab

# Overview
overview-status-logging-in = Logowanie
overview-status-idle = Bezczynny
overview-status-busy = Zajęty
overview-status-error = Błąd
overview-status-logged-out = Wylogowany
overview-status-sso-pending = Oczekiwanie na SSO
overview-status-busy-with = Zajęty: { $reason }
overview-status-error-with = Błąd: { $error }
overview-crawl-waiting = Oczekiwanie
overview-crawl-tooltip-waiting = Crawler w oczekiwaniu
overview-crawl-restoring = Przywracanie
overview-crawl-tooltip-restoring = Przywracanie stanu crawlera
overview-crawl-error = Błąd
overview-crawl-tooltip-error = Crawl nie powiódł się
overview-crawl-finished = Ukończono
overview-crawl-tooltip-finished = Crawl ukończony
overview-crawl-tooltip-remaining = Crawler: pozostało { $remaining }
overview-tab = Przegląd
overview-log-in = Zaloguj
overview-log-out = Wyloguj
overview-settings = Ustawienia
overview-remove = Usuń
overview-remove-confirm = Usunąć?
overview-search-placeholder = Szukaj postaci lub serwerów...
overview-clear-selection = Wyczyść zaznaczenie
overview-add-account = Dodaj konto
overview-no-accounts = Brak kont
overview-no-accounts-hint = Dodaj konto, aby zacząć korzystać z pomocnika.
overview-no-matches = Brak wyników
overview-no-matches-hint = Żadna postać nie pasuje do wyszukiwania.
overview-clear-search = Wyczyść wyszukiwanie
overview-account-settings = Ustawienia kont
overview-selected-accounts =
    { $count ->
        [one] { $count } wybrane konto
        [few] { $count } wybrane konta
        [many] { $count } wybranych kont
       *[other] { $count } wybranego konta
    }
overview-skipped-hint =
    { $count ->
        [one] { $count } wybrane konto nie ma zapisanej konfiguracji i zostanie pominięte.
        [few] { $count } wybrane konta nie mają zapisanej konfiguracji i zostaną pominięte.
        [many] { $count } wybranych kont nie ma zapisanej konfiguracji i zostanie pominiętych.
       *[other] { $count } wybranego konta nie ma zapisanej konfiguracji i zostanie pominięte.
    }
overview-skipped =
    { $count ->
        [one] Pominięto { $count } konto
        [few] Pominięto { $count } konta
        [many] Pominięto { $count } kont
       *[other] Pominięto { $count } konta
    }
overview-bulk-auto-login = Automatyczne logowanie
overview-bulk-auto-login-hint = Loguje się automatycznie przy starcie pomocnika.
overview-bulk-auto-battle = Automatyczna walka
overview-bulk-auto-battle-hint = Zmienia konta online od razu; zapisane na następne logowanie.
overview-bulk-auto-lure = Automatyczne zwabianie
overview-bulk-auto-lure-hint = Zmienia konta online od razu; zapisane na następne logowanie.
overview-bulk-mixed = Mieszane
overview-bulk-mixed-tooltip = { $enabled } włączone, { $disabled } wyłączone w { $total } kontach
overview-bulk-on = Wł.
overview-bulk-off = Wył.
overview-bulk-click-again = Kliknij ponownie, aby pozostawić bez zmian
overview-bulk-current = Bieżąca wartość dla wszystkich zaznaczonych kont
overview-select-all = Zaznacz wszystkie widoczne konta
overview-col-status = Status
overview-col-server = SERWER
overview-col-character = POSTAĆ
overview-col-arena = ARENA
overview-col-auto-battle = Walka
overview-col-auto-lure = Zwab
overview-col-scrapbook = Przedmioty klasera
overview-col-crawl = CRAWL
overview-action-open = Otwórz konto
overview-action-log-in = Zaloguj
overview-action-continue-login = Kontynuuj logowanie
overview-arena-ready = Gotowe
overview-arena-ready-hint = Walka na arenie gotowa
overview-next-arena = Następna wolna walka na arenie o { $time }
overview-auto-battle = Automatyczna walka
overview-auto-lure = Automatyczne zwabianie
overview-auto-tooltip-on = { $setting } dla { $name }: wł.
overview-auto-tooltip-off = { $setting } dla { $name }: wył.
overview-auto-saved-on = { $setting } zapisano: wł.
overview-auto-saved-off = { $setting } zapisano: wył.
overview-open-account-hint = Otwórz { $name }
overview-account-unavailable = To konto nie jest już dostępne
overview-back-to-overview = Wróć do przeglądu

# Login and account import
login-error-invalid-server = Nieprawidłowy URL serwera
login-error-no-servers = Nie zwrócono żadnych serwerów
login-error-register-failed = Nie udało się zarejestrować konta
login-error-in-progress = Logowanie już trwa
login-error-credentials = Wprowadź nazwę użytkownika i hasło
login-error-select-server = Wybierz serwer
login-error-already-added = Konto zostało już dodane
login-error-active-account = Konto jest już aktywne
login-already-active = Już aktywne
login-already-added = Już dodano
login-import-added = { $code } · Dodano
login-import-logging-in = { $code } · Logowanie...
login-import-failed = Nie udało się: { $error }
login-import-none-found = Nie znaleziono kont dla tego konta.
login-import-select-all = Zaznacz wszystko
login-import-found =
    { $count ->
        [one] Znaleziono { $count } konto
        [few] Znaleziono { $count } konta
        [many] Znaleziono { $count } kont
       *[other] Znaleziono { $count } konta
    }
login-import-selected = Wybrano: { $count }
login-import-failed-count = Nieudane: { $count }
login-import-adding = Dodawanie { $count }...
login-import-add =
    { $count ->
        [one] Dodaj { $count } konto
        [few] Dodaj { $count } konta
        [many] Dodaj { $count } kont
       *[other] Dodaj { $count } konta
    }
login-import-title = Importuj konta
login-tab-sf = Konto S&F
login-tab-regular = Zwykłe
login-tab-steam = Steam
login-tab-google = Google
login-password-placeholder = Hasło
login-no-saved-sf = Brak zapisanych kont S&F
login-select-saved-sf = Wybierz zapisane konto S&F...
login-login-with-username = Zaloguj się nazwą użytkownika
login-sf-username = Nazwa użytkownika S&F
login-or = lub
login-saved-accounts = Zapisane konta
login-logging-in-as = Logowanie jako { $name }...
login-search-servers = Szukaj serwerów...
login-loading-servers = Ładowanie serwerów...
login-could-not-load-servers = Nie udało się załadować serwerów: { $error }
login-no-servers-available = Brak dostępnych serwerów.
login-username = Nazwa użytkownika
login-server = Serwer
login-sign-in-browser = Zaloguj się przez { $provider } w przeglądarce.
login-sso-auto-finish = Ten krok zakończy się automatycznie po zakończeniu autoryzacji.
login-preparing-sso = Przygotowywanie logowania przez { $provider }...
login-sso-failed = Logowanie przez { $provider } nie powiodło się
login-signed-in = Zalogowano przez { $provider }.
login-sso-open-list = Otwórz listę kont, aby wybrać postacie do importu.
login-open-login-page = Otwórz stronę logowania
login-waiting = Oczekiwanie...
login-view-accounts = Pokaż konta
login-log-in = Zaloguj
login-logging-in = Logowanie...
login-add-account-title = Dodaj konto
