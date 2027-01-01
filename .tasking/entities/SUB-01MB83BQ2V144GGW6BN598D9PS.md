---
schema: 1
id: SUB-01MB83BQ2V144GGW6BN598D9PS
kind: subtask
title: Исправить стерео FM mix_into_interleaved и доказать отсутствие alloc/dealloc
priority: 40
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
depends_on:
    - SUB-01MB83BQ2V144GGW6BN508X282
created_at: 2027-01-01T07:45:20.4759055Z
updated_at: 2027-01-01T07:45:20.4759055Z
completed_at: null
reopened_at: null
deleted_at: null
---

Часть исходной SUB-01MB73ENJC87KTY2SR6Y203CTZ. Добавить FmSynth::mix_into_interleaved(&mut self, output: &mut [f32], channels: usize) без аллокаций: один next_sample на голос/кадр, существующие pan gains, += в L/R для stereo, mono для channels=1, безопасно для channels=4 и нечётной длины; prune/telemetry как в существующем рендере. В AudioOutput callback заменить synth/sfx_synth mix_into на новый метод с channels. CPU-only FFT тесты FmPatch::simple 440 Hz: пик L/R 440±3 Hz при stereo и 440±3 Hz mono, не 880; предзаполненный 220 Hz mixer-сигнал сохраняется и суммируется. Создать crates/syringa-p/tests/audio_callback_no_dealloc.rs ровно с одним #[test] и global_allocator System wrapper, прогрев затем обнуление и серия drain_commands со всеми типами включая StartFmPatch + синтез + effects на предвыделенных буферах: 0 alloc и 0 dealloc; push команд до обнуления. Сохранить сигнатуры drain_pcm/drain_commands по аргументам и существующие coverage/stutter_sim тесты. Проверки: cargo fmt --all -- --check; cargo test -p syringa-p; cargo test --workspace. В результате указать FFT Hz, alloc/dealloc, API и файлы.

<!-- tasking-decompose:fingerprint=c0ae01e3c9e0412afe03e091f0345ed1bb1846193f524758a8586b732c2ca9cb:index=2 -->
