# Common
common-done = Erledigt
common-cancel = Abbrechen
common-apply = Übernehmen
common-back = Zurück
common-retry = Erneut versuchen
common-accounts = Accounts
common-logging-in = Anmeldung läuft...
common-logging-in-again = Erneute Anmeldung...
common-error = Fehler: { $error }

# App shell
app-window-title = Scrapbook Helper v{ $version }
app-update-available = Eine neue Version ist verfügbar!
app-download = Herunterladen
app-ignore = Ignorieren

# Widgets
widgets-class-tooltip = Klasse: { $class }
widgets-class-unavailable = Klasse nicht verfügbar

# Character classes
class-warrior = Krieger
class-mage = Magier
class-scout = Kundschafter
class-assassin = Assassine
class-battle-mage = Kampfmagier
class-berserker = Berserker
class-demon-hunter = Dämonenjäger
class-druid = Druide
class-bard = Barde
class-necromancer = Nekromant
class-paladin = Paladin
class-plague-doctor = Pestdoktor
class-blood-weaver = Blutweber

# Shared table headers
table-col-class = Klasse
table-col-class-hint = Charakterklasse
table-col-level = Stufe
table-col-level-hint = Charakterstufe
table-col-name = Name
table-col-name-hint = Charaktername

# Settings
settings-title = Globale Einstellungen
settings-language-label = Sprache
settings-language-hint = Sprache der Oberfläche. „Systemstandard“ folgt deinem Betriebssystem.
settings-language-system = Systemstandard
settings-theme-label = Design
settings-theme-hint = Ändert das Farbschema der App.
settings-auto-fetch-label = Neueres Ehrenhallen-Backup automatisch herunterladen
settings-auto-fetch-hint = Prüft beim Anmelden das gemeinsam genutzte Online-Backup der Ehrenhalle und lädt es herunter, wenn es neuer als deine lokale Kopie ist.
settings-auto-poll-label = Charaktere angemeldet lassen
settings-auto-poll-hint = Fragt angemeldete Charaktere regelmäßig ab, damit ihre Sitzungen aktiv bleiben und ihre Daten aktuell bleiben.
settings-simulation-label = Simulationsdurchläufe
settings-simulation-hint = Anzahl simulierter Kämpfe pro Ziel bei der Gewinnchancen-Schätzung. Höhere Werte sind genauer, dauern aber länger.
settings-blacklist-label = Blacklist-Schwelle
settings-blacklist-hint = Blendet Spieler aus den Angriffsziel-Ranglisten aus, nachdem sie dich so oft besiegt haben.

# Crawler
crawling-waiting = Crawler wartet
crawling-restoring = Serverdaten werden geladen...
crawling-failed = Crawling fehlgeschlagen
crawling-complete = Ehrenhalle abgeschlossen · { $crawled }
crawling-fetched = Abgerufen { $crawled }/{ $total }
crawling-settings-tooltip = Crawler-Einstellungen
crawling-settings-title = Crawler-Einstellungen
crawling-progress = Crawler-Fortschritt
crawling-progress-value = { $crawled } / { $total } · { $percent } %
crawling-order-label = Crawl-Reihenfolge
crawling-order-hint = Reihenfolge beim Abrufen der Ehrenhallen-Seiten während eines Crawls.
crawling-min-level-label = Min. Stufe
crawling-min-level-hint = Nur Spieler ab dieser Stufe einbeziehen.
crawling-max-level-label = Max. Stufe
crawling-max-level-hint = Nur Spieler bis zu dieser Stufe einbeziehen.
crawling-only-guild-label = Nur Spieler in einer Gilde
crawling-only-guild-hint = Nur Spieler einbeziehen, die derzeit in einer Gilde sind.
crawling-clear-hof = Ehrenhalle leeren
crawling-clear-hof-hint = Lokalen Crawl-Fortschritt verwerfen und neu mit der Spielerliste des Servers beginnen.
crawling-save-hof = Ehrenhalle speichern
crawling-save-hof-hint = Aktuellen Crawl-Fortschritt in einem lokalen Ehrenhallen-Backup speichern.
crawling-waiting-data = Crawler wartet auf Spielerdaten.
crawling-order-random = Zufällig
crawling-order-top-down = Von oben nach unten
crawling-order-bottom-up = Von unten nach oben

