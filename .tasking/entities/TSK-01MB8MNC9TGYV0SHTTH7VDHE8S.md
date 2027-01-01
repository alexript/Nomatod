---
schema: 1
id: TSK-01MB8MNC9TGYV0SHTTH7VDHE8S
kind: task
title: Разработать LevelResource v2 и манифест кампании для связанных пространств
priority: 2102
parent: STO-01MB8MKWYJKESXGJYSD4TJMQ12
depends_on:
    - TSK-01MB8MNAKZM8QCSGYA14SSE20Y
    - TSK-01MB8MNB6R4G5VY9E26VP43ZPR
created_at: 2027-01-01T12:47:42.9068031Z
updated_at: 2027-01-01T12:49:38.4718889Z
completed_at: null
reopened_at: null
deleted_at: null
---

Определить внешние JSON-схемы со стабильными ID и версией: bounds/зоны, граф связей, collision-геометрия, переходы и условия, checkpoints, двери/механизмы, encounters/triggers, награды, необязательные боссы, эвакуация, biome/visual refs, briefing и route acceptance profiles. Добавить каноническую сериализацию, диагностические пути ошибок и совместимость манифеста с 30+ картами. Готово round-trip примерами большой разветвлённой карты и отсутствием необходимости в `levelN_runtime.rs` или уникальных полях для конкретного уровня.
