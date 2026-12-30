---
schema: 1
id: SUB-01MB24R0D3FJZ6S69NQJ270S5F
kind: subtask
title: Добавить масштабируемый level loader smoke
priority: 10
parent: TSK-01MB1KY3R9MH09TD9ZY08RF4FD
depends_on:
    - SUB-01MB24R0D3FJZ6S69NQEV3WJAG
result: Добавлен --level-loader-smoke, коммит 70aba82. Smoke создаёт валидную кампанию 30 data-only уровней с 30 уникальными enemy refs, vector layers, geometry/spawns/extraction и локализацией; проходит ContentBundle.validate и ResourceRegistry::from_pack. Level.map30 компилируется без изменения игрового цикла и реально проходится OperatorMovement до Evacuated. Проверены диагностики levels[29].player_spawn, extraction outside bounds и unknown enemy, а также удаление player_spawn/visual_layers из JSON с восстановлением legacy defaults. Все стандартные проверки и 177 тестов прошли.
created_at: 2026-12-30T00:14:05.2194811Z
updated_at: 2026-12-30T00:21:28.0237131Z
completed_at: 2026-12-30T00:21:28.0237131Z
reopened_at: null
deleted_at: null
---

Создать --level-loader-smoke с data-only кампанией 30 уровней, загрузкой/валидацией/компиляцией новой карты и реальным movement/extraction в ней. Проверить диагностические ошибки отсутствующего входа/выхода за границами, broken refs и malformed geometry; старый JSON должен оставаться совместимым.

<!-- tasking-decompose:fingerprint=793fdc02db0334c23982d7e038fcc36ac10fb73d6e33b503c4832f68b0b6c7f7:index=1 -->
