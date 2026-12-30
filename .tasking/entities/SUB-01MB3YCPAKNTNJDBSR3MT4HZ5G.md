---
schema: 1
id: SUB-01MB3YCPAKNTNJDBSR3MT4HZ5G
kind: subtask
title: Интегрировать FM-аудио и сохранения в приложение
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
depends_on:
    - SUB-01MB45S7H22XM66J8CK4GWHNZV
result: Сохранение прогресса и FM-аудио разделены на две независимые интеграции с последующей финальной проверкой.
created_at: 2026-12-30T17:01:31.8591115Z
updated_at: 2026-12-30T19:49:55.9902198Z
completed_at: 2026-12-30T19:49:55.9902198Z
reopened_at: null
deleted_at: null
---

Подключить GameFeedback/MusicDirector/SfxDirector к реальным событиям приложения и AudioOutput, включая menu/level/boss/evacuation cues, громкость/mute/effects и pause/resume. Подключить загрузку и атомарное сохранение прогресса, экипировки и настроек в существующем platform save root с обработкой повреждённых файлов. Критерий: реальные события дают звук без записанных файлов, перезапуск восстанавливает прогресс и настройки, отсутствие аудиоустройства не мешает играть; device/offline/save smoke и стандартные проверки проходят; результат закоммичен.
