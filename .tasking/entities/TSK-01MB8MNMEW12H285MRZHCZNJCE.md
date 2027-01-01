---
schema: 1
id: TSK-01MB8MNMEW12H285MRZHCZNJCE
kind: task
title: Добавить телеметрию времени, исследования и выбора маршрутов
priority: 2107
parent: STO-01MB8MKWYJKESXGJYSD4TJMQ12
depends_on:
    - TSK-01MB8MNJJ4ZCA3F1TDZ63Q1KMJ
created_at: 2027-01-01T12:47:51.2600518Z
updated_at: 2027-01-01T12:49:41.9904699Z
completed_at: null
reopened_at: null
deleted_at: null
---

Собирать presentation-independent метрики: активное время попытки, путь по зонам, возвраты и петли, время без прогресса, encounters/смерти/retry, выбранные ветки, награды, operator/loadout и итог эвакуации. Формировать route comparison и текстовые/JSON heatmap-отчёты для автоматических реплеев и человеческих playtest в `target/level-diagnostics/`. Готово, когда можно отличить содержательные 5–10 минут от пустого бега/ожидания и сравнить эффективность маршрутов по реальным данным, не меняя симуляцию.
