---
schema: 1
id: SUB-01MB33RW5GD3706XSQ0W6VE1X7
kind: subtask
title: Связать контент и runtime уровня 1
priority: 20
parent: TSK-01MB1KY6WV7Z83SGH25GDYSNSX
result: 'Добавлены VerticalSliceRoom::load_level1 и validate_level1_content. Полный runtime использует общий CombatWorld для Skitter и Biome1Encounter: снаряды игрока повреждают новых врагов, их атаки применяются к LevelSession, checkpoint/artifact/extraction работают в том же маршруте, retry пересоздаёт encounter и исходные HP. Валидатор проверяет четыре уникальных и <=2 общих типов, pickup=reward, checkpoint и tutorial reward budget. Два unit-теста подтверждают ссылки, реальный урон Pouncer, checkpoint, retry и эвакуацию; прежний load_embedded остаётся совместимым. Проверки: fmt/clippy, cargo test --workspace (242 теста), --vertical-slice-smoke и --biome1-enemies-smoke. Коммит d4b5c7f.'
created_at: 2026-12-30T09:16:19.504229Z
updated_at: 2026-12-30T09:30:35.766211Z
completed_at: 2026-12-30T09:30:35.766211Z
reopened_at: null
deleted_at: null
---

Интегрировать четыре уникальных и не более двух общих типов врагов, первый артефакт, чекпоинт и эвакуацию в единый runtime маршрута. Проверить ссылки, награды, respawn/retry и отсутствие boss gate; добавить валидаторы порядка обучения и unit-тесты фактического состояния.

<!-- tasking-decompose:fingerprint=7d9b9fdfb6ed3cd25028ff361894602404b9070beadebebbab14668e5277225e:index=1 -->
