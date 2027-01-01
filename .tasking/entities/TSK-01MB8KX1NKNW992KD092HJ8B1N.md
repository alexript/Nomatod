---
schema: 1
id: TSK-01MB8KX1NKNW992KD092HJ8B1N
kind: task
title: Пересоздать босса Forge Colossus с фазовой геометрией
priority: 2057
parent: STO-01MB8KPQRQPMPY37F7T3YZVMSJ
depends_on:
    - TSK-01MB8KWW6RDHAMRFVCYK6V39RV
created_at: 2027-01-01T12:34:25.5876091Z
updated_at: 2027-01-01T12:37:56.1215346Z
completed_at: null
reopened_at: null
deleted_at: null
---

Заменить `boss_forge_colossus_visual.rs` объёмной ресурсной композицией с массивной кузнечной рамой, движущимися опорами/орудиями и уникальными фазовыми раскрытиями. Создать все клипы и процедурные heat/steam эффекты без baked textures; согласовать стопы, hurtbox и attack sockets с симуляцией. Готово `boss4_smoke`, визуальная приёмка каждой фазы, отсутствие пересечений и сохранение игрового маршрута эвакуации без обязательного убийства босса.
