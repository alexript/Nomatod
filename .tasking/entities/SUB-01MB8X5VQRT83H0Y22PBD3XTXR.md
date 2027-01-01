---
schema: 1
id: SUB-01MB8X5VQRT83H0Y22PBD3XTXR
kind: subtask
title: Добавить общий pointer dispatcher, hover/focus и векторный курсор редактора
priority: 30
parent: TSK-01MB8J7TRMSSW9VJJZHRS53P9G
depends_on:
    - SUB-01MB8X5VQRT83H0Y22P81REQYZ
created_at: 2027-01-01T15:16:31.6086042Z
updated_at: 2027-01-01T15:16:31.6086042Z
completed_at: null
reopened_at: null
deleted_at: null
---

Вторая часть TSK-01MB8J7TRMSSW9VJJZHRS53P9G. В syringa-audio-editor создать переиспользуемый pointer model: логические hit rects, hit-test, click, drag threshold, drag cancel Esc, wheel направления, panel focus. Добавить собственный векторный cursor/hover отрисовку. Подключить EditorApp без изменения keyboard/gamepad команд. Покрыть CPU tests pointer mapping/drag/cancel/focus; без окна/GPU. Подключить простые строки Overview Export/Resource browser и Resource browser Save/Revert/Close как первые реальные consumers, если это не требует переписывания layout. Обновить AGENTS «мышь опциональна». Проверки fmt/clippy/test editor и workspace.

<!-- tasking-decompose:fingerprint=7b96e14b8e5f511a817b268555e0ea7f812935b244a2d5b7141227010fb0892c:index=1 -->
