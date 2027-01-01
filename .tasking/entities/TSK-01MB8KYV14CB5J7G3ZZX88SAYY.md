---
schema: 1
id: TSK-01MB8KYV14CB5J7G3ZZX88SAYY
kind: task
title: Пересоздать частицы, следы, telegraphs и post-process
priority: 2066
parent: STO-01MB8KPRZTWPGQBHZZXY53P3RE
depends_on:
    - TSK-01MB8KR8S4AVBPX6R7JMAJZG86
    - TSK-01MB8KT883T46CYF0WCEC5STJ1
    - TSK-01MB8KX4KG0W47PW6N8SEVBG8Q
created_at: 2027-01-01T12:35:24.3246062Z
updated_at: 2027-01-01T12:38:27.3929894Z
completed_at: null
reopened_at: null
deleted_at: null
---

Перевести эффекты бега, попаданий, взрывов, arcane/electric, смерти, снарядов и эвакуации в ресурсные mesh/ribbon/процедурные эмиттеры с независимым seedable visual RNG. Настроить приоритет telegraphs, glow/screen shake/reduced effects и мягкие лимиты 512 world + 128 UI particles. Готово `effects_smoke` и перегрузочная сцена: игровые границы и длительность сигналов совпадают во всех presets, результат симуляции не меняется, старые baked/raster данные отсутствуют.
