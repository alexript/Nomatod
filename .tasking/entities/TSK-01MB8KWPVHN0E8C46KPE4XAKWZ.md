---
schema: 1
id: TSK-01MB8KWPVHN0E8C46KPE4XAKWZ
kind: task
title: Пересоздать общих врагов и базовый язык угрозы
priority: 2050
parent: STO-01MB8KPQRQPMPY37F7T3YZVMSJ
depends_on:
    - TSK-01MB8KR8S4AVBPX6R7JMAJZG86
created_at: 2027-01-01T12:34:14.5139388Z
updated_at: 2027-01-01T12:37:41.744023Z
completed_at: null
reopened_at: null
deleted_at: null
---

Заменить `enemy_visual.rs` и визуал `common_enemies` ресурсными объёмными моделями всех общих архетипов: у каждого своя топология масс/опор, направление атаки, idle/move/telegraph/attack/hit/death клипы и weak-point форма. Унифицировать friendly/enemy projectile grammar и danger маркировку без зависимости от цвета. Готово common enemies smoke, отсутствие низкополигональных заглушек и читаемость каждого telegraph при 64 px, grayscale и reduced effects.
