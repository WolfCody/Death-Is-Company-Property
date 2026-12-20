# DEATH IS COMPANY PROPERTY

**«Банка супа стоит дороже твоей жизни».**

A Rust-first tactical scavenging FPS / space horror game powered by Wolf Engine.

> Your soul belongs to the corporation. Death is a payroll event. Lost equipment becomes debt.

[Замысел игры и мир «Полставки»](docs/CONCEPT_RU.md) · [План первой смены](docs/SHIFT_001_RU.md)

**SETTINGS → STORY → РАДИО / INCOMING CALL** opens a replayable text prologue in Russian or English. The call is optional and does not change campaign state.

## Current prototype foundation
- Standalone Rust workspace; no Dungeon campaign or legacy Java HUD.
- Wolf Engine simulation: arena grid, line-of-sight, operator state, weapon magazine/reload and body-part trauma.
- First contract loop: salvage pickup, extraction and corporate debt on redeployment.
- Minimal Rust main menu: PLAY, SETTINGS, and the creator links. The radio archive and GuNTest lab remain under SETTINGS.
- GitHub Actions checks formatting, tests and Clippy, and attempts an ARM64 APK build.

## Локальная проверка

Для сборки всего проекта нужен Rust 1.90 или новее. В репозитории хранится `Cargo.lock`. Из корня проекта запусти те же проверки, что и в GitHub Actions.

```sh
rustup component add rustfmt clippy
bash tools/check.sh
```

Скрипт проверяет форматирование без изменения исходников, запускает тесты всех пакетов и Clippy. Для автоматического форматирования используй `cargo fmt --all`.

`cargo run --locked -p company-game` выводит сводку контракта в консоль. Для просмотра экранов терминала на компьютере выполни `cargo run --locked -q -p company-ui --example preview > company-terminal.ppm`. Игровой клиент запускается на Android.

## Android ARM64 APK

Нужны Java с `keytool`, Android SDK Command-line Tools с `sdkmanager` в PATH и переменная `ANDROID_HOME`, указывающая на каталог SDK. Из корня репозитория в Bash на Linux можно повторить сборку CI.

```sh
sdkmanager "platforms;android-35" "build-tools;35.0.1" "ndk;27.3.13750724"
export ANDROID_NDK_ROOT="$ANDROID_HOME/ndk/27.3.13750724"
rustup target add aarch64-linux-android
cargo install cargo-apk --version 0.10.0 --locked
cargo apk build --package company-android --target aarch64-linux-android
bash tools/check_apk.sh target/debug/apk/company-android.apk
```

Последняя команда проверяет подпись отладочного APK, архитектуру ARM64, ориентацию экрана и ресурсы иконки. Для быстрой проверки кода Android без упаковки APK достаточно установить цель Rust и выполнить `cargo check --locked -p company-android --target aarch64-linux-android`.

## Первая вылазка · 17 июля 2186 года

Нажми **PLAY**. Волк сразу появляется в шлюзе «Полдня» с Макаровым. Янтарная метка на схеме и светящийся ярлык на объекте обозначают лом. Подойди и нажми **TAKE**. Павшие охранники с доступным оружием обозначаются отдельной точкой. **TAKE** у тела подбирает WF516, оставшиеся заряды в магазине и запас. Следующие найденные винтовки пополняют резерв и груз; одно тело можно обыскать один раз. Извлечённое оружие учитывается в расчёте по 180 кредитов за экземпляр. Новый рейс начинается с выданного ПМ.

Бирюзовая метка у шлюза показывает путь к **DOCK**. При возврате с любым грузом расчёт закрывается, следующая высадка происходит в другом районе. После «Полдня» идёт грузовой трюм HOLD 06, затем ремонтный док DRYDOCK, далее цикл повторяется. Сданный лом не появляется заново; память о находках отдельных районов сохраняется. Охрана появляется заново при очередном рейсе.

**MENU** приостанавливает рейс. **CONTINUE** возвращает в него. После гибели расчёт закрывается автоматически, долг за комплект 450, тело бесплатно. **SETTINGS → LAB** открывает изолированный полигон GuNTest. **SETTINGS → STORY** сохраняет доступ к текстовому радиопрологу. Ссылки GitHub и YouTube на главном экране открываются средствами Android.

Охранники разделены на четыре роли с разной бронёй, здоровьем, скоростью преследования и точностью. При видимой цели ведут непрерывный огонь целым магазином, пока позиция и линия позволяют. Дым выстрела и пыль у точки попадания постепенно рассеиваются за долю секунды, закрываются стенами и рисуются и на GPU, и на CPU.

Закрытые рейсы, наличные, долг и уже сданные находки сохраняются в приватном каталоге приложения. Активный рейс можно приостановить до закрытия процесса; после принудительной остановки он начинается заново с последнего расчёта. Полноценная физика разгерметизации, жилой корабль и сложная сюжетная кампания ещё в разработке.

[Кампания](docs/CAMPAIGN_RU.md) · [Буксир ПТ-6](docs/POLSTAVKI_RU.md) · [Свободная вахта, идея](docs/FREE_WATCH_RU.md)

При ошибке записи расчёта игра показывает предупреждение и повторяет попытку через пять секунд, пока приложение активно. Если при запуске существующее сохранение не удалось прочитать, оно остаётся на диске. В этой сессии расчёты будут доступны только в памяти.

See [architecture](docs/ARCHITECTURE.md).

[Снабжение у шлюза, охрана и план полётов ПТ-6](docs/EVA_RU.md)
