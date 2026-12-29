---
schema: 1
id: SUB-01MB2118AXT843M5BZ3WHW3QF9
kind: subtask
title: Реализовать данные и конечный автомат AI врагов
priority: 10
parent: TSK-01MB1KV6C9P48JWCBHPP4131X1
result: 'Реализован fixed-tick конечный автомат AI в crates/nomatod/src/enemy_ai.rs, коммит f22e372. AiParameters задаёт дальность/FOV, память, телеграфирование, длительности атаки/восстановления/урона и урон. EnemyAi покрывает Idle/Pursue/Telegraph/Attack/Recover/Hurt/Dead, line-of-sight через наблюдение, потерю цели, одно событие атаки с зафиксированной целью, shared DamagePacket/Health, invulnerability и смерть. Пять тестов проверяют сенсоры, память, телеграфирование/cooldown, урон и детерминизм. cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings и cargo test --workspace прошли: 135 тестов.'
created_at: 2026-12-29T23:09:13.9496923Z
updated_at: 2026-12-29T23:12:54.5559015Z
completed_at: 2026-12-29T23:12:54.5559015Z
reopened_at: null
deleted_at: null
---

Добавить конфигурации сенсоров и атак, обнаружение/потерю цели с памятью, состояния Idle/Pursue/Telegraph/Attack/Recover/Hurt/Dead, fixed-tick переходы и получение урона. Покрыть ограничения дальности/поля зрения/line of sight, телеграфирование и детерминизм тестами.
