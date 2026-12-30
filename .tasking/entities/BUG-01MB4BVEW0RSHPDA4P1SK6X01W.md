---
schema: 1
id: BUG-01MB4BVEW0RSHPDA4P1SK6X01W
kind: bug
title: Исправить потоковое воспроизведение музыки
priority: 50
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
result: 'Исправлены потоковая музыка и UI SFX: MusicDirector выводится через PCM с учётом sample rate/stereo и обновляется в меню/gameplay; ClearPcm отбрасывает устаревшие данные при backpressure. UI-голоса завершаются через SfxDirector::tick_with_output вместо бесконечного sustain. Для устранения резкого окраса UI SFX заменены на короткие тихие simple-тона (UiMove 330 Hz, UiConfirm 440 Hz, UiCancel 220 Hz, velocity <= 0.12, duration <= 4 ticks), distortion на SFX-шине отключён. Анализ waveform/спектрограммы подтвердил короткий импульс без шумового хвоста: UI peak 0.00571 против 0.07175 у музыки, RMS 0.00074 против 0.02124. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (238 Nomatod, 104 syringa-p, 4 doctest); --audio-smoke; --window-smoke. Коммиты 12e80c3, c1a9347, 19aa38d, ab62871 и 0422ab7; release пересобран.'
created_at: 2026-12-30T20:56:47.2328774Z
updated_at: 2026-12-30T21:57:50.6983114Z
completed_at: 2026-12-30T20:57:00.341894Z
reopened_at: null
deleted_at: null
---

Пользователь сообщил быстрое ритмичное жужжание вместо музыки и несоблюдение временных характеристик. Подтверждено: GameFeedback::render_audio использовался только offline, native AudioOutput получал лишь SFX, поэтому MusicDirector не попадал на устройство. Требуется потоковая передача музыки с sample-accurate таймингом и проверками.
