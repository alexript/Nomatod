---
schema: 1
id: SUB-01MB41QP6DVGE7AVAJV6V59NE1
kind: subtask
title: Подключить все уровни и механики операторов
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
depends_on:
    - SUB-01MB41QP6DVGE7AVAJV5628X1V
result: Задача разделена на адаптеры уровней 2–5 и подключение механик шести операторов/смены оружия.
created_at: 2026-12-30T17:59:57.901475Z
updated_at: 2026-12-30T18:13:58.969417Z
completed_at: 2026-12-30T18:13:58.969417Z
reopened_at: null
deleted_at: null
---

Расширить GameplaySession на уровни 2–5 через существующие Level runtime, не создавая параллельные правила. Подключить механики шести операторов, смену оружия/улучшений и взаимодействия, смерть/retry/эвакуацию и награды для всех уровней. Критерий: каждый из пяти уровней запускается выбранным оператором и имеет reproducible route к эвакуации, operator mechanics и weapon switching работают через реальные InputSnapshot, валидаторы и стандартные проверки проходят; результат закоммичен.

<!-- tasking-decompose:fingerprint=aaa422107cc5e45ea8784a33811dff6088dab258b20113e90254ae2f34f43daa:index=1 -->
