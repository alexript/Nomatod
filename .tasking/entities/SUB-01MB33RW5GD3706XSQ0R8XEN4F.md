---
schema: 1
id: SUB-01MB33RW5GD3706XSQ0R8XEN4F
kind: subtask
title: Оформить маршрут и векторное окружение уровня 1
priority: 20
parent: TSK-01MB1KY6WV7Z83SGH25GDYSNSX
result: 'Добавлены validate_level1_route и draw_level1_environment. Валидатор проверяет order=1, extraction после входа, solid в безопасной зоне, one-way tutorial, отсутствие BossZone и врагов возле спавна, поддержку player_spawn. Renderer использует data-driven VectorAppearance/geometry/interactions и процедурную relay-сетку с входным маркером, без растров. Два теста проверяют маршрут/отклонение boss gate и тесселляцию в 1920x1080 и 900x600. Проверки: fmt/clippy, cargo test --workspace (240 тестов), --level-loader-smoke и --biome1-enemies-smoke. Коммит d340698.'
created_at: 2026-12-30T09:16:19.504229Z
updated_at: 2026-12-30T09:22:10.4537079Z
completed_at: 2026-12-30T09:22:10.4537079Z
reopened_at: null
deleted_at: null
---

Проверить и дополнить data-driven геометрию обучающего маршрута от входа до эвакуации: базовые solid/one-way участки, безопасный старт, последовательное введение препятствий и отсутствие обязательного босса. Добавить векторное окружение по своду стиля с фоновыми/игровыми слоями и тесселляцией в двух разрешениях; покрыть тестами.

<!-- tasking-decompose:fingerprint=7d9b9fdfb6ed3cd25028ff361894602404b9070beadebebbab14668e5277225e:index=0 -->
