app-title = Oprogramowanie
about-summary = Przeglądaj, instaluj i aktualizuj aplikacje oraz pakiety systemowe
translator-credits = sachesi

tab-explore = Przeglądaj
tab-installed = Zainstalowane
tab-updates = Aktualizacje
tab-updates-count = Aktualizacje ({ $count })
tab-updates-overflow = Aktualizacje (99+)

menu-software-sources = Źródła oprogramowania
menu-preferences = Preferencje
menu-packages = Pakiety
menu-view = Widok
menu-go = Przejdź
menu-back = Wstecz
menu-remove-unused-runtimes = Usuń nieużywane środowiska
menu-source-filter = Filtr źródeł

shortcut-section-navigation = Nawigacja
shortcut-section-general = Ogólne
shortcut-search = Szukaj
shortcut-refresh = Sprawdź aktualizacje
shortcut-explore = Przeglądaj
shortcut-installed = Zainstalowane
shortcut-updates = Aktualizacje
shortcut-preferences = Preferencje

action-add = Dodaj
action-add-remote = Dodaj zdalne repozytorium…
action-add-source = Dodaj źródło
action-cancel = Anuluj
action-check-updates = Sprawdź aktualizacje
action-clear-search = Wyczyść wyszukiwanie
action-close = Zamknij
action-download-prepare = Pobierz i przygotuj
action-install = Zainstaluj
action-next-screenshot = Następny zrzut ekranu
action-open = Otwórz
action-open-updates = Otwórz aktualizacje
action-previous-screenshot = Poprzedni zrzut ekranu
action-remove = Usuń
action-remove-remote = Usuń repozytorium
action-remove-unused = Usuń nieużywane
action-restart = Uruchom ponownie
action-restart-update = Uruchom ponownie i zaktualizuj
action-search = Szukaj
action-uninstall = Odinstaluj
action-update = Zaktualizuj
action-update-all = Zaktualizuj wszystko
action-update-system = Zaktualizuj system

loading-catalog = Wczytywanie katalogu oprogramowania…
search-placeholder = Szukaj aplikacji i pakietów
search-applications = Aplikacje
search-system-packages = Pakiety systemowe
search-system-packages-desc = Narzędzia wiersza poleceń i biblioteki z repozytoriów dystrybucji
search-system-loading = Wyszukiwanie pakietów systemowych…

filter-all = Wszystkie
filter-all-sources = Wszystkie źródła
filter-installed = Zainstalowane
source-flatpak = Flatpak
source-native = System
scope-user = Użytkownik
scope-system = System

badge-installed = Zainstalowana
badge-security = Bezpieczeństwo
badge-unused = Nieużywane
badge-verified = Zweryfikowana

banner-offline = Brak połączenia. Połącz się z internetem, aby sprawdzić aktualizacje lub zainstalować oprogramowanie
banner-offline-ready = { $count ->
    [one] { $count } aktualizacja systemu gotowa do instalacji przy ponownym uruchomieniu
    [few] { $count } aktualizacje systemu gotowe do instalacji przy ponownym uruchomieniu
    [many] { $count } aktualizacji systemu gotowych do instalacji przy ponownym uruchomieniu
   *[other] { $count } aktualizacji systemu gotowych do instalacji przy ponownym uruchomieniu
}
banner-offline-completed = Zainstalowano aktualizacje systemu
banner-offline-failed = Aktualizacje systemu nie powiodły się: { $detail }
offline-update-failed-fallback = Aktualizacja offline nie została ukończona
banner-native-unavailable = Zarządzanie pakietami systemowymi jest niedostępne w tym systemie; wyświetlane jest tylko oprogramowanie Flatpak
banner-flatpak-unavailable = Flatpak jest niedostępny w tym systemie; wyświetlane są tylko pakiety systemowe
banner-no-backends = Ani PackageKit, ani Flatpak nie są dostępne w tym systemie

explore-featured = Polecane
explore-categories = Kategorie
explore-more = Więcej aplikacji

cat-audio-video = Dźwięk i wideo
cat-create = Tworzenie
cat-develop = Programowanie
cat-games = Gry
cat-graphics = Grafika
cat-network = Sieć
cat-office = Biuro
cat-science = Nauka
cat-system = System
cat-utilities = Narzędzia
category-app-count = { $count ->
    [one] { $count } aplikacja
    [few] { $count } aplikacje
    [many] { $count } aplikacji
   *[other] { $count } aplikacji
}

