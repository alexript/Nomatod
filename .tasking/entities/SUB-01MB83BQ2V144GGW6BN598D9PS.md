---
schema: 1
id: SUB-01MB83BQ2V144GGW6BN598D9PS
kind: subtask
title: Исправить стерео FM mix_into_interleaved и доказать отсутствие alloc/dealloc
priority: 40
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
depends_on:
    - SUB-01MB83BQ2V144GGW6BN508X282
result: |-
    Выполнено, коммит 0f4b5d4 (`Fix interleaved FM mixing and verify callback allocations`).

    Файлы: `crates/syringa-p/src/audio/{synth.rs,output.rs}`, `crates/syringa-p/tests/audio_callback_telemetry_allocations.rs`, новый `crates/syringa-p/tests/audio_callback_no_dealloc.rs`.

    Реализация:
    - Новый `pub fn FmSynth::mix_into_interleaved(&mut self, output: &mut [f32], channels: usize)`: каждый active/fading голос вызывает `next_sample()` один раз на кадр; используется прежний scale `1/sqrt(slots)` и `voice.pan_gains()`, добавление через `+=`, sanitize/clamp после суммирования, один `prune_inactive()` и telemetry. `channels=0` безопасно трактуется как 1, mono не удваивает питч, stereo использует L/R, channels>2 сохраняет дополнительные каналы, нечётный хвост не паникует.
    - Interleaved telemetry пушится без временных L/R Vec: stereo/mono напрямую `push_pcm`, многоканальный путь пушит L/R по кадрам через `push_sample`; voice snapshots сохранены.
    - `AudioOutput` callback теперь вызывает `mix_into_interleaved(..., channels)` для music и SFX synth вместо mono `mix_into` по interleaved-срезу.
    - Для внешнего интеграционного allocator-теста `AudioCommand` и `drain_commands` доступны как `pub` с `#[doc(hidden)]`; аргументы и поведение сохранены. `drain_pcm` по-прежнему возвращает прочитанное `usize` через общий модуль `pcm_stream`.
    - Существующий `audio_callback_telemetry_allocations` переведён на production interleaved mixing, сохраняя проверку bit-identical telemetry on/off и 0 alloc при переполнении tap.

    Измерения: `FmPatch::simple()` 440 Hz после attack -> FFT peak mono 439.453125 Hz, stereo L 439.453125 Hz, R 439.453125 Hz (bin resolution 2.9296875 Hz, отклонение 0.546875 Hz; не 880). Предзаполненный mixer-сигнал 220 Hz сохраняется в спектре вместе с FM 440 Hz; channels=4 и 1023 samples безопасны/finite.
    Новый `audio_callback_no_dealloc.rs` содержит ровно один `#[test]` и System global allocator со счётчиками alloc/dealloc. Все типы команд, включая 16 inline StartFmPatch, Start/Stop, StartFm/StopFm, volumes, mute, sends/bypass, Delay/Reverb/Distortion и ClearPcm, ставятся в кольцо до обнуления. Production drain_commands + mixer + PCM + stereo synths + effects, 64 блока после warmup: allocations=0, deallocations=0, finite output.

    Проверки: `cargo fmt --all -- --check` OK; `cargo clippy -p syringa-p --all-targets -- -D warnings` OK; `cargo test -p syringa-p` OK: 191 unit + 11 integration + 4 doctest = 206 passed; `cargo test --workspace -- --test-threads=1` exit 0: 530 passed, 0 failed, 1 ignored (штатный nested resource_e2e). `git diff --check` и LF-проверка всех четырёх .rs OK; git status после коммита чистый. Нативное устройство/GPU новым тестом не использовались.
created_at: 2027-01-01T07:45:20.4759055Z
updated_at: 2027-01-01T08:56:48.310047Z
completed_at: 2027-01-01T08:56:48.310047Z
reopened_at: null
deleted_at: null
---

Часть исходной SUB-01MB73ENJC87KTY2SR6Y203CTZ. Добавить FmSynth::mix_into_interleaved(&mut self, output: &mut [f32], channels: usize) без аллокаций: один next_sample на голос/кадр, существующие pan gains, += в L/R для stereo, mono для channels=1, безопасно для channels=4 и нечётной длины; prune/telemetry как в существующем рендере. В AudioOutput callback заменить synth/sfx_synth mix_into на новый метод с channels. CPU-only FFT тесты FmPatch::simple 440 Hz: пик L/R 440±3 Hz при stereo и 440±3 Hz mono, не 880; предзаполненный 220 Hz mixer-сигнал сохраняется и суммируется. Создать crates/syringa-p/tests/audio_callback_no_dealloc.rs ровно с одним #[test] и global_allocator System wrapper, прогрев затем обнуление и серия drain_commands со всеми типами включая StartFmPatch + синтез + effects на предвыделенных буферах: 0 alloc и 0 dealloc; push команд до обнуления. Сохранить сигнатуры drain_pcm/drain_commands по аргументам и существующие coverage/stutter_sim тесты. Проверки: cargo fmt --all -- --check; cargo test -p syringa-p; cargo test --workspace. В результате указать FFT Hz, alloc/dealloc, API и файлы.

<!-- tasking-decompose:fingerprint=c0ae01e3c9e0412afe03e091f0345ed1bb1846193f524758a8586b732c2ca9cb:index=2 -->
