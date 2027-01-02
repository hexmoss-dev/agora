app-title = Software
about-summary = Sfoglia, installa e aggiorna applicazioni e pacchetti di sistema
translator-credits = sachesi

tab-explore = Esplora
tab-installed = Installate
tab-updates = Aggiornamenti
tab-updates-count = Aggiornamenti ({ $count })
tab-updates-overflow = Aggiornamenti (99+)

menu-software-sources = Sorgenti software
menu-preferences = Preferenze
menu-packages = Pacchetti
menu-view = Visualizza
menu-go = Vai
menu-back = Indietro
menu-remove-unused-runtimes = Rimuovi runtime inutilizzati
menu-source-filter = Filtro sorgenti

shortcut-section-navigation = Navigazione
shortcut-section-general = Generali
shortcut-search = Cerca
shortcut-refresh = Controlla aggiornamenti
shortcut-explore = Esplora
shortcut-installed = Installate
shortcut-updates = Aggiornamenti
shortcut-preferences = Preferenze

action-add = Aggiungi
action-add-remote = Aggiungi repository…
action-add-source = Aggiungi sorgente
action-cancel = Annulla
action-check-updates = Controlla aggiornamenti
action-clear-search = Cancella ricerca
action-close = Chiudi
action-download-prepare = Scarica e prepara
action-install = Installa
action-next-screenshot = Schermata successiva
action-open = Apri
action-open-updates = Apri aggiornamenti
action-previous-screenshot = Schermata precedente
action-remove = Rimuovi
action-remove-remote = Rimuovi repository
action-remove-unused = Rimuovi inutilizzati
action-restart = Riavvia
action-restart-update = Riavvia e aggiorna
action-search = Cerca
action-uninstall = Disinstalla
action-update = Aggiorna
action-update-all = Aggiorna tutto
action-update-system = Aggiorna sistema

loading-catalog = Caricamento catalogo software…
search-placeholder = Cerca applicazioni e pacchetti
search-applications = Applicazioni
search-system-packages = Pacchetti di sistema
search-system-packages-desc = Strumenti da riga di comando e librerie dai repository della distribuzione
search-system-loading = Ricerca pacchetti di sistema…

filter-all = Tutti
filter-all-sources = Tutte le sorgenti
filter-installed = Installate
source-flatpak = Flatpak
source-native = Sistema
scope-user = Utente
scope-system = Sistema

badge-installed = Installata
badge-security = Sicurezza
badge-unused = Inutilizzato
badge-verified = Verificata

banner-offline = Offline. Connettiti a Internet per controllare gli aggiornamenti o installare software
banner-offline-ready = { $count ->
    [one] { $count } aggiornamento di sistema pronto per l’installazione al riavvio
   *[other] { $count } aggiornamenti di sistema pronti per l’installazione al riavvio
}
banner-offline-completed = Aggiornamenti di sistema installati
banner-offline-failed = Aggiornamenti di sistema non riusciti: { $detail }
offline-update-failed-fallback = L’aggiornamento offline non è stato completato
banner-native-unavailable = La gestione dei pacchetti di sistema non è disponibile su questo sistema; vengono mostrati solo software Flatpak
banner-flatpak-unavailable = Flatpak non è disponibile su questo sistema; vengono mostrati solo pacchetti di sistema
banner-no-backends = Né PackageKit né Flatpak sono disponibili su questo sistema

explore-featured = In evidenza
explore-categories = Categorie
explore-more = Altre applicazioni

cat-audio-video = Audio e video
cat-create = Creazione
cat-develop = Sviluppo
cat-games = Giochi
cat-graphics = Grafica
cat-network = Rete
cat-office = Ufficio
cat-science = Scienza
cat-system = Sistema
cat-utilities = Utilità
category-app-count = { $count ->
    [one] { $count } app
   *[other] { $count } app
}

empty-catalog-title = Nessun software disponibile
empty-catalog-body = Abilita un repository Flatpak o un repository della distribuzione per sfogliare il software.
empty-category-title = Nessuna applicazione nella categoria
empty-category-body = Prova a cambiare sorgente o controlla i tuoi repository software.
empty-search-title = Nessun software corrispondente
empty-search-body = Prova un termine di ricerca diverso o controlla le sorgenti abilitate.
empty-installed-title = Nessuna applicazione installata
empty-installed-body = Le applicazioni che installi appaiono qui.

