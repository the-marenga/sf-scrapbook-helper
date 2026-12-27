# Common
common-done = Terminé
common-cancel = Annuler
common-apply = Appliquer
common-back = Retour
common-retry = Réessayer
common-accounts = Comptes
common-logging-in = Connexion en cours...
common-logging-in-again = Nouvelle connexion...
common-error = Erreur : { $error }

# App shell
app-window-title = Scrapbook Helper v{ $version }
app-update-available = Une nouvelle version est disponible !
app-download = Télécharger
app-ignore = Ignorer

# Widgets
widgets-class-tooltip = Classe : { $class }
widgets-class-unavailable = Classe indisponible

# Character classes
class-warrior = Guerrier
class-mage = Mage
class-scout = Éclaireur
class-assassin = Assassin
class-battle-mage = Mage de combat
class-berserker = Berserker
class-demon-hunter = Chasseur de démons
class-druid = Druide
class-bard = Barde
class-necromancer = Nécromancien
class-paladin = Paladin
class-plague-doctor = Docteur Peste
class-blood-weaver = Tisseur de sang

# Shared table headers
table-col-class = Classe
table-col-class-hint = Classe du personnage
table-col-level = Niveau
table-col-level-hint = Niveau du personnage
table-col-name = Nom
table-col-name-hint = Nom du personnage

# Settings
settings-title = Paramètres globaux
settings-language-label = Langue
settings-language-hint = Langue de l'interface. « Par défaut (système) » suit votre système d'exploitation.
settings-language-system = Par défaut (système)
settings-theme-label = Thème
settings-theme-hint = Modifie le thème de couleurs de l'application.
settings-auto-fetch-label = Télécharger automatiquement la sauvegarde Panthéon plus récente
settings-auto-fetch-hint = Vérifie la sauvegarde en ligne partagée du Panthéon à la connexion et la télécharge si elle est plus récente que votre copie locale.
settings-auto-poll-label = Garder les personnages connectés
settings-auto-poll-hint = Interroge périodiquement les personnages connectés pour maintenir leurs sessions actives et leurs données à jour.
settings-simulation-label = Itérations de simulation
settings-simulation-hint = Nombre de combats simulés par cible pour estimer le taux de victoire. Des valeurs plus élevées sont plus précises mais plus lentes.
settings-blacklist-label = Seuil de blacklist
settings-blacklist-hint = Masque les joueurs des classements de cibles d'attaque après qu'ils vous ont battu autant de fois.

# Crawler
crawling-waiting = Crawler en attente
crawling-restoring = Chargement des données du serveur...
crawling-failed = Échec du crawling
crawling-complete = Panthéon terminé · { $crawled }
crawling-fetched = Récupéré { $crawled }/{ $total }
crawling-settings-tooltip = Paramètres du crawler
crawling-settings-title = Paramètres du crawler
crawling-progress = Progression du crawler
crawling-progress-value = { $crawled } / { $total } · { $percent } %
crawling-order-label = Ordre de crawling
crawling-order-hint = Ordre utilisé pour récupérer les pages du Panthéon pendant un crawling.
crawling-min-level-label = Niveau min
crawling-min-level-hint = N'inclure que les joueurs de ce niveau ou plus.
crawling-max-level-label = Niveau max
crawling-max-level-hint = N'inclure que les joueurs de ce niveau ou moins.
crawling-only-guild-label = Joueurs en guilde uniquement
crawling-only-guild-hint = N'inclure que les joueurs actuellement dans une guilde.
crawling-clear-hof = Vider le Panthéon
crawling-clear-hof-hint = Abandonner la progression locale du crawling et repartir de la liste des joueurs du serveur.
crawling-save-hof = Sauvegarder le Panthéon
crawling-save-hof-hint = Enregistrer la progression actuelle du crawling dans une sauvegarde Panthéon locale.
crawling-waiting-data = Le crawler attend les données des joueurs.
crawling-order-random = Aléatoire
crawling-order-top-down = De haut en bas
crawling-order-bottom-up = De bas en haut

# Account view
account-status-logging-in = Connexion en cours
account-status-logging-in-again = Nouvelle connexion
account-status-busy = Occupé
account-status-error = Erreur
account-tab-scrapbook = Album
account-tab-underworld = Enfers
account-config-tooltip = Configuration du compte
account-config-title = Configuration du compte
account-config-empty = Ce compte n'a aucune configuration enregistrée.
account-option-auto-login = Connexion auto
account-option-auto-login-hint = Se connecte automatiquement au démarrage de l'helper.
account-option-auto-battle = Combat auto
account-option-auto-battle-hint = Active le combat auto pour les prochaines connexions et immédiatement pour les comptes en ligne.
account-option-auto-lure = Attirer auto
account-option-auto-lure-hint = Attire automatiquement des héros pour les prochaines connexions et immédiatement pour les comptes en ligne.

