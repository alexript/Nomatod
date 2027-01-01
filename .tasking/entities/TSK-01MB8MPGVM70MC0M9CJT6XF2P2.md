---
schema: 1
id: TSK-01MB8MPGVM70MC0M9CJT6XF2P2
kind: task
title: Добавить playtest, replay и сквозные проверки в редактор уровней
priority: 2112
parent: STO-01MB8MKWYJKESXGJYSD4TJMQ12
created_at: 2027-01-01T12:48:20.3404338Z
updated_at: 2027-01-01T12:48:20.3404338Z
completed_at: null
reopened_at: null
deleted_at: null
---

Запускать настоящую симуляцию из выбранной точки и с старта карты с любым оператором и разрешённой экипировкой, переключать keyboard/gamepad, записывать/воспроизводить input, измерять время и строить route/heatmap отчёты. Добавить `--resource-smoke`, `--window-smoke`, `--scenario-smoke`: создать большую карту, сохранить копию, проверить граф и физические маршруты, пересобрать игру и пройти embedded версию из пустого cwd. Готово повторяемыми отчётами в `target/level-diagnostics/editor/` и подтверждением, что исходный `--project` не изменился.
