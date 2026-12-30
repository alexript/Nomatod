---
schema: 1
id: SUB-01MB364C40TVA9JJVGGG8C4NHK
kind: subtask
title: Создать векторные силуэты и телеграфы биома 3
priority: 30
parent: TSK-01MB1KV7NT50PTAJFGXZHVJVCH
result: 'Добавлен Biome3Visual с четырьмя уникальными силуэтами и детерминированными анимациями. Bulwark/Prism имеют направленную shield geometry и трещины, Orbit — вращающиеся узлы/траектории и 4 кольца, Spiker — animated crown, 4 telegraph области и pending spikes с делениями задержки. Состояния Telegraph/Attack/Hurt/Dead поддержаны без растров. Три теста проверяют уникальность mesh-сигнатур, тесселляцию атак в двух разрешениях и повторяемость pending spikes. Проверки: fmt/clippy, cargo test --workspace (257 тестов), --enemy-smoke и --vector-smoke. Коммит 8812ede.'
created_at: 2026-12-30T09:57:33.4401858Z
updated_at: 2026-12-30T10:13:05.2775138Z
completed_at: 2026-12-30T10:13:05.2775138Z
reopened_at: null
deleted_at: null
---

Добавить различимые силуэты Bulwark, Prism, Orbit и Spiker, направленную геометрию защиты, орбитальные траектории, радиальные залпы и последовательные шипы без растров. Проверить процедурные анимации, уникальность и тесселляцию состояний в двух разрешениях.

<!-- tasking-decompose:fingerprint=aa3e191687c5b9cfe55edffb7ca834fc7a9c2757e9cff6da5a59c4fcf17906b9:index=1 -->