# Scrapbook
scrapbook-missing = Ce compte n'a pas d'album.
scrapbook-ready = Prêt
scrapbook-stat-mushrooms = Champignons
scrapbook-stat-items = Objets trouvés
scrapbook-stat-attributes = Attributs
scrapbook-stat-level = Niveau
scrapbook-stat-next-fight = Prochain combat libre
scrapbook-target-filters = Filtres de cibles
scrapbook-max-level = Niveau max
scrapbook-max-level-hint = N'inclure que les cibles dont le niveau est au plus égal à cette valeur.
scrapbook-max-attributes = Attributs max
scrapbook-max-attributes-hint = N'inclure que les cibles dont les attributs totaux sont au plus égaux à cette valeur.
scrapbook-min-winrate = Taux de victoire min %
scrapbook-min-winrate-hint = N'afficher et n'attaquer automatiquement que les cibles ayant au moins ce taux de victoire.
scrapbook-auto-battle = Combat auto
scrapbook-auto-battle-hint = Attaque automatiquement une nouvelle cible de la liste quand votre combat d'arène est prêt.
scrapbook-copy-battle-order = Copier l'ordre optimal
scrapbook-copy-battle-order-hint = Copie la liste classée des cibles de l'album dans le presse-papiers.
scrapbook-recent-attacks = Attaques récentes
scrapbook-no-targets = Aucune cible ne correspond aux filtres actuels.
scrapbook-col-missing = Manquant
scrapbook-col-missing-hint = Objets de l'album manquant pour cette cible
scrapbook-col-attributes = Attributs
scrapbook-col-attributes-hint = Attributs totaux de la cible
scrapbook-col-winrate = Victoire
scrapbook-col-winrate-hint = Probabilité estimée de gagner un combat d'arène sur { $count } combats simulés.
scrapbook-attack-confirm = Attaquer maintenant ? Cela dépensera un champignon.
scrapbook-attack = Attaquer
scrapbook-winrate-tooltip = Taux de victoire estimé : { $value } % sur { $count } combats simulés.
scrapbook-simulating = Simulation des combats...
scrapbook-no-combat-data = Les données de combat de la cible ne sont pas encore disponibles.
scrapbook-winrate-pending = Taux de victoire pas encore simulé.
scrapbook-attack-gain = (+{ $missing })

# Underworld
underworld-not-unlocked = Les enfers ne sont pas débloqués pour ce compte.
underworld-stat-lured = Attirés aujourd'hui
underworld-stat-souls = Âmes remplies
underworld-stat-avg-level = Niveau moyen
underworld-lure-filter = Filtre des cibles à attirer
underworld-max-level = Niveau max
underworld-max-level-hint = N'inclure que les cibles à attirer dont le niveau est au plus égal à cette valeur.
underworld-auto-lure = Attirer auto
underworld-auto-lure-hint = Attire automatiquement un nouveau héros de la liste tant qu'il reste des héros à attirer aujourd'hui.
underworld-copy-best-lures = Copier les meilleures cibles
underworld-copy-best-lures-hint = Copie la liste classée des cibles à attirer dans le presse-papiers.
underworld-recent-lures = Héros attirés récemment
underworld-no-targets = Aucune cible à attirer pour l'instant.
underworld-col-items = Objets
underworld-col-items-hint = Équipement porté par la cible
underworld-daily-limit = Quota quotidien de héros attirés atteint
underworld-lure = Attirer

# Overview
overview-status-logging-in = Connexion en cours
overview-status-idle = Inactif
overview-status-busy = Occupé
overview-status-error = Erreur
overview-status-logged-out = Déconnecté
overview-status-sso-pending = SSO en attente
overview-status-busy-with = Occupé : { $reason }
overview-status-error-with = Erreur : { $error }
overview-crawl-waiting = En attente
overview-crawl-tooltip-waiting = Crawler en attente
overview-crawl-restoring = Restauration
overview-crawl-tooltip-restoring = Restauration de l'état du crawler
overview-crawl-error = Erreur
overview-crawl-tooltip-error = Échec du crawl
overview-crawl-finished = Terminé
overview-crawl-tooltip-finished = Crawl terminé
overview-crawl-tooltip-remaining = Crawler : { $remaining } restants
overview-tab = Vue d'ensemble
overview-log-in = Se connecter
overview-log-out = Se déconnecter
overview-settings = Paramètres
overview-remove = Retirer
overview-remove-confirm = Retirer ?
overview-search-placeholder = Rechercher des personnages ou des serveurs...
overview-clear-selection = Effacer la sélection
overview-add-account = Ajouter un compte
overview-no-accounts = Aucun compte
overview-no-accounts-hint = Ajoutez un compte pour commencer à utiliser l'helper.
overview-no-matches = Aucun résultat
overview-no-matches-hint = Aucun personnage ne correspond à votre recherche.
overview-clear-search = Effacer la recherche
overview-account-settings = Paramètres des comptes
overview-selected-accounts =
    { $count ->
        [one] { $count } compte sélectionné
       *[other] { $count } comptes sélectionnés
    }
overview-skipped-hint =
    { $count ->
        [one] { $count } compte sélectionné n'a pas de configuration enregistrée et sera ignoré.
       *[other] { $count } comptes sélectionnés n'ont pas de configuration enregistrée et seront ignorés.
    }
