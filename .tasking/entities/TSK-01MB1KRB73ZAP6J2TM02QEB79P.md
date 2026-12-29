---
schema: 1
id: TSK-01MB1KRB73ZAP6J2TM02QEB79P
kind: task
title: Реализовать здоровье, урон, смерть и возрождение
priority: 10
parent: STO-01MB1KJVRZKP83EVAAPV3JXMXZ
depends_on:
    - TSK-01MB1KRAN58FXC5R8BTNWRMA3Q
result: 'Добавлен nomatod::health с Health, DamageOutcome, ContactDamage, PlayerLife/DeathCause, Checkpoint, LevelRuntime и LevelSession. Урон блокируется в invulnerability ticks; contact damage задаёт направленный knockback через OperatorMovement. Реализованы смерть от урона/падения, checkpoint activation, respawn с reset transient runtime и restart_attempt с полной очисткой collected/defeated/tick и начальным checkpoint. Respawn происходит в текущем приложении, attempts сохраняется; полный retry увеличивает attempts. Добавлены 5 unit-тестов: неуязвимость, одинаковые правила при разных run_speed операторов, смертельный урон/checkpoint, падение/respawn, полный restart. Пройдены cargo fmt, Clippy -D warnings и cargo test --workspace (43 passed).'
created_at: 2026-12-29T19:17:10.4991255Z
updated_at: 2026-12-29T21:14:32.8547037Z
completed_at: 2026-12-29T21:14:32.8547037Z
reopened_at: null
deleted_at: null
---

Добавить HP, контактный урон, неуязвимость после попадания, отбрасывание, смерть/падение, контрольные точки и повторную попытку без перезапуска приложения. Критерий: правила одинаково работают для всех операторов, состояние уровня корректно сбрасывается, невозможно получить повторный урон в период неуязвимости.
