---
schema: 1
id: BUG-01MB4BVEW0RSHPDA4P1SK6X01W
kind: bug
title: Исправить потоковое воспроизведение музыки
priority: 50
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
result: 'Исправлены потоковая музыка и UI SFX: MusicDirector выводится через PCM с учётом sample rate и stereo, обновляется и в меню, и в gameplay; ClearPcm отбрасывает устаревшие данные при backpressure. UI SFX переведены на SfxDirector::trigger_with_output/tick_with_output и завершаются по длительности вместо бесконечного sustain, поэтому фоновый гул устранён. Максимальная влажность delay/reverb/distortion ограничена 25% effect intensity для уменьшения дребезга. Добавлены тесты истечения UI-голосов, PCM, количества сэмплов и продвижения музыки в меню. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (237 Nomatod, 104 syringa-p, 4 doctest); --audio-smoke; --window-smoke. Release прошёл 30 циклов меню без EarlyExit и без ошибок stderr. Коммиты 12e80c3, c1a9347, 19aa38d и ab62871; release пересобран.'
created_at: 2026-12-30T20:56:47.2328774Z
updated_at: 2026-12-30T21:45:16.6052859Z
completed_at: 2026-12-30T20:57:00.341894Z
reopened_at: null
deleted_at: null
---

Пользователь сообщил быстрое ритмичное жужжание вместо музыки и несоблюдение временных характеристик. Подтверждено: GameFeedback::render_audio использовался только offline, native AudioOutput получал лишь SFX, поэтому MusicDirector не попадал на устройство. Требуется потоковая передача музыки с sample-accurate таймингом и проверками.
