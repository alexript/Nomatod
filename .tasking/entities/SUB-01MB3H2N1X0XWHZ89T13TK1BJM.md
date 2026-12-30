---
schema: 1
id: SUB-01MB3H2N1X0XWHZ89T13TK1BJM
kind: subtask
title: Интегрировать музыкальные состояния и smoke
priority: 30
parent: TSK-01MB1KYCFPBEE1REM9P893FVNG
depends_on:
    - SUB-01MB3H2N1X0XWHZ89T12WKRY1N
result: 'MusicDirector интегрирован с Sequencer: переходы Menu/Level/Boss/Evacuation применяются только на границе цикла, повторный cue не создаёт лишний switch, активный music_id и pending состояние доступны. Уровни 1–5 привязаны к music.biome1–5. --campaign-music-smoke проверяет семь точных переходов, маркеры босса/эвакуации, конечные сэмплы и отсутствие записанных аудиофайлов; сценарий добавлен в regression suite (26 headless scenarios). Проверки: fmt, clippy -D warnings, cargo test --workspace (302 теста), итоговый regression. Коммит 8a0a161.'
created_at: 2026-12-30T13:08:51.389015Z
updated_at: 2026-12-30T13:22:06.6576224Z
completed_at: 2026-12-30T13:22:06.6576224Z
reopened_at: null
deleted_at: null
---

Интегрировать MusicDirector с переходами Menu/Level/Boss/Evacuation через Sequencer, привязать music_id уровней и добавить smoke переключений без аудиофайлов.

<!-- tasking-decompose:fingerprint=3b52a00bb2d1c1607548fbb32496f0fff529d76386ff4af853ade64fbef17bd9:index=1 -->
