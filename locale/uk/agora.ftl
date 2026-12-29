app-title = Програми
about-summary = Перегляд, встановлення й оновлення програм і системних пакунків
translator-credits = sachesi

tab-explore = Огляд
tab-installed = Встановлені
tab-updates = Оновлення
tab-updates-count = Оновлення ({ $count })
tab-updates-overflow = Оновлення (99+)

menu-software-sources = Джерела програм
menu-preferences = Налаштування
menu-packages = Пакунки
menu-view = Перегляд
menu-go = Перехід
menu-back = Назад
menu-remove-unused-runtimes = Вилучити невикористані середовища
menu-source-filter = Фільтр джерел

shortcut-section-navigation = Навігація
shortcut-section-general = Загальні
shortcut-search = Пошук
shortcut-refresh = Перевірити оновлення
shortcut-explore = Огляд
shortcut-installed = Встановлені
shortcut-updates = Оновлення
shortcut-preferences = Налаштування

action-add = Додати
action-add-remote = Додати сховище…
action-add-source = Додати джерело
action-cancel = Скасувати
action-check-updates = Перевірити оновлення
action-clear-search = Очистити пошук
action-close = Закрити
action-download-prepare = Завантажити й підготувати
action-install = Встановити
action-next-screenshot = Наступний знімок
action-open = Відкрити
action-open-updates = Відкрити оновлення
action-previous-screenshot = Попередній знімок
action-remove = Вилучити
action-remove-remote = Вилучити сховище
action-remove-unused = Вилучити невикористані
action-restart = Перезавантажити
action-restart-update = Перезавантажити й оновити
action-search = Пошук
action-uninstall = Видалити
action-update = Оновити
action-update-all = Оновити все
action-update-system = Оновити систему

loading-catalog = Завантаження каталогу програм…
search-placeholder = Пошук програм і пакунків
search-applications = Програми
search-system-packages = Системні пакунки
search-system-packages-desc = Консольні утиліти й бібліотеки зі сховищ дистрибутива
search-system-loading = Пошук системних пакунків…

filter-all = Усі
filter-all-sources = Усі джерела
filter-installed = Встановлені
source-flatpak = Flatpak
source-native = Система
scope-user = Користувач
scope-system = Система

badge-installed = Встановлено
badge-security = Безпека
badge-unused = Невикористане
badge-verified = Перевірено

banner-offline = Немає з’єднання. Під’єднайтеся до інтернету, щоб перевіряти оновлення або встановлювати програми
banner-offline-ready = { $count ->
    [one] { $count } системне оновлення готове до встановлення під час перезавантаження
    [few] { $count } системні оновлення готові до встановлення під час перезавантаження
   *[other] { $count } системних оновлень готові до встановлення під час перезавантаження
}
banner-offline-completed = Системні оновлення успішно встановлено
banner-offline-failed = Помилка системних оновлень: { $detail }
offline-update-failed-fallback = Офлайн-оновлення не завершилося
banner-native-unavailable = Керування системними пакунками недоступне на цій системі; показано лише програми Flatpak
banner-flatpak-unavailable = Flatpak недоступний на цій системі; показано лише системні пакунки
banner-no-backends = На цій системі недоступні ані PackageKit, ані Flatpak

explore-featured = Рекомендовані
explore-categories = Категорії
explore-more = Інші програми

cat-audio-video = Аудіо та відео
cat-create = Творчість
cat-develop = Розробка
cat-games = Ігри
cat-graphics = Графіка
cat-network = Мережа
cat-office = Офіс
cat-science = Наука
cat-system = Система
cat-utilities = Утиліти
category-app-count = { $count ->
    [one] { $count } програма
    [few] { $count } програми
   *[other] { $count } програм
}

empty-catalog-title = Програм не знайдено
empty-catalog-body = Увімкніть сховище Flatpak або репозиторій дистрибутива для перегляду програм.
empty-category-title = У категорії немає програм
empty-category-body = Спробуйте змінити джерело або перевірити налаштування сховищ.
empty-search-title = Нічого не знайдено
empty-search-body = Спробуйте інший запит або перевірте увімкнені джерела.
empty-installed-title = Немає встановлених програм
empty-installed-body = Встановлені програми з’являться тут.

