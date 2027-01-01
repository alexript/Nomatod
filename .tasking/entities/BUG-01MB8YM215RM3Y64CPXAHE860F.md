---
schema: 1
id: BUG-01MB8YM215RM3Y64CPXAHE860F
kind: bug
title: Измерить и вынести производство LiveAudioCore в worker syringa-p
priority: 30
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
result: 'Коммит 84759e2 Add dedicated audio production worker. В syringa-p добавлены AudioWorker/AudioWorkerProcessor/AudioWorkerOptions: отдельный именованный поток, bounded lock-free SPSC commands, периодический pump с wake, latest-only snapshot channel с одним pending и coalescing, атомарные stats, stop/drop join. Тесты подтверждают независимое от UI производство непрерывной PCM последовательности 0..512, смену target командой, Full при переполнении, coalescing и завершение потока/processor drop. Baseline реального EditorApp сохранён в target/audio-diagnostics/overview-worker/before.json: advance_frames(512) mean 1.237 ms при бюджете 10.667 ms; STFT 0.2 s mean 1.090 ms; refresh mean 1.115 ms; Overview 44058 vertices/92958 indices; scene build mean 7.788 ms; tessellation mean 146.803 ms; offscreen upload+render+readback mean 188.876 ms. Повторяемый явный профиль: NOMATOD_OVERVIEW_PROFILE_LABEL=before cargo test -p syringa-audio-editor --test overview_cpu_profile -- --ignored --test-threads=1. Пройдены fmt/diff check, clippy -p syringa-p -p syringa-audio-editor --all-targets -D warnings, полные tests обоих пакетов (196 engine unit, 72 editor unit, integration/doc tests), exit 0. Интеграция приложений — следующая зависимая bug-задача.'
created_at: 2027-01-01T15:41:45.3816275Z
updated_at: 2027-01-01T16:05:56.1851853Z
completed_at: 2027-01-01T16:05:56.1851853Z
reopened_at: null
deleted_at: null
---

Первая часть разложенного BUG-01MB8XWK7WN5DH938HK9S7927M. Измерить LiveAudioCore::advance_frames, STFT/SpectrogramAnalyzer, visualization refresh, Scene tessellation/GPU upload и сохранить сырые результаты только в target/. В syringa-p реализовать выделенный bounded/lock-free audio production worker с явным жизненным циклом, backpressure и latest-snapshots; API не должен зависеть от Nomatod или редактора. Перенести вызовы pump/advance_frames с render/UI-потока на worker без изменения offline/headless детерминированного пути. CPU-тесты: независимость от блокировки UI, tempo/PCM continuity, bounded очереди, корректная остановка/drop. Не менять раскладку Overview в этой части. Проверки fmt, clippy syringa-p, tests; коммит.

<!-- tasking-decompose:fingerprint=5429adfe825e9edcaf49b24509dd108f427d97f790ffb16884c153a1af85b41d:index=0 -->
