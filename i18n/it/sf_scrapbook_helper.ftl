# Common
common-done = Fatto
common-cancel = Annulla
common-apply = Applica
common-back = Indietro
common-retry = Riprova
common-accounts = Account
common-logging-in = Accesso in corso...
common-logging-in-again = Nuovo accesso in corso...
common-error = Errore: { $error }

# App shell
app-window-title = Scrapbook Helper v{ $version }
app-update-available = È disponibile una nuova versione!
app-download = Scarica
app-ignore = Ignora

# Widgets
widgets-class-tooltip = Classe: { $class }
widgets-class-unavailable = Classe non disponibile

# Character classes
class-warrior = Guerriero
class-mage = Mago
class-scout = Esploratore
class-assassin = Assassino
class-battle-mage = Mago Guerriero
class-berserker = Berserker
class-demon-hunter = Cacciatore di Demoni
class-druid = Druido
class-bard = Bardo
class-necromancer = Necromante
class-paladin = Paladino
class-plague-doctor = Medico della Peste
class-blood-weaver = Tessitore di sangue

# Shared table headers
table-col-class = Classe
table-col-class-hint = Classe del personaggio
table-col-level = Livello
table-col-level-hint = Livello del personaggio
table-col-name = Nome
table-col-name-hint = Nome del personaggio

# Settings
settings-title = Impostazioni globali
settings-language-label = Lingua
settings-language-hint = Lingua dell'interfaccia. «Predefinita di sistema» segue il sistema operativo.
settings-language-system = Predefinita di sistema
settings-theme-label = Tema
settings-theme-hint = Cambia il tema colore dell'app.
settings-auto-fetch-label = Scarica automaticamente il backup della Hall of Fame più recente
settings-auto-fetch-hint = Controlla al login il backup online condiviso della Hall of Fame e lo scarica se è più recente della tua copia locale.
settings-auto-poll-label = Mantieni connessi i personaggi
settings-auto-poll-hint = Interroga periodicamente i personaggi connessi per mantenere attive le sessioni e aggiornati i dati.
settings-simulation-label = Iterazioni di simulazione
settings-simulation-hint = Numero di combattimenti simulati per bersaglio nella stima del tasso di vittoria. Valori più alti sono più accurati ma richiedono più tempo.
settings-blacklist-label = Soglia della blacklist
settings-blacklist-hint = Nasconde i giocatori dalle classifiche dei bersagli d'attacco dopo che ti hanno sconfitto questo numero di volte.

# Crawler
crawling-waiting = Crawler in attesa
crawling-restoring = Caricamento dei dati del server...
crawling-failed = Crawling non riuscito
crawling-complete = Hall of Fame completata · { $crawled }
crawling-fetched = Recuperati { $crawled }/{ $total }
crawling-settings-tooltip = Impostazioni del crawler
crawling-settings-title = Impostazioni del crawler
crawling-progress = Avanzamento del crawler
crawling-progress-value = { $crawled } / { $total } · { $percent } %
crawling-order-label = Ordine di crawling
crawling-order-hint = Ordine usato per recuperare le pagine della Hall of Fame durante un crawling.
crawling-min-level-label = Livello min
crawling-min-level-hint = Includi solo i giocatori a questo livello o superiore.
crawling-max-level-label = Livello max
crawling-max-level-hint = Includi solo i giocatori a questo livello o inferiore.
crawling-only-guild-label = Solo giocatori in una gilda
crawling-only-guild-hint = Includi solo i giocatori attualmente in una gilda.
crawling-clear-hof = Svuota Hall of Fame
crawling-clear-hof-hint = Elimina l'avanzamento locale del crawling e ricomincia dall'elenco dei giocatori del server.
crawling-save-hof = Salva Hall of Fame
crawling-save-hof-hint = Salva l'avanzamento attuale del crawling in un backup locale della Hall of Fame.
crawling-waiting-data = Il crawler è in attesa dei dati dei giocatori.
crawling-order-random = Casuale
crawling-order-top-down = Dall'alto verso il basso
crawling-order-bottom-up = Dal basso verso l'alto

# Account view
account-status-logging-in = Accesso in corso
account-status-logging-in-again = Nuovo accesso in corso
account-status-busy = Occupato
account-status-error = Errore
account-tab-scrapbook = Album
account-tab-underworld = Mondo Sotterraneo
account-config-tooltip = Configurazione dell'account
account-config-title = Configurazione account
account-config-empty = Questo account non ha una configurazione salvata.
account-option-auto-login = Accesso automatico
account-option-auto-login-hint = Accedi automaticamente all'avvio dell'helper.
account-option-auto-battle = Combattimento automatico
account-option-auto-battle-hint = Attiva il combattimento automatico per i prossimi accessi e subito per gli account online.
account-option-auto-lure = Attira automaticamente
account-option-auto-lure-hint = Attiva l'attiramento automatico per i prossimi accessi e subito per gli account online.

