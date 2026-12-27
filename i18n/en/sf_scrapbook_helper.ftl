# Common
common-done = Done
common-cancel = Cancel
common-apply = Apply
common-back = Back
common-retry = Retry
common-accounts = Accounts
common-logging-in = Logging in...
common-logging-in-again = Logging in again...
common-error = Error: { $error }

# App shell
app-window-title = Scrapbook Helper v{ $version }
app-update-available = A new Version is available!
app-download = Download
app-ignore = Ignore

# Widgets
widgets-class-tooltip = Class: { $class }
widgets-class-unavailable = Class unavailable

# Character classes
class-warrior = Warrior
class-mage = Mage
class-scout = Scout
class-assassin = Assassin
class-battle-mage = Battle Mage
class-berserker = Berserker
class-demon-hunter = Demon Hunter
class-druid = Druid
class-bard = Bard
class-necromancer = Necromancer
class-paladin = Paladin
class-plague-doctor = Plague Doctor
class-blood-weaver = Blood Weaver

# Shared table headers
table-col-class = Class
table-col-class-hint = Character class
table-col-level = Level
table-col-level-hint = Character level
table-col-name = Name
table-col-name-hint = Character name

# Settings
settings-title = Global Settings
settings-language-label = Language
settings-language-hint = Language used for the interface. "System default" follows your operating system.
settings-language-system = System default
settings-theme-label = Theme
settings-theme-hint = Changes the app's color theme.
settings-auto-fetch-label = Auto-download newer HoF backup
settings-auto-fetch-hint = Checks the shared online Hall of Fame backup on login and downloads it when it is newer than your local copy.
settings-auto-poll-label = Keep characters logged in
settings-auto-poll-hint = Periodically polls logged-in characters so their sessions stay alive and their tracked data stays fresh.
settings-simulation-label = Simulation iterations
settings-simulation-hint = Number of simulated fights per target when estimating winrate. Higher values are more accurate but take longer.
settings-blacklist-label = Blacklist threshold
settings-blacklist-hint = Hides players from attack target rankings after they have defeated you this many times.

# Crawler
crawling-waiting = Crawler waiting
crawling-restoring = Loading server data...
crawling-failed = Crawling failed
crawling-complete = HoF complete · { $crawled }
crawling-fetched = Fetched { $crawled }/{ $total }
crawling-settings-tooltip = Crawler settings
crawling-settings-title = Crawler Settings
crawling-progress = Crawler progress
crawling-progress-value = { $crawled } / { $total } · { $percent }%
crawling-order-label = Crawl order
crawling-order-hint = Order used to fetch Hall of Fame pages during a crawl.
crawling-min-level-label = Min level
crawling-min-level-hint = Only include players at or above this level.
crawling-max-level-label = Max level
crawling-max-level-hint = Only include players at or below this level.
crawling-only-guild-label = Only players in a guild
crawling-only-guild-hint = Only include players who are currently in a guild.
crawling-clear-hof = Clear HoF
crawling-clear-hof-hint = Discard local crawl progress and start over from the server's player list.
crawling-save-hof = Save HoF
crawling-save-hof-hint = Save the current crawl progress to a local HoF backup.
crawling-waiting-data = Crawler is waiting for player data.
crawling-order-random = Random
crawling-order-top-down = Top Down
crawling-order-bottom-up = Bottom Up

# Account view
account-status-logging-in = Logging in
account-status-logging-in-again = Logging in again
account-status-busy = Busy
account-status-error = Error
account-tab-scrapbook = Scrapbook
account-tab-underworld = Underworld
account-config-tooltip = Account configuration
account-config-title = Account Configuration
account-config-empty = This account has no saved configuration.
account-option-auto-login = Auto-login
account-option-auto-login-hint = Log in automatically when the helper starts.
account-option-auto-battle = Auto-battle
account-option-auto-battle-hint = Enables auto-battle for future logins and immediately while the account is online.
account-option-auto-lure = Auto-lure
account-option-auto-lure-hint = Enables auto-lure for future logins and immediately while the account is online.

