---
schema: 1
id: SUB-01MB33RW5GD3706XSQ0XFDB184
kind: subtask
title: Проверить прохождение уровня шестью операторами
priority: 20
parent: TSK-01MB1KY6WV7Z83SGH25GDYSNSX
depends_on:
    - SUB-01MB33RW5GD3706XSQ0R8XEN4F
    - SUB-01MB33RW5GD3706XSQ0W6VE1X7
result: 'Добавлены VerticalSliceRoom::load_level1_with_operator и --level1-smoke. Все шесть реальных профилей со стартовой экипировкой проходят маршрут от спавна до эвакуации клавиатурой и геймпадом, без телепортации: fixed-tick движение/прыжки/огонь, первая попытка, живой оператор, stabilizer, checkpoint.mid, эвакуация без boss gate. Результаты источников совпадают; 925 суммарных ticks и 38 vector scenes. validate_level1_content проверяется перед запусками. Проверки: fmt/clippy, cargo test --workspace (242 теста), --vertical-slice-smoke и --biome1-enemies-smoke. Коммит 1fabc7d.'
created_at: 2026-12-30T09:16:19.504229Z
updated_at: 2026-12-30T09:36:52.7879183Z
completed_at: 2026-12-30T09:36:52.7879183Z
reopened_at: null
deleted_at: null
---

Добавить --level1-smoke: клавиатура и геймпад, каждый из шести операторов с базовой экипировкой проходит маршрут от спавна до эвакуации с реальным fixed-tick движением, получает артефакт и чекпоинт, переживает встречи или использует обход, без обязательного босса. Проверить vector scenes и валидаторы уникальности.

<!-- tasking-decompose:fingerprint=7d9b9fdfb6ed3cd25028ff361894602404b9070beadebebbab14668e5277225e:index=2 -->
