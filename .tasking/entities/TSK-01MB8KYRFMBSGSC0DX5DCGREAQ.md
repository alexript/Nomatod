---
schema: 1
id: TSK-01MB8KYRFMBSGSC0DX5DCGREAQ
kind: task
title: Пересоздать интерактивные объекты, checkpoint и эвакуацию
priority: 2065
parent: STO-01MB8KPRZTWPGQBHZZXY53P3RE
depends_on:
    - TSK-01MB8KR8S4AVBPX6R7JMAJZG86
    - TSK-01MB8KX7H0ESMD538QGDF45SN9
    - TSK-01MB8KYJ4F326ACH0V19450EG5
created_at: 2027-01-01T12:35:21.7163273Z
updated_at: 2027-01-01T12:38:25.6601017Z
completed_at: null
reopened_at: null
deleted_at: null
---

Заменить `interaction_visual.rs` и связанные draw-path ресурсными моделями pickup, checkpoint, дверей, механизмов и точки эвакуации. Для каждого реализовать idle/focus/activated/depleted, подвижные скобы и однозначную связь с фактическим collision/проходом. Готово `interaction_smoke` и сквозные проверки подбора/активации/эвакуации во всех уровнях; цель видна без текста и не похожа на вражеский telegraph.