# Scrapbook
scrapbook-missing = This account does not have a scrapbook.
scrapbook-ready = Ready
scrapbook-stat-mushrooms = Mushrooms
scrapbook-stat-items = Items found
scrapbook-stat-attributes = Total attributes
scrapbook-stat-level = Level
scrapbook-stat-next-fight = Next free fight
scrapbook-target-filters = Target filters
scrapbook-max-level = Max level
scrapbook-max-level-hint = Only include targets whose level is at most this value.
scrapbook-max-attributes = Max attributes
scrapbook-max-attributes-hint = Only include targets whose total attributes are at most this value.
scrapbook-min-winrate = Min winrate %
scrapbook-min-winrate-hint = Only show and auto-attack targets with at least this winrate.
scrapbook-auto-battle = Auto-battle
scrapbook-auto-battle-hint = Automatically attacks a fresh target from the list when your arena fight is ready.
scrapbook-copy-battle-order = Copy optimal battle order
scrapbook-copy-battle-order-hint = Copy the ranked list of scrapbook targets to the clipboard.
scrapbook-recent-attacks = Recent attacks
scrapbook-no-targets = No targets match the current filters.
scrapbook-col-missing = Missing
scrapbook-col-missing-hint = Scrapbook items this target is missing
scrapbook-col-attributes = Attributes
scrapbook-col-attributes-hint = Total attributes of the target
scrapbook-col-winrate = Winrate
scrapbook-col-winrate-hint = Estimated chance to win an arena fight over { $count } simulated fights.
scrapbook-attack-confirm = Attack now? This will spend a mushroom.
scrapbook-attack = Attack
scrapbook-winrate-tooltip = Estimated winrate: { $value }% over { $count } simulated fights.
scrapbook-simulating = Simulating fights...
scrapbook-no-combat-data = Target combat data is not available yet.
scrapbook-winrate-pending = Winrate not simulated yet.
scrapbook-attack-gain = (+{ $missing })

# Underworld
underworld-not-unlocked = Underworld is not unlocked for this account.
underworld-stat-lured = Lured today
underworld-stat-souls = Souls filled
underworld-stat-avg-level = Avg unit level
underworld-lure-filter = Lure filter
underworld-max-level = Max level
underworld-max-level-hint = Only include lure targets whose level is at most this value.
underworld-auto-lure = Auto-lure
underworld-auto-lure-hint = Automatically lures a fresh target from the list while daily lures remain.
underworld-copy-best-lures = Copy best lures
underworld-copy-best-lures-hint = Copy the ranked list of lure targets to the clipboard.
underworld-recent-lures = Recent lures
underworld-no-targets = No lure targets yet.
underworld-col-items = Items
underworld-col-items-hint = Equipment items carried by the target
underworld-daily-limit = Daily lure limit reached
underworld-lure = Lure

# Overview
overview-status-logging-in = Logging in
overview-status-idle = Idle
overview-status-busy = Busy
overview-status-error = Error
overview-status-logged-out = Logged out
overview-status-sso-pending = SSO pending
overview-status-busy-with = Busy: { $reason }
overview-status-error-with = Error: { $error }
overview-crawl-waiting = Waiting
overview-crawl-tooltip-waiting = Crawler waiting
overview-crawl-restoring = Restoring
overview-crawl-tooltip-restoring = Restoring crawler state
overview-crawl-error = Error
overview-crawl-tooltip-error = Crawl failed
overview-crawl-finished = Finished
overview-crawl-tooltip-finished = Crawl finished
overview-crawl-tooltip-remaining = Crawler: { $remaining } remaining
overview-tab = Overview
overview-log-in = Log in
overview-log-out = Log out
overview-settings = Settings
overview-remove = Remove
overview-remove-confirm = Remove?
overview-search-placeholder = Search characters or servers...
overview-clear-selection = Clear selection
overview-add-account = Add Account
overview-no-accounts = No accounts yet
overview-no-accounts-hint = Add an account to start using the helper.
overview-no-matches = No matches
overview-no-matches-hint = No characters match your search.
overview-clear-search = Clear search
overview-account-settings = Account Settings
overview-selected-accounts =
    { $count ->
        [one] { $count } selected account
       *[other] { $count } selected accounts
    }
