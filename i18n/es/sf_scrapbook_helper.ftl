# Common
common-done = Hecho
common-cancel = Cancelar
common-apply = Aplicar
common-back = Atrás
common-retry = Reintentar
common-accounts = Cuentas
common-logging-in = Iniciando sesión...
common-logging-in-again = Iniciando sesión de nuevo...
common-error = Error: { $error }

# App shell
app-window-title = Scrapbook Helper v{ $version }
app-update-available = ¡Hay una nueva versión disponible!
app-download = Descargar
app-ignore = Ignorar

# Widgets
widgets-class-tooltip = Clase: { $class }
widgets-class-unavailable = Clase no disponible

# Character classes
class-warrior = Guerrero
class-mage = Mago
class-scout = Explorador
class-assassin = Asesino
class-battle-mage = Mago de Batalla
class-berserker = Berserker
class-demon-hunter = Cazademonios
class-druid = Druida
class-bard = Bardo
class-necromancer = Nigromante
class-paladin = Paladín
class-plague-doctor = Doctor de la Peste
class-blood-weaver = Maestro de la Sangre

# Shared table headers
table-col-class = Clase
table-col-class-hint = Clase del personaje
table-col-level = Nivel
table-col-level-hint = Nivel del personaje
table-col-name = Nombre
table-col-name-hint = Nombre del personaje

# Settings
settings-title = Ajustes globales
settings-language-label = Idioma
settings-language-hint = Idioma de la interfaz. «Predeterminado del sistema» sigue tu sistema operativo.
settings-language-system = Predeterminado del sistema
settings-theme-label = Tema
settings-theme-hint = Cambia el tema de colores de la aplicación.
settings-auto-fetch-label = Descargar automáticamente la copia más reciente del Salón de la Fama
settings-auto-fetch-hint = Comprueba al iniciar sesión la copia en línea compartida del Salón de la Fama y la descarga si es más reciente que tu copia local.
settings-auto-poll-label = Mantener a los personajes conectados
settings-auto-poll-hint = Consulta periódicamente a los personajes conectados para mantener sus sesiones activas y sus datos actualizados.
settings-simulation-label = Iteraciones de simulación
settings-simulation-hint = Número de combates simulados por objetivo al estimar la tasa de victoria. Los valores más altos son más precisos pero tardan más.
settings-blacklist-label = Umbral de lista negra
settings-blacklist-hint = Oculta jugadores de las clasificaciones de objetivos de ataque después de que te hayan derrotado este número de veces.

# Crawler
crawling-waiting = Crawler en espera
crawling-restoring = Cargando datos del servidor...
crawling-failed = Error de crawling
crawling-complete = Salón de la Fama completado · { $crawled }
crawling-fetched = Recuperados { $crawled }/{ $total }
crawling-settings-tooltip = Ajustes del crawler
crawling-settings-title = Ajustes del crawler
crawling-progress = Progreso del crawler
crawling-progress-value = { $crawled } / { $total } · { $percent } %
crawling-order-label = Orden de crawling
crawling-order-hint = Orden usado para recuperar las páginas del Salón de la Fama durante un crawling.
crawling-min-level-label = Nivel mín.
crawling-min-level-hint = Incluir solo jugadores de este nivel o superior.
crawling-max-level-label = Nivel máx.
crawling-max-level-hint = Incluir solo jugadores de este nivel o inferior.
crawling-only-guild-label = Solo jugadores en un gremio
crawling-only-guild-hint = Incluir solo jugadores que estén actualmente en un gremio.
crawling-clear-hof = Vaciar Salón de la Fama
crawling-clear-hof-hint = Descartar el progreso local del crawling y empezar de nuevo desde la lista de jugadores del servidor.
crawling-save-hof = Guardar Salón de la Fama
crawling-save-hof-hint = Guardar el progreso actual del crawling en una copia local del Salón de la Fama.
crawling-waiting-data = El crawler está esperando los datos de los jugadores.
crawling-order-random = Aleatorio
crawling-order-top-down = De arriba abajo
crawling-order-bottom-up = De abajo arriba

# Account view
account-status-logging-in = Iniciando sesión
account-status-logging-in-again = Iniciando sesión de nuevo
account-status-busy = Ocupado
account-status-error = Error
account-tab-scrapbook = Álbum
account-tab-underworld = Inframundo
account-config-tooltip = Configuración de la cuenta
account-config-title = Configuración de la cuenta
account-config-empty = Esta cuenta no tiene una configuración guardada.
account-option-auto-login = Inicio de sesión automático
account-option-auto-login-hint = Inicia sesión automáticamente al arrancar el helper.
account-option-auto-battle = Combate automático
account-option-auto-battle-hint = Activa el combate automático para futuros inicios de sesión y de inmediato para las cuentas en línea.
account-option-auto-lure = Atraer automáticamente
account-option-auto-lure-hint = Activa el atraer automático para futuros inicios de sesión y de inmediato para las cuentas en línea.

