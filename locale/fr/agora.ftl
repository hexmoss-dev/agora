app-title = Logiciels
about-summary = Parcourir, installer et mettre à jour des applications et paquets système
translator-credits = sachesi

tab-explore = Explorer
tab-installed = Installés
tab-updates = Mises à jour
tab-updates-count = Mises à jour ({ $count })
tab-updates-overflow = Mises à jour (99+)

menu-software-sources = Sources de logiciels
menu-preferences = Préférences
menu-packages = Paquets
menu-view = Affichage
menu-go = Aller
menu-back = Retour
menu-remove-unused-runtimes = Supprimer les environnements inutilisés
menu-source-filter = Filtrer par source

shortcut-section-navigation = Navigation
shortcut-section-general = Général
shortcut-search = Rechercher
shortcut-refresh = Vérifier les mises à jour
shortcut-explore = Explorer
shortcut-installed = Installés
shortcut-updates = Mises à jour
shortcut-preferences = Préférences

action-add = Ajouter
action-add-remote = Ajouter un dépôt…
action-add-source = Ajouter une source
action-cancel = Annuler
action-check-updates = Vérifier les mises à jour
action-clear-search = Effacer la recherche
action-close = Fermer
action-download-prepare = Télécharger et préparer
action-install = Installer
action-next-screenshot = Capture suivante
action-open = Ouvrir
action-open-updates = Ouvrir les mises à jour
action-previous-screenshot = Capture précédente
action-remove = Supprimer
action-remove-remote = Supprimer le dépôt
action-remove-unused = Supprimer les inutilisés
action-restart = Redémarrer
action-restart-update = Redémarrer et mettre à jour
action-search = Rechercher
action-uninstall = Désinstaller
action-update = Mettre à jour
action-update-all = Tout mettre à jour
action-update-system = Mettre à jour le système

loading-catalog = Chargement du catalogue de logiciels…
search-placeholder = Rechercher des applications et paquets
search-applications = Applications
search-system-packages = Paquets système
search-system-packages-desc = Outils en ligne de commande et bibliothèques des dépôts de la distribution
search-system-loading = Recherche de paquets système…

filter-all = Tous
filter-all-sources = Toutes les sources
filter-installed = Installés
source-flatpak = Flatpak
source-native = Système
scope-user = Utilisateur
scope-system = Système

badge-installed = Installé
badge-security = Sécurité
badge-unused = Inutilisé
badge-verified = Vérifié

banner-offline = Hors ligne. Connectez-vous à Internet pour vérifier les mises à jour ou installer des logiciels
banner-offline-ready = { $count ->
    [one] { $count } mise à jour système prête à être installée au redémarrage
   *[other] { $count } mises à jour système prêtes à être installées au redémarrage
}
banner-offline-completed = Mises à jour système installées
banner-offline-failed = Échec des mises à jour système : { $detail }
offline-update-failed-fallback = La mise à jour hors ligne ne s’est pas terminée
banner-native-unavailable = La gestion des paquets système est indisponible sur ce système ; seuls les logiciels Flatpak sont affichés
banner-flatpak-unavailable = Flatpak est indisponible sur ce système ; seuls les paquets système sont affichés
banner-no-backends = Ni PackageKit ni Flatpak n’est disponible sur ce système

explore-featured = À la une
explore-categories = Catégories
explore-more = Plus d’applications

cat-audio-video = Audio et vidéo
cat-create = Création
cat-develop = Développement
cat-games = Jeux
cat-graphics = Graphisme
cat-network = Réseau
cat-office = Bureautique
cat-science = Sciences
cat-system = Système
cat-utilities = Utilitaires
category-app-count = { $count ->
    [one] { $count } application
   *[other] { $count } applications
}

empty-catalog-title = Aucun logiciel disponible
empty-catalog-body = Activez un dépôt Flatpak ou un dépôt de distribution pour parcourir les logiciels.
empty-category-title = Aucune application dans cette catégorie
empty-category-body = Essayez de changer de source ou de vérifier vos dépôts logiciels.
empty-search-title = Aucun logiciel correspondant
empty-search-body = Essayez un autre terme de recherche ou vérifiez vos sources activées.
empty-installed-title = Aucune application installée
empty-installed-body = Les applications que vous installez apparaissent ici.