# Account view
account-status-logging-in = Anmeldung läuft
account-status-logging-in-again = Erneute Anmeldung
account-status-busy = Beschäftigt
account-status-error = Fehler
account-tab-scrapbook = Sammelalbum
account-tab-underworld = Unterwelt
account-config-tooltip = Account-Konfiguration
account-config-title = Account-Konfiguration
account-config-empty = Für diesen Account ist keine Konfiguration gespeichert.
account-option-auto-login = Auto-Anmeldung
account-option-auto-login-hint = Meldet sich beim Start des Helfers automatisch an.
account-option-auto-battle = Auto-Kampf
account-option-auto-battle-hint = Aktiviert Auto-Kampf für künftige Anmeldungen und sofort für online befindliche Accounts.
account-option-auto-lure = Auto-Anlocken
account-option-auto-lure-hint = Aktiviert Auto-Anlocken für künftige Anmeldungen und sofort für online befindliche Accounts.

# Scrapbook
scrapbook-missing = Dieser Account besitzt kein Sammelalbum.
scrapbook-ready = Bereit
scrapbook-stat-mushrooms = Pilze
scrapbook-stat-items = Gefundene Gegenstände
scrapbook-stat-attributes = Gesamtattribute
scrapbook-stat-level = Stufe
scrapbook-stat-next-fight = Nächster freier Kampf
scrapbook-target-filters = Zielfilter
scrapbook-max-level = Max. Stufe
scrapbook-max-level-hint = Nur Ziele einbeziehen, deren Stufe höchstens diesem Wert entspricht.
scrapbook-max-attributes = Max. Attribute
scrapbook-max-attributes-hint = Nur Ziele einbeziehen, deren Gesamtattribute höchstens diesem Wert entsprechen.
scrapbook-min-winrate = Min. Gewinnchance %
scrapbook-min-winrate-hint = Nur Ziele mit mindestens dieser Gewinnchance anzeigen und automatisch angreifen.
scrapbook-auto-battle = Auto-Kampf
scrapbook-auto-battle-hint = Greift automatisch ein neues Ziel aus der Liste an, wenn dein Arena-Kampf bereit ist.
scrapbook-copy-battle-order = Optimale Reihenfolge
scrapbook-copy-battle-order-hint = Kopiert die rangierte Liste der Sammelalbum-Ziele in die Zwischenablage.
scrapbook-recent-attacks = Letzte Angriffe
scrapbook-no-targets = Keine Ziele entsprechen den aktuellen Filtern.
scrapbook-col-missing = Fehlend
scrapbook-col-missing-hint = Sammelalbum-Gegenstände, die diesem Ziel fehlen
scrapbook-col-attributes = Attribute
scrapbook-col-attributes-hint = Gesamtattribute des Ziels
scrapbook-col-winrate = Siegchance
scrapbook-col-winrate-hint = Geschätzte Chance, einen Arena-Kampf über { $count } simulierte Kämpfe zu gewinnen.
scrapbook-attack-confirm = Jetzt angreifen? Dies verbraucht einen Pilz.
scrapbook-attack = Angreifen
scrapbook-winrate-tooltip = Geschätzte Gewinnchance: { $value } % über { $count } simulierte Kämpfe.
scrapbook-simulating = Kämpfe werden simuliert...
scrapbook-no-combat-data = Kampfdaten des Ziels sind noch nicht verfügbar.
scrapbook-winrate-pending = Gewinnchance noch nicht simuliert.
scrapbook-attack-gain = (+{ $missing })