# Scrapbook
scrapbook-missing = Esta cuenta no tiene un álbum.
scrapbook-ready = Listo
scrapbook-stat-mushrooms = Setas
scrapbook-stat-items = Objetos encontrados
scrapbook-stat-attributes = Atributos totales
scrapbook-stat-level = Nivel
scrapbook-stat-next-fight = Próximo combate disponible
scrapbook-target-filters = Filtros de objetivos
scrapbook-max-level = Nivel máx.
scrapbook-max-level-hint = Incluir solo objetivos cuyo nivel sea como máximo este valor.
scrapbook-max-attributes = Atributos máx.
scrapbook-max-attributes-hint = Incluir solo objetivos cuyos atributos totales sean como máximo este valor.
scrapbook-min-winrate = Tasa de victoria mín. %
scrapbook-min-winrate-hint = Mostrar y atacar automáticamente solo objetivos con al menos esta tasa de victoria.
scrapbook-auto-battle = Combate automático
scrapbook-auto-battle-hint = Ataca automáticamente un nuevo objetivo de la lista cuando tu combate de arena esté listo.
scrapbook-copy-battle-order = Copiar orden de combate óptimo
scrapbook-copy-battle-order-hint = Copia al portapapeles la lista ordenada de objetivos del álbum.
scrapbook-recent-attacks = Ataques recientes
scrapbook-no-targets = Ningún objetivo coincide con los filtros actuales.
scrapbook-col-missing = Faltan
scrapbook-col-missing-hint = Objetos del álbum que le faltan a este objetivo
scrapbook-col-attributes = Atributos
scrapbook-col-attributes-hint = Atributos totales del objetivo
scrapbook-col-winrate = Victoria
scrapbook-col-winrate-hint = Probabilidad estimada de ganar un combate de arena en { $count } combates simulados.
scrapbook-attack-confirm = ¿Atacar ahora? Esto gastará una seta.
scrapbook-attack = Atacar
scrapbook-winrate-tooltip = Tasa de victoria estimada: { $value } % en { $count } combates simulados.
scrapbook-simulating = Simulando combates...
scrapbook-no-combat-data = Los datos de combate del objetivo aún no están disponibles.
scrapbook-winrate-pending = Tasa de victoria aún no simulada.
scrapbook-attack-gain = (+{ $missing })

# Underworld
underworld-not-unlocked = El Inframundo no está desbloqueado para esta cuenta.
underworld-stat-lured = Atraídos hoy
underworld-stat-souls = Almas llenadas
underworld-stat-avg-level = Nivel medio de unidad
underworld-lure-filter = Filtro de objetivos a atraer
underworld-max-level = Nivel máx.
underworld-max-level-hint = Incluir solo objetivos a atraer cuyo nivel sea como máximo este valor.
underworld-auto-lure = Atraer automáticamente
underworld-auto-lure-hint = Atrae automáticamente un nuevo objetivo de la lista mientras queden atracciones diarias.
underworld-copy-best-lures = Copiar mejores objetivos
underworld-copy-best-lures-hint = Copia al portapapeles la lista ordenada de objetivos a atraer.
underworld-recent-lures = Atraídos recientemente
underworld-no-targets = Aún no hay objetivos a atraer.
underworld-col-items = Objetos
underworld-col-items-hint = Objetos de equipo que lleva el objetivo
underworld-daily-limit = Límite diario de atracciones alcanzado
underworld-lure = Atraer

# Overview
overview-status-logging-in = Iniciando sesión
overview-status-idle = Inactivo
overview-status-busy = Ocupado
overview-status-error = Error
overview-status-logged-out = Desconectado
overview-status-sso-pending = SSO pendiente
overview-status-busy-with = Ocupado: { $reason }
overview-status-error-with = Error: { $error }
overview-crawl-waiting = En espera
overview-crawl-tooltip-waiting = Crawler en espera
overview-crawl-restoring = Restaurando
overview-crawl-tooltip-restoring = Restaurando el estado del crawler
overview-crawl-error = Error
overview-crawl-tooltip-error = Crawl fallido
overview-crawl-finished = Terminado
overview-crawl-tooltip-finished = Crawl terminado
overview-crawl-tooltip-remaining = Crawler: { $remaining } restantes
overview-tab = Resumen
overview-log-in = Iniciar sesión
overview-log-out = Cerrar sesión
overview-settings = Ajustes
overview-remove = Eliminar
overview-remove-confirm = ¿Eliminar?
overview-search-placeholder = Buscar personajes o servidores...
overview-clear-selection = Limpiar selección
overview-add-account = Añadir cuenta
overview-no-accounts = Aún no hay cuentas
overview-no-accounts-hint = Añade una cuenta para empezar a usar el helper.
overview-no-matches = Sin resultados
overview-no-matches-hint = Ningún personaje coincide con tu búsqueda.
overview-clear-search = Limpiar búsqueda
overview-account-settings = Ajustes de cuentas
overview-selected-accounts =
    { $count ->
        [one] { $count } cuenta seleccionada
       *[other] { $count } cuentas seleccionadas
    }
