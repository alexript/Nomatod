---
schema: 1
id: TSK-01MB8MNJJ4ZCA3F1TDZ63Q1KMJ
kind: task
title: Реализовать физические replay-проверки маршрутов операторами и экипировкой
priority: 2106
parent: STO-01MB8MKWYJKESXGJYSD4TJMQ12
depends_on:
    - TSK-01MB8MNG4ZAERZHWX5FT8EWXPJ
    - TSK-01MB8MNGYQ9S9CMEE111G88NWQ
created_at: 2027-01-01T12:47:49.3164437Z
updated_at: 2027-01-01T12:49:41.3105993Z
completed_at: null
reopened_at: null
deleted_at: null
---

Добавить воспроизводимые input-маршруты от старта до эвакуации через реальную симуляцию, без телепортации и подмены collision. Для каждой карты проверять базовый маршрут всеми шестью операторами и профильные маршруты с рекомендованными/альтернативными наборами, включая Tessa jump limits, смену оружия, checkpoint/retry и обход боссов. Готово отчётами ticks/путь/смерти/награды/boss_engaged и negative tests, где непроходимая геометрия или разрыв маршрута обнаруживаются автоматически.
