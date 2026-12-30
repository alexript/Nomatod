---
schema: 1
id: SUB-01MB42MPHMPMRJCEXCBDE81VNC
kind: subtask
title: Подключить уровень 3 к campaign room
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
depends_on:
    - SUB-01MB42MPHMPMRJCEXCBA2EQ9YX
result: 'Biome3Encounter подключён к общей CampaignRoom/GameplaySession с shared CombatWorld, врагами, pickups/checkpoint, эвакуацией и наградами через общие interactions/inventory. Добавлены step_level_with_combat и retry с сохранением Level в encounter; общий шаг комнаты обрабатывает попадания по Biome3 врагам и пересоздаёт encounter при retry. GameplaySession выбирает level.biome3 по стабильному ID. Production-тест проходит разблокировку и запуск уровня 3, проверяет сброс encounter после смерти/retry и эвакуацию в Results. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (225 Nomatod, 103 syringa-p, 4 doctest); --level3-smoke; --window-smoke. Коммит 786a9d1.'
created_at: 2026-12-30T18:15:48.5320767Z
updated_at: 2026-12-30T18:35:32.6210399Z
completed_at: 2026-12-30T18:35:32.6210399Z
reopened_at: null
deleted_at: null
---

Добавить Biome3Encounter в общую CampaignRoom/GameplaySession с полным fixed-tick вводом, боем, pickups/checkpoint, наградами, смертью/retry и эвакуацией. Критерий: level.biome3 запускается в production application и имеет воспроизводимый маршрут к эвакуации, retry восстанавливает encounter, существующие level3 validators и стандартные проверки проходят; результат закоммичен.

<!-- tasking-decompose:fingerprint=6bc5f28f88747fc395603f46e4a187bb62925c35ebac91d0c9736d4c6b68b25b:index=1 -->