empty-catalog-title = Brak dostępnego oprogramowania
empty-catalog-body = Włącz repozytorium Flatpak lub repozytorium dystrybucji, aby przeglądać oprogramowanie.
empty-category-title = Brak aplikacji w tej kategorii
empty-category-body = Spróbuj zmienić źródła lub sprawdzić repozytoria oprogramowania.
empty-search-title = Brak pasującego oprogramowania
empty-search-body = Spróbuj innego zapytania lub sprawdź włączone źródła.
empty-installed-title = Brak zainstalowanych aplikacji
empty-installed-body = Zainstalowane aplikacje pojawią się tutaj.

installed-active-jobs = Aktywne operacje
installed-applications = Zainstalowane aplikacje
installed-runtimes = Środowiska uruchomieniowe i dodatki
runtimes-summary = { $count ->
    [one] { $count } współdzielone środowisko lub dodatek
    [few] { $count } współdzielone środowiska i dodatki
    [many] { $count } współdzielonych środowisk i dodatków
   *[other] { $count } współdzielonych środowisk i dodatków
}
runtimes-unused-title = { $count ->
    [one] { $count } nieużywane środowisko
    [few] { $count } nieużywane środowiska
    [many] { $count } nieużywanych środowisk
   *[other] { $count } nieużywanych środowisk
}
runtimes-unused-size = Zwolnij { $size } miejsca na dysku
runtime-kind-addon = Dodatek
runtime-kind-runtime = Środowisko

updates-available-heading = Dostępne aktualizacje
updates-applications = Aktualizacje aplikacji
updates-system-group = Aktualizacje systemu
updates-summary-count = { $count ->
    [one] { $count } gotowa aktualizacja
    [few] { $count } gotowe aktualizacje
    [many] { $count } gotowych aktualizacji
   *[other] { $count } gotowych aktualizacji
}
updates-summary-size = { $count ->
    [one] { $count } gotowa aktualizacja · { $size }
    [few] { $count } gotowe aktualizacje · { $size }
    [many] { $count } gotowych aktualizacji · { $size }
   *[other] { $count } gotowych aktualizacji · { $size }
}
updates-system-summary = { $count ->
    [one] { $count } pakiet systemowy
    [few] { $count } pakiety systemowe
    [many] { $count } pakietów systemowych
   *[other] { $count } pakietów systemowych
}
updates-system-summary-size = { $count ->
    [one] { $count } pakiet systemowy · { $size }
    [few] { $count } pakiety systemowe · { $size }
    [many] { $count } pakietów systemowych · { $size }
   *[other] { $count } pakietów systemowych · { $size }
}
updates-disabled-offline = Połącz się z internetem, aby pobrać aktualizacje
updates-checking = Sprawdzanie aktualizacji…
updates-in-progress = Aktualizowanie oprogramowania…
updates-offline-explain = Pobiera pakiety i bezpiecznie je instaluje przy ponownym uruchomieniu
updates-prepared-explain = Pobrano i gotowe do instalacji przy ponownym uruchomieniu
updates-live-explain = Instaluje pakiety systemowe natychmiast bez ponownego uruchomienia
updates-system-prepared-title = Gotowe do ponownego uruchomienia
updates-system-prepare-title = Aktualizacja systemu offline
updates-system-live-title = Aktualizacja pakietów systemowych
updates-up-to-date-title = Oprogramowanie jest aktualne
updates-up-to-date-checked = Ostatnie sprawdzenie: { $when }. Wszystkie aplikacje i pakiety systemowe są aktualne.
updates-never-checked = Sprawdź aktualizacje, aby zobaczyć nowości.
updates-check-failed-title = Nie udało się sprawdzić aktualizacji
updates-check-failed-body = Sprawdź połączenie sieciowe lub źródła oprogramowania i spróbuj ponownie.

details-title-fallback = Aplikacja
details-missing-title = Nie znaleziono aplikacji
details-missing-body = Tej aplikacji nie ma we włączonych źródłach oprogramowania.
details-no-source = Obecnie nie jest włączone żadne źródło instalacyjne
details-eol-notice = Koniec wsparcia: { $reason }
details-description = Opis
details-permissions = Uprawnienia
details-information = Szczegóły
details-whats-new = Co nowego
details-open-screenshot = Wyświetl zrzut ekranu
details-screenshot-unavailable = Zrzut ekranu niedostępny
install-disabled-offline = Połącz się z internetem, aby zainstalować oprogramowanie

permissions-unsandboxed-title = Bez piaskownicy
permissions-unsandboxed-body = Zainstalowana jako pakiet systemowy z pełnym dostępem do plików i sprzętu
permissions-sandboxed-title = W piaskownicy
permissions-sandboxed-body = Działa w odizolowanej piaskownicy Flatpak bez dodatkowych uprawnień
permissions-unknown-title = Nie wczytano uprawnień
permissions-unknown-body = Nie udało się zweryfikować uprawnień piaskownicy przed instalacją

