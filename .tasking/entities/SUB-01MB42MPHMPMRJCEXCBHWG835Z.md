---
schema: 1
id: SUB-01MB42MPHMPMRJCEXCBHWG835Z
kind: subtask
title: Подключить уровень 5 к campaign room
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
depends_on:
    - SUB-01MB42MPHMPMRJCEXCBF57HJPZ
result: 'Biome5Encounter подключён к общей CampaignRoom/GameplaySession с shared CombatWorld, врагами, pickups/checkpoint, Field Kit и общей эвакуацией. Добавлены step_level_with_combat и retry с сохранением Level; campaign room обрабатывает попадания по Biome5 врагам и пересоздаёт encounter при retry. GameplaySession теперь выбирает все пять стабильных level id через одну реализацию. Production-тест подтверждает запуск level.biome5, retry и переход Results → CampaignComplete после Continue; полный UI-маршрут использует production-сессии всех уровней. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (227 Nomatod, 103 syringa-p, 4 doctest); --level5-smoke; --campaign-routes-smoke (30 completions); --campaign-acceptance-smoke; --window-smoke. Коммит e6fd141.'
created_at: 2026-12-30T18:15:48.5320767Z
updated_at: 2026-12-30T18:47:24.7909943Z
completed_at: 2026-12-30T18:47:24.7909943Z
reopened_at: null
deleted_at: null
---

Добавить Biome5Encounter в общую CampaignRoom/GameplaySession с полным fixed-tick вводом, боем, pickups/checkpoint, Field Kit, смертью/retry, эвакуацией и CampaignComplete. Критерий: level.biome5 запускается в production application и имеет воспроизводимый маршрут к эвакуации, retry восстанавливает encounter, все пять уровней работают через общую сессию, валидаторы и стандартные проверки проходят; результат закоммичен.

<!-- tasking-decompose:fingerprint=6bc5f28f88747fc395603f46e4a187bb62925c35ebac91d0c9736d4c6b68b25b:index=3 -->
