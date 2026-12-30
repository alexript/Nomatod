---
schema: 1
id: TSK-01MB1KY8VCXZH4M8JPM1GMSEF9
kind: task
title: Добавить валидатор проходимости и наполнения уровней
priority: 20
parent: STO-01MB1KJWGS2V4FN6RDT4847M2T
depends_on:
    - TSK-01MB1KRAN58FXC5R8BTNWRMA3Q
    - TSK-01MB1KY3R9MH09TD9ZY08RF4FD
    - TSK-01MB1KY6WV7Z83SGH25GDYSNSX
    - TSK-01MB1KY790YV9TEV7ZMS0YKE19
    - TSK-01MB1KY7M9MP6A16GPFZGSMWPQ
    - TSK-01MB1KY830TYBAGBRZ8PKS2WK8
    - TSK-01MB1KY8EASSFEEEH2P0BEEFMT
result: 'Добавлен общий валидатор проходимости и наполнения кампании. Он проверяет старт и supporting geometry, чекпоинты, соответствие наград pickups, границы, extraction, spawn counts и ссылки encounter/boss, а также вызывает специализированные валидаторы уровней 1–5 и общий enemy validator. --campaign-routes-smoke выполняет 30 воспроизводимых fixed-tick прохождений: шесть операторов на каждом из пяти уровней (925/996/996/1079/996 ticks по уровням), и negative structural check. Unit-тесты отдельно подтверждают диагностику отсутствующего checkpoint, unknown enemy и заблокированной геометрии. Проверка добавлена в CI на трёх ОС. Проверки: fmt, clippy -D warnings, cargo test --workspace (299 тестов), campaign-routes/campaign-enemies smoke. Коммит da271aa.'
created_at: 2026-12-29T19:20:24.6841944Z
updated_at: 2026-12-30T12:55:39.3984815Z
completed_at: 2026-12-30T12:55:39.3984815Z
reopened_at: null
deleted_at: null
---

Проверять наличие старта, чекпоинтов, артефактов и эвакуации, допустимые размеры/границы, связность основного пути по параметрам движения и корректность encounter-ссылок. Дополнить автоматическими smoke-проходами или воспроизводимыми input-записями. Критерий: типовые блокеры прохождения обнаруживаются до ручной приёмки, каждый уровень имеет воспроизводимый сценарий завершения.
