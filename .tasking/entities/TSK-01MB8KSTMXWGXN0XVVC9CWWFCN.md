---
schema: 1
id: TSK-01MB8KSTMXWGXN0XVVC9CWWFCN
kind: task
title: Определить JSON-схемы palette, material, mesh и model
priority: 2020
parent: STO-01MB8KPK44VD6A90AP24322KEF
depends_on:
    - TSK-01MB8KR7XGR43D25VMTZH70KBV
created_at: 2027-01-01T12:32:40.0935773Z
updated_at: 2027-01-01T12:36:48.9474559Z
completed_at: null
reopened_at: null
deleted_at: null
---

В `syringa_p::graphics::resources` определить serde-типы схемы 1 со стабильными ID для палитр, бестекстурных материалов/градиентов, indexed mesh, model parts/attachments/LOD и sockets. Задать каноническую сериализацию, bounds и явные запреты raster/texture fields; добавить компактные валидные примеры всех типов. Готово round-trip тестами, документацией полей и отсутствием зависимости движка от Nomatod.