overview-skipped-hint =
    { $count ->
        [one] { $count } selected account has no saved config and will be skipped.
       *[other] { $count } selected accounts have no saved config and will be skipped.
    }
overview-skipped = { $count } skipped
overview-bulk-auto-login = Auto-login
overview-bulk-auto-login-hint = Logs in automatically when the helper starts.
overview-bulk-auto-battle = Auto-battle
overview-bulk-auto-battle-hint = Changes online accounts now; saved for the next login.
overview-bulk-auto-lure = Auto-lure
overview-bulk-auto-lure-hint = Changes online accounts now; saved for the next login.
overview-bulk-mixed = Mixed
overview-bulk-mixed-tooltip = { $enabled } enabled, { $disabled } disabled across { $total } accounts
overview-bulk-on = On
overview-bulk-off = Off
overview-bulk-click-again = Click again to leave unchanged
overview-bulk-current = Current value for all selected accounts
overview-select-all = Select all visible accounts
overview-col-status = Status
overview-col-server = SERVER
overview-col-character = CHARACTER
overview-col-arena = ARENA
overview-col-auto-battle = Auto-Battle
overview-col-auto-lure = Auto-Lure
overview-col-scrapbook = Scrapbook items
overview-col-crawl = CRAWL
overview-action-open = Open account
overview-action-log-in = Log in
overview-action-continue-login = Continue login
overview-arena-ready = Ready
overview-arena-ready-hint = Arena fight ready
overview-next-arena = Next free arena fight at { $time }
overview-auto-battle = Auto-battle
overview-auto-lure = Auto-lure
overview-auto-tooltip-on = { $setting } for { $name }: on
overview-auto-tooltip-off = { $setting } for { $name }: off
overview-auto-saved-on = { $setting } saved: on
overview-auto-saved-off = { $setting } saved: off
overview-open-account-hint = Open { $name }
overview-account-unavailable = This account is no longer available
overview-back-to-overview = Back to Overview

# Login and account import
login-error-invalid-server = Invalid Server URL
login-error-no-servers = No servers returned
login-error-register-failed = Failed to register account
login-error-in-progress = Login already in progress
login-error-credentials = Enter username and password
login-error-select-server = Select a server
login-error-already-added = Account is already added
login-error-active-account = Account is already active
login-already-active = Already active
login-already-added = Already added
login-import-added = { $code } · Added
login-import-logging-in = { $code } · Logging in...
login-import-failed = Failed: { $error }
login-import-none-found = No accounts were found for this account.
login-import-select-all = Select all
login-import-found =
    { $count ->
        [one] { $count } account found
       *[other] { $count } accounts found
    }
login-import-selected = { $count } selected
login-import-failed-count = { $count } failed
login-import-adding = Adding { $count }...
login-import-add =
    { $count ->
        [one] Add { $count } account
       *[other] Add { $count } accounts
    }
login-import-title = Import Accounts
login-tab-sf = S&F Account
login-tab-regular = Regular
login-tab-steam = Steam
login-tab-google = Google
login-password-placeholder = Password
login-no-saved-sf = No saved S&F accounts
login-select-saved-sf = Select saved S&F account...
login-login-with-username = Log in with username
login-sf-username = S&F username
login-or = or
login-saved-accounts = Saved accounts
login-logging-in-as = Logging in as { $name }...
login-search-servers = Search servers...
login-loading-servers = Loading servers...
login-could-not-load-servers = Could not load servers: { $error }
login-no-servers-available = No servers available.
login-username = Username
login-server = Server
login-sign-in-browser = Sign in through { $provider } in your browser.
login-sso-auto-finish = This step finishes automatically once authorization completes.
login-preparing-sso = Preparing { $provider } login...
login-sso-failed = { $provider } login failed
login-signed-in = Signed in through { $provider }.
login-sso-open-list = Open the account list to choose characters to import.
login-open-login-page = Open login page
login-waiting = Waiting...
login-view-accounts = View accounts
login-log-in = Log in
login-logging-in = Logging in...
login-add-account-title = Add Account