installed-active-jobs = Opérations en cours
installed-applications = Applications installées
installed-runtimes = Environnements et modules
runtimes-summary = { $count ->
    [one] { $count } environnement partagé ou module
   *[other] { $count } environnements partagés et modules
}
runtimes-unused-title = { $count ->
    [one] { $count } environnement inutilisé
   *[other] { $count } environnements inutilisés
}
runtimes-unused-size = Libérer { $size } d’espace disque
runtime-kind-addon = Module
runtime-kind-runtime = Environnement

updates-available-heading = Mises à jour disponibles
updates-applications = Mises à jour d’applications
updates-system-group = Mises à jour système
updates-summary-count = { $count ->
    [one] { $count } mise à jour prête
   *[other] { $count } mises à jour prêtes
}
updates-summary-size = { $count ->
    [one] { $count } mise à jour prête · { $size }
   *[other] { $count } mises à jour prêtes · { $size }
}
updates-system-summary = { $count ->
    [one] { $count } paquet système
   *[other] { $count } paquets système
}
updates-system-summary-size = { $count ->
    [one] { $count } paquet système · { $size }
   *[other] { $count } paquets système · { $size }
}
updates-disabled-offline = Connectez-vous à Internet pour télécharger les mises à jour
updates-checking = Recherche de mises à jour…
updates-in-progress = Mise à jour des logiciels…
updates-offline-explain = Télécharge les paquets et les installe proprement au redémarrage
updates-prepared-explain = Téléchargé et prêt à être installé au redémarrage
updates-live-explain = Installe les paquets système immédiatement sans redémarrer
updates-system-prepared-title = Prêt à redémarrer
updates-system-prepare-title = Mise à jour système hors ligne
updates-system-live-title = Mise à jour des paquets système
updates-up-to-date-title = Les logiciels sont à jour
updates-up-to-date-checked = Dernière vérification : { $when }. Toutes les applications et tous les paquets système sont à jour.
updates-never-checked = Vérifiez les mises à jour pour voir les nouveautés.
updates-check-failed-title = Impossible de vérifier les mises à jour
updates-check-failed-body = Vérifiez votre connexion réseau ou vos sources de logiciels et réessayez.

details-title-fallback = Application
details-missing-title = Application introuvable
details-missing-body = Cette application ne figure pas dans vos sources de logiciels activées.
details-no-source = Aucune source installable n’est actuellement activée
details-eol-notice = Fin de vie : { $reason }
details-description = Description
details-permissions = Permissions
details-information = Détails
details-whats-new = Nouveautés
details-open-screenshot = Voir la capture
details-screenshot-unavailable = Capture indisponible
install-disabled-offline = Connectez-vous à Internet pour installer des logiciels

permissions-unsandboxed-title = Hors bac à sable
permissions-unsandboxed-body = Installé comme paquet système avec un accès complet à vos fichiers et à votre matériel
permissions-sandboxed-title = En bac à sable
permissions-sandboxed-body = S’exécute dans un bac à sable Flatpak isolé sans permissions supplémentaires
permissions-unknown-title = Permissions non chargées
permissions-unknown-body = Les permissions du bac à sable n’ont pas pu être vérifiées avant l’installation

