about-summary = Поиск, установка и обновление приложений и системных пакетов
translator-credits = sachesi

tab-explore = Обзор
tab-installed = Установленные
tab-updates = Обновления
tab-updates-count = Обновления ({ $count })
tab-updates-overflow = Обновления (99+)

menu-software-sources = Источники программ
menu-preferences = Настройки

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
    [one] 1 системное обновление готово к установке при перезагрузке
    [few] { $count } системных обновления готовы к установке при перезагрузке
   *[other] { $count } системных обновлений готовы к установке при перезагрузке
}
banner-offline-completed = Системные обновления успешно установлены
banner-offline-failed = Ошибка системных обновлений: { $detail }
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
    [one] 1 приложение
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
    [one] 1 общая среда или дополнение
    [few] { $count } общие среды и дополнения
   *[other] { $count } общих сред и дополнений
}
runtimes-unused-title = { $count ->
    [one] 1 неиспользуемая среда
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
    [one] Готово 1 обновление
    [few] Готовы { $count } обновления
   *[other] Готово { $count } обновлений
}
updates-summary-size = { $count ->
    [one] Готово 1 обновление · { $size }
    [few] Готовы { $count } обновления · { $size }
   *[other] Готово { $count } обновлений · { $size }
}
updates-system-summary = { $count ->
    [one] 1 системный пакет
    [few] { $count } системных пакета
   *[other] { $count } системных пакетов
}
updates-system-summary-size = { $count ->
    [one] 1 системный пакет · { $size }
    [few] { $count } системных пакета · { $size }
   *[other] { $count } системных пакетов · { $size }
}
updates-disabled-offline = Подключитесь к интернету для загрузки обновлений
updates-checking = Проверка обновлений…
updates-in-progress = Обновление программ…
updates-offline-explain = Скачивает пакеты и безопасно устанавливает их при перезагрузке
updates-live-explain = Устанавливает системные пакеты сразу без перезагрузки
updates-up-to-date-title = Программы актуальны
updates-up-to-date-checked = Последняя проверка: { $when }. Все приложения и системные пакеты обновлены.
updates-never-checked = Проверьте наличие обновлений.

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

alert-uninstall-title = Удалить { $name }?
alert-uninstall-body = Вы сможете установить это приложение повторно в любое время.
alert-uninstall-dependents = Удаление этого пакета также удалит зависимые пакеты: { $packages }.
uninstall-delete-data = Удалить данные и настройки приложения
alert-remove-remote-title = Удалить { $name }?
alert-remove-remote-body = Приложения из этого репозитория перестанут получать обновления.
alert-restart-title = Перезагрузить и установить обновления?
alert-restart-body = { $count ->
    [one] Компьютер перезагрузится для установки 1 подготовленного системного обновления.
    [few] Компьютер перезагрузится для установки { $count } подготовленных системных обновлений.
   *[other] Компьютер перезагрузится для установки { $count } подготовленных системных обновлений.
}

toast-operation-canceled = Операция отменена
toast-auth-canceled = Авторизация отменена
toast-sources-updated = Источники программ обновлены
toast-restarting-for-updates = Перезагрузка для установки обновлений…
toast-app-not-found = Приложение { $id } не найдено
toast-launch-failed = Не удалось открыть { $name }
toast-invalid-link = Заблокирована ссылка с неподдерживаемой схемой

size-bytes = { $count ->
    [one] 1 байт
    [few] { $count } байта
   *[other] { $count } байтов
}
size-kb = { $value } КБ
size-mb = { $value } МБ
size-gb = { $value } ГБ

notification-updates-title = Доступны обновления программ
notification-updates-body = { $count ->
    [one] Доступно 1 обновление для установки.
    [few] Доступны { $count } обновления для установки.
   *[other] Доступно { $count } обновлений для установки.
}
notification-updates-security-body = { $count ->
    [one] Готово 1 обновление, включая обновления безопасности ({ $security }).
    [few] Готовы { $count } обновления, включая обновления безопасности ({ $security }).
   *[other] Готово { $count } обновлений, включая обновления безопасности ({ $security }).
}
