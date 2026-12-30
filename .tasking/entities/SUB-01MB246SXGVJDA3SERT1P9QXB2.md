---
schema: 1
id: SUB-01MB246SXGVJDA3SERT1P9QXB2
kind: subtask
title: Реализовать общий арсенал и правила экипировки
priority: 10
parent: TSK-01MB1KV5DB7PRVRX84KHBZKMN8
result: Добавлен BrigadeInventory, коммит 3bfa68d. Шесть Loadout используют общий found-artifact BTreeSet; starting artifacts загружаются из content. BetweenLevels разрешает выбор/экипировку любого оператора, InLevel запрещает select_operator и изменения неактивных, но разрешает активному оружие/upgrades. Активные OperatorStats и WeaponRuntime перестраиваются с cooldown/fire-rate, maximum/recovery energy; energy_fraction сохраняется через новые WeaponRuntime APIs. tick_active возвращает ActiveShot {ShotCommand, DamagePacket, Projectile}, switch_weapon_next использует найденный арсенал. Четыре теста покрывают shared loadouts/permissions, undiscovered rejection, energy+upgrade rebuild и смену DamageType/Projectile. Все стандартные проверки прошли, 174 теста.
created_at: 2026-12-30T00:04:41.5209888Z
updated_at: 2026-12-30T00:08:48.530693Z
completed_at: 2026-12-30T00:08:48.530693Z
reopened_at: null
deleted_at: null
---

Добавить BrigadeInventory для шести Loadout, найденных артефактов, активного оператора и фаз BetweenLevels/InLevel. Активный меняет оружие/upgrades в уровне, остальные только между уровнями; смена оператора в уровне запрещена. Перестраивать WeaponRuntime/OperatorStats, сохранять долю энергии и выдавать ShotCommand+DamagePacket+Projectile.

<!-- tasking-decompose:fingerprint=47baa3e2ed3f751acab959045ae7f18552347725a8f020c3fea3f700fe0dbf52:index=0 -->
