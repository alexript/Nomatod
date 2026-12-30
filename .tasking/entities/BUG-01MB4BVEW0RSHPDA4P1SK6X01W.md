---
schema: 1
id: BUG-01MB4BVEW0RSHPDA4P1SK6X01W
kind: bug
title: Исправить потоковое воспроизведение музыки
priority: 50
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
result: 'Исправлено воспроизведение музыки полностью: AudioOutput получил lock-free PCM-очередь стерео сэмплов без аллокаций в callback. ApplicationAudio каждый fixed tick передаёт MusicDirector и SFX с учётом фактического sample rate и громкости шин. Mono из Sequencer дублируется в оба stereo-канала вместо ошибочной записи как interleaved stereo. Обновление потока перенесено в общий update, поэтому музыка играет и в меню, и в gameplay, останавливаясь только на pause. Добавлены проверки PCM/underrun, количества сэмплов за секунду, одинаковых каналов и продвижения музыки в меню. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (236 Nomatod, 103 syringa-p, 4 doctest); --audio-smoke; --window-smoke. Коммиты 12e80c3 и c1a9347; release пересобран.'
created_at: 2026-12-30T20:56:47.2328774Z
updated_at: 2026-12-30T21:11:59.3077205Z
completed_at: 2026-12-30T20:57:00.341894Z
reopened_at: null
deleted_at: null
---

Пользователь сообщил быстрое ритмичное жужжание вместо музыки и несоблюдение временных характеристик. Подтверждено: GameFeedback::render_audio использовался только offline, native AudioOutput получал лишь SFX, поэтому MusicDirector не попадал на устройство. Требуется потоковая передача музыки с sample-accurate таймингом и проверками.
