---
schema: 1
id: SUB-01MB480ZXZG7VJA3W0NM3T2XXV
kind: subtask
title: Подключить FM-аудио к реальным событиям приложения
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
depends_on:
    - SUB-01MB480ZXZG7VJA3W0NJB4X4NF
created_at: 2026-12-30T19:49:54.2392819Z
updated_at: 2026-12-30T19:49:54.2392819Z
completed_at: null
reopened_at: null
deleted_at: null
---

Интегрировать GameFeedback/MusicDirector/SfxDirector и AudioOutput с MenuEvent/VerticalSliceEvent: menu/level/boss/evacuation cues, выстрелы/спецмеханики, громкость/mute/effects, pause/resume. Использовать только генератор FM без записанных файлов и не допускать влияния аудио на fixed-tick результат. Критерий: реальные события производят конечные ненулевые сэмплы, отсутствие аудиоустройства не мешает играть, device/offline smoke и стандартные проверки проходят; результат закоммичен.

<!-- tasking-decompose:fingerprint=9166e705e1f7e51cf1da2e009eaa0cc4ca61e22bacdb3b109f5f8257c8837897:index=1 -->
