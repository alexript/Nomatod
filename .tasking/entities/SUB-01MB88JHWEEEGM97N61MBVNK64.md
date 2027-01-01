---
schema: 1
id: SUB-01MB88JHWEEEGM97N61MBVNK64
kind: subtask
title: Перевести ApplicationAudio на demand-driven watermark pump
priority: 40
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
result: |-
    Выполнено, коммит bf53b64 (`Drive game music streaming from PCM watermarks`). Файлы: `crates/nomatod/src/{application.rs,application_audio.rs,feedback.rs}`.

    Game native output использует `AudioOutput::new_with_options`: max_voices=16, command_capacity=1024, pcm_capacity=131072 interleaved samples (~1.365 s stereo @48 kHz), default prebuffer=7200 frames/150 ms, target=9600 frames/200 ms, preferred OS Fixed(512) с Default fallback. Sample rate/channels по-прежнему берутся из открытого output.

    Добавлены `pub fn plan_watermark_pump_frames(occupied_samples, target_fill_samples, max_pump_frames, channels) -> usize` и `pub fn ApplicationAudio::pump_audio()`. Planner выравнивает дефицит до channels, ограничивает max pump=sample_rate/20 (50 ms, 2400 mono frames @48 kHz), пропускает чанки <128 frames (если max>=128). Production pump дополнительно ограничивается `queue_vacant_samples()/channels`, использует `pcm_target_fill_samples()` и атомарный `queue_samples`, без ClearPcm/panic/log spam; ошибки доступны через `pump_queue_errors()`.

    `GameFeedback::render_music` рендерит только MusicDirector с clamp, без внутреннего SFX synth. Моно музыка умножается на music_volume и реплицируется во все каналы устройства. Большие stack arrays заменены на заранее выделенные `pump_music`, `pump_sfx`, `pump_interleaved` и overlay scratch с capacity под максимальный чанк. `step` вызывает pump; при Paused application вызывает только pump, который не рендерит, пока native output реально paused. Overlay, notes, metrics и bus/voice snapshots сохранены.

    Silent/offline сохраняет детерминированный fixed-tick render через отдельный `silent_sample_fraction`; native PCM от fixed-tick sr/60 отвязан. Обновлены `application_audio::streaming_advances_music_at_native_sample_rate` и `application::menu_audio_advances_without_gameplay`: native теперь обязан достичь как минимум 200 ms watermark (>=sample_rate/5 mono frames) и иметь 0 push errors, Silent по-прежнему обязан дать ровно sample_rate за 60 шагов. Это учитывает параллельное реальное потребление устройства вместо старого точного native равенства.

    Новые CPU tests: planner bounds/alignment/min chunk/zero max/zero channels; репликация сигнала во все каналы и безопасный нечётный хвост. Проверки: fmt OK; `cargo test -p nomatod --lib -- --test-threads=1` 247 passed; `cargo clippy -p nomatod --all-targets -- -D warnings` OK; `cargo check --workspace --all-targets` OK; `cargo test --workspace -- --test-threads=1` exit 0, 532 passed, 0 failed, 1 ignored. `git diff --check`, LF и финальный git status чистые. SFX routing и after-smoke вынесены в следующие зависимые подзадачи.
created_at: 2027-01-01T09:16:27.406859Z
updated_at: 2027-01-01T09:36:44.7582947Z
completed_at: 2027-01-01T09:36:44.7582947Z
reopened_at: null
deleted_at: null
---

Часть исходной SUB-01MB73ENJC87KTY2SR717601NG. В `crates/nomatod/src/application_audio.rs`, `feedback.rs`, `application.rs`: настроить `AudioOutput::new_with_options` для игры (max_voices=16, command_capacity=1024, PCM capacity около 1–2 с stereo с запасом, prebuffer 150–180 ms, target 200–250 ms, preferred OS buffer 512 с fallback). Добавить предвыделенные pump buffers и `pub fn plan_watermark_pump_frames(occupied_samples, target_fill_samples, max_pump_frames, channels) -> usize` с выравниванием channels и разумным min chunk; максимум pump ~50 ms. Добавить `GameFeedback::render_music` без внутреннего SFX synth. `pub fn ApplicationAudio::pump_audio` планирует от `queued`, `pcm_target_fill_samples`, `queue_vacant_samples`, рендерит только музыку, упаковывает каналы и атомарно пушит без ClearPcm; при ошибке не паниковать/не спамить. `step` использует pump; на состояниях, где gameplay step пропущен, но native stream не paused, вызывать только pump без gameplay/SFX ticks. Убрать привязку PCM к sr/60/sample_fraction. Осмысленно обновить два старых native timing asserts под опережающий watermark без ослабления до бессмысленного `>0`; сохранить overlay. Добавить unit tests planner и канальной упаковки без устройства. Проверки ограниченно ресурсоёмкие: cargo fmt; cargo test -p nomatod --lib; cargo check --workspace --all-targets. Зафиксировать выбранные параметры/API. Не реализовывать SFX-режим и after-smoke в этой части.

<!-- tasking-decompose:fingerprint=3da1ecf874d4de1e14960c059aa47513f14946eb9dad97b08357a959a59d773e:index=0 -->