installed-active-jobs = Активні операції
installed-applications = Встановлені програми
installed-runtimes = Середовища й доповнення
runtimes-summary = { $count ->
    [one] { $count } спільне середовище або доповнення
    [few] { $count } спільні середовища й доповнення
   *[other] { $count } спільних середовищ і доповнень
}
runtimes-unused-title = { $count ->
    [one] { $count } невикористане середовище
    [few] { $count } невикористані середовища
   *[other] { $count } невикористаних середовищ
}
runtimes-unused-size = Звільнити { $size } на диску
runtime-kind-addon = Доповнення
runtime-kind-runtime = Середовище

updates-available-heading = Доступні оновлення
updates-applications = Оновлення програм
updates-system-group = Системні оновлення
updates-summary-count = { $count ->
    [one] Готове { $count } оновлення
    [few] Готові { $count } оновлення
   *[other] Готово { $count } оновлень
}
updates-summary-size = { $count ->
    [one] Готове { $count } оновлення · { $size }
    [few] Готові { $count } оновлення · { $size }
   *[other] Готово { $count } оновлень · { $size }
}
updates-system-summary = { $count ->
    [one] { $count } системний пакунок
    [few] { $count } системні пакунки
   *[other] { $count } системних пакунків
}
updates-system-summary-size = { $count ->
    [one] { $count } системний пакунок · { $size }
    [few] { $count } системні пакунки · { $size }
   *[other] { $count } системних пакунків · { $size }
}
updates-disabled-offline = Під’єднайтеся до інтернету для завантаження оновлень
updates-checking = Перевірка оновлень…
updates-in-progress = Оновлення програм…
updates-offline-explain = Завантажує пакунки та безпечно встановлює їх під час перезавантаження
updates-prepared-explain = Завантажено й готово до встановлення під час перезавантаження
updates-live-explain = Встановлює системні пакунки одразу без перезавантаження
updates-system-prepared-title = Готово до перезавантаження
updates-system-prepare-title = Офлайн-оновлення системи
updates-system-live-title = Оновлення системних пакунків
updates-up-to-date-title = Програми актуальні
updates-up-to-date-checked = Остання перевірка: { $when }. Усі програми та системні пакунки оновлені.
updates-never-checked = Перевірте наявність оновлень.
updates-check-failed-title = Не вдалося перевірити оновлення
updates-check-failed-body = Перевірте під’єднання до мережі або джерела програм і спробуйте ще раз.

details-title-fallback = Програма
details-missing-title = Програму не знайдено
details-missing-body = Цієї програми немає в увімкнених джерелах програм.
details-no-source = Немає увімкненого джерела для встановлення
details-eol-notice = Підтримку завершено: { $reason }
details-description = Опис
details-permissions = Дозволи
details-information = Подробиці
details-whats-new = Що нового
details-open-screenshot = Переглянути знімок екрана
details-screenshot-unavailable = Знімок екрана недоступний
install-disabled-offline = Під’єднайтеся до інтернету для встановлення програм

permissions-unsandboxed-title = Без пісочниці
permissions-unsandboxed-body = Встановлюється як системний пакунок із повним доступом до файлів і пристроїв
permissions-sandboxed-title = У пісочниці
permissions-sandboxed-body = Працює в ізольованій пісочниці Flatpak без додаткових дозволів
permissions-unknown-title = Дозволи не завантажено
permissions-unknown-body = Дозволи пісочниці не вдалося перевірити до встановлення