installed-active-jobs = Operazioni attive
installed-applications = Applicazioni installate
installed-runtimes = Runtime e componenti aggiuntivi
runtimes-summary = { $count ->
    [one] { $count } runtime condiviso o componente aggiuntivo
   *[other] { $count } runtime condivisi e componenti aggiuntivi
}
runtimes-unused-title = { $count ->
    [one] { $count } runtime inutilizzato
   *[other] { $count } runtime inutilizzati
}
runtimes-unused-size = Libera { $size } di spazio su disco
runtime-kind-addon = Componente aggiuntivo
runtime-kind-runtime = Runtime

updates-available-heading = Aggiornamenti disponibili
updates-applications = Aggiornamenti applicazioni
updates-system-group = Aggiornamenti di sistema
updates-summary-count = { $count ->
    [one] { $count } aggiornamento pronto
   *[other] { $count } aggiornamenti pronti
}
updates-summary-size = { $count ->
    [one] { $count } aggiornamento pronto · { $size }
   *[other] { $count } aggiornamenti pronti · { $size }
}
updates-system-summary = { $count ->
    [one] { $count } pacchetto di sistema
   *[other] { $count } pacchetti di sistema
}
updates-system-summary-size = { $count ->
    [one] { $count } pacchetto di sistema · { $size }
   *[other] { $count } pacchetti di sistema · { $size }
}
updates-disabled-offline = Connettiti a Internet per scaricare gli aggiornamenti
updates-checking = Ricerca aggiornamenti…
updates-in-progress = Aggiornamento software…
updates-offline-explain = Scarica i pacchetti e li installa in modo sicuro al riavvio
updates-prepared-explain = Scaricato e pronto per l’installazione al riavvio
updates-live-explain = Installa subito i pacchetti di sistema senza riavviare
updates-system-prepared-title = Pronto al riavvio
updates-system-prepare-title = Aggiornamento di sistema offline
updates-system-live-title = Aggiornamento pacchetti di sistema
updates-up-to-date-title = Il software è aggiornato
updates-up-to-date-checked = Ultimo controllo: { $when }. Tutte le applicazioni e i pacchetti di sistema sono aggiornati.
updates-never-checked = Controlla gli aggiornamenti per vedere le novità.
updates-check-failed-title = Impossibile controllare gli aggiornamenti
updates-check-failed-body = Controlla la connessione di rete o le sorgenti software e riprova.

details-title-fallback = Applicazione
details-missing-title = Applicazione non trovata
details-missing-body = Questa applicazione non è presente nelle sorgenti software abilitate.
details-no-source = Nessuna sorgente installabile è attualmente abilitata
details-eol-notice = Fine del supporto: { $reason }
details-description = Descrizione
details-permissions = Permessi
details-information = Dettagli
details-whats-new = Novità
details-open-screenshot = Visualizza schermata
details-screenshot-unavailable = Schermata non disponibile
install-disabled-offline = Connettiti a Internet per installare software

permissions-unsandboxed-title = Senza sandbox
permissions-unsandboxed-body = Installata come pacchetto di sistema con accesso completo ai tuoi file e all’hardware
permissions-sandboxed-title = In sandbox
permissions-sandboxed-body = Eseguita in una sandbox Flatpak isolata senza permessi aggiuntivi
permissions-unknown-title = Permessi non caricati
permissions-unknown-body = Impossibile verificare i permessi della sandbox prima dell’installazione

