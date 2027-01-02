app-title = Software
about-summary = Explorar, instalar y actualizar aplicaciones y paquetes del sistema
translator-credits = sachesi

tab-explore = Explorar
tab-installed = Instaladas
tab-updates = Actualizaciones
tab-updates-count = Actualizaciones ({ $count })
tab-updates-overflow = Actualizaciones (99+)

menu-software-sources = Orígenes de software
menu-preferences = Preferencias
menu-packages = Paquetes
menu-view = Ver
menu-go = Ir
menu-back = Atrás
menu-remove-unused-runtimes = Eliminar entornos sin usar
menu-source-filter = Filtro de orígenes

shortcut-section-navigation = Navegación
shortcut-section-general = General
shortcut-search = Buscar
shortcut-refresh = Buscar actualizaciones
shortcut-explore = Explorar
shortcut-installed = Instaladas
shortcut-updates = Actualizaciones
shortcut-preferences = Preferencias

action-add = Añadir
action-add-remote = Añadir repositorio…
action-add-source = Añadir origen
action-cancel = Cancelar
action-check-updates = Buscar actualizaciones
action-clear-search = Limpiar búsqueda
action-close = Cerrar
action-download-prepare = Descargar y preparar
action-install = Instalar
action-next-screenshot = Captura siguiente
action-open = Abrir
action-open-updates = Abrir actualizaciones
action-previous-screenshot = Captura anterior
action-remove = Quitar
action-remove-remote = Quitar repositorio
action-remove-unused = Quitar sin usar
action-restart = Reiniciar
action-restart-update = Reiniciar y actualizar
action-search = Buscar
action-uninstall = Desinstalar
action-update = Actualizar
action-update-all = Actualizar todo
action-update-system = Actualizar sistema

loading-catalog = Cargando catálogo de software…
search-placeholder = Buscar aplicaciones y paquetes
search-applications = Aplicaciones
search-system-packages = Paquetes del sistema
search-system-packages-desc = Herramientas de línea de comandos y bibliotecas de los repositorios de la distribución
search-system-loading = Buscando paquetes del sistema…

filter-all = Todos
filter-all-sources = Todos los orígenes
filter-installed = Instaladas
source-flatpak = Flatpak
source-native = Sistema
scope-user = Usuario
scope-system = Sistema

badge-installed = Instalada
badge-security = Seguridad
badge-unused = Sin usar
badge-verified = Verificada

banner-offline = Sin conexión. Conéctese a Internet para buscar actualizaciones o instalar software
banner-offline-ready = { $count ->
    [one] { $count } actualización del sistema lista para instalarse al reiniciar
   *[other] { $count } actualizaciones del sistema listas para instalarse al reiniciar
}
banner-offline-completed = Actualizaciones del sistema instaladas
banner-offline-failed = Error en las actualizaciones del sistema: { $detail }
offline-update-failed-fallback = La actualización sin conexión no se completó
banner-native-unavailable = La gestión de paquetes del sistema no está disponible en este equipo; solo se muestra software Flatpak
banner-flatpak-unavailable = Flatpak no está disponible en este equipo; solo se muestran paquetes del sistema
banner-no-backends = Ni PackageKit ni Flatpak están disponibles en este sistema

explore-featured = Destacadas
explore-categories = Categorías
explore-more = Más aplicaciones

cat-audio-video = Audio y vídeo
cat-create = Creación
cat-develop = Desarrollo
cat-games = Juegos
cat-graphics = Gráficos
cat-network = Red
cat-office = Oficina
cat-science = Ciencia
cat-system = Sistema
cat-utilities = Utilidades
category-app-count = { $count ->
    [one] { $count } aplicación
   *[other] { $count } aplicaciones
}

empty-catalog-title = No hay software disponible
empty-catalog-body = Active un repositorio Flatpak o un repositorio de la distribución para explorar software.
empty-category-title = No hay aplicaciones en esta categoría
empty-category-body = Pruebe a cambiar de origen o revisar sus repositorios de software.
empty-search-title = No se encontró software coincidente
empty-search-body = Pruebe con otro término de búsqueda o revise sus orígenes activos.
empty-installed-title = No hay aplicaciones instaladas
empty-installed-body = Las aplicaciones que instale aparecerán aquí.

