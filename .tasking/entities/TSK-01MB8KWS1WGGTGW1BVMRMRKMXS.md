---
schema: 1
id: TSK-01MB8KWS1WGGTGW1BVMRMRKMXS
kind: task
title: Пересоздать уникальных врагов Glass Tundra
priority: 2053
parent: STO-01MB8KPQRQPMPY37F7T3YZVMSJ
depends_on:
    - TSK-01MB8KR8S4AVBPX6R7JMAJZG86
    - TSK-01MB8KWPVHN0E8C46KPE4XAKWZ
created_at: 2027-01-01T12:34:16.7642338Z
updated_at: 2027-01-01T12:37:47.7844616Z
completed_at: null
reopened_at: null
deleted_at: null
---

Создать ресурсные модели всех `biome3_enemies` с управляемыми кристаллическими гранями, изогнутыми опорами и разными силуэтами, избегая случайного острого кубизма. Материалы различают лёд/стекло/опасные кромки; фазовые и attack состояния читаются изменением формы. Готово `biome3_enemies_smoke`, корректные нормали/грани/depth, grayscale и hazard-отличие, а также удаление старой hardcoded отрисовки после перехода.
