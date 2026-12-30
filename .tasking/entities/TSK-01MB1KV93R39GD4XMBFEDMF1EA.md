---
schema: 1
id: TSK-01MB1KV93R39GD4XMBFEDMF1EA
kind: task
title: Реализовать необязательного босса уровня 4
priority: 30
parent: STO-01MB1KJW99M4BN5A4440KBDW3D
depends_on:
    - TSK-01MB1KNEKC7RXR3WJPF623NC62
    - TSK-01MB1KV3AFVXR05DJJP2QGF4EG
    - TSK-01MB1KV6C9P48JWCBHPP4131X1
result: 'Необязательный босс уровня 4 полностью реализован и интегрирован: уникальный Forge Colossus на 320 HP, три фазы Arcane/Electric/Explosive с пониженным уроном остальных типов без иммунитета, рикошетные снаряды и радиальный залп, процедурное векторное исполнение, проходимый обход без боя, награда Adaptive Core и полный retry. Все три подзадачи закрыты. Проверки: fmt, clippy -D warnings, 288 unit-тестов, --boss4-smoke, --biome4-enemies-smoke, --enemy-smoke, --vector-smoke. Коммиты 3350d13, 5a2cb52, 7211e81.'
created_at: 2026-12-29T19:18:46.6488714Z
updated_at: 2026-12-30T12:14:09.0666149Z
completed_at: 2026-12-30T12:14:00.5148999Z
reopened_at: null
deleted_at: null
---

Добавить второго уникального босса в обходной зоне, с фазами, уязвимостями к разным специализациям и ценной наградой. Не блокировать достижение точки эвакуации победой. Критерий: босс масштабирует сложность относительно доступных артефактов, обход и завершение уровня без боя проверены.
