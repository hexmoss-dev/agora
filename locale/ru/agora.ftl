app-title = Приложения
about-summary = Поиск, установка и обновление приложений и системных пакетов
translator-credits = sachesi

tab-explore = Обзор
tab-installed = Установленные
tab-updates = Обновления
tab-updates-count = Обновления ({ $count })
tab-updates-overflow = Обновления (99+)

menu-software-sources = Источники программ
menu-preferences = Настройки
menu-packages = Пакеты
menu-view = Вид
menu-go = Переход
menu-back = Назад
menu-remove-unused-runtimes = Удалить неиспользуемые среды
menu-source-filter = Фильтр источников

shortcut-section-navigation = Навигация
shortcut-section-general = Основные
shortcut-search = Поиск
shortcut-refresh = Проверить обновления
shortcut-explore = Обзор
shortcut-installed = Установленные
shortcut-updates = Обновления
shortcut-preferences = Настройки

action-add = Добавить
action-add-remote = Добавить репозиторий…
action-add-source = Добавить источник
action-cancel = Отмена
action-check-updates = Проверить обновления
action-clear-search = Очистить поиск
action-close = Закрыть
action-download-prepare = Скачать и подготовить
action-install = Установить
action-next-screenshot = Следующий снимок
action-open = Открыть
action-open-updates = Открыть обновления
action-previous-screenshot = Предыдущий снимок
action-remove = Удалить
action-remove-remote = Удалить репозиторий
action-remove-unused = Удалить неиспользуемые
action-restart = Перезагрузить
action-restart-update = Перезагрузить и обновить
action-search = Поиск
action-uninstall = Удалить
action-update = Обновить
action-update-all = Обновить все
action-update-system = Обновить систему

loading-catalog = Загрузка каталога программ…
search-placeholder = Поиск приложений и пакетов
search-applications = Приложения
search-system-packages = Системные пакеты
search-system-packages-desc = Консольные утилиты и библиотеки из репозиториев дистрибутива
search-system-loading = Поиск системных пакетов…

filter-all = Все
filter-all-sources = Все источники
filter-installed = Установленные
source-flatpak = Flatpak
source-native = Система
scope-user = Пользователь
scope-system = Система

badge-installed = Установлено
badge-security = Безопасность
badge-unused = Не используется
badge-verified = Проверено

banner-offline = Нет подключения. Подключитесь к интернету для проверки обновлений и установки программ
banner-offline-ready = { $count ->
    [one] { $count } системное обновление готово к установке при перезагрузке
    [few] { $count } системных обновления готовы к установке при перезагрузке
   *[other] { $count } системных обновлений готовы к установке при перезагрузке
}
banner-offline-completed = Системные обновления успешно установлены
banner-offline-failed = Ошибка системных обновлений: { $detail }
offline-update-failed-fallback = Офлайн-обновление не завершилось
banner-native-unavailable = Управление системными пакетами недоступно на этой системе; показаны только приложения Flatpak
banner-flatpak-unavailable = Flatpak недоступен на этой системе; показаны только системные пакеты
banner-no-backends = На этой системе недоступны ни PackageKit, ни Flatpak

explore-featured = Рекомендуемые
explore-categories = Категории
explore-more = Другие приложения

cat-audio-video = Аудио и видео
cat-create = Творчество
cat-develop = Разработка
cat-games = Игры
cat-graphics = Графика
cat-network = Сеть
cat-office = Офис
cat-science = Наука
cat-system = Система
cat-utilities = Утилиты
category-app-count = { $count ->
    [one] { $count } приложение
    [few] { $count } приложения
   *[other] { $count } приложений
}

empty-catalog-title = Программы не найдены
empty-catalog-body = Включите репозиторий Flatpak или системный репозиторий для просмотра каталога.
empty-category-title = В категории нет приложений
empty-category-body = Попробуйте выбрать другой источник или проверить репозитории.
empty-search-title = Ничего не найдено
empty-search-body = Попробуйте другой запрос или проверьте включенные источники.
empty-installed-title = Нет установленных приложений
empty-installed-body = Установленные приложения появятся здесь.

