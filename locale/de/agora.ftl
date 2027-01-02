app-title = Software
about-summary = Anwendungen und Systempakete durchsuchen, installieren und aktualisieren
translator-credits = sachesi

tab-explore = Entdecken
tab-installed = Installiert
tab-updates = Aktualisierungen
tab-updates-count = Aktualisierungen ({ $count })
tab-updates-overflow = Aktualisierungen (99+)

menu-software-sources = Softwarequellen
menu-preferences = Einstellungen
menu-packages = Pakete
menu-view = Ansicht
menu-go = Gehe zu
menu-back = Zurück
menu-remove-unused-runtimes = Unbenutzte Laufzeiten entfernen
menu-source-filter = Quellenfilter

shortcut-section-navigation = Navigation
shortcut-section-general = Allgemein
shortcut-search = Suchen
shortcut-refresh = Nach Aktualisierungen suchen
shortcut-explore = Entdecken
shortcut-installed = Installiert
shortcut-updates = Aktualisierungen
shortcut-preferences = Einstellungen

action-add = Hinzufügen
action-add-remote = Repository hinzufügen…
action-add-source = Quelle hinzufügen
action-cancel = Abbrechen
action-check-updates = Nach Aktualisierungen suchen
action-clear-search = Suche leeren
action-close = Schließen
action-download-prepare = Herunterladen und vorbereiten
action-install = Installieren
action-next-screenshot = Nächstes Bildschirmfoto
action-open = Öffnen
action-open-updates = Aktualisierungen öffnen
action-previous-screenshot = Vorheriges Bildschirmfoto
action-remove = Entfernen
action-remove-remote = Repository entfernen
action-remove-unused = Unbenutzte entfernen
action-restart = Neu starten
action-restart-update = Neu starten und aktualisieren
action-search = Suchen
action-uninstall = Deinstallieren
action-update = Aktualisieren
action-update-all = Alle aktualisieren
action-update-system = System aktualisieren

loading-catalog = Softwarekatalog wird geladen…
search-placeholder = Apps und Pakete durchsuchen
search-applications = Anwendungen
search-system-packages = Systempakete
search-system-packages-desc = Befehlszeilenwerkzeuge und Bibliotheken aus Distributionspaketquellen
search-system-loading = Systempakete werden durchsucht…

filter-all = Alle
filter-all-sources = Alle Quellen
filter-installed = Installiert
source-flatpak = Flatpak
source-native = System
scope-user = Benutzer
scope-system = System

badge-installed = Installiert
badge-security = Sicherheit
badge-unused = Unbenutzt
badge-verified = Verifiziert

banner-offline = Offline. Stellen Sie eine Internetverbindung her, um nach Aktualisierungen zu suchen oder Software zu installieren
banner-offline-ready = { $count ->
    [one] { $count } Systemaktualisierung ist zur Installation beim Neustart bereit
   *[other] { $count } Systemaktualisierungen sind zur Installation beim Neustart bereit
}
banner-offline-completed = Systemaktualisierungen installiert
banner-offline-failed = Systemaktualisierungen fehlgeschlagen: { $detail }
offline-update-failed-fallback = Offline-Aktualisierung wurde nicht abgeschlossen
banner-native-unavailable = Die Systempaketverwaltung ist auf diesem System nicht verfügbar; es wird nur Flatpak-Software angezeigt
banner-flatpak-unavailable = Flatpak ist auf diesem System nicht verfügbar; es werden nur Systempakete angezeigt
banner-no-backends = Weder PackageKit noch Flatpak ist auf diesem System verfügbar

explore-featured = Empfohlen
explore-categories = Kategorien
explore-more = Weitere Anwendungen

cat-audio-video = Audio und Video
cat-create = Kreativität
cat-develop = Entwicklung
cat-games = Spiele
cat-graphics = Grafik
cat-network = Netzwerk
cat-office = Büro
cat-science = Wissenschaft
cat-system = System
cat-utilities = Werkzeuge
category-app-count = { $count ->
    [one] { $count } App
   *[other] { $count } Apps
}