perm-host-fs-title = Повний доступ до файлової системи
perm-host-fs-body = Може читати й змінювати файли будь-де в системі
perm-host-fs-ro-title = Доступ до файлової системи лише для читання
perm-host-fs-ro-body = Може читати файли будь-де в системі
perm-home-fs-title = Доступ до домашньої теки
perm-home-fs-body = Може читати й змінювати файли в домашній теці
perm-home-fs-ro-title = Доступ до домашньої теки лише для читання
perm-home-fs-ro-body = Може читати файли в домашній теці
perm-custom-fs-title = Доступ до окремих тек
perm-custom-fs-ro-title = Доступ до тек лише для читання
perm-sensitive-fs-title = Доступ до чутливих тек
perm-network-title = Доступ до мережі
perm-network-body = Може під’єднуватися до інтернету й локальної мережі
perm-x11-title = Застаріла система вікон X11
perm-x11-body = Використовує X11 напряму без ізоляції дисплея Wayland
perm-dbus-all-title = Необмежений доступ до D-Bus
perm-dbus-all-body = Може звертатися до довільних системних і сеансових служб
perm-ssh-auth-title = Доступ до агента SSH
perm-ssh-auth-body = Може використовувати ключі з вашого агента автентифікації SSH
perm-gpg-agent-title = Доступ до агента GPG
perm-gpg-agent-body = Може підписувати або розшифровувати дані через ваш агент GPG
perm-pcsc-title = Доступ до смарткарток
perm-pcsc-body = Може взаємодіяти зі смарткартками та ключами безпеки
perm-cups-title = Доступ до друку
perm-cups-body = Може надсилати завдання друку на налаштовані принтери
perm-audio-title = Доступ до звуку
perm-audio-body = Може відтворювати або записувати звук
perm-devices-all-title = Повний доступ до пристроїв
perm-devices-all-body = Має доступ до камер, контролерів введення та USB-пристроїв
perm-gpu-title = Апаратне прискорення GPU
perm-gpu-body = Використовує апаратне відтворення графіки
perm-kvm-title = Доступ до апаратної віртуалізації
perm-kvm-body = Може використовувати пристрої віртуалізації KVM
perm-devel-title = Налагодження та трасування процесів
perm-devel-body = Може під’єднувати налагоджувачі й перевіряти інші процеси в пісочниці
perm-host-exec-title = Виконання команд на хості
perm-host-exec-body = Може запускати команди поза пісочницею через службу сеансу Flatpak
perm-session-bus-title = Доступ до служб сеансу
perm-system-bus-title = Доступ до системних служб

origin-flatpak-label = Flatpak ({ $remote } · { $scope })
origin-native-plain = Системний пакунок
origin-native-repo = Системний пакунок ({ $repo })
age-rating-all = Для будь-якого віку

detail-version = Версія
detail-download-size = Розмір завантаження
detail-installed-size = Встановлений розмір
detail-source = Джерело
detail-license = Ліцензія
detail-age-rating = Вікове обмеження

link-website = Вебсайт
link-bugtracker = Трекер помилок
link-donate = Підтримати
link-source-code = Вихідний код

local-kind-flatpakref = Посилання на програму Flatpak
local-kind-flatpakrepo = Конфігурація сховища Flatpak
local-kind-flatpak-bundle = Офлайн-пакунок Flatpak
local-kind-rpm = Системний пакунок RPM
local-kind-deb = Системний пакунок Debian
local-unsigned-warning = Цей пакунок не підписаний довіреним джерелом. Встановлюйте його лише якщо довіряєте походженню.
local-file-path = Файл
local-file-size = Розмір файлу
local-remote-url = URL сховища
flatpak-install-scope = Область встановлення
local-native-unavailable = Встановлення системних пакунків недоступне на цій системі
local-flatpak-unavailable = Flatpak недоступний на цій системі
local-busy-wait = Зачекайте завершення поточних операцій
local-bundle-origin = Джерело: { $origin }
local-package-fallback = Пакунок

dialog-software-sources = Джерела програм
dialog-add-remote = Додати сховище Flatpak
dialog-preferences = Налаштування

sources-flatpak-section = Сховища Flatpak
sources-native-section = Системні репозиторії
sources-no-flatpak-remotes = Сховища Flatpak не налаштовано
sources-no-flatpak-remotes-body = Додайте сховище, щоб переглядати програми Flatpak
sources-native-unavailable-title = Системні репозиторії недоступні
sources-flatpak-unavailable-title = Flatpak недоступний
sources-no-native-repos = Системні репозиторії не знайдено

remote-name-label = Назва
remote-url-label = URL сховища
remote-url-hint = Введіть назву сховища та адресу https://
remote-name-invalid = Назва сховища може містити лише латинські літери, цифри, «.», «-» і «_»

pref-page-general = Загальні
pref-page-updates = Оновлення
pref-section-sources = Джерела й пошук
pref-section-updates = Поведінка оновлень
pref-preferred-source = Бажане джерело
pref-preferred-source-desc = Джерело за замовчуванням, коли програма є у Flatpak і системних репозиторіях
pref-flatpak-scope = Область Flatpak за замовчуванням
pref-flatpak-scope-desc = Встановлювати нові програми Flatpak для поточного користувача або всієї системи
pref-show-system-packages = Системні пакунки в пошуку
pref-show-system-packages-desc = Показувати консольні пакунки в додатковому розділі результатів пошуку
pref-auto-check = Перевіряти автоматично
pref-auto-check-desc = Виконувати періодичну перевірку оновлень через таймер systemd
pref-check-interval = Інтервал перевірки
pref-check-interval-desc = Як часто фоновий процес шукає нові оновлення
pref-check-interval-disabled = Увімкніть автоматичну перевірку, щоб змінити інтервал
pref-skip-metered = Пропускати лімітовані мережі
pref-skip-metered-desc = Не виконувати фонову перевірку в мобільних або лімітованих мережах
pref-native-offline = Офлайн-оновлення системи
pref-native-offline-desc = Завантажувати системні оновлення й безпечно встановлювати їх під час перезавантаження
interval-6h = Кожні 6 годин
interval-daily = Щодня
interval-weekly = Щотижня

