---
schema: 1
id: SUB-01MB83BQ2V144GGW6BN8VNEHX6
kind: subtask
title: Провести полный регрессион аудиоядра и нативный audio-smoke
priority: 40
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
depends_on:
    - SUB-01MB83BQ2V144GGW6BN598D9PS
result: |-
    Приёмка аудиоядра завершена. Коммиты: 5bb8211 (atomic queue/options), 8bb2b3a (prebuffer/recovery/metrics), 0f4b5d4 (stereo FM/alloc-dealloc), 3b01113 (AGENTS.md contract). Финальный коммит `3b01113` обновляет `AGENTS.md`; рабочее дерево чистое.

    Совокупный список файлов: `crates/syringa-p/src/audio/{mod.rs,output.rs,pcm_stream.rs,synth.rs,stutter_sim.rs,coverage.rs}`, `crates/syringa-p/tests/{audio_callback_no_dealloc.rs,audio_callback_telemetry_allocations.rs}`, `crates/nomatod/src/audio_stutter_smoke.rs`, `AGENTS.md`.

    Итоговый API/единицы: `AudioStreamOptions { max_voices, command_capacity, pcm_capacity_samples, prebuffer_frames, target_fill_frames, preferred_os_buffer_frames }`; defaults 8, 64, 65536 interleaved samples, 7200 frames (150 ms @48k), 9600 frames (200 ms @48k), Some(512). `AudioOutput::new_with_options(options, telemetry)`; sample methods `queue_vacant_samples`, `pcm_prebuffer_target_samples` (14400 stereo samples/150 ms по умолчанию), `pcm_target_fill_samples` (19200/200 ms), `clear_pcm_queue`. `AudioStreamInfo` содержит requested/selected `buffer_size_frames` (0 = Default). `PcmStreamControl` и `PcmFade` в `audio::pcm_stream`; `drain_pcm -> usize`; `FmSynth::mix_into_interleaved(&mut [f32], channels)`; `CallbackBlockStats.pcm_rebuffer_count`; честные last block/budget и отдельные PCM underrun/CPU overrun.

    Критерии подтверждены: атомарный queue без ClearPcm при переполнении; Buffering не читает PCM; реальный underrun переходит в rebuffer без потери/повтора; PCM добавляется к music; pause/resume сохраняет кольцо; inline FmPatch; OS Fixed(512) с fallback Default. CPU-модель 10 s с stops 30–120 ms: 0 underrun/rebuffer/QueueFull и sample-exact порядок. Stop 450 ms: 1 rebuffer, 960 missing samples (10 ms stereo), 0 ClearPcm/QueueFull/повторов. Fade 5 ms in/3 ms out. FFT mono/L/R = 439.453125 Hz вместо 880. Callback после warmup: 0 alloc и 0 dealloc.

    `tick_live` редактора совместим: его target 50% = 32768 samples при default ring > resume threshold 14400; push ограничен свободным местом, регрессии не обнаружены, код менять не потребовалось. Старые coverage/stutter_sim сохранены как диагностика «до» и проходят.

    Финальные проверки на текущем дереве: `cargo fmt --all -- --check` exit 0; `cargo clippy --workspace --all-targets -- -D warnings` exit 0; `cargo test --workspace -- --test-threads=1` exit 0, 530 passed, 0 failed, 1 ignored (штатный nested resource_e2e). Нативный `cargo run -p nomatod --release -- --audio-smoke` exit 0: Qualcomm Aqstic, 48000 Hz, 2 channels; offline max delta 0.085052; music+SFX, volume/mute, pause/resume, stream_errors=0. LF и `git diff --check` OK; `.tasking`/временные файлы в коммиты не включались.
created_at: 2027-01-01T07:45:20.4759055Z
updated_at: 2027-01-01T09:15:39.1837622Z
completed_at: 2027-01-01T09:15:39.1837622Z
reopened_at: null
deleted_at: null
---

Финальная приёмка исходной SUB-01MB73ENJC87KTY2SR6Y203CTZ после предыдущих частей. Проверить tick_live редактора и совместимость его ~50% fill pacing с prebuffer threshold; исправить только при реальной регрессии. Прогнать cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace; cargo run -p nomatod --release -- --audio-smoke. Проверить LF во всех изменённых .rs и git status без временных файлов/.tasking/.lock. Убедиться, что выполнены все критерии исходной задачи: atomic queue, prebuffer/rebuffer, no PCM overwrite, stereo pitch, honest metrics, options/fallback, 0 alloc/dealloc, coverage/stutter_sim/editor/game tests. Зафиксировать в result полный список файлов, публичные API/единицы samples vs frames, дефолты и пороги, числа underrun/FFT/alloc, passed counts и audio-smoke. Не закрывать при любой невыполненной проверке.

<!-- tasking-decompose:fingerprint=c0ae01e3c9e0412afe03e091f0345ed1bb1846193f524758a8586b732c2ca9cb:index=3 -->
