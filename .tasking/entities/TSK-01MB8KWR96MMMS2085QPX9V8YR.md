---
schema: 1
id: TSK-01MB8KWR96MMMS2085QPX9V8YR
kind: task
title: Пересоздать уникальных врагов Flooded Foundry
priority: 2052
parent: STO-01MB8KPQRQPMPY37F7T3YZVMSJ
depends_on:
    - TSK-01MB8KR8S4AVBPX6R7JMAJZG86
    - TSK-01MB8KWPVHN0E8C46KPE4XAKWZ
created_at: 2027-01-01T12:34:15.9741485Z
updated_at: 2027-01-01T12:37:45.5300168Z
completed_at: null
reopened_at: null
deleted_at: null
---

Перевести все архетипы `biome2_enemies` в объёмные ресурсы с мотивами резервуаров, труб-дуг, обечаек и жидкостных механизмов; сохранить индивидуальную топологию и AI-пластику каждого. Добавить клипы состояний, процедурные water/steam реакции и читаемые attack poses. Готово `biome2_enemies_smoke`, кадры в воде и на суше, корректная глубина/прозрачность и отсутствие старого `biome2_visual.rs` production draw-path.