empty-catalog-title = Keine Software verfügbar
empty-catalog-body = Aktivieren Sie ein Flatpak-Repository oder eine Distributionspaketquelle, um Software zu durchsuchen.
empty-category-title = Keine Anwendungen in dieser Kategorie
empty-category-body = Versuchen Sie, die Quellen zu wechseln oder Ihre Softwarequellen zu prüfen.
empty-search-title = Keine passende Software
empty-search-body = Versuchen Sie einen anderen Suchbegriff oder prüfen Sie Ihre aktivierten Quellen.
empty-installed-title = Keine installierten Anwendungen
empty-installed-body = Installierte Anwendungen erscheinen hier.

installed-active-jobs = Laufende Vorgänge
installed-applications = Installierte Anwendungen
installed-runtimes = Laufzeiten und Erweiterungen
runtimes-summary = { $count ->
    [one] { $count } gemeinsame Laufzeit oder Erweiterung
   *[other] { $count } gemeinsame Laufzeiten und Erweiterungen
}
runtimes-unused-title = { $count ->
    [one] { $count } unbenutzte Laufzeit
   *[other] { $count } unbenutzte Laufzeiten
}
runtimes-unused-size = { $size } Speicherplatz freigeben
runtime-kind-addon = Erweiterung
runtime-kind-runtime = Laufzeit

updates-available-heading = Aktualisierungen verfügbar
updates-applications = Anwendungsaktualisierungen
updates-system-group = Systemaktualisierungen
updates-summary-count = { $count ->
    [one] { $count } Aktualisierung bereit
   *[other] { $count } Aktualisierungen bereit
}
updates-summary-size = { $count ->
    [one] { $count } Aktualisierung bereit · { $size }
   *[other] { $count } Aktualisierungen bereit · { $size }
}
updates-system-summary = { $count ->
    [one] { $count } Systempaket
   *[other] { $count } Systempakete
}
updates-system-summary-size = { $count ->
    [one] { $count } Systempaket · { $size }
   *[other] { $count } Systempakete · { $size }
}
updates-disabled-offline = Stellen Sie eine Internetverbindung her, um Aktualisierungen herunterzuladen
updates-checking = Suche nach Aktualisierungen…
updates-in-progress = Software wird aktualisiert…
updates-offline-explain = Lädt Pakete herunter und installiert sie sauber beim Neustart
updates-prepared-explain = Heruntergeladen und bereit zur Installation beim Neustart
updates-live-explain = Installiert Systempakete sofort ohne Neustart
updates-system-prepared-title = Bereit zum Neustart
updates-system-prepare-title = Offline-Systemaktualisierung
updates-system-live-title = Systempaketaktualisierung
updates-up-to-date-title = Software ist aktuell
updates-up-to-date-checked = Zuletzt geprüft: { $when }. Alle Anwendungen und Systempakete sind aktuell.
updates-never-checked = Suchen Sie nach Aktualisierungen, um Neuigkeiten zu sehen.
updates-check-failed-title = Suche nach Aktualisierungen fehlgeschlagen
updates-check-failed-body = Prüfen Sie Ihre Netzwerkverbindung oder Softwarequellen und versuchen Sie es erneut.

details-title-fallback = Anwendung
details-missing-title = Anwendung nicht gefunden
details-missing-body = Diese Anwendung befindet sich nicht in Ihren aktivierten Softwarequellen.
details-no-source = Derzeit ist keine installierbare Quelle aktiviert
details-eol-notice = Unterstützungsende: { $reason }
details-description = Beschreibung
details-permissions = Berechtigungen
details-information = Details
details-whats-new = Neuigkeiten
details-open-screenshot = Bildschirmfoto anzeigen
details-screenshot-unavailable = Bildschirmfoto nicht verfügbar
install-disabled-offline = Stellen Sie eine Internetverbindung her, um Software zu installieren

