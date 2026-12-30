---
schema: 1
id: SUB-01MB3YCNYRABQWDTF0V46V5VSR
kind: subtask
title: Подключ playable-уровни к игровому циклу
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
depends_on:
    - SUB-01MB3ZFCJ5PP16FBS5AQVATGSX
created_at: 2026-12-30T17:01:31.4805026Z
updated_at: 2026-12-30T17:20:45.2110249Z
completed_at: null
reopened_at: null
deleted_at: null
---

Создать gameplay-сессию поверх существующих Level runtime/VerticalSliceRoom и механик операторов: fixed-tick реальный ввод, движение/прыжки/огонь/смена оружия/взаимодействие, смерть/retry, эвакуация и переход к результатам. Подключить векторное окружение, персонажей, врагов, боссов, VFX, камеру и HUD для всех пяти уровней без дублирования правил. Критерий: выбранный оператор управляется в окне клавиатурой и геймпадом, уровень можно пройти и повторить, FPS не меняет результат; interactive smoke и стандартные проверки проходят; результат закоммичен.
