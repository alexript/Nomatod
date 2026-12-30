---
schema: 1
id: TSK-01MB1M1AV9W1FC47803GDS24HN
kind: task
title: Оптимизировать полный игровой кадр и загрузку уровней
priority: 30
parent: STO-01MB1KJXA5QV4PXD3A8XYZWHMN
depends_on:
    - TSK-01MB1KY8VCXZH4M8JPM1GMSEF9
    - TSK-01MB1KYCXWDGYZ24PZNW5ZCQN9
    - TSK-01MB1M18KKFRE76DDHMNHXCQ4J
created_at: 2026-12-29T19:22:05.0336205Z
updated_at: 2026-12-30T14:04:09.420623Z
completed_at: 2026-12-30T14:04:09.420623Z
reopened_at: null
deleted_at: null
---

Профилировать CPU/GPU/память на самых насыщенных сценах, устранить лишние аллокации и перестроения векторной геометрии, ограничить частицы и голоса, настроить бюджеты загрузки и frame time. Критерий: согласованные целевые FPS и время загрузки соблюдаются на минимальной конфигурации, рост уровня не вызывает неограниченное потребление ресурсов.
