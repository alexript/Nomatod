---
schema: 1
id: TSK-01MB1KNCWMF262RQNHW0M2S52M
kind: task
title: Реализовать окно и цикл платформенных событий
priority: 10
parent: STO-01MB1KJVAZ0WN1Y7VE2JDYVYDS
depends_on:
    - TSK-01MB1KNC7HJCG50N1338P307W8
    - TSK-01MB1KNCD0V4R75BZW6XQCXEGD
result: В syringa-p добавлен публичный модуль app на winit 0.30 с WindowConfig/WindowSize/WindowState, PlatformEvent, WindowAction, WindowError и run_window. Реализованы создание окна при resumed, единоразовый Created, CloseRequested с выходом, FocusChanged, Resized, Suspended/Resumed и RedrawRequested; состояние окна сохраняется в одном WindowState. В nomatod добавлен --window-smoke, открывающий настоящее окно и завершающий цикл после третьего redraw. Зависимость winit настроена без default features, с rwh_06/wayland/x11. Пройдены cargo fmt, Clippy -D warnings, cargo test --workspace, обычный запуск и реальный cargo run -p nomatod -- --window-smoke на Windows (Window smoke passed).
created_at: 2026-12-29T19:15:33.9083718Z
updated_at: 2026-12-29T20:01:50.7124363Z
completed_at: 2026-12-29T20:01:50.7124363Z
reopened_at: null
deleted_at: null
---

В syringa-p реализовать создание окна, обработку закрытия, фокуса, изменения размера и приостановки/возобновления на Windows, Linux и macOS. Критерий: приложение корректно запускается, закрывается и реагирует на события окна без зависаний и потери состояния.
