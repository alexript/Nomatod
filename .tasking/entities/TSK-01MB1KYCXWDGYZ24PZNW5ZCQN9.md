---
schema: 1
id: TSK-01MB1KYCXWDGYZ24PZNW5ZCQN9
kind: task
title: Оптимизировать аудиодвижок и нагрузку голосов
priority: 20
parent: STO-01MB1KJWQX4YB0F0VQQE5HGMCJ
created_at: 2026-12-29T19:20:28.8601527Z
updated_at: 2026-12-29T19:20:28.8601527Z
completed_at: null
reopened_at: null
deleted_at: null
---

Добавить voice stealing, приоритеты, кэширование неизменных вычислений, контроль аллокаций в audio callback и настройки качества эффектов. Измерить CPU и задержку на минимальной целевой конфигурации. Критерий: заданный бюджет аудио соблюдается при самом насыщенном encounter, отключение лишних голосов/эффектов не меняет игровую логику.
