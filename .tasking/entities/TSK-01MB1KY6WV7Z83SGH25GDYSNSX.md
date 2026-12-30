---
schema: 1
id: TSK-01MB1KY6WV7Z83SGH25GDYSNSX
kind: task
title: Построить и наполнить уровень 1
priority: 20
parent: STO-01MB1KJWGS2V4FN6RDT4847M2T
depends_on:
    - TSK-01MB1KNEKC7RXR3WJPF623NC62
    - TSK-01MB1KNETETX7YDGQ4E25PA206
    - TSK-01MB1KRBSS9K6BVANS1JDZB2A1
    - TSK-01MB1KV61WV2Q2XJZF7D5A0TZC
    - TSK-01MB1KV6PESRSW1CY9GJH2GBTZ
    - TSK-01MB1KV70HSZ0ZQVZEFVNYK1CA
    - TSK-01MB1KY6HFKK61HCW3HVF9NEX6
    - TSK-01MB1M16SXR8HJ0K00YY14X24G
    - TSK-01MB1M178H2M5JJ08EWS2MGMC0
    - TSK-01MB1M1851XASNAZKF0MQ1FVF5
result: 'Уровень 1 построен и наполнен через три подзадачи. validate_level1_route и векторное окружение проверяют безопасный старт, solid/one-way и отсутствие boss gate; load_level1 объединяет четырёх уникальных и одного общего врага, артефакт, чекпоинт, общий combat и retry; --level1-smoke подтверждает прохождение каждым из шести операторов с базовой экипировкой клавиатурой и геймпадом (925 ticks, 38 scenes). fmt/clippy и 242 workspace-теста пройдены; vertical-slice, level-loader и biome1 smoke зелёные. Коммиты: d340698, d4b5c7f, 1fabc7d.'
created_at: 2026-12-29T19:20:22.6839785Z
updated_at: 2026-12-30T09:37:03.5972914Z
completed_at: 2026-12-30T09:36:52.7879183Z
reopened_at: null
deleted_at: null
---

Создать обучающий маршрут с базовой платформенной геометрией, четырьмя уникальными и не более чем двумя общими типами врагов, первым артефактом, чекпоинтом и эвакуацией. Добавить векторное окружение по своду стиля. Критерий: уровень проходится каждым из шести операторов с базовой экипировкой и постепенно знакомит с правилами без обязательного босса.
