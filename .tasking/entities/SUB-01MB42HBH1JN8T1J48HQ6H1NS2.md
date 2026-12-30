---
schema: 1
id: SUB-01MB42HBH1JN8T1J48HQ6H1NS2
kind: subtask
title: Подключить механики операторов и смену оружия
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
depends_on:
    - SUB-01MB42MPHMPMRJCEXCBHWG835Z
result: Механики разделены на общую смену оружия/улучшений и шесть уникальных operator special systems.
created_at: 2026-12-30T18:13:58.9452265Z
updated_at: 2026-12-30T18:48:07.2327573Z
completed_at: 2026-12-30T18:48:07.2327573Z
reopened_at: null
deleted_at: null
---

Интегрировать существующие механики шести операторов в общую GameplaySession для всех пяти уровней: специальные действия, особенности огня/ближнего боя/дронов, weapon next/previous и применение улучшений через InputSnapshot. Сохранять запрет смены оператора во время попытки и совместимость артефактов. Критерий: каждый оператор использует свою механику через клавиатуру и геймпад, смена оружия меняет реальные выстрелы/характеристики, fixed-tick тесты и стандартные проверки проходят; результат закоммичен.

<!-- tasking-decompose:fingerprint=c16aa42d07edf96da69532117d502db0f5d981993fbc68a09ca2cd5824255c72:index=1 -->
