---
schema: 1
id: SUB-01MB1RXCXRS7KW4EHCZJ4N7H99
kind: subtask
title: Интегрировать ввод в игровой цикл и smoke
priority: 10
parent: TSK-01MB1KRAC7C1Q18NKR7NXJF71P
depends_on:
    - SUB-01MB1RXCXRS7KW4EHCZHKXXQNR
result: 'WindowApplication теперь владеет Input, обрабатывает winit KeyboardInput/MouseInput, опрашивает gilrs перед redraw и отпускает клавиатуру/мышь при focus loss/suspend. Game::update получает InputSnapshot на каждый fixed tick; отдельный snapshot на тик сохраняет JustPressed один раз, paused кадры очищают stale transitions. Добавлен --input-smoke: реальные Input/ControlSettings проходят MainMenu -> OperatorSelect -> Playing -> Paused -> Playing -> Results -> CampaignComplete -> MainMenu клавиатурой и геймпадом без мыши, меняют оператора, отключают/переподключают геймпад и выполняют save/load JSON с новой привязкой Fire=F. Проверка: Input smoke passed: keyboard and gamepad full cycle, hot-plug, saved settings. Также пройдены 20 unit-тестов, Clippy, fmt, window smoke, game smoke и обычный запуск.'
created_at: 2026-12-29T20:47:18.9689758Z
updated_at: 2026-12-29T21:02:14.4979449Z
completed_at: 2026-12-29T21:02:14.4979449Z
reopened_at: null
deleted_at: null
---

Передавать InputSnapshot в Game::update, сохранять ввод при hot-plug и добавить сквозной smoke последовательности меню/выбора/уровня/паузы/результата с клавиатурными и геймпадными событиями без мыши. Проверить сохранение настроек реальным запуском.

<!-- tasking-decompose:fingerprint=b89a61ccd1ac9ceb611c2fb71da4d41287e27568496856ef262bc98cf053bcea:index=2 -->
