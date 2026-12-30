---
schema: 1
id: BUG-01MB4BVEW0RSHPDA4P1SK6X01W
kind: bug
title: Исправить потоковое воспроизведение музыки
priority: 50
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
created_at: 2026-12-30T20:56:47.2328774Z
updated_at: 2026-12-30T20:56:47.2328774Z
completed_at: null
reopened_at: null
deleted_at: null
---

Пользователь сообщил быстрое ритмичное жужжание вместо музыки и несоблюдение временных характеристик. Подтверждено: GameFeedback::render_audio использовался только offline, native AudioOutput получал лишь SFX, поэтому MusicDirector не попадал на устройство. Требуется потоковая передача музыки с sample-accurate таймингом и проверками.