# Underworld
underworld-not-unlocked = Die Unterwelt ist für diesen Account nicht freigeschaltet.
underworld-stat-lured = Heute angelockt
underworld-stat-souls = Seelen gefüllt
underworld-stat-avg-level = Ø Einheitenstufe
underworld-lure-filter = Anlock-Filter
underworld-max-level = Max. Stufe
underworld-max-level-hint = Nur Anlock-Ziele einbeziehen, deren Stufe höchstens diesem Wert entspricht.
underworld-auto-lure = Auto-Anlocken
underworld-auto-lure-hint = Lockt automatisch ein neues Ziel aus der Liste an, solange tägliche Anlockungen übrig sind.
underworld-copy-best-lures = Beste Anlock-Ziele
underworld-copy-best-lures-hint = Kopiert die rangierte Liste der Anlock-Ziele in die Zwischenablage.
underworld-recent-lures = Letzte Anlockungen
underworld-no-targets = Noch keine Anlock-Ziele.
underworld-col-items = Gegenstände
underworld-col-items-hint = Ausrüstungsgegenstände des Ziels
underworld-daily-limit = Tägliches Anlock-Limit erreicht
underworld-lure = Anlocken

# Overview
overview-status-logging-in = Anmeldung läuft
overview-status-idle = Leerlauf
overview-status-busy = Beschäftigt
overview-status-error = Fehler
overview-status-logged-out = Abgemeldet
overview-status-sso-pending = SSO ausstehend
overview-status-busy-with = Beschäftigt: { $reason }
overview-status-error-with = Fehler: { $error }
overview-crawl-waiting = Wartet
overview-crawl-tooltip-waiting = Crawler wartet
overview-crawl-restoring = Wird wiederhergestellt
overview-crawl-tooltip-restoring = Crawler-Zustand wird wiederhergestellt
overview-crawl-error = Fehler
overview-crawl-tooltip-error = Crawl fehlgeschlagen
overview-crawl-finished = Fertig
overview-crawl-tooltip-finished = Crawl abgeschlossen
overview-crawl-tooltip-remaining = Crawler: { $remaining } übrig
overview-tab = Übersicht
overview-log-in = Anmelden
overview-log-out = Abmelden
overview-settings = Einstellungen
overview-remove = Entfernen
overview-remove-confirm = Entfernen?
overview-search-placeholder = Charaktere oder Server suchen...
overview-clear-selection = Auswahl aufheben
overview-add-account = Account hinzufügen
overview-no-accounts = Noch keine Accounts
overview-no-accounts-hint = Füge einen Account hinzu, um den Helfer zu nutzen.
overview-no-matches = Keine Treffer
overview-no-matches-hint = Keine Charaktere entsprechen deiner Suche.
overview-clear-search = Suche löschen
overview-account-settings = Account-Einstellungen
overview-selected-accounts =
    { $count ->
        [one] { $count } ausgewählter Account
       *[other] { $count } ausgewählte Accounts
    }
overview-skipped-hint =
    { $count ->
        [one] { $count } ausgewählter Account hat keine gespeicherte Konfiguration und wird übersprungen.
       *[other] { $count } ausgewählte Accounts haben keine gespeicherte Konfiguration und werden übersprungen.
    }