perm-host-fs-title = Accès complet au système de fichiers
perm-host-fs-body = Peut lire et modifier des fichiers partout sur le système
perm-host-fs-ro-title = Accès en lecture seule au système de fichiers
perm-host-fs-ro-body = Peut lire des fichiers partout sur le système
perm-home-fs-title = Accès au dossier personnel
perm-home-fs-body = Peut lire et écrire des fichiers dans votre dossier personnel
perm-home-fs-ro-title = Accès en lecture seule au dossier personnel
perm-home-fs-ro-body = Peut lire des fichiers dans votre dossier personnel
perm-custom-fs-title = Accès à des dossiers spécifiques
perm-custom-fs-ro-title = Accès en lecture seule à des dossiers
perm-sensitive-fs-title = Accès à des dossiers sensibles
perm-network-title = Accès réseau
perm-network-body = Peut se connecter à Internet et au réseau local
perm-x11-title = Fenêtrage X11 hérité
perm-x11-body = Utilise X11 directement sans isolation d’affichage Wayland
perm-dbus-all-title = Accès D-Bus illimité
perm-dbus-all-body = Peut communiquer avec n’importe quel service système ou de session
perm-ssh-auth-title = Accès à l’agent SSH
perm-ssh-auth-body = Peut utiliser les clés détenues par votre agent d’authentification SSH
perm-gpg-agent-title = Accès à l’agent GPG
perm-gpg-agent-body = Peut signer ou déchiffrer des données via votre agent GPG
perm-pcsc-title = Accès aux cartes à puce
perm-pcsc-body = Peut communiquer avec des cartes à puce et clés de sécurité
perm-cups-title = Accès à l’impression
perm-cups-body = Peut envoyer des tâches d’impression aux imprimantes configurées
perm-audio-title = Accès audio
perm-audio-body = Peut lire ou enregistrer du son
perm-devices-all-title = Accès complet aux périphériques
perm-devices-all-body = Peut accéder aux caméras, contrôleurs d’entrée et périphériques USB
perm-gpu-title = Accélération GPU
perm-gpu-body = Utilise le rendu graphique matériel
perm-kvm-title = Accès à la virtualisation matérielle
perm-kvm-body = Peut accéder aux périphériques de virtualisation KVM
perm-devel-title = Débogage et traçage de processus
perm-devel-body = Peut attacher des débogueurs et inspecter d’autres processus isolés
perm-host-exec-title = Exécution de commandes hôtes
perm-host-exec-body = Peut exécuter des commandes hors du bac à sable via l’assistant de session Flatpak
perm-session-bus-title = Accès aux services de session
perm-system-bus-title = Accès aux services système

origin-flatpak-label = Flatpak ({ $remote } · { $scope })
origin-native-plain = Paquet système
origin-native-repo = Paquet système ({ $repo })
age-rating-all = Tous publics

detail-version = Version
detail-download-size = Taille du téléchargement
detail-installed-size = Taille installée
detail-source = Source
detail-license = Licence
detail-age-rating = Classification par âge

link-website = Site web
link-bugtracker = Suivi des bogues
link-donate = Faire un don
link-source-code = Code source

local-kind-flatpakref = Référence d’application Flatpak
local-kind-flatpakrepo = Configuration de dépôt Flatpak
local-kind-flatpak-bundle = Paquet hors ligne Flatpak
local-kind-rpm = Paquet système RPM
local-kind-deb = Paquet système Debian
local-unsigned-warning = Ce paquet n’est pas signé par une source logicielle de confiance. Ne l’installez que si vous avez confiance en sa provenance.
local-file-path = Fichier
local-file-size = Taille du fichier
local-remote-url = URL du dépôt
flatpak-install-scope = Portée d’installation
local-native-unavailable = L’installation de paquets système est indisponible sur ce système
local-flatpak-unavailable = Flatpak est indisponible sur ce système
local-busy-wait = Attendez la fin des opérations en cours
local-bundle-origin = Origine : { $origin }
local-package-fallback = Paquet

dialog-software-sources = Sources de logiciels
dialog-add-remote = Ajouter un dépôt Flatpak
dialog-preferences = Préférences

sources-flatpak-section = Dépôts Flatpak
sources-native-section = Dépôts système
sources-no-flatpak-remotes = Aucun dépôt Flatpak configuré
sources-no-flatpak-remotes-body = Ajoutez un dépôt distant pour parcourir les applications Flatpak
sources-native-unavailable-title = Dépôts système indisponibles
sources-flatpak-unavailable-title = Flatpak indisponible
sources-no-native-repos = Aucun dépôt système trouvé

remote-name-label = Nom
remote-url-label = URL du dépôt
remote-url-hint = Saisissez un nom de dépôt et une URL https://
remote-name-invalid = Le nom du dépôt ne peut contenir que des lettres, chiffres, '.', '-' et '_'

pref-page-general = Général
pref-page-updates = Mises à jour
pref-section-sources = Sources et recherche
pref-section-updates = Comportement des mises à jour
pref-preferred-source = Source préférée
pref-preferred-source-desc = Source par défaut lorsqu’une application est disponible à la fois en Flatpak et dans les dépôts système
pref-flatpak-scope = Portée Flatpak par défaut
pref-flatpak-scope-desc = Installer les nouvelles applications Flatpak pour votre compte utilisateur ou pour tout le système
pref-show-system-packages = Paquets système dans la recherche
pref-show-system-packages-desc = Inclure les paquets en ligne de commande dans une section secondaire de recherche
pref-auto-check = Vérifier automatiquement
pref-auto-check-desc = Exécuter des vérifications périodiques en arrière-plan via le minuteur utilisateur systemd
pref-check-interval = Intervalle de vérification
pref-check-interval-desc = Fréquence des vérifications automatiques en arrière-plan
pref-check-interval-disabled = Activez la vérification automatique pour modifier l’intervalle
pref-skip-metered = Ignorer les connexions limitées
pref-skip-metered-desc = Éviter les vérifications automatiques sur les réseaux cellulaires ou limités
pref-native-offline = Installer les mises à jour système hors ligne
pref-native-offline-desc = Télécharger les mises à jour système et les installer en toute sécurité au redémarrage
interval-6h = Toutes les 6 heures
interval-daily = Quotidienne
interval-weekly = Hebdomadaire

