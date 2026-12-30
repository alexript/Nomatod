---
schema: 1
id: TSK-01MB1KV5DB7PRVRX84KHBZKMN8
kind: task
title: Реализовать инвентарь и правила смены экипировки
priority: 10
parent: STO-01MB1KJW2WFSX1X7N3K2MT030D
depends_on:
    - TSK-01MB1KRB73ZAP6J2TM02QEB79P
    - TSK-01MB1KRBGZYSJ6YH3QHY2GKTJV
    - TSK-01MB1KV3AFVXR05DJJP2QGF4EG
created_at: 2026-12-29T19:18:42.8590431Z
updated_at: 2026-12-30T00:12:47.5756043Z
completed_at: 2026-12-30T00:12:47.5756043Z
reopened_at: null
deleted_at: null
---

Добавить общий найденный арсенал бригады и экипировку шести Nomatod. Активный оператор может менять апгрейд/оружие в любой момент уровня; остальных — только между уровнями. Смена оператора во время уровня запрещена. Критерий: ограничения соблюдаются и в UI, и в игровой логике, смена оружия корректно обновляет текущую атаку и ресурсы.
