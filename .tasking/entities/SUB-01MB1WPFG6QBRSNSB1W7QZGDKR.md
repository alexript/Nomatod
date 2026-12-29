---
schema: 1
id: SUB-01MB1WPFG6QBRSNSB1W7QZGDKR
kind: subtask
title: Добавить реальный audio smoke и контроль задержки
priority: 10
parent: TSK-01MB1KY9NCHHG38BZS0TSW0NC8
depends_on:
    - SUB-01MB1WPFG6QBRSNSB1W7GVZPSH
result: 'Добавлен --audio-smoke. Offline рендерит секунду music+SFX при блоках 64/128/256 и 512 samples, сравнивает samples (без накопления задержки), проверяет underruns, finite/clipping и максимальный переход. Реальный сценарий запускает default AudioOutput, music 220 Hz + SFX 660 Hz, меняет volume, mute/unmute, pause/resume, останавливает голоса и проверяет stream_errors=0. Проверка Windows: Offline audio max delta 0.085052; устройство Динамики (Qualcomm(R) Aqstic(TM) Audio Adapter Device), 48000 Hz, 2 channels; Audio smoke passed. Все 77 unit-тестов, Clippy и fmt прошли.'
created_at: 2026-12-29T21:53:26.5343968Z
updated_at: 2026-12-29T22:05:02.8901452Z
completed_at: 2026-12-29T22:05:02.8901452Z
reopened_at: null
deleted_at: null
---

Добавить --audio-smoke с тестовым music+SFX сигналом, volume/mute, pause/resume и offline проверкой непрерывности/отсутствия клиппинга и накопления задержки. Прогнать доступное устройство вывода без щелчков и сбоя игры.

<!-- tasking-decompose:fingerprint=c36ede2aa69c00a96fd4820a3cce34308f185f0f7fac8bed5f87223f26ca5fae:index=2 -->
