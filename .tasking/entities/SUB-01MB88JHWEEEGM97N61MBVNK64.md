---
schema: 1
id: SUB-01MB88JHWEEEGM97N61MBVNK64
kind: subtask
title: Перевести ApplicationAudio на demand-driven watermark pump
priority: 40
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
created_at: 2027-01-01T09:16:27.406859Z
updated_at: 2027-01-01T09:16:27.406859Z
completed_at: null
reopened_at: null
deleted_at: null
---

Часть исходной SUB-01MB73ENJC87KTY2SR717601NG. В `crates/nomatod/src/application_audio.rs`, `feedback.rs`, `application.rs`: настроить `AudioOutput::new_with_options` для игры (max_voices=16, command_capacity=1024, PCM capacity около 1–2 с stereo с запасом, prebuffer 150–180 ms, target 200–250 ms, preferred OS buffer 512 с fallback). Добавить предвыделенные pump buffers и `pub fn plan_watermark_pump_frames(occupied_samples, target_fill_samples, max_pump_frames, channels) -> usize` с выравниванием channels и разумным min chunk; максимум pump ~50 ms. Добавить `GameFeedback::render_music` без внутреннего SFX synth. `pub fn ApplicationAudio::pump_audio` планирует от `queued`, `pcm_target_fill_samples`, `queue_vacant_samples`, рендерит только музыку, упаковывает каналы и атомарно пушит без ClearPcm; при ошибке не паниковать/не спамить. `step` использует pump; на состояниях, где gameplay step пропущен, но native stream не paused, вызывать только pump без gameplay/SFX ticks. Убрать привязку PCM к sr/60/sample_fraction. Осмысленно обновить два старых native timing asserts под опережающий watermark без ослабления до бессмысленного `>0`; сохранить overlay. Добавить unit tests planner и канальной упаковки без устройства. Проверки ограниченно ресурсоёмкие: cargo fmt; cargo test -p nomatod --lib; cargo check --workspace --all-targets. Зафиксировать выбранные параметры/API. Не реализовывать SFX-режим и after-smoke в этой части.

<!-- tasking-decompose:fingerprint=3da1ecf874d4de1e14960c059aa47513f14946eb9dad97b08357a959a59d773e:index=0 -->
