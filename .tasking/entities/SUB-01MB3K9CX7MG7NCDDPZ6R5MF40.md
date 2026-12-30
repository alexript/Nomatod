---
schema: 1
id: SUB-01MB3K9CX7MG7NCDDPZ6R5MF40
kind: subtask
title: Устранить повторные аллокации кадра
priority: 30
parent: TSK-01MB1M1AV9W1FC47803GDS24HN
result: 'Устранены повторные аллокации кадра: LayeredScene использует общие lyon Fill/StrokeTessellator, не создаёт layer ID vectors, заранее резервирует mesh/draw_order; Scene поддерживает tessellate_with; ParticleSystem хранит pending_emissions с постоянной capacity EMITTER_LIMIT вместо Vec на каждый tick. Общий performance allocation counter вынесен для следующего frame smoke. Проверки: fmt, clippy -D warnings, cargo test --workspace (305 тестов), audio-performance smoke сохраняет 0 callback allocations. Коммит 582b2a3.'
created_at: 2026-12-30T13:47:29.57523Z
updated_at: 2026-12-30T13:56:18.290821Z
completed_at: 2026-12-30T13:56:18.290821Z
reopened_at: null
deleted_at: null
---

Устранить повторные аллокации: LayeredScene без layer ID vectors и с reserve mesh/draw_order, общие lyon tessellators, ParticleSystem pending emissions с постоянной capacity.

<!-- tasking-decompose:fingerprint=5b139c5c1fb49576d7c4ac50f72ec41f5564a3d0d9e93b208072304f75cb4da7:index=0 -->