# Scrapbook
scrapbook-missing = Questo account non ha un album.
scrapbook-ready = Pronto
scrapbook-stat-mushrooms = Funghi
scrapbook-stat-items = Oggetti trovati
scrapbook-stat-attributes = Attributi totali
scrapbook-stat-level = Livello
scrapbook-stat-next-fight = Prossimo combattimento libero
scrapbook-target-filters = Filtri bersagli
scrapbook-max-level = Livello max
scrapbook-max-level-hint = Includi solo i bersagli il cui livello è al massimo questo valore.
scrapbook-max-attributes = Attributi max
scrapbook-max-attributes-hint = Includi solo i bersagli i cui attributi totali sono al massimo questo valore.
scrapbook-min-winrate = Tasso di vittoria min %
scrapbook-min-winrate-hint = Mostra e attacca automaticamente solo i bersagli con almeno questo tasso di vittoria.
scrapbook-auto-battle = Combattimento automatico
scrapbook-auto-battle-hint = Attacca automaticamente un nuovo bersaglio dalla lista quando il tuo combattimento in arena è pronto.
scrapbook-copy-battle-order = Copia ordine di combattimento ottimale
scrapbook-copy-battle-order-hint = Copia negli appunti la lista ordinata dei bersagli dell'album.
scrapbook-recent-attacks = Attacchi recenti
scrapbook-no-targets = Nessun bersaglio corrisponde ai filtri attuali.
scrapbook-col-missing = Mancanti
scrapbook-col-missing-hint = Oggetti dell'album che mancano a questo bersaglio
scrapbook-col-attributes = Attributi
scrapbook-col-attributes-hint = Attributi totali del bersaglio
scrapbook-col-winrate = Vittoria
scrapbook-col-winrate-hint = Probabilità stimata di vincere un combattimento in arena su { $count } combattimenti simulati.
scrapbook-attack-confirm = Attaccare ora? Questo consumerà un fungo.
scrapbook-attack = Attacca
scrapbook-winrate-tooltip = Tasso di vittoria stimato: { $value } % su { $count } combattimenti simulati.
scrapbook-simulating = Simulazione dei combattimenti...
scrapbook-no-combat-data = I dati di combattimento del bersaglio non sono ancora disponibili.
scrapbook-winrate-pending = Tasso di vittoria non ancora simulato.
scrapbook-attack-gain = (+{ $missing })

# Underworld
underworld-not-unlocked = Il Mondo Sotterraneo non è sbloccato per questo account.
underworld-stat-lured = Attirati oggi
underworld-stat-souls = Anime riempite
underworld-stat-avg-level = Livello medio unità
underworld-lure-filter = Filtro bersagli da attirare
underworld-max-level = Livello max
underworld-max-level-hint = Includi solo i bersagli da attirare il cui livello è al massimo questo valore.
underworld-auto-lure = Attira automaticamente
underworld-auto-lure-hint = Attira automaticamente un nuovo bersaglio dalla lista finché restano attiramenti giornalieri.
underworld-copy-best-lures = Copia migliori bersagli
underworld-copy-best-lures-hint = Copia negli appunti la lista ordinata dei bersagli da attirare.
underworld-recent-lures = Attirati di recente
underworld-no-targets = Ancora nessun bersaglio da attirare.
underworld-col-items = Oggetti
underworld-col-items-hint = Oggetti di equipaggiamento trasportati dal bersaglio
underworld-daily-limit = Limite giornaliero di attiramenti raggiunto
underworld-lure = Attira

# Overview
overview-status-logging-in = Accesso in corso
overview-status-idle = Inattivo
overview-status-busy = Occupato
overview-status-error = Errore
overview-status-logged-out = Disconnesso
overview-status-sso-pending = SSO in attesa
overview-status-busy-with = Occupato: { $reason }
overview-status-error-with = Errore: { $error }
overview-crawl-waiting = In attesa
overview-crawl-tooltip-waiting = Crawler in attesa
overview-crawl-restoring = Ripristino
overview-crawl-tooltip-restoring = Ripristino dello stato del crawler
overview-crawl-error = Errore
overview-crawl-tooltip-error = Crawl non riuscito
overview-crawl-finished = Completato
overview-crawl-tooltip-finished = Crawl completato
overview-crawl-tooltip-remaining = Crawler: { $remaining } rimanenti
overview-tab = Panoramica
overview-log-in = Accedi
overview-log-out = Disconnetti
overview-settings = Impostazioni
overview-remove = Rimuovi
overview-remove-confirm = Rimuovere?
overview-search-placeholder = Cerca personaggi o server...
overview-clear-selection = Deseleziona
overview-add-account = Aggiungi account
overview-no-accounts = Ancora nessun account
overview-no-accounts-hint = Aggiungi un account per iniziare a usare l'helper.
overview-no-matches = Nessun risultato
overview-no-matches-hint = Nessun personaggio corrisponde alla tua ricerca.
overview-clear-search = Cancella ricerca
overview-account-settings = Impostazioni account
overview-selected-accounts =
    { $count ->
        [one] { $count } account selezionato
       *[other] { $count } account selezionati
    }