installed-active-jobs = Operaciones activas
installed-applications = Aplicaciones instaladas
installed-runtimes = Entornos de ejecución y complementos
runtimes-summary = { $count ->
    [one] { $count } entorno compartido o complemento
   *[other] { $count } entornos compartidos y complementos
}
runtimes-unused-title = { $count ->
    [one] { $count } entorno sin usar
   *[other] { $count } entornos sin usar
}
runtimes-unused-size = Liberar { $size } de espacio en disco
runtime-kind-addon = Complemento
runtime-kind-runtime = Entorno

updates-available-heading = Actualizaciones disponibles
updates-applications = Actualizaciones de aplicaciones
updates-system-group = Actualizaciones del sistema
updates-summary-count = { $count ->
    [one] { $count } actualización lista
   *[other] { $count } actualizaciones listas
}
updates-summary-size = { $count ->
    [one] { $count } actualización lista · { $size }
   *[other] { $count } actualizaciones listas · { $size }
}
updates-system-summary = { $count ->
    [one] { $count } paquete del sistema
   *[other] { $count } paquetes del sistema
}
updates-system-summary-size = { $count ->
    [one] { $count } paquete del sistema · { $size }
   *[other] { $count } paquetes del sistema · { $size }
}
updates-disabled-offline = Conéctese a Internet para descargar actualizaciones
updates-checking = Buscando actualizaciones…
updates-in-progress = Actualizando software…
updates-offline-explain = Descarga los paquetes y los instala limpiamente al reiniciar
updates-prepared-explain = Descargada y lista para instalarse al reiniciar
updates-live-explain = Instala los paquetes del sistema de inmediato sin reiniciar
updates-system-prepared-title = Listo para reiniciar
updates-system-prepare-title = Actualización del sistema sin conexión
updates-system-live-title = Actualización de paquetes del sistema
updates-up-to-date-title = El software está actualizado
updates-up-to-date-checked = Última comprobación: { $when }. Todas las aplicaciones y paquetes del sistema están al día.
updates-never-checked = Busque actualizaciones para ver las novedades.
updates-check-failed-title = No se pudieron buscar actualizaciones
updates-check-failed-body = Compruebe su conexión de red o sus orígenes de software e inténtelo de nuevo.

details-title-fallback = Aplicación
details-missing-title = Aplicación no encontrada
details-missing-body = Esta aplicación no se encuentra en sus orígenes de software activos.
details-no-source = No hay ningún origen instalable activo actualmente
details-eol-notice = Fin de soporte: { $reason }
details-description = Descripción
details-permissions = Permisos
details-information = Detalles
details-whats-new = Novedades
details-open-screenshot = Ver captura
details-screenshot-unavailable = Captura no disponible
install-disabled-offline = Conéctese a Internet para instalar software

permissions-unsandboxed-title = Sin aislamiento
permissions-unsandboxed-body = Instalada como paquete del sistema con acceso completo a sus archivos y hardware
permissions-sandboxed-title = Aislada
permissions-sandboxed-body = Se ejecuta en un entorno aislado Flatpak sin permisos adicionales
permissions-unknown-title = Permisos no cargados
permissions-unknown-body = No se pudieron verificar los permisos del entorno aislado antes de la instalación

