---
schema: 1
id: SUB-01MB9SMCK4R6RKXB30RGQ2CJZA
kind: subtask
title: Применить и измерить безопасное ускорение сборки
priority: 20
parent: TSK-01MB8WZZQ3AHAKEBF5E1DVFX1P
depends_on:
    - SUB-01MB9SM0ZK41FAC5RDZEZFFHKD
created_at: 2027-01-01T23:33:47.7485114Z
updated_at: 2027-01-01T23:34:11.127068Z
completed_at: null
reopened_at: null
deleted_at: null
---

Вторая часть после baseline. По отчётам выбрать минимальные меры: dev debug info, codegen/linker, jobs/optional cache без обязательной внешней установки. Зафиксировать config/Cargo profiles/AGENTS, повторить одной методикой after и записать выигрыш по cold/incremental/check/clippy/test. Отклонить неэффективное числами. Не менять release и resource-e2e target isolation. Зелёные стандартные проверки и реальные game/editor smoke. Коммит.