overview-skipped-hint =
    { $count ->
        [one] { $count } account selezionato non ha una configurazione salvata e verrà saltato.
       *[other] { $count } account selezionati non hanno una configurazione salvata e verranno saltati.
    }
overview-skipped =
    { $count ->
        [one] { $count } saltato
       *[other] { $count } saltati
    }
overview-bulk-auto-login = Accesso automatico
overview-bulk-auto-login-hint = Accedi automaticamente all'avvio dell'helper.
overview-bulk-auto-battle = Combattimento automatico
overview-bulk-auto-battle-hint = Modifica subito gli account online; salvato per il prossimo accesso.
overview-bulk-auto-lure = Attira automaticamente
overview-bulk-auto-lure-hint = Modifica subito gli account online; salvato per il prossimo accesso.
overview-bulk-mixed = Misto
overview-bulk-mixed-tooltip = { $enabled } attivi, { $disabled } disattivi su { $total } account
overview-bulk-on = Attivo
overview-bulk-off = Disattivo
overview-bulk-click-again = Fai di nuovo clic per lasciare invariato
overview-bulk-current = Valore attuale per tutti gli account selezionati
overview-select-all = Seleziona tutti gli account visibili
overview-col-status = Stato
overview-col-server = SERVER
overview-col-character = PERSONAGGIO
overview-col-arena = ARENA
overview-col-auto-battle = Comb. auto
overview-col-auto-lure = Attira
overview-col-scrapbook = Oggetti album
overview-col-crawl = CRAWL
overview-action-open = Apri account
overview-action-log-in = Accedi
overview-action-continue-login = Continua accesso
overview-arena-ready = Pronto
overview-arena-ready-hint = Combattimento in arena pronto
overview-next-arena = Prossimo combattimento in arena libero alle { $time }
overview-auto-battle = Combattimento automatico
overview-auto-lure = Attira automaticamente
overview-auto-tooltip-on = { $setting } per { $name }: attivo
overview-auto-tooltip-off = { $setting } per { $name }: disattivo
overview-auto-saved-on = { $setting } salvato: attivo
overview-auto-saved-off = { $setting } salvato: disattivo
overview-open-account-hint = Apri { $name }
overview-account-unavailable = Questo account non è più disponibile
overview-back-to-overview = Torna alla panoramica

# Login and account import
login-error-invalid-server = URL del server non valido
login-error-no-servers = Nessun server restituito
login-error-register-failed = Impossibile registrare l'account
login-error-in-progress = Accesso già in corso
login-error-credentials = Inserisci nome utente e password
login-error-select-server = Seleziona un server
login-error-already-added = L'account è già stato aggiunto
login-error-active-account = L'account è già attivo
login-already-active = Già attivo
login-already-added = Già aggiunto
login-import-added = { $code } · Aggiunto
login-import-logging-in = { $code } · Accesso in corso...
login-import-failed = Non riuscito: { $error }
login-import-none-found = Nessun account trovato per questo account.
login-import-select-all = Seleziona tutto
login-import-found =
    { $count ->
        [one] { $count } account trovato
       *[other] { $count } account trovati
    }
login-import-selected =
    { $count ->
        [one] { $count } selezionato
       *[other] { $count } selezionati
    }
login-import-failed-count =
    { $count ->
        [one] { $count } non riuscito
       *[other] { $count } non riusciti
    }
login-import-adding = Aggiunta di { $count }...
login-import-add = Aggiungi { $count } account
login-import-title = Importa account
login-tab-sf = Account S&F
login-tab-regular = Normale
login-tab-steam = Steam
login-tab-google = Google
login-password-placeholder = Password
login-no-saved-sf = Nessun account S&F salvato
login-select-saved-sf = Seleziona account S&F salvato...
login-login-with-username = Accedi con nome utente
login-sf-username = Nome utente S&F
login-or = oppure
login-saved-accounts = Account salvati
login-logging-in-as = Accesso come { $name }...
login-search-servers = Cerca server...
login-loading-servers = Caricamento server...
login-could-not-load-servers = Impossibile caricare i server: { $error }
login-no-servers-available = Nessun server disponibile.
login-username = Nome utente
login-server = Server
login-sign-in-browser = Accedi tramite { $provider } nel browser.
login-sso-auto-finish = Questo passaggio si completa automaticamente una volta terminata l'autorizzazione.
login-preparing-sso = Preparazione dell'accesso tramite { $provider }...
login-sso-failed = Accesso tramite { $provider } non riuscito
login-signed-in = Accesso effettuato tramite { $provider }.
login-sso-open-list = Apri l'elenco degli account per scegliere i personaggi da importare.
login-open-login-page = Apri pagina di accesso
login-waiting = Attesa...
login-view-accounts = Mostra account
login-log-in = Accedi
login-logging-in = Accesso in corso...
login-add-account-title = Aggiungi account
