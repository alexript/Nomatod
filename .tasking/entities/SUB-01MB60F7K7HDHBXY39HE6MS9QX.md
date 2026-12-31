---
schema: 1
id: SUB-01MB60F7K7HDHBXY39HE6MS9QX
kind: subtask
title: Подключить tap-точки к AudioOutput, StereoMixer, FmSynth, AudioEffects и Sequencer
priority: 40
parent: TSK-01MB5R8HCZ5AS80MZF1XR534G4
depends_on:
    - SUB-01MB60F7K7HDHBXY39HAXRVW3A
created_at: 2026-12-31T12:16:21.0955658Z
updated_at: 2026-12-31T12:16:21.0955658Z
completed_at: null
reopened_at: null
deleted_at: null
---

Интегрировать сбор в звуковой тракт syringa-p с публичным API включения/выключения tap (чтобы при выключенном tap не было накладных расходов и побочного влияния на звук) и реэкспорт модулей через audio/mod.rs: (1) мастер-выход в callback AudioOutput (output.rs, стерео интерливированный снимок финального микса и метрики underrun/stream_errors/время рендера блока); (2) шины StereoMixer Music и SFX (микшер пишет в tap или AudioOutput снимает шины до процессинга); (3) группы FM-голосов FmSynth (музыкальные и SFX синтезаторы) и снимок активных голосов/лимита/voice stealing (добавить счётчик stealing в FmSynth и геттеры состояния слотов); (4) AudioEffects вход/посылы и выход обработанного сигнала, параметры и bypass; (5) Sequencer структурированный снимок/поток событий note-on/note-off, активные дорожки, позиция tick/sample, циклы, текущий/pending cue (pending_score/pending form). Сбор должен оставаться без аллокаций/блокировок в callback при активном сборе и не менять сэмплы звука. Публичный модуль и типы доступны как из syringa-p напрямую для редактора и тестов, так и игре (например метод передачи SFX director snapshot из игры в аналитический сборщик).

<!-- tasking-decompose:fingerprint=0e93f8570d4c2f1c19dc00be520a1e63ed36670e219a865d320c9b474bea893f:index=2 -->
