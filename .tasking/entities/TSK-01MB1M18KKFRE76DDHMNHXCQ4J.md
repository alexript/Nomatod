---
schema: 1
id: TSK-01MB1M18KKFRE76DDHMNHXCQ4J
kind: task
title: Связать игровые события с анимацией, VFX и FM-звуком
priority: 20
parent: STO-01MB1KJXA5QV4PXD3A8XYZWHMN
depends_on:
    - TSK-01MB1KNECBR8KAZD4EY85B1S6P
    - TSK-01MB1KNEKC7RXR3WJPF623NC62
    - TSK-01MB1KRBSS9K6BVANS1JDZB2A1
    - TSK-01MB1KY6WV7Z83SGH25GDYSNSX
    - TSK-01MB1KY790YV9TEV7ZMS0YKE19
    - TSK-01MB1KY7M9MP6A16GPFZGSMWPQ
    - TSK-01MB1KY830TYBAGBRZ8PKS2WK8
    - TSK-01MB1KY8EASSFEEEH2P0BEEFMT
    - TSK-01MB1KYBWFBTZVYQVYFA9VQ54A
    - TSK-01MB1KYCFPBEE1REM9P893FVNG
    - TSK-01MB1M1851XASNAZKF0MQ1FVF5
result: 'Игровые события полностью связаны с анимацией, векторными частицами, фильтрами, динамическими тенями, FM SFX и музыкой. Шесть специализаций имеют различимые атаки, BossEngaged и Evacuated переключают FM-сигналы, все эффекты генерируются в реальном времени без запечённых изображений/аудио. Сквозной smoke подтверждает реальные события и идентичный игровой результат при high/zero effects. Обе подзадачи закрыты. Проверки: fmt, clippy, 305 unit-тестов, regression из 27 headless сценариев. Коммиты 406e74b и 1ebfd23.'
created_at: 2026-12-29T19:22:02.7391619Z
updated_at: 2026-12-30T13:34:41.6245312Z
completed_at: 2026-12-30T13:34:31.3196656Z
reopened_at: null
deleted_at: null
---

Интегрировать события движения, атак, попаданий, AI, артефактов, боссов, UI и эвакуации с векторной пластикой, частицами, фильтрами, тенями, музыкой и SFX. Критерий: обратная связь своевременна и различима для всех шести специализаций, эффекты не влияют на исход симуляции и не используют запечённые изображения/аудио.
