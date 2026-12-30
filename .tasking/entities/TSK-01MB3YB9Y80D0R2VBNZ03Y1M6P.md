---
schema: 1
id: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
kind: task
title: Подключить интерактивный режим на run_game
priority: 40
parent: STO-01MB3YAZ7PSZ9SE6HQ270P90QN
created_at: 2026-12-30T17:00:46.4085269Z
updated_at: 2026-12-30T20:57:00.341894Z
completed_at: 2026-12-30T20:57:00.341894Z
reopened_at: 2026-12-30T20:56:47.2455863Z
deleted_at: null
---

Заменить заглушку запуска без аргументов на полноценное приложение Nomatod через syringa_p::app::run_game. Использовать существующие campaign screens, runtime уровней, vector rendering, input, FM audio и saves без дублирования игровых правил. Критерий: пользователь запускает обычный nomatod.exe, выбирает оператора и уровень клавиатурой или геймпадом, играет без scripted input и автоматического выхода, может умереть/повторить, эвакуироваться, продолжить кампанию и выйти через меню; существующие smoke-флаги продолжают работать.