installed-active-jobs = Активные операции
installed-applications = Установленные приложения
installed-runtimes = Среды и дополнения
runtimes-summary = { $count ->
    [one] { $count } общая среда или дополнение
    [few] { $count } общие среды и дополнения
   *[other] { $count } общих сред и дополнений
}
runtimes-unused-title = { $count ->
    [one] { $count } неиспользуемая среда
    [few] { $count } неиспользуемые среды
   *[other] { $count } неиспользуемых сред
}
runtimes-unused-size = Освободить { $size } на диске
runtime-kind-addon = Дополнение
runtime-kind-runtime = Среда

updates-available-heading = Доступны обновления
updates-applications = Обновления приложений
updates-system-group = Системные обновления
updates-summary-count = { $count ->
    [one] Готово { $count } обновление
    [few] Готовы { $count } обновления
   *[other] Готово { $count } обновлений
}
updates-summary-size = { $count ->
    [one] Готово { $count } обновление · { $size }
    [few] Готовы { $count } обновления · { $size }
   *[other] Готово { $count } обновлений · { $size }
}
updates-system-summary = { $count ->
    [one] { $count } системный пакет
    [few] { $count } системных пакета
   *[other] { $count } системных пакетов
}
updates-system-summary-size = { $count ->
    [one] { $count } системный пакет · { $size }
    [few] { $count } системных пакета · { $size }
   *[other] { $count } системных пакетов · { $size }
}
updates-disabled-offline = Подключитесь к интернету для загрузки обновлений
updates-checking = Проверка обновлений…
updates-in-progress = Обновление программ…
updates-offline-explain = Скачивает пакеты и безопасно устанавливает их при перезагрузке
updates-prepared-explain = Загружено и готово к установке при перезагрузке
updates-live-explain = Устанавливает системные пакеты сразу без перезагрузки
updates-system-prepared-title = Готово к перезагрузке
updates-system-prepare-title = Офлайн-обновление системы
updates-system-live-title = Обновление системных пакетов
updates-up-to-date-title = Программы актуальны
updates-up-to-date-checked = Последняя проверка: { $when }. Все приложения и системные пакеты обновлены.
updates-never-checked = Проверьте наличие обновлений.
updates-check-failed-title = Не удалось проверить обновления
updates-check-failed-body = Проверьте подключение к сети или источники программ и попробуйте снова.

details-title-fallback = Приложение
details-missing-title = Приложение не найдено
details-missing-body = Это приложение отсутствует во включенных источниках программ.
details-no-source = Нет включенного источника для установки
details-eol-notice = Поддержка завершена: { $reason }
details-description = Описание
details-permissions = Разрешения
details-information = Подробности
details-whats-new = Что нового
details-open-screenshot = Открыть снимок экрана
details-screenshot-unavailable = Снимок экрана недоступен
install-disabled-offline = Подключитесь к интернету для установки программ

permissions-unsandboxed-title = Без песочницы
permissions-unsandboxed-body = Устанавливается как системный пакет с полным доступом к файлам и устройствам
permissions-sandboxed-title = В песочнице
permissions-sandboxed-body = Работает в изолированной песочнице Flatpak без дополнительных разрешений
permissions-unknown-title = Разрешения не загружены
permissions-unknown-body = Разрешения песочницы не удалось проверить до установки

