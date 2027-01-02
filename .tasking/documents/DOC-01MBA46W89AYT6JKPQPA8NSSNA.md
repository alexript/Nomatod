---
schema: 1
id: DOC-01MBA46W89AYT6JKPQPA8NSSNA
title: Neurocast — статус приёмки экранов
entity_id: STO-01MB8NSZMND9GGVWFTS817F1KP
created_at: 2027-01-02T02:38:39.3698763Z
updated_at: 2027-01-02T03:08:37.8415668Z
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
| Выбор уровня | **Проверено** | `.../00002-levelselect.png` в обоих размерах; 32-level scroll, locked/completed/replay и двухстрочные удлинённые названия проверены, высота строки увеличена до 1.2 units |
| Выбор оператора | **Проверено** | `.../00003-operatorselect.png` в обоих размерах; шесть карточек, stats/equipment/quotes и четырёхстрочные описания не пересекаются; малые роли увеличены до 0.20 units (18 px при 1080p) |
| Briefing | **Проверено** | `.../00005-briefing.png` в обоих размерах; summary/intel/unknown и prompts читаются, удлинённые summary/intel переносятся в пределы выделенных зон |

Для `TSK-01MB8NVPBQAJRT2GHYA16J73MY` отклонений production layout на главном меню, паузе и настройках не найдено, поэтому размеры и навигация не менялись. В `menu_smoke` добавлена проверка переноса удлинённой русской локализации в пределах `max_width`; ожидания изменения громкости привязаны к `GameSettings::default()` и фактическим Left/Right-действиям.

Для `TSK-01MB8NVW467AERKH84RDBKEX9Y` в `campaign_screens_smoke` весь keyboard/gamepad маршрут выполняется с удлинённой русской локализацией. Проверяются width, перенос и максимальное число строк для level title, operator description, briefing summary/intel; сохранены 32-level scroll и completed-level replay.

Проверки: `--menu-smoke`, `--ui-smoke`, `--campaign-screens-smoke` (72 vector scenes на источник ввода), полный `--font-acceptance-smoke` с обновлением оконных снимков, `cargo fmt --all -- --check`, `CARGO_BUILD_JOBS=2 cargo clippy --workspace --all-targets -- -D warnings`, `CARGO_BUILD_JOBS=2 cargo test --workspace -- --test-threads=1` — успешно.
