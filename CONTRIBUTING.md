# Разработка Simlecraft

## Быстрый старт

Понадобятся стабильный Rust с Cargo и rustfmt, системный компоновщик и компилятор C. Проверенная версия Rust — 1.101.0. На Mac подойдут Xcode Command Line Tools. На Windows используйте Rust x64 MSVC и Visual Studio Build Tools с компонентами C++ и Windows SDK.

```sh
cargo run --locked --release
```

Проект не требует Node.js для сборки. Rust встраивает HTML, CSS, JS, SVG и шрифт из `ui/` в исполняемый файл. После изменения интерфейса пересоберите приложение. Для запуска без графического окна выполните `cargo run --locked --release -- --no-browser`. Ссылка в терминале содержит временный токен управления.

## Проверки перед изменением

```sh
cargo fmt --check
cargo test --locked --release
```

Базовые тесты используют локальные сокеты. Им нужен loopback. Следующие две проверки обращаются к ретранслятору. Они работают без реального мира и без учётной записи Minecraft.

```sh
cargo test --locked --release online_invite -- --ignored
cargo build --locked --release
python3 tests/smoke.py target/release/simlecraft
```

На Windows укажите `python tests/smoke.py target/release/simlecraft.exe`. Для сквозного теста нужен Python 3.10+. Скрипт запускает один тестовый сервер и три процесса приложения, проверяет отказ с неверным токеном панели, два подключения, передачу пакетов, выход участника и отзыв доступа. Не запускайте Python с флагом оптимизации, который отключает assert.

Перед выпуском дополнительно проверьте установку и удаление на обеих системах, вход реальных клиентов одной версии из двух разных сетей, регенерацию приглашения, уход компьютера в сон и восстановление. Сравните RTT, время входа и плавность загрузки чанков при прямом маршруте и при маршруте через ретранслятор.

## Установщики

### macOS

На Mac с Xcode Command Line Tools и Python 3 выполните из корня проекта

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
bash packaging/macos.sh
cd dist
shasum -a 256 ./*.pkg
```

Сценарий собирает обе архитектуры, объединяет их через lipo, проверяет Info.plist, ставит локальную подпись ad hoc и упаковывает приложение через pkgbuild и productbuild. Параметр BundleIsRelocatable отключён, чтобы старая сборка в target не перехватила обновление. Пакет устанавливает приложение в `/Applications`. Для публичного релиза с проверенным издателем нужны сертификаты Developer ID и нотариализация.

### Windows x64

Установите NSIS 3, Python 3 и Rust MSVC x64. В PowerShell выполните

```powershell
./packaging/windows.ps1
Get-FileHash dist/*.exe -Algorithm SHA256
```

Установщик добавляет ярлык в меню «Пуск» и запись для удаления. Папка установки — `%LOCALAPPDATA%\Programs\Simlecraft`. Сертификат Authenticode в проект не входит.

### Кросс-компиляция Windows на Mac

Для сборки под x64 использованы MinGW-w64, NSIS 3 и Python 3. Из корня проекта выполните

```sh
rustup target add x86_64-pc-windows-gnu
bash packaging/windows-gnu.sh
```

Для MinGW сценарий добавляет в установщик WebView2Loader.dll из зафиксированной Cargo-зависимости webview2-com-sys. Сборка MSVC использует статическую библиотеку. Обеим версиям требуется [WebView2 Runtime](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution).

### GitHub Actions

[Workflow](.github/workflows/build.yml) запускается для push, pull request и вручную. Он собирает отдельные артефакты на macOS и Windows и добавляет SHA256SUMS. Публикация релиза не автоматизирована. При смене версии синхронизируйте Cargo.toml, Cargo.lock, интерфейс, документацию и стандартное значение VERSION в windows.nsi.

## Структура

- `src/desktop.rs` создаёт системное окно Tao, встроенную панель Wry и меню macOS.
- `src/main.rs` управляет локальной панелью и временем жизни сессии.
- `src/minecraft.rs` ищет LAN-объявления и проверяет ответ игрового порта.
- `src/tunnel.rs` устанавливает соединение, проверяет код, пересылает байты и собирает данные о маршруте.
- `packaging/` содержит сборку установщиков, иконки и генератор текстов лицензий.
- `tests/smoke.py` проверяет приложение как отдельный процесс.

В pull request укажите ОС, версию игры, ожидаемое поведение и проверки. Исключайте из отчётов приглашения, URL локальной панели и IP-адреса участников. О проблемах безопасности сообщайте [приватно](SECURITY.md).