job-queued = En file d’attente
job-authorizing = En attente d’autorisation…
job-canceling = Annulation…
job-working = En cours…
job-cannot-cancel = Impossible d’annuler pendant cette étape
job-flatpak-updates = Mises à jour Flatpak
job-flatpak-system-updates = Mises à jour système Flatpak
job-unused-runtimes = Environnements inutilisés
error-partial-update-failed = { $count ->
    [one] { $count } mise à jour a échoué : { $detail }
   *[other] { $count } mises à jour ont échoué : { $detail }
}

alert-uninstall-title = Désinstaller { $name } ?
alert-uninstall-body-source = Ceci supprime { $source }. Vous pourrez réinstaller cette application à tout moment.
alert-uninstall-dependents-source = La suppression de { $source } supprimera aussi les paquets dépendants : { $packages }.
uninstall-delete-data = Supprimer les données et paramètres de l’application
alert-remove-remote-title = Supprimer { $name } ?
alert-remove-remote-body = Les applications de ce dépôt ne recevront plus de mises à jour.
alert-restart-title = Redémarrer et installer les mises à jour ?
alert-restart-body = { $count ->
    [one] Votre ordinateur va redémarrer pour installer { $count } mise à jour système préparée.
   *[other] Votre ordinateur va redémarrer pour installer { $count } mises à jour système préparées.
}
alert-remove-unused-title = { $count ->
    [one] Supprimer { $count } environnement inutilisé ?
   *[other] Supprimer { $count } environnements inutilisés ?
}
alert-remove-unused-body = { $count ->
    [one] Ceci supprime { $count } environnement inutilisé et libère { $size } d’espace disque. Les applications qui en auront besoin plus tard le téléchargeront de nouveau.
   *[other] Ceci supprime { $count } environnements inutilisés et libère { $size } d’espace disque. Les applications qui en auront besoin plus tard les téléchargeront de nouveau.
}

toast-operation-canceled = Opération annulée
toast-auth-canceled = Autorisation annulée
toast-sources-updated = Sources de logiciels mises à jour
toast-restarting-for-updates = Redémarrage pour installer les mises à jour…
toast-app-not-found = Application { $id } introuvable
toast-launch-failed = Impossible d’ouvrir { $name }
toast-invalid-link = Lien bloqué avec un schéma non pris en charge
toast-installed = { $name } installé
toast-uninstalled = { $name } désinstallé
toast-updated = { $name } mis à jour
toast-already-up-to-date = { $name } est déjà à jour
toast-unused-removed = Environnements inutilisés supprimés
toast-offline-ready = Mises à jour système prêtes à être installées au redémarrage
toast-remote-added = { $name } ajouté

size-bytes = { $count ->
    [one] { $count } octet
   *[other] { $count } octets
}
size-kb = { $value } ko
size-mb = { $value } Mo
size-gb = { $value } Go

notification-updates-title = Mises à jour logicielles disponibles
notification-updates-body = { $count ->
    [one] { $count } mise à jour logicielle est prête à être installée.
   *[other] { $count } mises à jour logicielles sont prêtes à être installées.
}
notification-updates-security-body = { $count ->
    [one] { $count } mise à jour prête, dont { $security } de sécurité.
   *[other] { $security ->
        [one] { $count } mises à jour prêtes, dont { $security } mise à jour de sécurité.
       *[other] { $count } mises à jour prêtes, dont { $security } mises à jour de sécurité.
    }
}
notification-install-complete-title = Installation terminée
notification-remove-complete-title = Désinstallation terminée
notification-update-complete-title = Logiciels mis à jour
notification-offline-ready-title = Redémarrer pour installer les mises à jour
