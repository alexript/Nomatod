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
result: 'Сформирован единый автоматический регрессионный набор: cargo run -p nomatod -- --regression-smoke выполняет 25 headless сценариев за ~8 секунд после сборки. Покрыты fixed timestep/FPS independence, движение и коллизии, урон, все операторы и уровни, совместимость и ограничения экипировки, сохранения и восстановление, AI всех биомов и боссов, локализация/UI, схемы контента, доля уникальных врагов и FM sequencer transitions. Оконный animation smoke и аудиодевайсные smoke остаются отдельными; дублирующие тяжёлые UI-сценарии исключены после проверки времени выполнения. Команда добавлена в CI на Windows, Linux и macOS вместе с fmt, clippy и cargo test --workspace. Все 299 unit-тестов, clippy -D warnings и итоговый regression запуск прошли. Коммит 7d02034.'
created_at: 2026-12-29T19:22:05.6443401Z
updated_at: 2026-12-30T13:07:25.1455336Z
completed_at: 2026-12-30T13:07:25.1455336Z
reopened_at: null
deleted_at: null
---

Покрыть unit/integration-тестами fixed timestep, движение/коллизии, урон, всех операторов, совместимость, ограничения экипировки, сохранения, AI, локализацию, FM-синтез, схемы контента и долю уникальных врагов. Критерий: единая команда запускает проверки на трёх ОС, критические игровые инварианты защищены от регрессий.
