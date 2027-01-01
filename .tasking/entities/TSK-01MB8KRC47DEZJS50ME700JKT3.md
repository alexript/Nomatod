---
schema: 1
id: TSK-01MB8KRC47DEZJS50ME700JKT3
kind: task
title: Добавить объёмные mesh-примитивы и ортографическую 2.5D-камеру
priority: 2010
parent: STO-01MB8KPJ83NXX4XRYBA2KRJM65
depends_on:
    - TSK-01MB8KR7XGR43D25VMTZH70KBV
created_at: 2027-01-01T12:31:52.4552164Z
updated_at: 2027-01-01T12:36:38.3403012Z
completed_at: null
reopened_at: null
deleted_at: null
---

В `syringa-p` реализовать независимые от игры типы indexed triangle mesh, position/normal/color/part data, bounds, Transform3/костные преобразования и ортографическую камеру для XY-геймплея с Z-глубиной. Обеспечить согласованную winding, нормали, culling и единицы измерения по разделам 4–5 свода. Готово unit-тестами на корректные mesh/ошибки данных и headless построением сцены без игровых типов в API.