perm-host-fs-title = Pełny dostęp do systemu plików
perm-host-fs-body = Może odczytywać i modyfikować pliki w dowolnym miejscu systemu
perm-host-fs-ro-title = Dostęp do systemu plików tylko do odczytu
perm-host-fs-ro-body = Może odczytywać pliki w dowolnym miejscu systemu
perm-home-fs-title = Dostęp do katalogu domowego
perm-home-fs-body = Może odczytywać i zapisywać pliki w katalogu domowym
perm-home-fs-ro-title = Dostęp do katalogu domowego tylko do odczytu
perm-home-fs-ro-body = Może odczytywać pliki w katalogu domowym
perm-custom-fs-title = Dostęp do wybranych folderów
perm-custom-fs-ro-title = Dostęp do folderów tylko do odczytu
perm-sensitive-fs-title = Dostęp do wrażliwych folderów
perm-network-title = Dostęp do sieci
perm-network-body = Może łączyć się z internetem i siecią lokalną
perm-x11-title = Starsze okna X11
perm-x11-body = Używa X11 bezpośrednio bez izolacji wyświetlania Wayland
perm-dbus-all-title = Nieograniczony dostęp do D-Bus
perm-dbus-all-body = Może komunikować się z dowolnymi usługami systemowymi lub sesji
perm-ssh-auth-title = Dostęp do agenta SSH
perm-ssh-auth-body = Może używać kluczy przechowywanych przez agenta uwierzytelniania SSH
perm-gpg-agent-title = Dostęp do agenta GPG
perm-gpg-agent-body = Może podpisywać lub odszyfrowywać dane przy użyciu agenta GPG
perm-pcsc-title = Dostęp do kart inteligentnych
perm-pcsc-body = Może komunikować się z kartami inteligentnymi i kluczami bezpieczeństwa
perm-cups-title = Dostęp do drukowania
perm-cups-body = Może wysyłać zadania drukowania do skonfigurowanych drukarek
perm-audio-title = Dostęp do dźwięku
perm-audio-body = Może odtwarzać lub nagrywać dźwięk
perm-devices-all-title = Pełny dostęp do urządzeń
perm-devices-all-body = Może uzyskiwać dostęp do kamer, kontrolerów wejściowych i urządzeń USB
perm-gpu-title = Akceleracja GPU
perm-gpu-body = Używa sprzętowego renderowania grafiki
perm-kvm-title = Dostęp do wirtualizacji sprzętowej
perm-kvm-body = Może uzyskiwać dostęp do urządzeń wirtualizacji KVM
perm-devel-title = Debugowanie i śledzenie procesów
perm-devel-body = Może podłączać debugery i sprawdzać inne procesy w piaskownicy
perm-host-exec-title = Wykonywanie poleceń na hoście
perm-host-exec-body = Może uruchamiać polecenia poza piaskownicą przez pomocnika sesji Flatpak
perm-session-bus-title = Dostęp do usług sesji
perm-system-bus-title = Dostęp do usług systemowych

origin-flatpak-label = Flatpak ({ $remote } · { $scope })
origin-native-plain = Pakiet systemowy
origin-native-repo = Pakiet systemowy ({ $repo })
age-rating-all = Dla wszystkich

detail-version = Wersja
detail-download-size = Rozmiar pobierania
detail-installed-size = Rozmiar po instalacji
detail-source = Źródło
detail-license = Licencja
detail-age-rating = Kategoria wiekowa

link-website = Strona internetowa
link-bugtracker = Zgłaszanie błędów
link-donate = Wesprzyj
link-source-code = Kod źródłowy

local-kind-flatpakref = Odwołanie do aplikacji Flatpak
local-kind-flatpakrepo = Konfiguracja repozytorium Flatpak
local-kind-flatpak-bundle = Pakiet offline Flatpak
local-kind-rpm = Pakiet systemowy RPM
local-kind-deb = Pakiet systemowy Debian
local-unsigned-warning = Ten pakiet nie jest podpisany przez zaufane źródło oprogramowania. Zainstaluj go tylko, jeśli ufasz jego pochodzeniu.
local-file-path = Plik
local-file-size = Rozmiar pliku
local-remote-url = Adres URL repozytorium
flatpak-install-scope = Zakres instalacji
local-native-unavailable = Instalacja pakietów systemowych jest niedostępna w tym systemie
local-flatpak-unavailable = Flatpak jest niedostępny w tym systemie
local-busy-wait = Poczekaj na zakończenie bieżących operacji
local-bundle-origin = Źródło: { $origin }
local-package-fallback = Pakiet

