---
schema: 1
id: TSK-01MB8MNG4ZAERZHWX5FT8EWXPJ
kind: task
title: Реализовать универсальный runtime больших зон, связей и маршрутных механик
priority: 2104
parent: STO-01MB8MKWYJKESXGJYSD4TJMQ12
depends_on:
    - TSK-01MB8KRFKJ0CS017H5PQYYK9PA
    - TSK-01MB8MNEJYBRVXDMB57439Z4PM
created_at: 2027-01-01T12:47:46.8471891Z
updated_at: 2027-01-01T12:49:39.980979Z
completed_at: null
reopened_at: null
deleted_at: null
---

Заменить короткие level-specific сценарии общим исполнением LevelResource: активные зоны, переходы, камера и culling больших карт, двери/переключатели/разрушаемые или специализированные обходы, moving hazards/platforms, encounters по triggers, checkpoints/retry, награды и эвакуация. Все правила детерминированы на fixed ticks и управляются данными; визуальные качества не влияют на результат. Готово сквозной data-only картой с петлями, тремя путями и необязательным боссом, без `if level.order == N` в production runtime.
