---
schema: 1
id: TSK-01MB1KY9NCHHG38BZS0TSW0NC8
kind: task
title: Реализовать кроссплатформенный аудиовывод и микшер
priority: 10
parent: STO-01MB1KJWQX4YB0F0VQQE5HGMCJ
depends_on:
    - TSK-01MB1KNCD0V4R75BZW6XQCXEGD
    - TSK-01MB1KNCWMF262RQNHW0M2S52M
created_at: 2026-12-29T19:20:25.5162184Z
updated_at: 2026-12-29T22:05:02.8901452Z
completed_at: 2026-12-29T22:05:02.8901452Z
reopened_at: null
deleted_at: null
---

В syringa-p добавить аудиопоток для Windows/Linux/macOS, стерео-микшер музыки и SFX, громкость/отключение, обработку underrun и независимость игрового темпа от аудиочастоты. Критерий: тестовый сигнал воспроизводится без щелчков и накопления задержки, смена устройства/пауза не приводит к сбою игры.
