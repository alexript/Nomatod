---
schema: 1
id: SUB-01MB60F7K7HDHBXY39HFY2NXE5
kind: subtask
title: 'Приёмка аудиоанализа и tap: 0 аллокаций, переполнение, живой и офлайн сценарии'
priority: 40
parent: TSK-01MB5R8HCZ5AS80MZF1XR534G4
depends_on:
    - SUB-01MB60F7K7HDHBXY39HE6MS9QX
result: |-
    Финальная приёмка модуля аудиоанализа и сбора сигналов выполнена (коммит a764cc8).

    - Новый интеграционный GlobalAlloc-тест `crates/syringa-p/tests/audio_callback_telemetry_allocations.rs` (отдельный процесс, один тест — никаких параллельных потоков тестов при замере):
      (a) Побитовая идентичность офлайн-рендера подтверждена для трёх вариантов: без телеметрии, с подключённой но выключенной телеметрией, с полностью включённой телеметрией сразу на всех узлах (`StereoMixer`, `FmSynth` Music и Sfx, `AudioEffects` Music и Sfx, `Sequencer`) — 64 блока вывода совпадают побитово (`music`, `sfx`, `seq`).
      (b) В горячем цикле аудиоколбэка (`mix_buses` + `mix_into` + `process_bus` + `Sequencer::render` + активный сбор tap во всех 15 источниках и публикация всех снимков + запись `note_event_ring` при НЕпрочитанных и постоянно переполняющихся кольцах вместимостью 64 сэмпла и 16 событий) 2 000 блоков дали **0 аллокаций** (`GlobalAlloc` счётчик). Producer-типы tap (`SignalTapProducer`, `NoteEventProducer`, хранилища снимков) построены исключительно на атомиках — мьютексов нет вообще (0 блокировок по построению).
      (c) Переполнение кольца не остановило и не задержало звук: после цикла потребитель вычитал ровно последние 64 самых свежих сэмпла MusicBus (`drop-oldest` политика), а счётчик потерь вырос более чем на 100 000 (точный учёт старых перезаписанных сэмплов). Кольцо нотных событий также сохранило новейшие события и посчитало переполненные (`lost_events() > 0`).
    - Повторно прогнан живой smoke на реальном аудиоустройстве Windows (`cargo run -p syringa-p --example audio_tap_smoke`): устройство Qualcomm Aqstic 48000 Гц, 2 канала. WAV офлайн-рендера и живые записи валидны. Сравнение tap off/on: overruns off=0, overruns on=0, stream_errors=0, dropped=0. Сбор `EngineTelemetry` через `AudioOutput::new_with_telemetry` вернул живые PCM за интервал: Master=38592 сэмпла, MusicBus=38592, SfxBus=38592, снимки метрик заполнены (`budget_ns=10 000 000`, `render_block_ns` последнего блока ~5,06 мс — внутри бюджета, overruns=0, errors=0); при выключении телеметрии в tap больше ничего не пишется, звук идёт.
    - Обновлён `AGENTS.md`: описаны публичные модули `syringa_p::audio::analysis` (FFT/STFT, огибающие, фаза, таймлайны, детекторы) и `syringa_p::audio::telemetry` (lock-free drop-oldest PCM tap, note_event_ring, атомарные снимки, `EngineTelemetry`, подключение `new_with_telemetry` и `set_telemetry`), их независимость от игры и переиспользование игрой, тестами и редактором.
    - Стандартные проверки проекта: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` — полностью зелёные (242 unit nomatod, 144 unit syringa-p, все 8 интеграционных файлов включая 4 GlobalAlloc-теста, 5 тестов редактора, doctest).
created_at: 2026-12-31T12:16:21.0955658Z
updated_at: 2026-12-31T13:16:04.136289Z
completed_at: 2026-12-31T13:16:04.136289Z
reopened_at: null
deleted_at: null
---

Финальная приёмка задачи TSK-01MB5R8HCZ5AS80MZF1XR534G4: интеграционный тест с GlobalAlloc-счётчиком (отдельный тест-файл с одним тестом как audio_voice_allocations.rs) подтверждает 0 аллокаций в горячем цикле audio callback (mix/mix_stereo/process_bus/Sequencer::render + tap push при активном сборе) и отсутствие Mutex в producer-типах tap; тест переполнения ringbuf показывает, что звук не останавливается и не задерживается, а счётчик потерь растёт корректно. Проверить сравнением офлайн-рендера с tap и без tap побитовую/пороговую идентичность звука. Ручной/автоматический smoke на реальном аудиоустройстве Windows (AudioOutput с включённым tap возвращает живые PCM и снимки за интервал). Прогнать cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace и затронутые smoke. Обновить AGENTS.md при необходимости описания публичной диагностики, сделать коммит и записать результат; после закрытия всех подзадач закрыть родительскую задачу TSK-01MB5R8HCZ5AS80MZF1XR534G4 сводным результатом.

<!-- tasking-decompose:fingerprint=0e93f8570d4c2f1c19dc00be520a1e63ed36670e219a865d320c9b474bea893f:index=3 -->
