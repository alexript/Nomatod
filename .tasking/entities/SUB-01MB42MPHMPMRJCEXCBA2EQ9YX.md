---
schema: 1
id: SUB-01MB42MPHMPMRJCEXCBA2EQ9YX
kind: subtask
title: Выделить общую campaign room и подключить уровень 2
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
result: 'VerticalSliceRoom расширен до общей campaign room: CompiledLevel/LevelSession/CombatWorld/Inventory используются для уровней 1 и 2, common enemy стал optional, добавлены Biome2Encounter и shared-combat шаг без двойного обновления врагов. Добавлены попадания по Biome2 врагам и Relay Warden, retry пересоздаёт encounter, эвакуация использует общие interactions/results. GameplaySession выбирает level.vertical_slice или level.biome2 по стабильному ID из CampaignFlow и возвращает диагностику для неподдержанных уровней. Production-тест подтверждает запуск level.biome2, retry со сбросом encounter и эвакуацию; прежние UI и level1 тесты сохранены. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (224 Nomatod, 103 syringa-p, 4 doctest); --level1-smoke; --level2-smoke; --window-smoke. Коммит b5e8695.'
created_at: 2026-12-30T18:15:48.5320767Z
updated_at: 2026-12-30T18:29:01.1692547Z
completed_at: 2026-12-30T18:29:01.1692547Z
reopened_at: null
deleted_at: null
---

Обобщить существующий VerticalSliceRoom в production CampaignRoom с общими CompiledLevel, LevelSession, CombatWorld, InputSnapshot, инвентарём, смертью/retry и результатами, не меняя поведение уровня 1. Подключить Biome2Encounter и level.biome2 к GameplaySession с выбором по CampaignFlow. Критерий: уровни 1 и 2 работают через одну базовую реализацию, уровень 2 запускается и эвакуируется в production application, retry восстанавливает Biome2Encounter и inventory, существующие level1/level2 валидаторы и стандартные проверки проходят; результат закоммичен.

<!-- tasking-decompose:fingerprint=6bc5f28f88747fc395603f46e4a187bb62925c35ebac91d0c9736d4c6b68b25b:index=0 -->
