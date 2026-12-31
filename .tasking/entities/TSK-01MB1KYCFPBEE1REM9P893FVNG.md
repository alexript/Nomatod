---
schema: 1
id: TSK-01MB1KYCFPBEE1REM9P893FVNG
kind: task
title: Сочинить музыку меню и пяти уровней
priority: 30
parent: STO-01MB1KJWQX4YB0F0VQQE5HGMCJ
depends_on:
    - TSK-01MB1KNDRSX95B20P80JYCY9NR
    - TSK-01MB1KY6WV7Z83SGH25GDYSNSX
    - TSK-01MB1KY790YV9TEV7ZMS0YKE19
    - TSK-01MB1KY7M9MP6A16GPFZGSMWPQ
    - TSK-01MB1KY830TYBAGBRZ8PKS2WK8
    - TSK-01MB1KY8EASSFEEEH2P0BEEFMT
    - TSK-01MB1KYANK394BC8DGQX1DJC9S
    - TSK-01MB1KYB4P8NC59EZ9RT8V67JK
related_to:
    - TSK-01MB5QY0P5W2R8CQ8C3YJMMQMP
    - TSK-01MB5QZF3254RM8FXSCCKX6Q9P
result: 'Музыка меню и пяти уровней полностью реализована: шесть оригинальных FM Score как инструкции генератора с разными темпами/мелодиями/тембрами, отдельные маркированные сигналы босса и эвакуации. MusicDirector переключает состояния точно на границах циклов, уровни используют music.biome1–5, повторный cue не создаёт лишний switch. Offline/unit проверки и smoke подтверждают валидацию, уникальность, конечные сэмплы, маркеры, циклы и семь переходов без записанных аудиофайлов. Обе подзадачи закрыты. Проверки: fmt, clippy, 302 unit-теста, sequencer/campaign-music/regression smoke. Коммиты 8707cd1 и 8a0a161.'
created_at: 2026-12-29T19:20:28.4069205Z
updated_at: 2026-12-31T09:49:04.477413Z
completed_at: 2026-12-30T13:22:06.6576224Z
reopened_at: null
deleted_at: null
---

Создать шесть оригинальных FM-композиций как инструкции генератора в исходниках, отразить характер бригады и биомов, добавить музыкальные сигналы боссов и эвакуации. Критерий: музыка генерируется в реальном времени, корректно циклится и переключается по состояниям, не использует предварительно записанные аудиофайлы.
