---
schema: 1
id: SUB-01MB37E6HKC53GZWAQT9JT63E2
kind: subtask
title: Создать векторные силуэты и телеграфы биома 4
priority: 30
parent: TSK-01MB1KV808MQWYVY8FZQESSW0W
result: 'Добавлен Biome4Visual с четырьмя уникальными силуэтами и детерминированными анимациями. Rammer имеет dash afterimages и shockwave ring, Climber — пружинные ноги и вертикальную стрелку, Catapult — moving arm, trajectory dots и ArcShell trails, Skater — drop-through chevrons и мины с делениями таймера. Состояния Telegraph/Attack/Hurt/Dead поддержаны без растров. Три теста проверяют уникальность mesh-сигнатур, тесселляцию атак в двух разрешениях и повторяемость shells/mines. Проверки: fmt/clippy, cargo test --workspace (266 тестов), --enemy-smoke и --vector-smoke. Коммит eb8211a.'
created_at: 2026-12-30T10:20:23.9878941Z
updated_at: 2026-12-30T10:39:49.1479532Z
completed_at: 2026-12-30T10:39:49.1479532Z
reopened_at: null
deleted_at: null
---

Добавить уникальные силуэты Rammer, Climber, Catapult и Skater, afterimages отскока, прыжок/вертикальные снаряды, баллистические траектории и drop-through/мины без растров. Проверить уникальность и тесселляцию состояний в двух разрешениях.

<!-- tasking-decompose:fingerprint=f3d918214d228cbc2286495ace10621e68f67e7757a19d5bb1a3e567a28bb618:index=1 -->
