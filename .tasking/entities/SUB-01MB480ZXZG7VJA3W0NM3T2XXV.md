---
schema: 1
id: SUB-01MB480ZXZG7VJA3W0NM3T2XXV
kind: subtask
title: Подключить FM-аудио к реальным событиям приложения
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
depends_on:
    - SUB-01MB480ZXZG7VJA3W0NJB4X4NF
result: 'Добавлен ApplicationAudio с GameFeedback/MusicDirector/SfxDirector и native AudioOutput. Menu/level/boss/evacuation cues, MenuEvent и VerticalSliceEvent подключены; SFX воспроизводятся как FM patches через lock-free очередь, настройки громкости/effect sends применяются только при изменении. Pause/resume управляет native stream, отсутствие устройства переводит приложение в беззвучный fallback без влияния на gameplay. Offline-тест подтверждает конечные ненулевые сэмплы, Evacuation cue и отсутствие stream errors. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (233 Nomatod, 103 syringa-p, 4 doctest); --audio-smoke (native device 48 kHz); --audio-performance-smoke; --feedback-smoke; --save-smoke; --window-smoke. Коммит b8913ab.'
created_at: 2026-12-30T19:49:54.2392819Z
updated_at: 2026-12-30T20:21:57.6416518Z
completed_at: 2026-12-30T20:21:57.6416518Z
reopened_at: null
deleted_at: null
---

Интегрировать GameFeedback/MusicDirector/SfxDirector и AudioOutput с MenuEvent/VerticalSliceEvent: menu/level/boss/evacuation cues, выстрелы/спецмеханики, громкость/mute/effects, pause/resume. Использовать только генератор FM без записанных файлов и не допускать влияния аудио на fixed-tick результат. Критерий: реальные события производят конечные ненулевые сэмплы, отсутствие аудиоустройства не мешает играть, device/offline smoke и стандартные проверки проходят; результат закоммичен.

<!-- tasking-decompose:fingerprint=9166e705e1f7e51cf1da2e009eaa0cc4ca61e22bacdb3b109f5f8257c8837897:index=1 -->