permissions-unsandboxed-title = Ohne Sandbox
permissions-unsandboxed-body = Als Systempaket mit vollem Zugriff auf Ihre Dateien und Hardware installiert
permissions-sandboxed-title = In Sandbox
permissions-sandboxed-body = Läuft in einer isolierten Flatpak-Sandbox ohne zusätzliche Berechtigungen
permissions-unknown-title = Berechtigungen nicht geladen
permissions-unknown-body = Sandbox-Berechtigungen konnten vor der Installation nicht überprüft werden

perm-host-fs-title = Vollständiger Dateisystemzugriff
perm-host-fs-body = Kann Dateien überall auf dem System lesen und ändern
perm-host-fs-ro-title = Schreibgeschützter Dateisystemzugriff
perm-host-fs-ro-body = Kann Dateien überall auf dem System lesen
perm-home-fs-title = Zugriff auf den persönlichen Ordner
perm-home-fs-body = Kann Dateien in Ihrem persönlichen Ordner lesen und schreiben
perm-home-fs-ro-title = Schreibgeschützter Zugriff auf den persönlichen Ordner
perm-home-fs-ro-body = Kann Dateien in Ihrem persönlichen Ordner lesen
perm-custom-fs-title = Zugriff auf bestimmte Ordner
perm-custom-fs-ro-title = Schreibgeschützter Ordnerzugriff
perm-sensitive-fs-title = Zugriff auf sensible Ordner
perm-network-title = Netzwerkzugriff
perm-network-body = Kann Verbindungen zum Internet und lokalen Netzwerk herstellen
perm-x11-title = Veraltetes X11-Fenstersystem
perm-x11-body = Verwendet X11 direkt ohne Wayland-Anzeigeisolation
perm-dbus-all-title = Uneingeschränkter D-Bus-Zugriff
perm-dbus-all-body = Kann mit beliebigen System- oder Sitzungsdiensten kommunizieren
perm-ssh-auth-title = SSH-Agent-Zugriff
perm-ssh-auth-body = Kann Schlüssel Ihres SSH-Authentifizierungsagenten verwenden
perm-gpg-agent-title = GPG-Agent-Zugriff
perm-gpg-agent-body = Kann Daten mit Ihrem GPG-Agenten signieren oder entschlüsseln
perm-pcsc-title = Smartcard-Zugriff
perm-pcsc-body = Kann mit Smartcards und Sicherheitsschlüsseln kommunizieren
perm-cups-title = Druckzugriff
perm-cups-body = Kann Druckaufträge an eingerichtete Drucker senden
perm-audio-title = Audiozugriff
perm-audio-body = Kann Ton abspielen oder aufnehmen
perm-devices-all-title = Vollständiger Gerätezugriff
perm-devices-all-body = Kann auf Kameras, Eingabegeräte und USB-Geräte zugreifen
perm-gpu-title = GPU-Beschleunigung
perm-gpu-body = Verwendet hardwarebeschleunigte Grafikdarstellung
perm-kvm-title = Hardware-Virtualisierungszugriff
perm-kvm-body = Kann auf KVM-Virtualisierungsgeräte zugreifen
perm-devel-title = Debugging und Prozessverfolgung
perm-devel-body = Kann Debugger anhängen und andere Sandbox-Prozesse untersuchen
perm-host-exec-title = Host-Befehlsausführung
perm-host-exec-body = Kann über den Flatpak-Sitzungshelfer Befehle außerhalb der Sandbox ausführen
perm-session-bus-title = Zugriff auf Sitzungsdienste
perm-system-bus-title = Zugriff auf Systemdienste

origin-flatpak-label = Flatpak ({ $remote } · { $scope })
origin-native-plain = Systempaket
origin-native-repo = Systempaket ({ $repo })
age-rating-all = Alle Altersstufen

detail-version = Version
detail-download-size = Downloadgröße
detail-installed-size = Installierte Größe
detail-source = Quelle
detail-license = Lizenz
detail-age-rating = Altersfreigabe

