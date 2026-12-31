---
schema: 1
id: SUB-01MB65GQMWA2VC1V27VYZM8JNN
kind: subtask
title: 'Векторные панели: голоса и полифония, нотная карта/таймлайн секвенсора, события SFX'
priority: 40
parent: TSK-01MB5R93PBXS8E8AY6QE2W6MA7
depends_on:
    - SUB-01MB65GQMWA2VC1V27VX0SAJBJ
created_at: 2026-12-31T13:44:33.1806121Z
updated_at: 2026-12-31T13:44:33.1806121Z
completed_at: null
reopened_at: null
deleted_at: null
---

Подзадача 2/4 задачи TSK-01MB5R93PBXS8E8AY6QE2W6MA7. Использовать общие блоки рамок/осей/полилиний/палитры и входной срез из подзадачи 1 в модуле визуализации syringa-p. Реализовать представления (5)–(7) в векторной `Scene` с осями, единицами (время/слоты/кол-во голосов/частоты нот), легендами и ограничением числа примитивов (без NaN/inf, только VectorPath/Stroke/Fill/TextRun):

1) (5) Диаграмма голосов и полифонии: для Music и SFX (`VoiceSnapshot` из `EngineTelemetry.music_voices.load()`/`sfx_voices` — проверить метод чтения сторов в telemetry.rs, а также `VoiceSnapshot::default` для SFX при необходимости заполнить) отображаются слоты `0..slot_count` (занятость `active`, `releasing` отдельным цветом/штрихом, цвет/маркер типа `VoiceKind` Music vs SFX, `priority` или `age` в подсказке/полосе), шкала/полоса утилизации лимита полифонии (`active_voices / polyphony_limit`), текстовые счётчики активных/лимита и моменты/счётчик voice stealing (`voice_stealing_count`, история приращений stealing во времени как маркеры на мини-таймлайне или числовой индикатор с историей — сохранить историю в модели оверлея/накопителе). На вход допускается история снимков во времени (`&[(f32, VoiceSnapshot)]` или ряд активных голосов + stealing), чтобы был виден график активных голосов от времени относительно `polyphony_limit`.
2) (6) Нотная карта / таймлайн секвенсора: пианоролл/дорожки по времени на основе `TimelineLanes` (нотные события из `note_event_ring` -> `note_events_to_timeline` или напрямую `TimelineLanes` с интервалами note-on..note-off) и/или `SequencerSnapshot`. Показать активные дорожки (`active_tracks`/`track_mask`), текущую позицию (`sample_position`/`tick`), текущий цикл/раздел формы (`loop_count`/`form_loop_count`, `section_index`/`section_pass`, `playing`), текущий cue/трек и `pending_cue` (`current_cue`/`pending_cue` — подписи `cue N -> pending M` и вертикальный маркер границы/позиции перехода). Подсветка аномалий: пересекающиеся активные ноты/дорожки от разных cue/треков (наслоение двух треков) выделяются цветом рамки/фона зоны пересечения; залипшие ноты (note-on без note-off дольше заданного порога в секундах, параметр `stuck_note_seconds`) и пропавшие note-off (незакрытые интервалы на конце окна) помечаются специальным цветом/маркером. Легенда объясняет цвета обычной ноты, releasing/overlap, залипшей/незакрытой ноты и маркера `pending_cue`.
3) (7) Диаграмма событий SFX: по `SfxEngineSnapshot` и/или ряду событий/снимков SFX во времени (`SfxEventRecord` собственной структуры модуля, если в движке нет готового кольца SFX-событий — проверить `crates/nomatod/src/audio_sfx.rs` и telemetry: НЕ ссылаться на игровые типы из syringa-p; определить нейтральную структуру записи SFX-события `{ time_seconds, category/id (число или строковый label), suppressed/cooldown/rate_limited, polyphony }`) — срабатывания по типам/категориям (цветные маркеры/полосы по lane категории), счётчики и индикаторы `cooldown_active`, `rate_limited_events`, `suppressed_events`, `dropped_events`, график параллельности `active_instances` относительно `max_instances` и лимита громкости `volume`.
4) Unit-тесты: построить реальное состояние движком — запустить `Sequencer`/`FmSynth` через `OfflineAudioRenderer` или `render` блоками с `EngineTelemetry` (`set_telemetry`, `set_note_event_tap` + `note_event_ring`), прогнать переход `switch_form_at_loop`/`switch_section_at_boundary` или `set_cue_ids` с `pending_cue` (получить `SequencerSnapshot` с `pending_cue.is_some()`), собрать `TimelineLanes` из `note_event_ring` consumer; вручную сконструировать случаи пересечения двух треков/cue и залипшей ноты (без NoteOff дольше порога) — тест проверяет, что аномалии детектируются моделью/метриками представления (например публичный метод `inspect_anomalies(...) -> NoteTimelineAnomalies { overlap_count, stuck_count, missing_off_count }`) и панель рисуется валидной ограниченной геометрией. Для голосов — 8 активных голосов с лимитом полифонии меньше числа нот (вызвать voice stealing, проверить `voice_stealing_count > 0`), для SFX — снимок с `active_instances`, `cooldown_active`, `suppressed_events`/`rate_limited_events` (или реальный движок SFX-событий). Каждое из 3 представлений тесселируется без ошибок, `scene.commands` в разумном пределе, нет NaN в координатах mesh.

Стандартные проверки fmt/clippy/test всего workspace зелёные, коммит, хеш в result через tasking_complete.

<!-- tasking-decompose:fingerprint=3699fb1cfb80dd9035fa908f09d4099770f4025a7ef66e8a143e14ac1d04d6d3:index=1 -->