perm-host-fs-title = Acceso completo al sistema de archivos
perm-host-fs-body = Puede leer y modificar archivos en cualquier lugar del sistema
perm-host-fs-ro-title = Acceso de solo lectura al sistema de archivos
perm-host-fs-ro-body = Puede leer archivos en cualquier lugar del sistema
perm-home-fs-title = Acceso a la carpeta personal
perm-home-fs-body = Puede leer y escribir archivos dentro de su carpeta personal
perm-home-fs-ro-title = Acceso de solo lectura a la carpeta personal
perm-home-fs-ro-body = Puede leer archivos dentro de su carpeta personal
perm-custom-fs-title = Acceso a carpetas específicas
perm-custom-fs-ro-title = Acceso de solo lectura a carpetas
perm-sensitive-fs-title = Acceso a carpetas sensibles
perm-network-title = Acceso a la red
perm-network-body = Puede conectarse a Internet y a la red local
perm-x11-title = Ventanas X11 heredadas
perm-x11-body = Usa X11 directamente sin aislamiento de pantalla Wayland
perm-dbus-all-title = Acceso sin restricciones a D-Bus
perm-dbus-all-body = Puede comunicarse con cualquier servicio del sistema o de la sesión
perm-ssh-auth-title = Acceso al agente SSH
perm-ssh-auth-body = Puede usar las claves almacenadas por su agente de autenticación SSH
perm-gpg-agent-title = Acceso al agente GPG
perm-gpg-agent-body = Puede firmar o descifrar datos usando su agente GPG
perm-pcsc-title = Acceso a tarjetas inteligentes
perm-pcsc-body = Puede comunicarse con tarjetas inteligentes y llaves de seguridad
perm-cups-title = Acceso a impresión
perm-cups-body = Puede enviar trabajos de impresión a las impresoras configuradas
perm-audio-title = Acceso de audio
perm-audio-body = Puede reproducir o grabar sonido
perm-devices-all-title = Acceso completo a dispositivos
perm-devices-all-body = Puede acceder a cámaras, mandos de entrada y dispositivos USB
perm-gpu-title = Aceleración por GPU
perm-gpu-body = Usa renderizado gráfico por hardware
perm-kvm-title = Acceso a virtualización por hardware
perm-kvm-body = Puede acceder a dispositivos de virtualización KVM
perm-devel-title = Depuración y trazado de procesos
perm-devel-body = Puede adjuntar depuradores e inspeccionar otros procesos aislados
perm-host-exec-title = Ejecución de comandos en el anfitrión
perm-host-exec-body = Puede ejecutar comandos fuera del entorno aislado mediante el asistente de sesión Flatpak
perm-session-bus-title = Acceso a servicios de sesión
perm-system-bus-title = Acceso a servicios del sistema

origin-flatpak-label = Flatpak ({ $remote } · { $scope })
origin-native-plain = Paquete del sistema
origin-native-repo = Paquete del sistema ({ $repo })
age-rating-all = Todas las edades

detail-version = Versión
detail-download-size = Tamaño de descarga
detail-installed-size = Tamaño instalado
detail-source = Origen
detail-license = Licencia
detail-age-rating = Clasificación por edad

link-website = Sitio web
link-bugtracker = Seguimiento de errores
link-donate = Donar
link-source-code = Código fuente

local-kind-flatpakref = Referencia de aplicación Flatpak
local-kind-flatpakrepo = Configuración de repositorio Flatpak
local-kind-flatpak-bundle = Paquete sin conexión Flatpak
local-kind-rpm = Paquete del sistema RPM
local-kind-deb = Paquete del sistema Debian
local-unsigned-warning = Este paquete no está firmado por un origen de software de confianza. Instálelo solo si confía en su procedencia.
local-file-path = Archivo
local-file-size = Tamaño del archivo
local-remote-url = URL del repositorio
flatpak-install-scope = Ámbito de instalación
local-native-unavailable = La instalación de paquetes del sistema no está disponible en este equipo
local-flatpak-unavailable = Flatpak no está disponible en este equipo
local-busy-wait = Espere a que terminen las operaciones en curso
local-bundle-origin = Origen: { $origin }
local-package-fallback = Paquete

dialog-software-sources = Orígenes de software
dialog-add-remote = Añadir repositorio Flatpak
dialog-preferences = Preferencias

sources-flatpak-section = Repositorios Flatpak
sources-native-section = Repositorios del sistema
sources-no-flatpak-remotes = No hay repositorios Flatpak configurados
sources-no-flatpak-remotes-body = Añada un repositorio remoto para explorar aplicaciones Flatpak
sources-native-unavailable-title = Repositorios del sistema no disponibles
sources-flatpak-unavailable-title = Flatpak no disponible
sources-no-native-repos = No se encontraron repositorios del sistema

remote-name-label = Nombre
remote-url-label = URL del repositorio
remote-url-hint = Introduzca un nombre de repositorio y una URL https://
remote-name-invalid = El nombre del repositorio solo puede contener letras, dígitos, '.', '-' y '_'

