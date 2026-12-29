---
schema: 1
id: TSK-01MB1M1BECD1542Q7ADHV1TBEJ
kind: task
title: Сформировать автоматический регрессионный набор
priority: 20
parent: STO-01MB1KJXH723ACMP124N7Y2MSB
depends_on:
    - TSK-01MB1KNCQADKPN9D07VKET3M46
    - TSK-01MB1KV5QQT3RPM8CS31Q2RA9Y
    - TSK-01MB1KV9E99G0FZA5DTZ864N2N
    - TSK-01MB1KY8VCXZH4M8JPM1GMSEF9
    - TSK-01MB1KYA4D0JZCETCQG5AAKS0V
    - TSK-01MB1M1920MRKG76HP85ZX7GAG
created_at: 2026-12-29T19:22:05.6443401Z
updated_at: 2026-12-29T19:26:47.4184018Z
completed_at: null
reopened_at: null
deleted_at: null
---

Покрыть unit/integration-тестами fixed timestep, движение/коллизии, урон, всех операторов, совместимость, ограничения экипировки, сохранения, AI, локализацию, FM-синтез, схемы контента и долю уникальных врагов. Критерий: единая команда запускает проверки на трёх ОС, критические игровые инварианты защищены от регрессий.