perm-host-fs-title = Полный доступ к файловой системе
perm-host-fs-body = Может читать и изменять файлы в любом месте системы
perm-host-fs-ro-title = Доступ к файловой системе только для чтения
perm-host-fs-ro-body = Может читать файлы в любом месте системы
perm-home-fs-title = Доступ к домашней папке
perm-home-fs-body = Может читать и изменять файлы в домашней папке
perm-home-fs-ro-title = Доступ к домашней папке только для чтения
perm-home-fs-ro-body = Может читать файлы в домашней папке
perm-custom-fs-title = Доступ к отдельным папкам
perm-custom-fs-ro-title = Доступ к папкам только для чтения
perm-sensitive-fs-title = Доступ к чувствительным папкам
perm-network-title = Доступ к сети
perm-network-body = Может подключаться к интернету и локальной сети
perm-x11-title = Устаревшая система окон X11
perm-x11-body = Использует X11 напрямую без изоляции дисплея Wayland
perm-dbus-all-title = Неограниченный доступ к D-Bus
perm-dbus-all-body = Может обращаться к произвольным системным и сеансовым службам
perm-ssh-auth-title = Доступ к агенту SSH
perm-ssh-auth-body = Может использовать ключи из вашего агента аутентификации SSH
perm-gpg-agent-title = Доступ к агенту GPG
perm-gpg-agent-body = Может подписывать или расшифровывать данные через ваш агент GPG
perm-pcsc-title = Доступ к смарт-картам
perm-pcsc-body = Может взаимодействовать со смарт-картами и ключами безопасности
perm-cups-title = Доступ к печати
perm-cups-body = Может отправлять задания печати на настроенные принтеры
perm-audio-title = Доступ к звуку
perm-audio-body = Может воспроизводить или записывать звук
perm-devices-all-title = Полный доступ к устройствам
perm-devices-all-body = Имеет доступ к камерам, контроллерам ввода и USB-устройствам
perm-gpu-title = Аппаратное ускорение GPU
perm-gpu-body = Использует аппаратную отрисовку графики
perm-kvm-title = Доступ к аппаратной виртуализации
perm-kvm-body = Может использовать устройства виртуализации KVM
perm-devel-title = Отладка и трассировка процессов
perm-devel-body = Может подключать отладчики и инспектировать другие процессы в песочнице
perm-host-exec-title = Выполнение команд на хосте
perm-host-exec-body = Может запускать команды вне песочницы через службу сеанса Flatpak
perm-session-bus-title = Доступ к службам сеанса
perm-system-bus-title = Доступ к системным службам

origin-flatpak-label = Flatpak ({ $remote } · { $scope })
origin-native-plain = Системный пакет
origin-native-repo = Системный пакет ({ $repo })
age-rating-all = Для всех возрастов

detail-version = Версия
detail-download-size = Размер загрузки
detail-installed-size = Установленный размер
detail-source = Источник
detail-license = Лицензия
detail-age-rating = Возрастной рейтинг

link-website = Сайт
link-bugtracker = Трекер ошибок
link-donate = Поддержать
link-source-code = Исходный код

local-kind-flatpakref = Ссылка на приложение Flatpak
local-kind-flatpakrepo = Конфигурация репозитория Flatpak
local-kind-flatpak-bundle = Офлайн-пакет Flatpak
local-kind-rpm = Системный пакет RPM
local-kind-deb = Системный пакет Debian
local-unsigned-warning = Этот пакет не подписан доверенным источником. Устанавливайте его только если доверяете происхождению.
local-file-path = Файл
local-file-size = Размер файла
local-remote-url = URL репозитория
flatpak-install-scope = Область установки
local-native-unavailable = Установка системных пакетов недоступна на этой системе
local-flatpak-unavailable = Flatpak недоступен на этой системе
local-busy-wait = Дождитесь завершения текущих операций
local-bundle-origin = Источник: { $origin }
local-package-fallback = Пакет

dialog-software-sources = Источники программ
dialog-add-remote = Добавить репозиторий Flatpak
dialog-preferences = Настройки

sources-flatpak-section = Репозитории Flatpak
sources-native-section = Системные репозитории
sources-no-flatpak-remotes = Репозитории Flatpak не настроены
sources-no-flatpak-remotes-body = Добавьте репозиторий для просмотра приложений Flatpak
sources-native-unavailable-title = Системные репозитории недоступны
sources-flatpak-unavailable-title = Flatpak недоступен
sources-no-native-repos = Системные репозитории не найдены

remote-name-label = Название
remote-url-label = URL репозитория
remote-url-hint = Введите название репозитория и адрес https://
remote-name-invalid = Название репозитория может содержать только латинские буквы, цифры, «.», «-» и «_»

pref-page-general = Основные
pref-page-updates = Обновления
pref-section-sources = Источники и поиск
pref-section-updates = Поведение обновлений
pref-preferred-source = Предпочитаемый источник
pref-preferred-source-desc = Источник по умолчанию, когда приложение доступно в Flatpak и системных репозиториях
pref-flatpak-scope = Область Flatpak по умолчанию
pref-flatpak-scope-desc = Устанавливать новые приложения Flatpak для текущего пользователя или всей системы
pref-show-system-packages = Системные пакеты в поиске
pref-show-system-packages-desc = Показывать консольные пакеты в дополнительном разделе результатов поиска
pref-auto-check = Проверять автоматически
pref-auto-check-desc = Выполнять периодическую проверку обновлений через таймер systemd
pref-check-interval = Интервал проверки
pref-check-interval-desc = Как часто фоновая проверка ищет обновления
pref-check-interval-disabled = Включите автоматическую проверку, чтобы изменить интервал
pref-skip-metered = Пропускать лимитные сети
pref-skip-metered-desc = Не выполнять фоновую проверку в мобильных или лимитных сетях
pref-native-offline = Офлайн-обновления системы
pref-native-offline-desc = Скачивать системные обновления и безопасно устанавливать их при перезагрузке
interval-6h = Каждые 6 часов
interval-daily = Ежедневно
interval-weekly = Еженедельно