dialog-software-sources = Źródła oprogramowania
dialog-add-remote = Dodaj repozytorium Flatpak
dialog-preferences = Preferencje

sources-flatpak-section = Repozytoria Flatpak
sources-native-section = Repozytoria systemowe
sources-no-flatpak-remotes = Nie skonfigurowano repozytoriów Flatpak
sources-no-flatpak-remotes-body = Dodaj zdalne repozytorium, aby przeglądać aplikacje Flatpak
sources-native-unavailable-title = Repozytoria systemowe niedostępne
sources-flatpak-unavailable-title = Flatpak niedostępny
sources-no-native-repos = Nie znaleziono repozytoriów systemowych

remote-name-label = Nazwa
remote-url-label = Adres URL repozytorium
remote-url-hint = Wpisz nazwę repozytorium i adres URL https://
remote-name-invalid = Nazwa repozytorium może zawierać tylko litery, cyfry, '.', '-' i '_'

pref-page-general = Ogólne
pref-page-updates = Aktualizacje
pref-section-sources = Źródła i wyszukiwanie
pref-section-updates = Zachowanie aktualizacji
pref-preferred-source = Preferowane źródło
pref-preferred-source-desc = Domyślne źródło, gdy aplikacja jest dostępna zarówno w Flatpak, jak i w repozytoriach systemowych
pref-flatpak-scope = Domyślny zakres Flatpak
pref-flatpak-scope-desc = Instaluj nowe aplikacje Flatpak dla bieżącego użytkownika lub dla całego systemu
pref-show-system-packages = Pakiety systemowe w wynikach wyszukiwania
pref-show-system-packages-desc = Dołączaj niegraficzne pakiety wiersza poleceń w dodatkowej sekcji wyników
pref-auto-check = Sprawdzaj automatycznie
pref-auto-check-desc = Uruchamiaj okresowe sprawdzanie aktualizacji w tle za pomocą zegara użytkownika systemd
pref-check-interval = Częstotliwość sprawdzania
pref-check-interval-desc = Jak często w tle wyszukiwać nowe aktualizacje
pref-check-interval-disabled = Włącz automatyczne sprawdzanie, aby zmienić częstotliwość
pref-skip-metered = Pomiń połączenia taryfowe
pref-skip-metered-desc = Unikaj automatycznego sprawdzania w sieciach komórkowych lub z limitem danych
pref-native-offline = Instaluj aktualizacje systemu offline
pref-native-offline-desc = Pobieraj aktualizacje systemu i instaluj je bezpiecznie podczas ponownego uruchomienia
interval-6h = Co 6 godzin
interval-daily = Codziennie
interval-weekly = Co tydzień

job-queued = W kolejce
job-authorizing = Oczekiwanie na autoryzację…
job-canceling = Anulowanie…
job-working = Praca w toku…
job-cannot-cancel = Nie można anulować podczas tego kroku
job-flatpak-updates = Aktualizacje Flatpak
job-flatpak-system-updates = Aktualizacje systemowe Flatpak
job-unused-runtimes = Nieużywane środowiska
error-partial-update-failed = { $count ->
    [one] Nie powiodła się { $count } aktualizacja: { $detail }
    [few] Nie powiodły się { $count } aktualizacje: { $detail }
    [many] Nie powiodło się { $count } aktualizacji: { $detail }
   *[other] Nie powiodło się { $count } aktualizacji: { $detail }
}

