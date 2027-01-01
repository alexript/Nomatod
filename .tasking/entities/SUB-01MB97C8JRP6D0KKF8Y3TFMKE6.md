---
schema: 1
id: SUB-01MB97C8JRP6D0KKF8Y3TFMKE6
kind: subtask
title: Провести native приёмку мыши на всех панелях редактора
priority: 30
parent: TSK-01MB8J7TRMSSW9VJJZHRS53P9G
depends_on:
    - SUB-01MB97C8JRP6D0KKF8Y3GVTB33
created_at: 2027-01-01T18:14:47.1282053Z
updated_at: 2027-01-01T18:14:47.1282053Z
completed_at: null
reopened_at: null
deleted_at: null
---

Вторая часть SUB-01MB8X5VQRT83H0Y22PFX44MJM после реализации. Добавить/выполнить реальный Windows window smoke с hover/click/drag/wheel на Overview, Patches, Sequencer, FX, SfxVoices и API Checklist/resources, проверяя модель и отсутствие влияния на audio/fixed tick. Прогнать headless scenario/snapshot, fmt, clippy --workspace --all-targets -D warnings, cargo test --workspace. Сохранить отчёт только в target, обновить AGENTS при новых командах, коммит и полный result. Не закрывать при непроверенных панелях.

<!-- tasking-decompose:fingerprint=f40d7f8408c37b2a7230782b8909461749af071fb4a76f7ae8d45b706d537b87:index=1 -->