perm-host-fs-title = Accesso completo al file system
perm-host-fs-body = Può leggere e modificare file ovunque sul sistema
perm-host-fs-ro-title = Accesso in sola lettura al file system
perm-host-fs-ro-body = Può leggere file ovunque sul sistema
perm-home-fs-title = Accesso alla cartella Home
perm-home-fs-body = Può leggere e scrivere file nella tua cartella Home
perm-home-fs-ro-title = Accesso in sola lettura alla cartella Home
perm-home-fs-ro-body = Può leggere file nella tua cartella Home
perm-custom-fs-title = Accesso a cartelle specifiche
perm-custom-fs-ro-title = Accesso in sola lettura a cartelle
perm-sensitive-fs-title = Accesso a cartelle sensibili
perm-network-title = Accesso alla rete
perm-network-body = Può connettersi a Internet e alla rete locale
perm-x11-title = Finestre X11 legacy
perm-x11-body = Usa X11 direttamente senza isolamento di visualizzazione Wayland
perm-dbus-all-title = Accesso D-Bus senza restrizioni
perm-dbus-all-body = Può comunicare con qualsiasi servizio di sistema o sessione
perm-ssh-auth-title = Accesso all’agente SSH
perm-ssh-auth-body = Può usare le chiavi gestite dal tuo agente di autenticazione SSH
perm-gpg-agent-title = Accesso all’agente GPG
perm-gpg-agent-body = Può firmare o decifrare dati usando il tuo agente GPG
perm-pcsc-title = Accesso alle smart card
perm-pcsc-body = Può comunicare con smart card e chiavi di sicurezza
perm-cups-title = Accesso alla stampa
perm-cups-body = Può inviare lavori di stampa alle stampanti configurate
perm-audio-title = Accesso audio
perm-audio-body = Può riprodurre o registrare audio
perm-devices-all-title = Accesso completo ai dispositivi
perm-devices-all-body = Può accedere a fotocamere, controller di input e dispositivi USB
perm-gpu-title = Accelerazione GPU
perm-gpu-body = Usa il rendering grafico hardware
perm-kvm-title = Accesso alla virtualizzazione hardware
perm-kvm-body = Può accedere ai dispositivi di virtualizzazione KVM
perm-devel-title = Debug e tracciamento processi
perm-devel-body = Può collegare debugger e ispezionare altri processi in sandbox
perm-host-exec-title = Esecuzione di comandi host
perm-host-exec-body = Può eseguire comandi fuori dalla sandbox tramite l’helper di sessione Flatpak
perm-session-bus-title = Accesso ai servizi di sessione
perm-system-bus-title = Accesso ai servizi di sistema

origin-flatpak-label = Flatpak ({ $remote } · { $scope })
origin-native-plain = Pacchetto di sistema
origin-native-repo = Pacchetto di sistema ({ $repo })
age-rating-all = Tutte le età

detail-version = Versione
detail-download-size = Dimensione download
detail-installed-size = Dimensione installata
detail-source = Sorgente
detail-license = Licenza
detail-age-rating = Fascia d’età

link-website = Sito web
link-bugtracker = Segnalazione bug
link-donate = Dona
link-source-code = Codice sorgente

local-kind-flatpakref = Riferimento applicazione Flatpak
local-kind-flatpakrepo = Configurazione repository Flatpak
local-kind-flatpak-bundle = Pacchetto offline Flatpak
local-kind-rpm = Pacchetto di sistema RPM
local-kind-deb = Pacchetto di sistema Debian
local-unsigned-warning = Questo pacchetto non è firmato da una sorgente software attendibile. Installalo solo se ti fidi della sua provenienza.
local-file-path = File
local-file-size = Dimensione file
local-remote-url = URL repository
flatpak-install-scope = Ambito di installazione
local-native-unavailable = L’installazione di pacchetti di sistema non è disponibile su questo sistema
local-flatpak-unavailable = Flatpak non è disponibile su questo sistema
local-busy-wait = Attendi il completamento delle operazioni in corso
local-bundle-origin = Origine: { $origin }
local-package-fallback = Pacchetto

dialog-software-sources = Sorgenti software
dialog-add-remote = Aggiungi repository Flatpak
dialog-preferences = Preferenze

sources-flatpak-section = Repository Flatpak
sources-native-section = Repository di sistema
sources-no-flatpak-remotes = Nessun repository Flatpak configurato
sources-no-flatpak-remotes-body = Aggiungi un repository remoto per sfogliare le applicazioni Flatpak
sources-native-unavailable-title = Repository di sistema non disponibili
sources-flatpak-unavailable-title = Flatpak non disponibile
sources-no-native-repos = Nessun repository di sistema trovato

remote-name-label = Nome
remote-url-label = URL repository
remote-url-hint = Inserisci un nome per il repository e un URL https://
remote-name-invalid = Il nome del repository può contenere solo lettere, cifre, '.', '-' e '_'

pref-page-general = Generali
pref-page-updates = Aggiornamenti
pref-section-sources = Sorgenti e ricerca
pref-section-updates = Comportamento aggiornamenti
pref-preferred-source = Sorgente preferita
pref-preferred-source-desc = Sorgente predefinita quando un’app è disponibile sia in Flatpak sia nei repository di sistema
pref-flatpak-scope = Ambito Flatpak predefinito
pref-flatpak-scope-desc = Installa le nuove app Flatpak per il tuo account utente o per tutto il sistema
pref-show-system-packages = Pacchetti di sistema nella ricerca
pref-show-system-packages-desc = Includi pacchetti da riga di comando non grafici in una sezione secondaria di ricerca
pref-auto-check = Controlla automaticamente
pref-auto-check-desc = Esegui controlli periodici in background tramite il timer utente systemd
pref-check-interval = Intervallo di controllo
pref-check-interval-desc = Frequenza dei controlli in background per nuovi aggiornamenti
pref-check-interval-disabled = Abilita i controlli automatici per cambiare l’intervallo
pref-skip-metered = Salta connessioni a consumo
pref-skip-metered-desc = Evita controlli automatici su reti cellulari o a consumo
pref-native-offline = Installa aggiornamenti di sistema offline
pref-native-offline-desc = Scarica gli aggiornamenti di sistema e installali in sicurezza al riavvio
interval-6h = Ogni 6 ore
interval-daily = Giornaliero
interval-weekly = Settimanale

