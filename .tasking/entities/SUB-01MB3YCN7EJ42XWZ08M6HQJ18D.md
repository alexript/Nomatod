---
schema: 1
id: SUB-01MB3YCN7EJ42XWZ08M6HQJ18D
kind: subtask
title: Создать оболочку интерактивного приложения
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
result: 'Добавлен production NomatodApplication на syringa_p::app::Game с инициализацией MenuController/CampaignScreens, пяти уровней, шести операторов, инвентаря, настроек, локализации и векторного UI. Запуск без аргументов вызывает run_game; --version сохраняет прежний вывод версии; smoke-флаги сохранены. CloseRequested завершает приложение, обновления и FramePresented не вызывают auto-exit. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (211 Nomatod, 102 syringa-p, 4 doctest); --window-smoke; обычный nomatod.exe оставался активным 5 секунд и завершился кодом 0 после CloseMainWindow. Коммит 9584ad4.'
created_at: 2026-12-30T17:01:30.7349616Z
updated_at: 2026-12-30T17:18:47.6597945Z
completed_at: 2026-12-30T17:18:47.6597945Z
reopened_at: null
deleted_at: null
---

Добавить production NomatodApplication, реализующий syringa_p::app::Game, и вызывать run_game при запуске без аргументов. Вынести вывод версии в --version, сохранить существующие smoke-флаги и диагностику ошибок окна/графики. Подключить базовое состояние приложения, обработку CloseRequested и выход через WindowAction без кадрового auto-exit. Критерий: обычный nomatod.exe открывает окно и продолжает работать до действия пользователя; window lifecycle, fmt, clippy и тесты проходят; результат закоммичен.
