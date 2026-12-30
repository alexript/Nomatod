---
schema: 1
id: TSK-01MB1KV8QY6R6KP514TNC91HKA
kind: task
title: Реализовать необязательного босса середины уровня 2
priority: 30
parent: STO-01MB1KJW99M4BN5A4440KBDW3D
depends_on:
    - TSK-01MB1KNEKC7RXR3WJPF623NC62
    - TSK-01MB1KV3AFVXR05DJJP2QGF4EG
    - TSK-01MB1KV6C9P48JWCBHPP4131X1
result: 'Необязательный трёхфазный босс уровня 2 полностью реализован и интегрирован: уникальная механика Relay Warden, векторные анимации, BossZone с проходимым верхним обходом, общий CombatWorld, награда Echo Coil и полный retry. Все три подзадачи закрыты. Проверки: fmt, clippy -D warnings, 278 unit-тестов, --boss2-smoke, --biome2-enemies-smoke, --enemy-smoke, --vector-smoke. Коммиты 1796ea5, aa7bda3, f1a2e4a.'
created_at: 2026-12-29T19:18:46.2706862Z
updated_at: 2026-12-30T11:39:24.0436632Z
completed_at: 2026-12-30T11:39:16.6031953Z
reopened_at: null
deleted_at: null
---

Добавить многофазного босса в ответвлении середины уровня с читаемыми телеграфами, собственным векторным исполнением и наградой-артефактом. Основной путь к эвакуации должен позволять избежать боя. Критерий: уровень завершается без победы над боссом, победа даёт заявленную награду, смерть и повторная попытка корректно сбрасывают бой.
