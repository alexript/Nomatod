---
schema: 1
id: BUG-01MB4BVEW0RSHPDA4P1SK6X01W
kind: bug
title: Исправить потоковое воспроизведение музыки
priority: 50
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
result: 'Исправлено воспроизведение музыки: AudioOutput получил lock-free PCM-очередь стерео сэмплов без аллокаций в callback. ApplicationAudio теперь каждый fixed tick передаёт MusicDirector и SFX на устройство с учётом фактического sample rate, громкости шин и дробного числа сэмплов на тик. Ранее на устройство поступали только короткие SFX, а MusicDirector работал лишь offline. Добавлены проверки порядка PCM/underrun и точного количества сэмплов за секунду. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (234 Nomatod, 103 syringa-p, 4 doctest); --audio-smoke; --audio-performance-smoke; --window-smoke. Коммит 12e80c3.'
created_at: 2026-12-30T20:56:47.2328774Z
updated_at: 2026-12-30T20:57:00.341894Z
completed_at: 2026-12-30T20:57:00.341894Z
reopened_at: null
deleted_at: null
---

Пользователь сообщил быстрое ритмичное жужжание вместо музыки и несоблюдение временных характеристик. Подтверждено: GameFeedback::render_audio использовался только offline, native AudioOutput получал лишь SFX, поэтому MusicDirector не попадал на устройство. Требуется потоковая передача музыки с sample-accurate таймингом и проверками.
