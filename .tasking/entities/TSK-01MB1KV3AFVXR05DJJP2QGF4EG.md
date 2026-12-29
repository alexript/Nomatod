---
schema: 1
id: TSK-01MB1KV3AFVXR05DJJP2QGF4EG
kind: task
title: Реализовать модель артефактов и совместимости
priority: 10
parent: STO-01MB1KJW2WFSX1X7N3K2MT030D
depends_on:
    - TSK-01MB1KNCHK3SCWG50R1XNNSJGF
    - TSK-01MB1KRC2NEPSTKS07MK03HCYG
    - TSK-01MB1KRCCP7A135AF2ZBV8W0NF
result: 'Добавлен nomatod::artifacts с ArtifactDefinition/Slot, quality power, CompatibilityFeedback с localization keys, ArtifactEvaluation, Loadout, OperatorStats и ArtifactRegistry. Registry строится из ContentBundle, связывает weapon artifact с damage type, выводит Offense/Defense/Mobility/Utility из модификаторов и хранит owned weapons. evaluate учитывает operator specialization и явную compatibility; equip заменяет слот и отклоняет zero compatibility/no effect с feedback. operator_stats применяет Add/Multiply с effective_power; weapon_packet использует ту же оценку и shot charge multiplier. Добавлены 4 unit-теста: definitions/quality/feedback, inventory stats, slot replace/useless combos, combat packet с общим multiplier. Пройдены fmt, Clippy -D warnings и cargo test --workspace (70 passed).'
created_at: 2026-12-29T19:18:40.7194406Z
updated_at: 2026-12-29T21:52:19.3406281Z
completed_at: 2026-12-29T21:52:19.3406281Z
reopened_at: null
deleted_at: null
---

Описать артефакты как оружие и улучшения с качеством, силой, типом урона, слотами и совместимостью по операторам. Связать эффективность с профилем Nomatod и специализацией, исключить бесполезные комбинации без обратной связи. Критерий: одни и те же правила применяются в инвентаре и бою, расчёт итоговых параметров покрыт тестами.
