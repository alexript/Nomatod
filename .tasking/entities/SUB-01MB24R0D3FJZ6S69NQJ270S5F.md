---
schema: 1
id: SUB-01MB24R0D3FJZ6S69NQJ270S5F
kind: subtask
title: Добавить масштабируемый level loader smoke
priority: 10
parent: TSK-01MB1KY3R9MH09TD9ZY08RF4FD
depends_on:
    - SUB-01MB24R0D3FJZ6S69NQEV3WJAG
created_at: 2026-12-30T00:14:05.2194811Z
updated_at: 2026-12-30T00:14:05.2194811Z
completed_at: null
reopened_at: null
deleted_at: null
---

Создать --level-loader-smoke с data-only кампанией 30 уровней, загрузкой/валидацией/компиляцией новой карты и реальным movement/extraction в ней. Проверить диагностические ошибки отсутствующего входа/выхода за границами, broken refs и malformed geometry; старый JSON должен оставаться совместимым.

<!-- tasking-decompose:fingerprint=793fdc02db0334c23982d7e038fcc36ac10fb73d6e33b503c4832f68b0b6c7f7:index=1 -->
