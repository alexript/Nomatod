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
related_to:
    - TSK-01MB5QXZEYRXQ1WHT5YPQNAPWA
    - TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
    - TSK-01MB5R8HCZ5AS80MZF1XR534G4
result: 'Кроссплатформенный аудиовывод реализован тремя подзадачами. Коммиты: 695f520 (preallocated stereo music/SFX mixer), 24d7026 (cpal f32/i16/u16 stream, SPSC commands, scratch без аллокаций, pause/resume), 1e1021e (offline+real audio smoke). Реальный сигнал воспроизведён на Windows Qualcomm Audio Adapter 48 kHz stereo; volume/mute, pause/resume и остановка голосов прошли без stream errors. Offline сравнение разных callback chunk sizes подтвердило отсутствие накопления задержки, клиппинга и недопустимых discontinuities. Все 77 тестов и стандартные проверки прошли.'
created_at: 2026-12-29T19:20:25.5162184Z
updated_at: 2026-12-31T09:53:33.3270378Z
completed_at: 2026-12-29T22:05:02.8901452Z
reopened_at: null
deleted_at: null
---

В syringa-p добавить аудиопоток для Windows/Linux/macOS, стерео-микшер музыки и SFX, громкость/отключение, обработку underrun и независимость игрового темпа от аудиочастоты. Критерий: тестовый сигнал воспроизводится без щелчков и накопления задержки, смена устройства/пауза не приводит к сбою игры.