link-website = Website
link-bugtracker = Fehlerverfolgung
link-donate = Spenden
link-source-code = Quellcode

local-kind-flatpakref = Flatpak-Anwendungsreferenz
local-kind-flatpakrepo = Flatpak-Repository-Konfiguration
local-kind-flatpak-bundle = Flatpak-Offline-Paket
local-kind-rpm = RPM-Systempaket
local-kind-deb = Debian-Systempaket
local-unsigned-warning = Dieses Paket ist nicht von einer vertrauenswürdigen Softwarequelle signiert. Installieren Sie es nur, wenn Sie der Herkunft vertrauen.
local-file-path = Datei
local-file-size = Dateigröße
local-remote-url = Repository-URL
flatpak-install-scope = Installationsbereich
local-native-unavailable = Die Installation von Systempaketen ist auf diesem System nicht verfügbar
local-flatpak-unavailable = Flatpak ist auf diesem System nicht verfügbar
local-busy-wait = Warten Sie, bis laufende Vorgänge abgeschlossen sind
local-bundle-origin = Herkunft: { $origin }
local-package-fallback = Paket

dialog-software-sources = Softwarequellen
dialog-add-remote = Flatpak-Repository hinzufügen
dialog-preferences = Einstellungen

sources-flatpak-section = Flatpak-Repositories
sources-native-section = Systempaketquellen
sources-no-flatpak-remotes = Keine Flatpak-Repositories eingerichtet
sources-no-flatpak-remotes-body = Fügen Sie ein Repository hinzu, um Flatpak-Anwendungen zu durchsuchen
sources-native-unavailable-title = Systempaketquellen nicht verfügbar
sources-flatpak-unavailable-title = Flatpak nicht verfügbar
sources-no-native-repos = Keine Systempaketquellen gefunden

remote-name-label = Name
remote-url-label = Repository-URL
remote-url-hint = Geben Sie einen Repository-Namen und eine https://-URL ein
remote-name-invalid = Der Repository-Name darf nur Buchstaben, Ziffern, '.', '-' und '_' enthalten

pref-page-general = Allgemein
pref-page-updates = Aktualisierungen
pref-section-sources = Quellen und Suche
pref-section-updates = Aktualisierungsverhalten
pref-preferred-source = Bevorzugte Quelle
pref-preferred-source-desc = Standardquelle, wenn eine App sowohl als Flatpak als auch in Systempaketquellen verfügbar ist
pref-flatpak-scope = Standard-Flatpak-Bereich
pref-flatpak-scope-desc = Neue Flatpak-Apps für Ihr Benutzerkonto oder systemweit installieren
pref-show-system-packages = Systempakete in der Suche
pref-show-system-packages-desc = Nicht-grafische Befehlszeilenpakete in einem zweiten Suchabschnitt anzeigen
pref-auto-check = Automatisch prüfen
pref-auto-check-desc = Regelmäßige Hintergrundprüfungen über den systemd-Benutzer-Timer ausführen
pref-check-interval = Prüfintervall
pref-check-interval-desc = Wie oft im Hintergrund nach Aktualisierungen gesucht wird
pref-check-interval-disabled = Aktivieren Sie automatische Prüfungen, um das Intervall zu ändern
pref-skip-metered = Getaktete Verbindungen überspringen
pref-skip-metered-desc = Automatische Prüfungen über Mobilfunk- oder getaktete Netzwerke vermeiden
pref-native-offline = Systemaktualisierungen offline installieren
pref-native-offline-desc = Systemaktualisierungen herunterladen und sicher beim Neustart installieren
interval-6h = Alle 6 Stunden
interval-daily = Täglich
interval-weekly = Wöchentlich

