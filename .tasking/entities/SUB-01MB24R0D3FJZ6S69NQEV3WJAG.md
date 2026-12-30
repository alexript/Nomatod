---
schema: 1
id: SUB-01MB24R0D3FJZ6S69NQEV3WJAG
kind: subtask
title: Расширить схему и компиляцию декларативных уровней
priority: 10
parent: TSK-01MB1KY3R9MH09TD9ZY08RF4FD
result: Расширена схема Level и добавлен CompiledLevel, коммит 6af5090. player_spawn и visual_layers имеют serde defaults для старого JSON; visual layers содержат Background/World/Vfx VectorAppearance. Validator проверяет entrance/extraction/spawns в bounds и vector appearances вместе с существующими encounters/interactives/rewards refs. CompiledLevel собирает Solid/OneWay/Hazard geometry в PlatformWorld, создаёт WorldInteractions, player Aabb, EnemySpawn encounter plan и visual layer data без map-specific code; malformed geometry возвращает LevelCompileError с path. Два теста покрывают компиляцию/support и диагностику. Все стандартные проверки и 177 тестов прошли.
created_at: 2026-12-30T00:14:05.2194811Z
updated_at: 2026-12-30T00:17:42.0747534Z
completed_at: 2026-12-30T00:17:42.0747534Z
reopened_at: null
deleted_at: null
---

Добавить player_spawn и векторные visual layers к существующим geometry/spawns/interactives/extraction. Валидировать границы, вход/выход, ссылки и appearances. Создать CompiledLevel, который собирает PlatformWorld, WorldInteractions, spawn и encounter plan только из Level без кода конкретной карты.

<!-- tasking-decompose:fingerprint=793fdc02db0334c23982d7e038fcc36ac10fb73d6e33b503c4832f68b0b6c7f7:index=0 -->
