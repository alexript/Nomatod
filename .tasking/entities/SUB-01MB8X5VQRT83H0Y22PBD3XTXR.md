---
schema: 1
id: SUB-01MB8X5VQRT83H0Y22PBD3XTXR
kind: subtask
title: Добавить общий pointer dispatcher, hover/focus и векторный курсор редактора
priority: 30
parent: TSK-01MB8J7TRMSSW9VJJZHRS53P9G
depends_on:
    - SUB-01MB8X5VQRT83H0Y22P81REQYZ
result: 'Коммит 9e31faf Add optional pointer controls to the audio editor. Добавлены pointer::LogicalRect/PointerZone/PointerTarget/PointerEvent/PointerDispatcher: logical hit-test, hover, panel focus, click on matching release, 5 px drag threshold, DragStart/Move/End, Esc cancel, X/Y wheel. EditorApp строит зоны из существующей world-layout без переписывания панелей; подключены вкладки, Overview rows (Export, Section jump, Resource browser), Resource browser Open/Save/Revert/Close и wheel selection/scroll. Keyboard/gamepad путь не изменён; Esc drag-cancel потребляется. Hover подсвечивает tabs/rows, собственный VectorPath cursor конвертирует logical→world и рисуется через Scene; WindowConfig::cursor_visible отключает системный cursor в редакторе, native resize/viewport передаются в dispatcher. CPU tests покрывают mapping/click/drag threshold/cancel/focus/wheel/leave и реальные EditorApp tab/resource/cursor mesh без GPU. AGENTS.md обновлён. Пройдены fmt, git diff --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace -- --test-threads=1 (252 Nomatod + 6 bin, 76 editor, 196 engine, integration/doc tests) и cargo run -p syringa-audio-editor -- --window-smoke: 24 кадра, native_audio=true. git status чистый.'
created_at: 2027-01-01T15:16:31.6086042Z
updated_at: 2027-01-01T17:52:27.5127648Z
completed_at: 2027-01-01T17:52:27.5127648Z
reopened_at: null
deleted_at: null
---

Вторая часть TSK-01MB8J7TRMSSW9VJJZHRS53P9G. В syringa-audio-editor создать переиспользуемый pointer model: логические hit rects, hit-test, click, drag threshold, drag cancel Esc, wheel направления, panel focus. Добавить собственный векторный cursor/hover отрисовку. Подключить EditorApp без изменения keyboard/gamepad команд. Покрыть CPU tests pointer mapping/drag/cancel/focus; без окна/GPU. Подключить простые строки Overview Export/Resource browser и Resource browser Save/Revert/Close как первые реальные consumers, если это не требует переписывания layout. Обновить AGENTS «мышь опциональна». Проверки fmt/clippy/test editor и workspace.

<!-- tasking-decompose:fingerprint=7b96e14b8e5f511a817b268555e0ea7f812935b244a2d5b7141227010fb0892c:index=1 -->
