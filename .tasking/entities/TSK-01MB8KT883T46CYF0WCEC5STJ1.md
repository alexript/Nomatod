---
schema: 1
id: TSK-01MB8KT883T46CYF0WCEC5STJ1
kind: task
title: Добавить редактор эффектов/биомов и сквозные smoke редактора
priority: 2035
parent: STO-01MB8KPM0ZFZ1Q8Y1JE0RPTTF9
depends_on:
    - TSK-01MB8KRFKJ0CS017H5PQYYK9PA
    - TSK-01MB8KSZBWBHRXTP42ZTECRWVQ
    - TSK-01MB8KT4WPVH6H2DE2P8EB4BDN
    - TSK-01MB8KT5XV58MZRQP4KA3VW3R5
created_at: 2027-01-01T12:32:54.0192437Z
updated_at: 2027-01-01T12:37:03.2018775Z
completed_at: null
reopened_at: null
deleted_at: null
---

Реализовать emitter/ribbon/mesh частицы, quality tiers, telegraphs, tile kit, три фоновых слоя и компоновку тестовой сцены биома. Добавить `--resource-smoke`, `--window-smoke`, `--scenario-smoke` и `--ui-snapshot`: создать/изменить каждый resource kind, атомарно сохранить копию проекта, перечитать строгим валидатором, пересобрать probe/игру и проверить embedded результат. Готово отчётом и PNG/SVG реальных кадров в `target/visual-diagnostics/editor/`, исходный `--project` не меняется.