overview-skipped-hint =
    { $count ->
        [one] { $count } cuenta seleccionada no tiene configuración guardada y se omitirá.
       *[other] { $count } cuentas seleccionadas no tienen configuración guardada y se omitirán.
    }
overview-skipped =
    { $count ->
        [one] { $count } omitida
       *[other] { $count } omitidas
    }
overview-bulk-auto-login = Inicio de sesión automático
overview-bulk-auto-login-hint = Inicia sesión automáticamente al arrancar el helper.
overview-bulk-auto-battle = Combate automático
overview-bulk-auto-battle-hint = Cambia las cuentas en línea ahora; se guarda para el próximo inicio de sesión.
overview-bulk-auto-lure = Atraer automáticamente
overview-bulk-auto-lure-hint = Cambia las cuentas en línea ahora; se guarda para el próximo inicio de sesión.
overview-bulk-mixed = Mixto
overview-bulk-mixed-tooltip = { $enabled } activados, { $disabled } desactivados en { $total } cuentas
overview-bulk-on = Activado
overview-bulk-off = Desactivado
overview-bulk-click-again = Haz clic de nuevo para dejar sin cambios
overview-bulk-current = Valor actual para todas las cuentas seleccionadas
overview-select-all = Seleccionar todas las cuentas visibles
overview-col-status = Estado
overview-col-server = SERVIDOR
overview-col-character = PERSONAJE
overview-col-arena = ARENA
overview-col-auto-battle = Combate
overview-col-auto-lure = Atraer
overview-col-scrapbook = Objetos del álbum
overview-col-crawl = CRAWL
overview-action-open = Abrir cuenta
overview-action-log-in = Iniciar sesión
overview-action-continue-login = Continuar inicio de sesión
overview-arena-ready = Listo
overview-arena-ready-hint = Combate de arena listo
overview-next-arena = Próximo combate de arena disponible a las { $time }
overview-auto-battle = Combate automático
overview-auto-lure = Atraer automáticamente
overview-auto-tooltip-on = { $setting } para { $name }: activado
overview-auto-tooltip-off = { $setting } para { $name }: desactivado
overview-auto-saved-on = { $setting } guardado: activado
overview-auto-saved-off = { $setting } guardado: desactivado
overview-open-account-hint = Abrir { $name }
overview-account-unavailable = Esta cuenta ya no está disponible
overview-back-to-overview = Volver al resumen

# Login and account import
login-error-invalid-server = URL de servidor no válida
login-error-no-servers = No se devolvieron servidores
login-error-register-failed = No se pudo registrar la cuenta
login-error-in-progress = Ya se está iniciando sesión
login-error-credentials = Introduce usuario y contraseña
login-error-select-server = Selecciona un servidor
login-error-already-added = La cuenta ya se ha añadido
login-error-active-account = La cuenta ya está activa
login-already-active = Ya activo
login-already-added = Ya añadido
login-import-added = { $code } · Añadido
login-import-logging-in = { $code } · Iniciando sesión...
login-import-failed = Falló: { $error }
login-import-none-found = No se encontraron cuentas para esta cuenta.
login-import-select-all = Seleccionar todo
login-import-found =
    { $count ->
        [one] { $count } cuenta encontrada
       *[other] { $count } cuentas encontradas
    }
login-import-selected =
    { $count ->
        [one] { $count } seleccionada
       *[other] { $count } seleccionadas
    }
login-import-failed-count = { $count } fallidas
login-import-adding = Añadiendo { $count }...
login-import-add =
    { $count ->
        [one] Añadir { $count } cuenta
       *[other] Añadir { $count } cuentas
    }
login-import-title = Importar cuentas
login-tab-sf = Cuenta S&F
login-tab-regular = Normal
login-tab-steam = Steam
login-tab-google = Google
login-password-placeholder = Contraseña
login-no-saved-sf = No hay cuentas S&F guardadas
login-select-saved-sf = Seleccionar cuenta S&F guardada...
login-login-with-username = Iniciar sesión con nombre de usuario
login-sf-username = Nombre de usuario S&F
login-or = o
login-saved-accounts = Cuentas guardadas
login-logging-in-as = Iniciando sesión como { $name }...
login-search-servers = Buscar servidores...
login-loading-servers = Cargando servidores...
login-could-not-load-servers = No se pudieron cargar los servidores: { $error }
login-no-servers-available = No hay servidores disponibles.
login-username = Nombre de usuario
login-server = Servidor
login-sign-in-browser = Inicia sesión mediante { $provider } en tu navegador.
login-sso-auto-finish = Este paso termina automáticamente cuando se completa la autorización.
login-preparing-sso = Preparando el inicio de sesión mediante { $provider }...
login-sso-failed = Falló el inicio de sesión mediante { $provider }
login-signed-in = Sesión iniciada mediante { $provider }.
login-sso-open-list = Abre la lista de cuentas para elegir personajes que importar.
login-open-login-page = Abrir página de inicio de sesión
login-waiting = Esperando...
login-view-accounts = Ver cuentas
login-log-in = Iniciar sesión
login-logging-in = Iniciando sesión...
login-add-account-title = Añadir cuenta