pref-page-general = General
pref-page-updates = Actualizaciones
pref-section-sources = Orígenes y búsqueda
pref-section-updates = Comportamiento de actualizaciones
pref-preferred-source = Origen preferido
pref-preferred-source-desc = Origen predeterminado cuando una aplicación está disponible en Flatpak y en repositorios del sistema
pref-flatpak-scope = Ámbito predeterminado de Flatpak
pref-flatpak-scope-desc = Instalar las nuevas aplicaciones Flatpak para su cuenta de usuario o para todo el sistema
pref-show-system-packages = Paquetes del sistema en la búsqueda
pref-show-system-packages-desc = Incluir paquetes de línea de comandos no gráficos en una sección secundaria de búsqueda
pref-auto-check = Comprobar automáticamente
pref-auto-check-desc = Ejecutar comprobaciones periódicas en segundo plano mediante el temporizador de usuario systemd
pref-check-interval = Intervalo de comprobación
pref-check-interval-desc = Con qué frecuencia se buscan actualizaciones en segundo plano
pref-check-interval-disabled = Active la comprobación automática para cambiar el intervalo
pref-skip-metered = Omitir conexiones de uso medido
pref-skip-metered-desc = Evitar comprobaciones automáticas en redes móviles o de uso medido
pref-native-offline = Instalar actualizaciones del sistema sin conexión
pref-native-offline-desc = Descargar actualizaciones del sistema e instalarlas con seguridad al reiniciar
interval-6h = Cada 6 horas
interval-daily = A diario
interval-weekly = Semanalmente

job-queued = En cola
job-authorizing = Esperando autorización…
job-canceling = Cancelando…
job-working = En curso…
job-cannot-cancel = No se puede cancelar durante este paso
job-flatpak-updates = Actualizaciones de Flatpak
job-flatpak-system-updates = Actualizaciones del sistema Flatpak
job-unused-runtimes = Entornos sin usar
error-partial-update-failed = { $count ->
    [one] Falló { $count } actualización: { $detail }
   *[other] Fallaron { $count } actualizaciones: { $detail }
}

alert-uninstall-title = ¿Desinstalar { $name }?
alert-uninstall-body-source = Esto elimina { $source }. Puede volver a instalar esta aplicación en cualquier momento.
alert-uninstall-dependents-source = Eliminar { $source } también eliminará los paquetes dependientes: { $packages }.
uninstall-delete-data = Eliminar datos y ajustes de la aplicación
alert-remove-remote-title = ¿Quitar { $name }?
alert-remove-remote-body = Las aplicaciones de este repositorio dejarán de recibir actualizaciones.
alert-restart-title = ¿Reiniciar e instalar actualizaciones?
alert-restart-body = { $count ->
    [one] Su equipo se reiniciará para instalar { $count } actualización del sistema preparada.
   *[other] Su equipo se reiniciará para instalar { $count } actualizaciones del sistema preparadas.
}
alert-remove-unused-title = { $count ->
    [one] ¿Eliminar { $count } entorno sin usar?
   *[other] ¿Eliminar { $count } entornos sin usar?
}
alert-remove-unused-body = { $count ->
    [one] Esto elimina { $count } entorno sin usar y libera { $size } de espacio en disco. Las aplicaciones que lo necesiten más adelante volverán a descargarlo.
   *[other] Esto elimina { $count } entornos sin usar y libera { $size } de espacio en disco. Las aplicaciones que los necesiten más adelante volverán a descargarlos.
}

toast-operation-canceled = Operación cancelada
toast-auth-canceled = Autorización cancelada
toast-sources-updated = Orígenes de software actualizados
toast-restarting-for-updates = Reiniciando para instalar actualizaciones…
toast-app-not-found = No se encontró la aplicación { $id }
toast-launch-failed = No se pudo abrir { $name }
toast-invalid-link = Enlace bloqueado por esquema no compatible
toast-installed = { $name } instalada
toast-uninstalled = { $name } desinstalada
toast-updated = { $name } actualizada
toast-already-up-to-date = { $name } ya está actualizada
toast-unused-removed = Entornos sin usar eliminados
toast-offline-ready = Actualizaciones del sistema listas para instalarse al reiniciar
toast-remote-added = { $name } añadido

size-bytes = { $count ->
    [one] { $count } byte
   *[other] { $count } bytes
}
size-kb = { $value } KB
size-mb = { $value } MB
size-gb = { $value } GB

notification-updates-title = Actualizaciones de software disponibles
notification-updates-body = { $count ->
    [one] { $count } actualización de software lista para instalar.
   *[other] { $count } actualizaciones de software listas para instalar.
}
notification-updates-security-body = { $count ->
    [one] { $count } actualización lista, incluida { $security } de seguridad.
   *[other] { $security ->
        [one] { $count } actualizaciones listas, incluida { $security } actualización de seguridad.
       *[other] { $count } actualizaciones listas, incluidas { $security } actualizaciones de seguridad.
    }
}
notification-install-complete-title = Instalación completada
notification-remove-complete-title = Desinstalación completada
notification-update-complete-title = Software actualizado
notification-offline-ready-title = Reiniciar para instalar actualizaciones
