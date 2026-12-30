---
schema: 1
id: SUB-01MB246SXGVJDA3SERT1V77TV4
kind: subtask
title: Добавить UI-модель доступности и inventory smoke
priority: 10
parent: TSK-01MB1KV5DB7PRVRX84KHBZKMN8
depends_on:
    - SUB-01MB246SXGVJDA3SERT1P9QXB2
result: 'Добавлены InventoryUiModel и --inventory-smoke, коммит c4c6c2c. OperatorUiItem/EquipmentUiItem содержат selected/equipped, enabled и disabled_reason; UI использует те же phase/compatibility checks, что и BrigadeInventory. В уровне все operator choices disabled, активный арсенал enabled, неактивный disabled с inventory.equipment.locked; между уровнями доступны все. Строки причин добавлены в en.json. Smoke использует настоящий Input и ControlSettings для Fire/WeaponNext: проверяет kinetic→energy ActiveShot, сохранение энергии, запреты select/equip, UI states, select/equip другого оператора после finish_level и локализацию причин. Дополнительный unit test сравнивает UI/gameplay permissions. Все стандартные проверки и 175 тестов прошли.'
created_at: 2026-12-30T00:04:41.5209888Z
updated_at: 2026-12-30T00:12:47.5756043Z
completed_at: 2026-12-30T00:12:47.5756043Z
reopened_at: null
deleted_at: null
---

Добавить данные для UI с enabled/disabled operator/equipment items и локализованными причинами ограничений. Создать --inventory-smoke с реальным вводом смены оружия, выстрелами/ресурсами, попытками запрещённой смены и переходами между уровнями.

<!-- tasking-decompose:fingerprint=47baa3e2ed3f751acab959045ae7f18552347725a8f020c3fea3f700fe0dbf52:index=1 -->
