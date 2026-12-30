---
schema: 1
id: SUB-01MB3AKXE9TCQKGS3YHBWER5EM
kind: subtask
title: Реализовать трёхфазную механику босса Relay Warden
priority: 30
parent: TSK-01MB1KV8QY6R6KP514TNC91HKA
result: 'Добавлены boss_relay_warden.json и OptionalBoss с тремя фазами: dash и melee, 4 радиальные области после 60% HP, 3 быстрые области и 24-tick уязвимое окно после 30% HP. Используются общие EnemyActor/EnemyAi/CombatWorld. Победа выдаёт artifact.echo_coil один раз, reset восстанавливает исходные HP, фазу, active, dash и reward. Два unit-теста проверяют все фазы и уязвимость, однократную награду и reset. Проверки: fmt/clippy, cargo test --workspace (275 тестов), --enemy-smoke. Коммит 1796ea5.'
created_at: 2026-12-30T11:15:57.0018052Z
updated_at: 2026-12-30T11:20:47.3738083Z
completed_at: 2026-12-30T11:20:47.3738083Z
reopened_at: null
deleted_at: null
---

Добавить босса с фазами здоровья: рывок и снаряды, радиальные области, быстрые залпы с уязвимым окном. Переходы на 60% и 30% HP должны иметь читаемые телеграфы, урон идёт через общие combat/AI API, победа выдаёт echo_coil один раз, reset полностью восстанавливает бой. Покрыть unit-тестами.

<!-- tasking-decompose:fingerprint=fc170c38ae7620c0b038cc4c0fd601f329c6d81513b700908ca2588224d8dba9:index=0 -->
