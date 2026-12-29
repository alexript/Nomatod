---
schema: 1
id: TSK-01MB1M16B70D2P3W7YH2M81D9W
kind: task
title: Реализовать навигацию UI без мыши
priority: 10
parent: STO-01MB1KJX2B12WNBJ4C5HTMXY6J
depends_on:
    - TSK-01MB1KRAC7C1Q18NKR7NXJF71P
    - TSK-01MB1M15WPVR7JNSYRDCS61ZYS
result: 'Добавлены nomatod::ui_navigation с MenuItem/MenuList, MenuStack и PromptModel. Фокус wrap/skip disabled, scroll visible range, replace_items сохраняет stable ID, Confirm/Cancel/Pause выдают UiEvent Activated/Back/ExitRequested, pop восстанавливает parent focus/scroll. PromptModel определяет keyboard/gamepad/optional mouse по JustPressed, отдаёт localization prompt keys и при disconnect возвращает keyboard без изменения menu focus. Добавлены английские prompt strings. Добавлены 5 unit-тестов: wrap/scroll/disabled, focus by ID, keyboard+gamepad activation, parent restore, prompts/hotplug. Пройдены fmt, Clippy -D warnings и cargo test --workspace (123 passed).'
created_at: 2026-12-29T19:22:00.4232149Z
updated_at: 2026-12-29T22:59:43.125811Z
completed_at: 2026-12-29T22:59:43.125811Z
reopened_at: null
deleted_at: null
---

Создать фокус, навигационную модель, активацию/возврат, прокрутку списков и отображение подсказок текущего устройства для клавиатуры и геймпада. Мышь остаётся необязательным дополнением. Критерий: каждый экран и настройка доступны обоими основными способами, фокус всегда виден и не теряется при смене списков/устройства.
