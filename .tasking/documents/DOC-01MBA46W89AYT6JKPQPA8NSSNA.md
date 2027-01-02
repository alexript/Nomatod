---
schema: 1
id: DOC-01MBA46W89AYT6JKPQPA8NSSNA
title: Neurocast — статус приёмки экранов
entity_id: STO-01MB8NSZMND9GGVWFTS817F1KP
created_at: 2027-01-02T02:38:39.3698763Z
updated_at: 2027-01-02T04:44:58.5417051Z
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
| Equipment активного оператора | **Проверено** | `.../00004-equipment.png` в обоих размерах и `--arsenal-smoke` in-level сценарий; активный оператор меняет оружие, остальные заблокированы, reason/message читаемы |
| Арсенал бригады | **Проверено** | Тот же PNG в обоих размерах; шесть loadouts, compatibility, quality/stats columns и prompts проверены. Минимальный текст 0.20 units, пять видимых artifact rows со scroll и двухстрочными именами |
| HUD здоровья/энергии/оружия | **Проверено** | `.../00006-playing.png` в обоих размерах; tabular digits выровнены, energy value вынесено со шкалы, основные роли не менее 0.20 units |
| HUD boss/artifacts/checkpoint | **Проверено** | `--hud-smoke` на реальных моделях artifact/checkpoint/boss; bounded notices и health values проходят tessellation на двух viewport |
| HUD tutorial/quotes/prompts | **Проверено** | `.../00006-playing.png` и `--hud-smoke`; длинный tutorial переносится до четырёх строк и не блокирует movement/fire, navigation prompt остаётся в panel |
| Поражение (`Dead`) | **Проверено** | `.../00010-dead.png` в обоих размерах; death detail, attempt/operator, empty artifacts, retry/return и keyboard/gamepad retry |
| Эвакуация (`Results`) | **Проверено** | `.../00011-results.png` в обоих размерах; recovered artifacts, operator/attempt и continue/retry, длинные действия помещаются в увеличенные панели |
| Финал (`CampaignComplete`) | **Проверено** | `.../00012-playing.png` в обоих размерах; final detail, rewards area и keyboard/gamepad continue |
| Resource browser | **Проверено** | `.../editor/{1280x720,1920x1080}/09_resource_empty.png` и `10_resource_error.png`; selected/empty states, IDs, dirty/validation, file rows с явным `…` и полный path в detail |
| Save/Revert и ошибки ресурсов | **Проверено** | Те же error PNG; Last action/global Error сохраняют полный field path через wrapping. Save/Revert/Close проверены resource UI tests, CLI и headless scenario |
| Audio overlay F3/F4 | **Проверено** | `.../00008-paused.png` в обоих размерах; Effects titles/bar labels и spectrum ticks не пересекаются, numeric labels остаются внутри panels. Live/Recording делят draw path и проходят renderer tests |

Для `TSK-01MB8NVPBQAJRT2GHYA16J73MY` отклонений production layout на главном меню, паузе и настройках не найдено, поэтому размеры и навигация не менялись. В `menu_smoke` добавлена проверка переноса удлинённой русской локализации в пределах `max_width`; ожидания изменения громкости привязаны к `GameSettings::default()` и фактическим Left/Right-действиям.

Для `TSK-01MB8NVW467AERKH84RDBKEX9Y` в `campaign_screens_smoke` весь keyboard/gamepad маршрут выполняется с удлинённой русской локализацией. Проверяются width, перенос и максимальное число строк для level title, operator description, briefing summary/intel; сохранены 32-level scroll и completed-level replay.

Для `TSK-01MB8NW0EVFP25S81Z74YSDZBS` arsenal smoke использует удлинённые русские name/description на представительном ресурсе, проверяет их в list/detail widths и выполняет весь keyboard/gamepad сценарий. Тесселяция сохранена для initial/equip/compatibility/lock состояний (24 сцены на источник), без повторного GPU/CPU-прогона каждого шага scroll.

Для `SUB-01MBA7YCVHSBBT5SSH7W16Q6K3` HUD smoke использует удлинённые русские tutorial/artifact/result строки, проверяет width и число строк, реальные movement/fire, notices, boss и все result transitions.

Для `SUB-01MBA7YCVHSBBT5SSH7ZC323EG` в общем `syringa-p::audio::viz` исправлены fitted mini-plot titles, categorical bar labels и numeric tick insets. Spectrum collision test сохраняет `20kHz` и отбрасывает конфликтующий `10kHz`. Commit `62ea086`.

Для `SUB-01MBAAGWFQFK6WRT49AKCWJ6P9` добавлены явный ellipsis в общем fitted/truncated text и полноценный wrapped error text. Полный field path сохраняется, short strings не меняются; добавлены regression tests. Snapshots обновлены, resource CLI и headless acceptance прошли. Commit `f1dede3`.

Проверки: `--menu-smoke`, `--ui-smoke`, `--campaign-screens-smoke`, `--arsenal-smoke`, `--hud-smoke`, `--game-smoke`, полный `--font-acceptance-smoke` с обновлением оконных снимков, editor `--ui-snapshot`, `--resource-smoke`, `--scenario-smoke`, `cargo fmt --all -- --check`, `CARGO_BUILD_JOBS=2 cargo clippy --workspace --all-targets -- -D warnings`, `CARGO_BUILD_JOBS=2 cargo test --workspace -- --test-threads=1` — успешно.
