---
schema: 1
id: TSK-01MB8KYJ4F326ACH0V19450EG5
kind: task
title: Собрать объёмный Relay Outpost и заменить level1/biome1 environment
priority: 2060
parent: STO-01MB8KPRZTWPGQBHZZXY53P3RE
depends_on:
    - TSK-01MB8KR8S4AVBPX6R7JMAJZG86
    - TSK-01MB8KT883T46CYF0WCEC5STJ1
created_at: 2027-01-01T12:35:15.2152783Z
updated_at: 2027-01-01T12:38:18.844453Z
completed_at: null
reopened_at: null
deleted_at: null
---

Создать ресурсный tile kit Relay Outpost: solid/one-way/hazard, стыки, нагруженные кромки, реле, скобы, силовые шины, landmarks и три фоновых слоя. Подключить весь первый уровень через biome manifest с instancing и корректным parallax/depth. Готово реальное прохождение уровня, читаемость collision plane, отсутствие плоской `level1_visual.rs` геометрии и style frames 720p/1080p/1440p по разделу 16 свода.