overview-skipped =
    { $count ->
        [one] { $count } ignoré
       *[other] { $count } ignorés
    }
overview-bulk-auto-login = Connexion auto
overview-bulk-auto-login-hint = Se connecte automatiquement au démarrage de l'helper.
overview-bulk-auto-battle = Combat auto
overview-bulk-auto-battle-hint = Modifie les comptes en ligne maintenant ; enregistré pour la prochaine connexion.
overview-bulk-auto-lure = Attirer auto
overview-bulk-auto-lure-hint = Modifie les comptes en ligne maintenant ; enregistré pour la prochaine connexion.
overview-bulk-mixed = Mixte
overview-bulk-mixed-tooltip = { $enabled } activés, { $disabled } désactivés sur { $total } comptes
overview-bulk-on = Activé
overview-bulk-off = Désactivé
overview-bulk-click-again = Cliquez à nouveau pour laisser inchangé
overview-bulk-current = Valeur actuelle pour tous les comptes sélectionnés
overview-select-all = Sélectionner tous les comptes visibles
overview-col-status = Statut
overview-col-server = SERVEUR
overview-col-character = PERSONNAGE
overview-col-arena = ARÈNE
overview-col-auto-battle = Combat
overview-col-auto-lure = Attirer
overview-col-scrapbook = Objets de l'album
overview-col-crawl = CRAWL
overview-action-open = Ouvrir le compte
overview-action-log-in = Se connecter
overview-action-continue-login = Continuer la connexion
overview-arena-ready = Prêt
overview-arena-ready-hint = Combat d'arène prêt
overview-next-arena = Prochain combat d'arène libre à { $time }
overview-auto-battle = Combat auto
overview-auto-lure = Attirer auto
overview-auto-tooltip-on = { $setting } pour { $name } : activé
overview-auto-tooltip-off = { $setting } pour { $name } : désactivé
overview-auto-saved-on = { $setting } enregistré : activé
overview-auto-saved-off = { $setting } enregistré : désactivé
overview-open-account-hint = Ouvrir { $name }
overview-account-unavailable = Ce compte n'est plus disponible
overview-back-to-overview = Retour à la vue d'ensemble

# Login and account import
login-error-invalid-server = URL de serveur invalide
login-error-no-servers = Aucun serveur retourné
login-error-register-failed = Échec de l'enregistrement du compte
login-error-in-progress = Connexion déjà en cours
login-error-credentials = Saisissez le nom d'utilisateur et le mot de passe
login-error-select-server = Sélectionnez un serveur
login-error-already-added = Le compte est déjà ajouté
login-error-active-account = Le compte est déjà actif
login-already-active = Déjà actif
login-already-added = Déjà ajouté
login-import-added = { $code } · Ajouté
login-import-logging-in = { $code } · Connexion...
login-import-failed = Échec : { $error }
login-import-none-found = Aucun compte trouvé pour ce compte.
login-import-select-all = Tout sélectionner
login-import-found =
    { $count ->
        [one] { $count } compte trouvé
       *[other] { $count } comptes trouvés
    }
login-import-selected =
    { $count ->
        [one] { $count } sélectionné
       *[other] { $count } sélectionnés
    }
login-import-failed-count = { $count } en échec
login-import-adding = Ajout de { $count }...
login-import-add =
    { $count ->
        [one] Ajouter { $count } compte
       *[other] Ajouter { $count } comptes
    }
login-import-title = Importer des comptes
login-tab-sf = Compte S&F
login-tab-regular = Classique
login-tab-steam = Steam
login-tab-google = Google
login-password-placeholder = Mot de passe
login-no-saved-sf = Aucun compte S&F enregistré
login-select-saved-sf = Sélectionner un compte S&F enregistré...
login-login-with-username = Se connecter avec un nom d'utilisateur
login-sf-username = Nom d'utilisateur S&F
login-or = ou
login-saved-accounts = Comptes enregistrés
login-logging-in-as = Connexion en tant que { $name }...
login-search-servers = Rechercher des serveurs...
login-loading-servers = Chargement des serveurs...
login-could-not-load-servers = Impossible de charger les serveurs : { $error }
login-no-servers-available = Aucun serveur disponible.
login-username = Nom d'utilisateur
login-server = Serveur
login-sign-in-browser = Connectez-vous via { $provider } dans votre navigateur.
login-sso-auto-finish = Cette étape se termine automatiquement une fois l'autorisation terminée.
login-preparing-sso = Préparation de la connexion via { $provider }...
login-sso-failed = Échec de la connexion via { $provider }
login-signed-in = Connecté via { $provider }.
login-sso-open-list = Ouvrez la liste des comptes pour choisir les personnages à importer.
login-open-login-page = Ouvrir la page de connexion
login-waiting = En attente...
login-view-accounts = Voir les comptes
login-log-in = Se connecter
login-logging-in = Connexion...
login-add-account-title = Ajouter un compte
