---
schema: 1
id: SUB-01MB1VWJBS1Z2GY042ZNHJ0YDM
kind: subtask
title: Реализовать состояние оружия, скорострельность и энергию
priority: 10
parent: TSK-01MB1KRCCP7A135AF2ZBV8W0NF
depends_on:
    - SUB-01MB1VWJBS1Z2GY042ZK5E4969
result: 'Добавлены WeaponConfig, WeaponInput, ShotCommand и WeaponRuntime. SemiAutomatic требует новый press, Automatic стреляет по tick cooldown, Burst выдаёт каждый burst_index один раз и ждёт новый press, Charge накапливает до charge_ticks и выстреливает на release с charge level/damage multiplier. Энергия восстанавливается на tick и атомарно списывается try_shot; sequence монотонен. Добавлены 6 unit-тестов: semi release/cooldown, automatic rate, energy+recovery, burst, charge, одинаковые команды при 60/10 FPS через FixedClock. Исправлены ожидания тестов под 100 fixed ticks в секунду и recovery перед выстрелом. Пройдены fmt, Clippy -D warnings и cargo test --workspace (59 passed).'
created_at: 2026-12-29T21:39:17.4976495Z
updated_at: 2026-12-29T21:44:53.6883938Z
completed_at: 2026-12-29T21:44:53.6883938Z
reopened_at: null
deleted_at: null
---

Добавить WeaponRuntime с fixed-tick cooldown, SemiAutomatic/Automatic/Burst/Charge, энергией и восстановлением, charge levels и детерминированными командами выстрела. Unit-тесты должны проверять задержки, отпускание кнопки, burst и независимость от FPS.

<!-- tasking-decompose:fingerprint=60577b08bb7911cb4d2b6c673717799a044ccf43f675f6880a0287e5a57e7a94:index=1 -->