job-queued = У черзі
job-authorizing = Очікування підтвердження…
job-canceling = Скасування…
job-working = Виконання…
job-cannot-cancel = На цьому етапі скасування неможливе
job-flatpak-updates = Оновлення Flatpak
job-flatpak-system-updates = Системні оновлення Flatpak
job-unused-runtimes = Невикористані середовища
error-partial-update-failed = { $count ->
    [one] Не вдалося встановити { $count } оновлення: { $detail }
    [few] Не вдалося встановити { $count } оновлення: { $detail }
   *[other] Не вдалося встановити { $count } оновлень: { $detail }
}

alert-uninstall-title = Видалити { $name }?
alert-uninstall-body-source = Буде видалено: { $source }. Ви зможете встановити цю програму повторно будь-коли.
alert-uninstall-dependents-source = Видалення { $source } також видалить залежні пакунки: { $packages }.
uninstall-delete-data = Видалити дані та налаштування програми
alert-remove-remote-title = Вилучити { $name }?
alert-remove-remote-body = Програми з цього сховища перестануть отримувати оновлення.
alert-restart-title = Перезавантажити й встановити оновлення?
alert-restart-body = { $count ->
    [one] Комп’ютер перезавантажиться для встановлення { $count } підготовленого системного оновлення.
    [few] Комп’ютер перезавантажиться для встановлення { $count } підготовлених системних оновлень.
   *[other] Комп’ютер перезавантажиться для встановлення { $count } підготовлених системних оновлень.
}
alert-remove-unused-title = { $count ->
    [one] Вилучити { $count } невикористане середовище?
    [few] Вилучити { $count } невикористані середовища?
   *[other] Вилучити { $count } невикористаних середовищ?
}
alert-remove-unused-body = { $count ->
    [one] Буде вилучено { $count } невикористане середовище, звільниться { $size } на диску. Програми, яким воно знадобиться пізніше, завантажать його знову.
    [few] Буде вилучено { $count } невикористані середовища, звільниться { $size } на диску. Програми, яким вони знадобляться пізніше, завантажать їх знову.
   *[other] Буде вилучено { $count } невикористаних середовищ, звільниться { $size } на диску. Програми, яким вони знадобляться пізніше, завантажать їх знову.
}

toast-operation-canceled = Операцію скасовано
toast-auth-canceled = Авторизацію скасовано
toast-sources-updated = Джерела програм оновлено
toast-restarting-for-updates = Перезавантаження для встановлення оновлень…
toast-app-not-found = Програму { $id } не знайдено
toast-launch-failed = Не вдалося відкрити { $name }
toast-invalid-link = Заблоковано посилання з непідтримуваною схемою
toast-installed = { $name } встановлено
toast-uninstalled = { $name } видалено
toast-updated = { $name } оновлено
toast-already-up-to-date = { $name } уже має найновішу версію
toast-unused-removed = Невикористані середовища вилучено
toast-offline-ready = Системні оновлення готові до встановлення під час перезавантаження
toast-remote-added = { $name } додано

size-bytes = { $count ->
    [one] { $count } байт
    [few] { $count } байти
   *[other] { $count } байтів
}
size-kb = { $value } КБ
size-mb = { $value } МБ
size-gb = { $value } ГБ

notification-updates-title = Доступні оновлення програм
notification-updates-body = { $count ->
    [one] Доступне { $count } оновлення для встановлення.
    [few] Доступні { $count } оновлення для встановлення.
   *[other] Доступно { $count } оновлень для встановлення.
}
notification-updates-security-body = { $count ->
    [one] Готове { $count } оновлення, зокрема оновлення безпеки ({ $security }).
    [few] Готові { $count } оновлення, зокрема оновлення безпеки ({ $security }).
   *[other] Готово { $count } оновлень, зокрема оновлення безпеки ({ $security }).
}
notification-install-complete-title = Встановлення завершено
notification-remove-complete-title = Видалення завершено
notification-update-complete-title = Програми оновлено
notification-offline-ready-title = Перезавантажте для оновлення
