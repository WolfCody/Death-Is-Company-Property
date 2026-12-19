# DEATH IS COMPANY PROPERTY

**«Банка супа стоит дороже твоей жизни».**

A Rust-first tactical scavenging FPS / space horror game powered by Wolf Engine.

> Your soul belongs to the corporation. Death is a payroll event. Lost equipment becomes debt.

[Замысел игры и мир «Полставки»](docs/CONCEPT_RU.md) · [План первой смены](docs/SHIFT_001_RU.md)

**OPEN CONTRACT → РАДИО / INCOMING CALL** opens a replayable text prologue in Russian or English. The call is optional and does not change campaign state.

## Current prototype foundation
- Standalone Rust workspace; no Dungeon campaign or legacy Java HUD.
- Wolf Engine simulation: arena grid, line-of-sight, operator state, weapon magazine/reload and body-part trauma.
- First contract loop: salvage pickup, extraction and corporate debt on redeployment.
- Original Rust corporate terminal: contract briefing and a suit check on Android.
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

**OPEN CONTRACT → SUIT CHECK → DEPLOY 001**. На схеме белая точка обозначает Волка, короткая отметка перед ней показывает направление взгляда. Иди прямо до первой янтарной точки и нажми **TAKE**. Вернись к бирюзовому шлюзу и нажми **DOCK**. Можно уйти с пустым мешком. Замок в восточной кладовой, путь через проём в переборке.

**MENU** приостанавливает рейс. **RESUME 001** возвращает в него. После гибели нажми **BILL** или **MENU** для расчёта. За тело удержат 0, за утраченный комплект 450. Выручка идёт сначала в погашение долга. **GUNTEST / LAB** остаётся отдельной тренировкой.

«Полдень» имеет собственный план отсеков, стены, аварийные светильники и пять собираемых 3D-предметов. Стартовый комплект — пистолет Макарова (8 в магазине и 24 запасных игровых патрона). WF516 доступна только на полигоне; враги сохраняют прежний ИИ и оружие. После гибели возвращаемся к чеку автоматически.

Закрытые рейсы, наличные, долг и уже сданные находки сохраняются в приватном каталоге приложения. Активный рейс можно приостановить в меню до закрытия процесса; при принудительной остановке приложения он начнётся заново с последнего расчёта. После сдачи всех пяти деталей запасы станции исчерпаны.

[Кампания](docs/CAMPAIGN_RU.md) · [Буксир ПТ-6](docs/POLSTAVKI_RU.md) · [Свободная вахта, идея](docs/FREE_WATCH_RU.md)

Preview the actual Rust UI on a host with `cargo run -q -p company-ui --example preview > company-terminal.ppm`.

See [architecture](docs/ARCHITECTURE.md).
