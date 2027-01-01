---
schema: 1
id: BUG-01MB8YM215RM3Y64CPXAS3PSAG
kind: bug
title: Подключить редактор и игру к audio worker без устаревшего backlog
priority: 30
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
depends_on:
    - BUG-01MB8YM215RM3Y64CPXAHE860F
created_at: 2027-01-01T15:41:45.3816275Z
updated_at: 2027-01-01T15:41:45.3816275Z
completed_at: null
reopened_at: null
deleted_at: null
---

Вторая часть BUG-01MB8XWK7WN5DH938HK9S7927M, зависит от worker в syringa-p. Подключить syringa-audio-editor и ApplicationAudio к общему engine API: приложения передают команды/партитуры и читают актуальные snapshots, не выполняют synthesis/pump на render-потоке. Сохранить finite audition, pause/resume, resource-e2e и offline smoke. Ограничить/сделать latest-only визуальные данные так, чтобы STFT и Overview refresh не блокировали worker. Обновить AGENTS.md с новым жизненным циклом и диагностической командой. Добавить повторяемый CPU/native Overview stress-smoke с интенсивной отрисовкой, метриками underrun/repeats/tempo/latest snapshots. Коммит.

<!-- tasking-decompose:fingerprint=5429adfe825e9edcaf49b24509dd108f427d97f790ffb16884c153a1af85b41d:index=1 -->