job-queued = In Warteschlange
job-authorizing = Warte auf Autorisierung…
job-canceling = Wird abgebrochen…
job-working = Wird ausgeführt…
job-cannot-cancel = In diesem Schritt nicht abbrechbar
job-flatpak-updates = Flatpak-Aktualisierungen
job-flatpak-system-updates = Flatpak-Systemaktualisierungen
job-unused-runtimes = Unbenutzte Laufzeiten
error-partial-update-failed = { $count ->
    [one] { $count } Aktualisierung fehlgeschlagen: { $detail }
   *[other] { $count } Aktualisierungen fehlgeschlagen: { $detail }
}

alert-uninstall-title = { $name } deinstallieren?
alert-uninstall-body-source = Dadurch wird { $source } entfernt. Sie können diese Anwendung jederzeit erneut installieren.
alert-uninstall-dependents-source = Das Entfernen von { $source } entfernt auch abhängige Pakete: { $packages }.
uninstall-delete-data = Anwendungsdaten und Einstellungen löschen
alert-remove-remote-title = { $name } entfernen?
alert-remove-remote-body = Anwendungen aus diesem Repository erhalten keine Aktualisierungen mehr.
alert-restart-title = Neu starten und Aktualisierungen installieren?
alert-restart-body = { $count ->
    [one] Ihr Computer wird neu gestartet, um { $count } vorbereitete Systemaktualisierung zu installieren.
   *[other] Ihr Computer wird neu gestartet, um { $count } vorbereitete Systemaktualisierungen zu installieren.
}
alert-remove-unused-title = { $count ->
    [one] { $count } unbenutzte Laufzeit entfernen?
   *[other] { $count } unbenutzte Laufzeiten entfernen?
}
alert-remove-unused-body = { $count ->
    [one] Dadurch wird { $count } unbenutzte Laufzeit entfernt und { $size } Speicherplatz freigegeben. Anwendungen, die sie später benötigen, laden sie erneut herunter.
   *[other] Dadurch werden { $count } unbenutzte Laufzeiten entfernt und { $size } Speicherplatz freigegeben. Anwendungen, die sie später benötigen, laden sie erneut herunter.
}

toast-operation-canceled = Vorgang abgebrochen
toast-auth-canceled = Autorisierung abgebrochen
toast-sources-updated = Softwarequellen aktualisiert
toast-restarting-for-updates = Neustart zur Installation von Aktualisierungen…
toast-app-not-found = Anwendung { $id } wurde nicht gefunden
toast-launch-failed = { $name } konnte nicht geöffnet werden
toast-invalid-link = Link mit nicht unterstütztem Schema blockiert
toast-installed = { $name } installiert
toast-uninstalled = { $name } deinstalliert
toast-updated = { $name } aktualisiert
toast-already-up-to-date = { $name } ist bereits aktuell
toast-unused-removed = Unbenutzte Laufzeiten entfernt
toast-offline-ready = Systemaktualisierungen bereit zur Installation beim Neustart
toast-remote-added = { $name } hinzugefügt

size-bytes = { $count ->
    [one] { $count } Byte
   *[other] { $count } Bytes
}
size-kb = { $value } KB
size-mb = { $value } MB
size-gb = { $value } GB

notification-updates-title = Softwareaktualisierungen verfügbar
notification-updates-body = { $count ->
    [one] { $count } Softwareaktualisierung ist zur Installation bereit.
   *[other] { $count } Softwareaktualisierungen sind zur Installation bereit.
}
notification-updates-security-body = { $count ->
    [one] { $count } Aktualisierung bereit, davon { $security } Sicherheitsaktualisierung.
   *[other] { $security ->
        [one] { $count } Aktualisierungen bereit, davon { $security } Sicherheitsaktualisierung.
       *[other] { $count } Aktualisierungen bereit, davon { $security } Sicherheitsaktualisierungen.
    }
}
notification-install-complete-title = Installation abgeschlossen
notification-remove-complete-title = Deinstallation abgeschlossen
notification-update-complete-title = Software aktualisiert
notification-offline-ready-title = Neu starten, um Aktualisierungen zu installieren
