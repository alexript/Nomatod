---
schema: 1
id: SUB-01MB3YCN7EJ42XWZ08M6HQJ18D
kind: subtask
title: Создать оболочку интерактивного приложения
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
created_at: 2026-12-30T17:01:30.7349616Z
updated_at: 2026-12-30T17:01:30.7349616Z
completed_at: null
reopened_at: null
deleted_at: null
---

Добавить production NomatodApplication, реализующий syringa_p::app::Game, и вызывать run_game при запуске без аргументов. Вынести вывод версии в --version, сохранить существующие smoke-флаги и диагностику ошибок окна/графики. Подключить базовое состояние приложения, обработку CloseRequested и выход через WindowAction без кадрового auto-exit. Критерий: обычный nomatod.exe открывает окно и продолжает работать до действия пользователя; window lifecycle, fmt, clippy и тесты проходят; результат закоммичен.
