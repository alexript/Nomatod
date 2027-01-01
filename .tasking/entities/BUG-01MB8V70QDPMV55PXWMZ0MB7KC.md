---
schema: 1
id: BUG-01MB8V70QDPMV55PXWMZ0MB7KC
kind: bug
title: Исправить стартовый гул и замедленное воспроизведение в syringa-audio-editor
priority: 30
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
created_at: 2027-01-01T14:42:12.3336513Z
updated_at: 2027-01-01T14:42:12.3336513Z
completed_at: null
reopened_at: null
deleted_at: null
---

Пользователь сообщает: при запуске редактора сразу слышен непрошенный гул примерно 440 Гц, а воспроизведение композиции сильно тормозит. Проверить начальное состояние транспорта/audition и то, почему активный голос появляется без действия пользователя; отдельно измерить tick_live/advance_frames, queue pacing и соответствие sample rate/tempo. Использовать native capture и существующие editor smokes. Критерий: при запуске без ввода тишина, запуск/пауза не создают паразитных голосов, композиция играет с корректной скоростью без underrun, повторяемый тест/нативный сценарий и workspace проверки зелёные. Не запускать параллельные GPU/audio stress процессы.
