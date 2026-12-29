---
schema: 1
id: TSK-01MB1KV6C9P48JWCBHPP4131X1
kind: task
title: Реализовать каркас поведения врагов
priority: 10
parent: STO-01MB1KJW99M4BN5A4440KBDW3D
depends_on:
    - TSK-01MB1KNECBR8KAZD4EY85B1S6P
    - TSK-01MB1KRB73ZAP6J2TM02QEB79P
    - TSK-01MB1KRCCP7A135AF2ZBV8W0NF
result: 'Каркас поведения врагов завершён тремя подзадачами. Коммиты: f22e372 — data-driven fixed-tick FSM, сенсоры range/FOV/LoS, память цели, Telegraph/Attack/Recover/Hurt/Dead и shared Health/Damage; 93945ea — Ground/Flying/Stationary на PlatformWorld, патруль/обрывы/прыжки/полёт, melee и projectile через CombatWorld; 7cb768a — уникальные векторные силуэты и debug/telegraph по DOC-01MB1TTCTZ8JMP3TX20P23GRKE, реальный --enemy-smoke. Все три архетипа работают в тестовой комнате; detect/lose/attack/death проверены, разные render schedules дают одинаковый результат. cargo fmt, clippy -D warnings и 144 unit-теста прошли; smoke завершился успешно с 9 атаками.'
created_at: 2026-12-29T19:18:43.8499822Z
updated_at: 2026-12-29T23:23:23.002717Z
completed_at: 2026-12-29T23:23:05.081652Z
reopened_at: null
deleted_at: null
---

Добавить состояния AI, обнаружение и потерю цели, телеграфирование атак, движение по платформам/в воздухе, ограничения сенсоров, получение урона и смерть. Поведения настраиваются данными и событиями fixed timestep. Критерий: наземный, летающий и стационарный прототипы работают в тестовой комнате; AI отлаживается визуально и не зависит от FPS.
