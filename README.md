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

## Host build
```sh
cargo fmt --all -- --check
cargo test --workspace --all-targets
cargo run -p company-game
```

## Android ARM64 APK
```sh
rustup target add aarch64-linux-android
cargo install cargo-apk
cargo apk build --package company-android --target aarch64-linux-android
```

## Первая вылазка · 17 июля 2186 года

Нажми **PLAY**. Волк сразу появляется в шлюзе «Полдня» с Макаровым. Янтарная метка на схеме и светящийся ярлык на объекте обозначают лом. Подойди и нажми **TAKE**. Павшие охранники с доступным оружием обозначаются отдельной точкой. **TAKE** у тела подбирает WF516, оставшиеся заряды в магазине и запас. Следующие найденные винтовки пополняют резерв и груз; одно тело можно обыскать один раз. Извлечённое оружие учитывается в расчёте по 180 кредитов за экземпляр. Новый рейс начинается с выданного ПМ.

Бирюзовая метка у шлюза показывает путь к **DOCK**. При возврате с любым грузом расчёт закрывается, следующая высадка происходит в другом районе. После «Полдня» идёт грузовой трюм HOLD 06, затем ремонтный док DRYDOCK, далее цикл повторяется. Сданный лом не появляется заново; память о находках отдельных районов сохраняется. Охрана появляется заново при очередном рейсе.

**MENU** приостанавливает рейс. **CONTINUE** возвращает в него. После гибели расчёт закрывается автоматически, долг за комплект 450, тело бесплатно. **SETTINGS → LAB** открывает изолированный полигон GuNTest. **SETTINGS → STORY** сохраняет доступ к текстовому радиопрологу. Ссылки GitHub и YouTube на главном экране открываются средствами Android.

Охранники разделены на четыре роли с разной бронёй, здоровьем, скоростью преследования и точностью. При видимой цели ведут непрерывный огонь целым магазином, пока позиция и линия позволяют. Дым выстрела и пыль у точки попадания постепенно рассеиваются за долю секунды, закрываются стенами и рисуются и на GPU, и на CPU.

Закрытые рейсы, наличные, долг и уже сданные находки сохраняются в приватном каталоге приложения. Активный рейс можно приостановить до закрытия процесса; после принудительной остановки он начинается заново с последнего расчёта. Полноценная физика разгерметизации, жилой корабль и сложная сюжетная кампания ещё в разработке.

[Кампания](docs/CAMPAIGN_RU.md) · [Буксир ПТ-6](docs/POLSTAVKI_RU.md) · [Свободная вахта, идея](docs/FREE_WATCH_RU.md)

Preview the actual Rust UI on a host with `cargo run -q -p company-ui --example preview > company-terminal.ppm`.

See [architecture](docs/ARCHITECTURE.md).

[Снабжение у шлюза, охрана и план полётов ПТ-6](docs/EVA_RU.md)
