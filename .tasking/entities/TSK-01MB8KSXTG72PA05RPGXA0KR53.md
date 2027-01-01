---
schema: 1
id: TSK-01MB8KSXTG72PA05RPGXA0KR53
kind: task
title: Реализовать строгий валидатор визуальных ресурсов и запрет растра
priority: 2022
parent: STO-01MB8KPK44VD6A90AP24322KEF
depends_on:
    - TSK-01MB8KSTMXWGXN0XVVC9CWWFCN
    - TSK-01MB8KSVHG51H5JX2EC0PBCW62
created_at: 2027-01-01T12:32:43.3446382Z
updated_at: 2027-01-01T12:36:51.7309326Z
completed_at: null
reopened_at: null
deleted_at: null
---

Проверять schema version, уникальность ID, все ссылки, finite/range значения, индексы, вырожденные треугольники, winding/normals/bounds, material/part/bone/clip compatibility, покрытие manifest и budgets. Добавить аудит игровых каталогов и embedded metadata на запрещённые растровые расширения, texture/sprite/atlas/bitmap поля и внешние runtime-зависимости. Готово тестами на каждый класс ошибки, lenient списком ошибок для редактора и строгой production загрузкой без panic.
