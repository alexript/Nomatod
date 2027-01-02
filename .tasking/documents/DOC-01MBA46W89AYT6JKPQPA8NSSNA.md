---
schema: 1
id: DOC-01MBA46W89AYT6JKPQPA8NSSNA
title: Neurocast — статус приёмки экранов
entity_id: STO-01MB8NSZMND9GGVWFTS817F1KP
created_at: 2027-01-02T02:38:39.3698763Z
updated_at: 2027-01-02T02:38:39.3698763Z
deleted_at: null
---

# Neurocast: статус приёмки экранов

Дополняет реестр `DOC-01MB9ZS7V65DZP86RCPGRM5ZTB`. Статус «проверено» ставится только после чтения реальных оконных PNG в обоих размерах и прохождения сценариев ввода.

## Проверено

| Экран | Статус | Доказательства |
|---|---|---|
| Главное меню | **Проверено** | `target/visual-diagnostics/font-screens/{1280x720,1920x1080}/00001-mainmenu.png`; заголовок, enabled/disabled пункты, focus и две колонки prompts читаются без clipping/overlap |
| Пауза | **Проверено** | `.../00007-paused.png` в обоих размерах; длинный `Return to operator selection`, иерархия и safe area в норме |
| Настройки и rebind | **Проверено** | `.../00009-paused.png` в обоих размерах; labels, tabular percentages, enabled state и keyboard/gamepad bindings разделены и читаемы |

Для `TSK-01MB8NVPBQAJRT2GHYA16J73MY` отклонений production layout на этих трёх экранах не найдено, поэтому размеры и навигация не менялись. В `menu_smoke` добавлена проверка переноса удлинённой русской локализации в пределах `max_width`; ожидания изменения громкости привязаны к `GameSettings::default()` и фактическим Left/Right-действиям.

Проверки: `--menu-smoke` (keyboard/gamepad, settings/save/rebind, pause, 100 tessellated scenes), `--ui-smoke`, полный `--font-acceptance-smoke` с обновлением оконных снимков, `cargo fmt --all -- --check`, `CARGO_BUILD_JOBS=2 cargo clippy --workspace --all-targets -- -D warnings`, `CARGO_BUILD_JOBS=2 cargo test --workspace -- --test-threads=1` — успешно.
