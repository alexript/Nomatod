---
schema: 1
id: SUB-01MB42MPHMPMRJCEXCBF57HJPZ
kind: subtask
title: Подключить уровень 4 к campaign room
priority: 40
parent: TSK-01MB3YB9Y80D0R2VBNZ03Y1M6P
depends_on:
    - SUB-01MB42MPHMPMRJCEXCBDE81VNC
result: 'Biome4Encounter и Forge Colossus подключены к общей CampaignRoom/GameplaySession с shared CombatWorld, врагами, pickups/checkpoint, наградами и общей эвакуацией. Добавлен step_level_with_combat без двойного шага врагов; campaign room обрабатывает попадания по Biome4 врагам и боссу, retry пересоздаёт encounter и восстанавливает босса. GameplaySession выбирает level.biome4 по стабильному ID. Production-тест подтверждает запуск, retry с 320 HP у Forge Colossus и эвакуацию при живом боссе. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (226 Nomatod, 103 syringa-p, 4 doctest); --level4-smoke; --boss4-smoke; --window-smoke. Коммит 1c2671e.'
created_at: 2026-12-30T18:15:48.5320767Z
updated_at: 2026-12-30T18:41:06.073246Z
completed_at: 2026-12-30T18:41:06.073246Z
reopened_at: null
deleted_at: null
---

Добавить Biome4Encounter и optional boss Forge Colossus в общую CampaignRoom/GameplaySession с боем, pickups/checkpoint, наградами, смертью/retry и эвакуацией без обязательного boss gate. Критерий: level.biome4 запускается в production application и имеет воспроизводимый маршрут к эвакуации, retry восстанавливает encounter/boss, существующие level4 validators и стандартные проверки проходят; результат закоммичен.

<!-- tasking-decompose:fingerprint=6bc5f28f88747fc395603f46e4a187bb62925c35ebac91d0c9736d4c6b68b25b:index=2 -->
