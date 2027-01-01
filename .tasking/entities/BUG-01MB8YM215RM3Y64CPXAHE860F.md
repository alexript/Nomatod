---
schema: 1
id: BUG-01MB8YM215RM3Y64CPXAHE860F
kind: bug
title: Измерить и вынести производство LiveAudioCore в worker syringa-p
priority: 30
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
created_at: 2027-01-01T15:41:45.3816275Z
updated_at: 2027-01-01T15:41:45.3816275Z
completed_at: null
reopened_at: null
deleted_at: null
---

Первая часть разложенного BUG-01MB8XWK7WN5DH938HK9S7927M. Измерить LiveAudioCore::advance_frames, STFT/SpectrogramAnalyzer, visualization refresh, Scene tessellation/GPU upload и сохранить сырые результаты только в target/. В syringa-p реализовать выделенный bounded/lock-free audio production worker с явным жизненным циклом, backpressure и latest-snapshots; API не должен зависеть от Nomatod или редактора. Перенести вызовы pump/advance_frames с render/UI-потока на worker без изменения offline/headless детерминированного пути. CPU-тесты: независимость от блокировки UI, tempo/PCM continuity, bounded очереди, корректная остановка/drop. Не менять раскладку Overview в этой части. Проверки fmt, clippy syringa-p, tests; коммит.

<!-- tasking-decompose:fingerprint=5429adfe825e9edcaf49b24509dd108f427d97f790ffb16884c153a1af85b41d:index=0 -->
