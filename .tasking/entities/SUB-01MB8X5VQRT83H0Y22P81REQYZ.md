---
schema: 1
id: SUB-01MB8X5VQRT83H0Y22P81REQYZ
kind: subtask
title: Добавить cursor position, wheel и entered/left в syringa-p input
priority: 30
parent: TSK-01MB8J7TRMSSW9VJJZHRS53P9G
result: Коммит d35d1e3 Add cursor and wheel input snapshots. В syringa-p добавлены cursor_position/cursor_inside/wheel_delta и key_is_down, synthetic setters, scale-factor conversion, line/pixel wheel deltas, Shift+wheel horizontal mapping, per-snapshot reset и winit CursorMoved/CursorEntered/CursorLeft/MouseWheel. CPU-тест покрывает координаты, wheel, reset и клавиши. Пройдены cargo fmt, clippy syringa-p -D warnings, cargo test -p syringa-p и полный cargo test --workspace -- --test-threads=1 (539 passed, 0 failed). git diff --check чистый.
created_at: 2027-01-01T15:16:31.6086042Z
updated_at: 2027-01-01T15:40:16.0614592Z
completed_at: 2027-01-01T15:40:16.0614592Z
reopened_at: null
deleted_at: null
---

Первая часть TSK-01MB8J7TRMSSW9VJJZHRS53P9G. В `crates/syringa-p/src/input.rs` и `app.rs` добавить pointer position в логических window coordinates, entered/left и vertical/horizontal wheel delta с line/pixel/high-precision handling. Согласовать с Input/InputSnapshot: snapshot-чтение без аллокаций, reset wheel после snapshot, отсутствие изменений для keyboard/gamepad-only игр. Обработать winit CursorMoved/CursorEntered/CursorLeft/MouseWheel и resize/scale-factor безопасно. Добавить CPU unit tests для событий, wheel accumulation/reset, enter/left и отсутствия влияния на существующие кнопки. Не менять editor UI в этой части. Проверки: fmt, clippy -p syringa-p --all-targets -D warnings, cargo test -p syringa-p. Коммит и result с точными API.

<!-- tasking-decompose:fingerprint=7b96e14b8e5f511a817b268555e0ea7f812935b244a2d5b7141227010fb0892c:index=0 -->
