---
schema: 1
id: BUG-01MB4BVEW0RSHPDA4P1SK6X01W
kind: bug
title: Исправить потоковое воспроизведение музыки
priority: 50
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
result: 'Исправлено воспроизведение музыки и backpressure: AudioOutput получил lock-free PCM-очередь и ClearPcm, который при переполнении отбрасывает устаревшие сэмплы на стороне audio callback и сохраняет текущий темп без очереди ошибок. Pause также очищает старый PCM перед resume. ApplicationAudio передаёт MusicDirector/SFX с учётом sample rate и громкости, mono дублируется в оба канала, музыка обновляется и в меню, и в gameplay. Добавлены проверки PCM/underrun, сброса устаревших данных, количества сэмплов и продвижения музыки в меню. Полные проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (236 Nomatod, 104 syringa-p, 4 doctest); --audio-smoke; --window-smoke. Длительная release-навигация по меню завершилась без Music streaming failed в консоли. Коммиты 12e80c3, c1a9347 и 19aa38d; release пересобран.'
created_at: 2026-12-30T20:56:47.2328774Z
updated_at: 2026-12-30T21:31:05.7858287Z
completed_at: 2026-12-30T20:57:00.341894Z
reopened_at: null
deleted_at: null
---

Пользователь сообщил быстрое ритмичное жужжание вместо музыки и несоблюдение временных характеристик. Подтверждено: GameFeedback::render_audio использовался только offline, native AudioOutput получал лишь SFX, поэтому MusicDirector не попадал на устройство. Требуется потоковая передача музыки с sample-accurate таймингом и проверками.