alert-uninstall-title = Odinstalować { $name }?
alert-uninstall-body-source = Spowoduje to usunięcie { $source }. W każdej chwili możesz ponownie zainstalować tę aplikację.
alert-uninstall-dependents-source = Usunięcie { $source } usunie również zależne pakiety: { $packages }.
uninstall-delete-data = Usuń dane i ustawienia aplikacji
alert-remove-remote-title = Usunąć { $name }?
alert-remove-remote-body = Aplikacje z tego repozytorium przestaną otrzymywać aktualizacje.
alert-restart-title = Uruchomić ponownie i zainstalować aktualizacje?
alert-restart-body = { $count ->
    [one] Komputer uruchomi się ponownie, aby zainstalować { $count } przygotowaną aktualizację systemu.
    [few] Komputer uruchomi się ponownie, aby zainstalować { $count } przygotowane aktualizacje systemu.
    [many] Komputer uruchomi się ponownie, aby zainstalować { $count } przygotowanych aktualizacji systemu.
   *[other] Komputer uruchomi się ponownie, aby zainstalować { $count } przygotowanych aktualizacji systemu.
}
alert-remove-unused-title = { $count ->
    [one] Usunąć { $count } nieużywane środowisko?
    [few] Usunąć { $count } nieużywane środowiska?
    [many] Usunąć { $count } nieużywanych środowisk?
   *[other] Usunąć { $count } nieużywanych środowisk?
}
alert-remove-unused-body = { $count ->
    [one] Spowoduje to usunięcie { $count } nieużywanego środowiska i zwolnienie { $size } miejsca na dysku. Aplikacje, które będą go później potrzebować, pobiorą je ponownie.
    [few] Spowoduje to usunięcie { $count } nieużywanych środowisk i zwolnienie { $size } miejsca na dysku. Aplikacje, które będą ich później potrzebować, pobiorą je ponownie.
    [many] Spowoduje to usunięcie { $count } nieużywanych środowisk i zwolnienie { $size } miejsca na dysku. Aplikacje, które będą ich później potrzebować, pobiorą je ponownie.
   *[other] Spowoduje to usunięcie { $count } nieużywanych środowisk i zwolnienie { $size } miejsca na dysku. Aplikacje, które będą ich później potrzebować, pobiorą je ponownie.
}

toast-operation-canceled = Anulowano operację
toast-auth-canceled = Anulowano autoryzację
toast-sources-updated = Zaktualizowano źródła oprogramowania
toast-restarting-for-updates = Ponowne uruchamianie w celu instalacji aktualizacji…
toast-app-not-found = Nie znaleziono aplikacji { $id }
toast-launch-failed = Nie udało się otworzyć { $name }
toast-invalid-link = Zablokowano odnośnik z nieobsługiwanym schematem
toast-installed = Zainstalowano { $name }
toast-uninstalled = Odinstalowano { $name }
toast-updated = Zaktualizowano { $name }
toast-already-up-to-date = { $name } jest już aktualna
toast-unused-removed = Usunięto nieużywane środowiska
toast-offline-ready = Aktualizacje systemu gotowe do instalacji przy ponownym uruchomieniu
toast-remote-added = Dodano { $name }

size-bytes = { $count ->
    [one] { $count } bajt
    [few] { $count } bajty
    [many] { $count } bajtów
   *[other] { $count } bajtów
}
size-kb = { $value } KB
size-mb = { $value } MB
size-gb = { $value } GB

notification-updates-title = Dostępne aktualizacje oprogramowania
notification-updates-body = { $count ->
    [one] { $count } aktualizacja oprogramowania jest gotowa do instalacji.
    [few] { $count } aktualizacje oprogramowania są gotowe do instalacji.
    [many] { $count } aktualizacji oprogramowania jest gotowych do instalacji.
   *[other] { $count } aktualizacji oprogramowania jest gotowych do instalacji.
}
notification-updates-security-body = { $count ->
    [one] { $count } gotowa aktualizacja, w tym { $security } zabezpieczeń.
    [few] { $security ->
        [one] { $count } gotowe aktualizacje, w tym { $security } aktualizacja zabezpieczeń.
        [few] { $count } gotowe aktualizacje, w tym { $security } aktualizacje zabezpieczeń.
        [many] { $count } gotowe aktualizacje, w tym { $security } aktualizacji zabezpieczeń.
       *[other] { $count } gotowe aktualizacje, w tym { $security } aktualizacji zabezpieczeń.
    }
    [many] { $security ->
        [one] { $count } gotowych aktualizacji, w tym { $security } aktualizacja zabezpieczeń.
        [few] { $count } gotowych aktualizacji, w tym { $security } aktualizacje zabezpieczeń.
        [many] { $count } gotowych aktualizacji, w tym { $security } aktualizacji zabezpieczeń.
       *[other] { $count } gotowych aktualizacji, w tym { $security } aktualizacji zabezpieczeń.
    }
   *[other] { $security ->
        [one] { $count } gotowych aktualizacji, w tym { $security } aktualizacja zabezpieczeń.
        [few] { $count } gotowych aktualizacji, w tym { $security } aktualizacje zabezpieczeń.
        [many] { $count } gotowych aktualizacji, w tym { $security } aktualizacji zabezpieczeń.
       *[other] { $count } gotowych aktualizacji, w tym { $security } aktualizacji zabezpieczeń.
    }
}
notification-install-complete-title = Instalacja zakończona
notification-remove-complete-title = Odinstalowanie zakończone
notification-update-complete-title = Zaktualizowano oprogramowanie
notification-offline-ready-title = Uruchom ponownie, aby zainstalować aktualizacje
