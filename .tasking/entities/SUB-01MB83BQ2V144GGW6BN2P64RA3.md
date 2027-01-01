---
schema: 1
id: SUB-01MB83BQ2V144GGW6BN2P64RA3
kind: subtask
title: Сделать PCM queue_samples атомарным и добавить настройки AudioOutput
priority: 40
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
result: |-
    Выполнено, коммит 5bb8211 (`Fix atomic PCM queueing and stream configuration`).

    Файлы: `crates/syringa-p/src/audio/output.rs`, `crates/syringa-p/src/audio/stutter_sim.rs`.

    Реализация:
    - `AudioCommand::StartFmPatch.patch` теперь `FmPatch` по значению во всех созданиях и `drain_commands`; `Box<FmPatch>` и callback dealloc устранены из команды. Диагностическая `stutter_sim` сохраняет историческую push/ClearPcm модель «до».
    - `pub(crate) fn push_all_or_nothing(producer: &mut HeapProd<f32>, samples: &[f32]) -> Result<(), AudioError>` используется в `AudioOutput::queue_samples`: при нехватке места очередь и содержимое не меняются, `ClearPcm` не отправляется; при достаточном месте пишется весь срез в исходном порядке.
    - Новые методы `clear_pcm_queue() -> Result<(), AudioError>`, `queue_vacant_samples() -> usize`, `pcm_prebuffer_target_samples() -> usize`, `pcm_target_fill_samples() -> usize`. Все sample-методы возвращают interleaved samples. Prebuffer = min(requested frames * channels, capacity/3), выровнено вниз до channels; target = min(requested frames * channels, capacity), также выровнено.
    - `AudioStreamOptions`: `max_voices=8`, `command_capacity=64`, `pcm_capacity_samples=65536`, `prebuffer_frames=7200` (150 ms при 48 kHz), `target_fill_frames=9600` (200 ms при 48 kHz), `preferred_os_buffer_frames=Some(512)`. `AudioOutput::new_with_options(options: AudioStreamOptions, telemetry: Option<Arc<EngineTelemetry>>) -> Result<Self, AudioError>`; старые `new`/`new_with_telemetry` сохраняют command capacity semantics и используют PCM default.
    - OS buffer: попытка `BufferSize::Fixed(preferred)`, при ошибке создания — новый набор колец и `BufferSize::Default`. `AudioStreamInfo` дополнен `requested_buffer_size_frames` и `buffer_size_frames` (frames; 0 = Default).
    - При 48 kHz/2ch default prebuffer = 14400 samples (150 ms), target = 19200 samples (200 ms). Тесты дополнительно проверяют ограничение capacity/3 и capacity.

    Проверки: `cargo fmt --all -- --check` OK; `cargo check --workspace --all-targets` OK (2 build jobs); `cargo test -p syringa-p -- --test-threads=1` OK: 182 unit + 10 integration + 4 doctest = 196 passed, 0 failed. `git diff --check` OK; оба .rs содержат только LF; git status после коммита чистый. Реальное аудиоустройство в этой части не открывалось; нативный smoke запланирован финальной приёмочной подзадачей.
created_at: 2027-01-01T07:45:20.4759055Z
updated_at: 2027-01-01T07:57:59.3267168Z
completed_at: 2027-01-01T07:57:59.3267168Z
reopened_at: null
deleted_at: null
---

Часть исходной SUB-01MB73ENJC87KTY2SR6Y203CTZ. В crates/syringa-p: заменить AudioCommand::StartFmPatch Box<FmPatch> на FmPatch по значению во всех созданиях/тестах; вынести и реализовать push_all_or_nothing для queue_samples через реальные HeapRb: при нехватке места Err(AudioError::QueueFull), ноль записанных сэмплов и ноль ClearPcm, при достаточном месте весь срез в исходном порядке. Сохранить явный ClearPcm в drain_commands и добавить публичные clear_pcm_queue() и queue_vacant_samples() (interleaved samples). Сохранить command queue_capacity semantics. Добавить AudioStreamOptions с max_voices, command_capacity, pcm_capacity_samples, prebuffer_frames, target_fill_frames, preferred_os_buffer_frames и Default, new_with_options(options, telemetry); старые new/new_with_telemetry делегируют с PCM 65536 samples. Добавить точные read-only accessors PCM prebuffer/target в согласованных единицах. Настроить preferred OS buffer с fallback на Default, расширив AudioStreamInfo полями requested/factual buffer_size_frames; не ломать probe_default_output_config и публичный API. Добавить CPU-only unit tests атомарности, порядка, совместимости и отсутствия Box dealloc в типе команды; обновить stutter_sim только для нового patch-by-value, сохранив его старую модель очереди. Проверки: cargo fmt --all -- --check; cargo test -p syringa-p; cargo check --workspace --all-targets. В результате перечислить API, дефолты, файлы и числа тестов. Не закрывать при красных проверках.

<!-- tasking-decompose:fingerprint=c0ae01e3c9e0412afe03e091f0345ed1bb1846193f524758a8586b732c2ca9cb:index=0 -->
