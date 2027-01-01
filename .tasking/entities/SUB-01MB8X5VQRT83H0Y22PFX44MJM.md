---
schema: 1
id: SUB-01MB8X5VQRT83H0Y22PFX44MJM
kind: subtask
title: Подключить Patches, SfxVoices, FX/Overview и провести оконную приёмку
priority: 30
parent: TSK-01MB8J7TRMSSW9VJJZHRS53P9G
depends_on:
    - SUB-01MB8X5VQRT83H0Y22PC2ET2S7
result: Финальная задача разбита на реализацию оставшихся mouse controls и отдельную native приёмку всех панелей. Уже завершены engine pointer input (d35d1e3), dispatcher/Overview/resources (9e31faf) и Sequencer editing (72adb10).
created_at: 2027-01-01T15:16:31.6086042Z
updated_at: 2027-01-01T18:14:47.1535824Z
completed_at: 2027-01-01T18:14:47.1535824Z
reopened_at: null
deleted_at: null
---

Финальная часть TSK-01MB8J7TRMSSW9VJJZHRS53P9G. Подключить слайдеры/матрицу/списки Patches, параметры SfxVoices, FX sliders/mute/solo/bypass, Overview timeline/wheel/zoom и оставшиеся resource controls через общий dispatcher. Проверить правые/middle/Shift где реально нужны, undo/redo, отсутствие влияния на fixed tick/audio. Прогнать CPU tests, headless scenario/snapshot, реальный Windows window smoke с hover/click/drag/wheel на всех панелях, fmt/clippy/workspace. Обновить AGENTS и tasking result полным покрытием. Не закрывать при непроверенных панелях.

<!-- tasking-decompose:fingerprint=7b96e14b8e5f511a817b268555e0ea7f812935b244a2d5b7141227010fb0892c:index=3 -->