job-queued = В очереди
job-authorizing = Ожидание авторизации…
job-canceling = Отмена…
job-working = Выполнение…
job-cannot-cancel = На этом этапе отмена невозможна
job-flatpak-updates = Обновления Flatpak
job-flatpak-system-updates = Системные обновления Flatpak
job-unused-runtimes = Неиспользуемые среды
error-partial-update-failed = { $count ->
    [one] Не удалось установить { $count } обновление: { $detail }
    [few] Не удалось установить { $count } обновления: { $detail }
   *[other] Не удалось установить { $count } обновлений: { $detail }
}

alert-uninstall-title = Удалить { $name }?
alert-uninstall-body-source = Будет удалено: { $source }. Вы сможете установить это приложение повторно в любое время.
alert-uninstall-dependents-source = Удаление { $source } также удалит зависимые пакеты: { $packages }.
uninstall-delete-data = Удалить данные и настройки приложения
alert-remove-remote-title = Удалить { $name }?
alert-remove-remote-body = Приложения из этого репозитория перестанут получать обновления.
alert-restart-title = Перезагрузить и установить обновления?
alert-restart-body = { $count ->
    [one] Компьютер перезагрузится для установки { $count } подготовленного системного обновления.
    [few] Компьютер перезагрузится для установки { $count } подготовленных системных обновлений.
   *[other] Компьютер перезагрузится для установки { $count } подготовленных системных обновлений.
}
alert-remove-unused-title = { $count ->
    [one] Удалить { $count } неиспользуемую среду?
    [few] Удалить { $count } неиспользуемые среды?
   *[other] Удалить { $count } неиспользуемых сред?
}
alert-remove-unused-body = { $count ->
    [one] Будет удалена { $count } неиспользуемая среда, освободится { $size } на диске. Приложения, которым она понадобится позже, загрузят её снова.
    [few] Будут удалены { $count } неиспользуемые среды, освободится { $size } на диске. Приложения, которым они понадобятся позже, загрузят их снова.
   *[other] Будут удалены { $count } неиспользуемых сред, освободится { $size } на диске. Приложения, которым они понадобятся позже, загрузят их снова.
}

toast-operation-canceled = Операция отменена
toast-auth-canceled = Авторизация отменена
toast-sources-updated = Источники программ обновлены
toast-restarting-for-updates = Перезагрузка для установки обновлений…
toast-app-not-found = Приложение { $id } не найдено
toast-launch-failed = Не удалось открыть { $name }
toast-invalid-link = Заблокирована ссылка с неподдерживаемой схемой
toast-installed = { $name } установлено
toast-uninstalled = { $name } удалено
toast-updated = { $name } обновлено
toast-already-up-to-date = { $name } уже имеет последнюю версию
toast-unused-removed = Неиспользуемые среды удалены
toast-offline-ready = Системные обновления готовы к установке при перезагрузке
toast-remote-added = { $name } добавлено

size-bytes = { $count ->
    [one] { $count } байт
    [few] { $count } байта
   *[other] { $count } байтов
}
size-kb = { $value } КБ
size-mb = { $value } МБ
size-gb = { $value } ГБ

notification-updates-title = Доступны обновления программ
notification-updates-body = { $count ->
    [one] Доступно { $count } обновление для установки.
    [few] Доступны { $count } обновления для установки.
   *[other] Доступно { $count } обновлений для установки.
}
notification-updates-security-body = { $count ->
    [one] Готово { $count } обновление, включая обновления безопасности ({ $security }).
    [few] Готовы { $count } обновления, включая обновления безопасности ({ $security }).
   *[other] Готово { $count } обновлений, включая обновления безопасности ({ $security }).
}
notification-install-complete-title = Установка завершена
notification-remove-complete-title = Удаление завершено
notification-update-complete-title = Программы обновлены
notification-offline-ready-title = Перезагрузите для обновления
