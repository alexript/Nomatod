---
schema: 1
id: SUB-01MB3K9CX7MG7NCDDPZ9FNX7WD
kind: subtask
title: Добавить frame-performance smoke и regression
priority: 30
parent: TSK-01MB1M1AV9W1FC47803GDS24HN
depends_on:
    - SUB-01MB3K9CX7MG7NCDDPZ6R5MF40
result: 'Добавлен --frame-performance-smoke: 128 объектов дают 0 rebuild после warmup (~0.21ms build), 64 emitters насыщают лимит 512/512 частиц с 0 аллокаций и ~0.075ms/tick после добавления O(1) счётчиков world/ui, 25 компиляций пяти уровней (~0.017ms каждая). Budgets: cached build <=16.67ms, particles <=2ms, compile <=50ms. Отчёт включает mesh vertices и dropped particles; сценарий добавлен в regression (29 headless scenarios). Проверки: fmt, clippy -D warnings, cargo test --workspace (305 тестов), regression и real vector smoke. Коммит 7f5f3ae.'
created_at: 2026-12-30T13:47:29.57523Z
updated_at: 2026-12-30T14:04:09.420623Z
completed_at: 2026-12-30T14:04:09.420623Z
reopened_at: null
deleted_at: null
---

Добавить frame-performance smoke: cached mesh rebuild=0, 64 emitters/512 particles, bounded allocations и время, compile пяти уровней, regression и отчёт CPU/mesh/memory.

<!-- tasking-decompose:fingerprint=5b139c5c1fb49576d7c4ac50f72ec41f5564a3d0d9e93b208072304f75cb4da7:index=1 -->
