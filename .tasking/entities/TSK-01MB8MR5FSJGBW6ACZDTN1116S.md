---
schema: 1
id: TSK-01MB8MR5FSJGBW6ACZDTN1116S
kind: task
title: Подтвердить производительность больших карт и кроссплатформенность
priority: 2122
parent: STO-01MB8MKWYJKESXGJYSD4TJMQ12
depends_on:
    - TSK-01MB8MR4TNEG1RHTH3D7P5H758
created_at: 2027-01-01T12:49:14.2335209Z
updated_at: 2027-01-01T12:50:07.2785471Z
completed_at: null
reopened_at: null
deleted_at: null
---

Измерить наихудшие зоны больших карт и editor viewport/playtest при 1080p: CPU/GPU frame time, активные зоны/сущности, collision broadphase, draw calls, память и отсутствие роста ресурсов при переходах/retry. Прогнать production, все replay, editor resource/window/scenario smoke и 30+ manifest на Windows, Linux и macOS через CI и доступные ручные проверки, цель стабильные 60 FPS на согласованной минимальной конфигурации. Готово после повторных стандартных проверок workspace, успешных реальных сценариев и отчётов вне git.
