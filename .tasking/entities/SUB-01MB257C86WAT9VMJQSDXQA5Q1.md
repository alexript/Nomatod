---
schema: 1
id: SUB-01MB257C86WAT9VMJQSDXQA5Q1
kind: subtask
title: Добавить keyboard/gamepad campaign flow smoke
priority: 10
parent: TSK-01MB1KY6HFKK61HCW3HVF9NEX6
depends_on:
    - SUB-01MB257C86WAT9VMJQS9ZB85F6
result: 'Добавлен --campaign-flow-smoke, коммит 8bf7e00. Настоящий Input и ControlSettings прогоняют Confirm/Cancel/Special/Pause/Restart/Right на клавиатуре и GamepadId(9), а игровые Died/Evacuated подаются как события. Keyboard и gamepad дают идентичные 18 состояний: меню, level/operator select, Equipment, Briefing, Playing, pause/resume, death, same-operator retry, Cancel+Right для другого оператора, evacuation/results и next unlock. Проверены locked attempt op0 при retry и op1 между попытками. Все стандартные проверки и 178 тестов прошли.'
created_at: 2026-12-30T00:22:28.8709858Z
updated_at: 2026-12-30T00:26:25.1671952Z
completed_at: 2026-12-30T00:26:25.1671952Z
reopened_at: null
deleted_at: null
---

Создать --campaign-flow-smoke с реальным Input и ControlSettings для полного цикла запуска, выбора уровня/оператора, экипировки, briefing, pause/resume, death/retry, смены оператора между попытками, evacuation/results/next level. Сравнить клавиатуру и геймпад.

<!-- tasking-decompose:fingerprint=fb871e36a5f2459f448b99359d4fc2ca25f548ac7e29a8832fa966116d7fd03f:index=1 -->