overview-skipped = { $count } übersprungen
overview-bulk-auto-login = Auto-Anmeldung
overview-bulk-auto-login-hint = Meldet sich beim Start des Helfers automatisch an.
overview-bulk-auto-battle = Auto-Kampf
overview-bulk-auto-battle-hint = Ändert Online-Accounts sofort; für die nächste Anmeldung gespeichert.
overview-bulk-auto-lure = Auto-Anlocken
overview-bulk-auto-lure-hint = Ändert Online-Accounts sofort; für die nächste Anmeldung gespeichert.
overview-bulk-mixed = Gemischt
overview-bulk-mixed-tooltip = { $enabled } aktiviert, { $disabled } deaktiviert bei { $total } Accounts
overview-bulk-on = Ein
overview-bulk-off = Aus
overview-bulk-click-again = Erneut klicken, um unverändert zu lassen
overview-bulk-current = Aktueller Wert für alle ausgewählten Accounts
overview-select-all = Alle sichtbaren Accounts auswählen
overview-col-status = Status
overview-col-server = SERVER
overview-col-character = CHARAKTER
overview-col-arena = ARENA
overview-col-auto-battle = Auto-Kampf
overview-col-auto-lure = Anlocken
overview-col-scrapbook = Sammelalbum-Gegenstände
overview-col-crawl = CRAWL
overview-action-open = Account öffnen
overview-action-log-in = Anmelden
overview-action-continue-login = Anmeldung fortsetzen
overview-arena-ready = Bereit
overview-arena-ready-hint = Arena-Kampf bereit
overview-next-arena = Nächster freier Arena-Kampf um { $time }
overview-auto-battle = Auto-Kampf
overview-auto-lure = Auto-Anlocken
overview-auto-tooltip-on = { $setting } für { $name }: an
overview-auto-tooltip-off = { $setting } für { $name }: aus
overview-auto-saved-on = { $setting } gespeichert: an
overview-auto-saved-off = { $setting } gespeichert: aus
overview-open-account-hint = { $name } öffnen
overview-account-unavailable = Dieser Account ist nicht mehr verfügbar
overview-back-to-overview = Zurück zur Übersicht

# Login and account import
login-error-invalid-server = Ungültige Server-URL
login-error-no-servers = Keine Server zurückgegeben
login-error-register-failed = Account konnte nicht registriert werden
login-error-in-progress = Anmeldung läuft bereits
login-error-credentials = Benutzername und Passwort eingeben
login-error-select-server = Server auswählen
login-error-already-added = Account wurde bereits hinzugefügt
login-error-active-account = Account ist bereits aktiv
login-already-active = Bereits aktiv
login-already-added = Bereits hinzugefügt
login-import-added = { $code } · Hinzugefügt
login-import-logging-in = { $code } · Anmeldung läuft...
login-import-failed = Fehlgeschlagen: { $error }
login-import-none-found = Für diesen Account wurden keine Accounts gefunden.
login-import-select-all = Alle auswählen
login-import-found =
    { $count ->
        [one] { $count } Account gefunden
       *[other] { $count } Accounts gefunden
    }
login-import-selected = { $count } ausgewählt
login-import-failed-count = { $count } fehlgeschlagen
login-import-adding = Füge { $count } hinzu...
login-import-add =
    { $count ->
        [one] { $count } Account hinzufügen
       *[other] { $count } Accounts hinzufügen
    }
login-import-title = Accounts importieren
login-tab-sf = S&F-Account
login-tab-regular = Regulär
login-tab-steam = Steam
login-tab-google = Google
login-password-placeholder = Passwort
login-no-saved-sf = Keine gespeicherten S&F-Accounts
login-select-saved-sf = Gespeicherten S&F-Account auswählen...
login-login-with-username = Mit Benutzername anmelden
login-sf-username = S&F-Benutzername
login-or = oder
login-saved-accounts = Gespeicherte Accounts
login-logging-in-as = Anmeldung als { $name }...
login-search-servers = Server suchen...
login-loading-servers = Server werden geladen...
login-could-not-load-servers = Server konnten nicht geladen werden: { $error }
login-no-servers-available = Keine Server verfügbar.
login-username = Benutzername
login-server = Server
login-sign-in-browser = Melde dich über { $provider } in deinem Browser an.
login-sso-auto-finish = Dieser Schritt wird automatisch abgeschlossen, sobald die Autorisierung abgeschlossen ist.
login-preparing-sso = Anmeldung über { $provider } wird vorbereitet...
login-sso-failed = { $provider }-Anmeldung fehlgeschlagen
login-signed-in = Über { $provider } angemeldet.
login-sso-open-list = Öffne die Account-Liste, um Charaktere zum Import auszuwählen.
login-open-login-page = Anmeldeseite öffnen
login-waiting = Warten...
login-view-accounts = Accounts anzeigen
login-log-in = Anmelden
login-logging-in = Anmeldung läuft...
login-add-account-title = Account hinzufügen
