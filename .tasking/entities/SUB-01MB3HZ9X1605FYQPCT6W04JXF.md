---
schema: 1
id: SUB-01MB3HZ9X1605FYQPCT6W04JXF
kind: subtask
title: Интегрировать feedback в реальный сценарий и regression
priority: 20
parent: TSK-01MB1M18KKFRE76DDHMNHXCQ4J
depends_on:
    - SUB-01MB3HZ9X1605FYQPCT4STDY6Y
result: 'BossEngaged интегрирован в VerticalSliceRoom через InteractionEvent::BossEntered. --feedback-smoke обрабатывает реальные события движения/атак, попаданий, смерти/retry, pickup/checkpoint и эвакуации с offline audio и векторными сценами в двух разрешениях. Настоящая BossZone уровня 2 переключает MusicDirector на boss signal, затем evacuation signal. High и zero effects дают идентичные тела, HP, попытки, находки, evacuation и историю событий. Сценарий добавлен в regression (27 headless scenarios). Проверки: fmt, clippy -D warnings, cargo test --workspace (305 тестов), итоговый regression. Коммит 1ebfd23.'
created_at: 2026-12-30T13:24:30.2410435Z
updated_at: 2026-12-30T13:34:31.3196656Z
completed_at: 2026-12-30T13:34:31.3196656Z
reopened_at: null
deleted_at: null
---

Интегрировать событие BossEngaged в VerticalSliceRoom и сквозной feedback-smoke на реальных событиях, векторных сценах и offline audio; сравнить результат симуляции при high/zero effects и добавить regression.

<!-- tasking-decompose:fingerprint=05a800f8f013063051daa89b17c6d3049b6e42a86e49afd233165727008e1f58:index=1 -->
