---
schema: 1
id: SUB-01MB83BQ2V144GGW6BN2P64RA3
kind: subtask
title: Сделать PCM queue_samples атомарным и добавить настройки AudioOutput
priority: 40
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
created_at: 2027-01-01T07:45:20.4759055Z
updated_at: 2027-01-01T07:45:20.4759055Z
completed_at: null
reopened_at: null
deleted_at: null
---

Часть исходной SUB-01MB73ENJC87KTY2SR6Y203CTZ. В crates/syringa-p: заменить AudioCommand::StartFmPatch Box<FmPatch> на FmPatch по значению во всех созданиях/тестах; вынести и реализовать push_all_or_nothing для queue_samples через реальные HeapRb: при нехватке места Err(AudioError::QueueFull), ноль записанных сэмплов и ноль ClearPcm, при достаточном месте весь срез в исходном порядке. Сохранить явный ClearPcm в drain_commands и добавить публичные clear_pcm_queue() и queue_vacant_samples() (interleaved samples). Сохранить command queue_capacity semantics. Добавить AudioStreamOptions с max_voices, command_capacity, pcm_capacity_samples, prebuffer_frames, target_fill_frames, preferred_os_buffer_frames и Default, new_with_options(options, telemetry); старые new/new_with_telemetry делегируют с PCM 65536 samples. Добавить точные read-only accessors PCM prebuffer/target в согласованных единицах. Настроить preferred OS buffer с fallback на Default, расширив AudioStreamInfo полями requested/factual buffer_size_frames; не ломать probe_default_output_config и публичный API. Добавить CPU-only unit tests атомарности, порядка, совместимости и отсутствия Box dealloc в типе команды; обновить stutter_sim только для нового patch-by-value, сохранив его старую модель очереди. Проверки: cargo fmt --all -- --check; cargo test -p syringa-p; cargo check --workspace --all-targets. В результате перечислить API, дефолты, файлы и числа тестов. Не закрывать при красных проверках.

<!-- tasking-decompose:fingerprint=c0ae01e3c9e0412afe03e091f0345ed1bb1846193f524758a8586b732c2ca9cb:index=0 -->