job-queued = In coda
job-authorizing = In attesa di autorizzazione…
job-canceling = Annullamento…
job-working = Operazione in corso…
job-cannot-cancel = Impossibile annullare in questo passaggio
job-flatpak-updates = Aggiornamenti Flatpak
job-flatpak-system-updates = Aggiornamenti di sistema Flatpak
job-unused-runtimes = Runtime inutilizzati
error-partial-update-failed = { $count ->
    [one] { $count } aggiornamento non riuscito: { $detail }
   *[other] { $count } aggiornamenti non riusciti: { $detail }
}

alert-uninstall-title = Disinstallare { $name }?
alert-uninstall-body-source = Questa azione rimuove { $source }. Puoi reinstallare questa applicazione in qualsiasi momento.
alert-uninstall-dependents-source = La rimozione di { $source } rimuoverà anche i pacchetti dipendenti: { $packages }.
uninstall-delete-data = Elimina dati e impostazioni dell’applicazione
alert-remove-remote-title = Rimuovere { $name }?
alert-remove-remote-body = Le applicazioni di questo repository smetteranno di ricevere aggiornamenti.
alert-restart-title = Riavviare e installare gli aggiornamenti?
alert-restart-body = { $count ->
    [one] Il computer si riavvierà per installare { $count } aggiornamento di sistema preparato.
   *[other] Il computer si riavvierà per installare { $count } aggiornamenti di sistema preparati.
}
alert-remove-unused-title = { $count ->
    [one] Rimuovere { $count } runtime inutilizzato?
   *[other] Rimuovere { $count } runtime inutilizzati?
}
alert-remove-unused-body = { $count ->
    [one] Questa azione rimuove { $count } runtime inutilizzato e libera { $size } di spazio su disco. Le applicazioni che ne avranno bisogno in seguito lo scaricheranno nuovamente.
   *[other] Questa azione rimuove { $count } runtime inutilizzati e libera { $size } di spazio su disco. Le applicazioni che ne avranno bisogno in seguito li scaricheranno nuovamente.
}

toast-operation-canceled = Operazione annullata
toast-auth-canceled = Autorizzazione annullata
toast-sources-updated = Sorgenti software aggiornate
toast-restarting-for-updates = Riavvio per installare gli aggiornamenti…
toast-app-not-found = Applicazione { $id } non trovata
toast-launch-failed = Impossibile aprire { $name }
toast-invalid-link = Collegamento bloccato con schema non supportato
toast-installed = { $name } installata
toast-uninstalled = { $name } disinstallata
toast-updated = { $name } aggiornata
toast-already-up-to-date = { $name } è già aggiornata
toast-unused-removed = Runtime inutilizzati rimossi
toast-offline-ready = Aggiornamenti di sistema pronti per l’installazione al riavvio
toast-remote-added = { $name } aggiunto

size-bytes = { $count ->
    [one] { $count } byte
   *[other] { $count } byte
}
size-kb = { $value } KB
size-mb = { $value } MB
size-gb = { $value } GB

notification-updates-title = Aggiornamenti software disponibili
notification-updates-body = { $count ->
    [one] { $count } aggiornamento software è pronto per l’installazione.
   *[other] { $count } aggiornamenti software sono pronti per l’installazione.
}
notification-updates-security-body = { $count ->
    [one] { $count } aggiornamento pronto, incluso { $security } di sicurezza.
   *[other] { $security ->
        [one] { $count } aggiornamenti pronti, incluso { $security } aggiornamento di sicurezza.
       *[other] { $count } aggiornamenti pronti, inclusi { $security } aggiornamenti di sicurezza.
    }
}
notification-install-complete-title = Installazione completata
notification-remove-complete-title = Disinstallazione completata
notification-update-complete-title = Software aggiornato
notification-offline-ready-title = Riavvia per installare gli aggiornamenti
