---
schema: 1
id: TSK-01MB8MPGVM70MC0M9CJT6XF2P2
kind: task
title: Добавить playtest, replay и сквозные проверки в редактор уровней
priority: 2112
parent: STO-01MB8MKWYJKESXGJYSD4TJMQ12
depends_on:
    - TSK-01MB8MNJJ4ZCA3F1TDZ63Q1KMJ
    - TSK-01MB8MNMEW12H285MRZHCZNJCE
    - TSK-01MB8MPD3M262ZTVB4KRT5VDY0
    - TSK-01MB8MPF9XJTRJR2DJYZ7Q6F1Y
created_at: 2027-01-01T12:48:20.3404338Z
updated_at: 2027-01-01T12:49:45.3920626Z
completed_at: null
reopened_at: null
deleted_at: null
---

Запускать настоящую симуляцию из выбранной точки и с старта карты с любым оператором и разрешённой экипировкой, переключать keyboard/gamepad, записывать/воспроизводить input, измерять время и строить route/heatmap отчёты. Добавить `--resource-smoke`, `--window-smoke`, `--scenario-smoke`: создать большую карту, сохранить копию, проверить граф и физические маршруты, пересобрать игру и пройти embedded версию из пустого cwd. Готово повторяемыми отчётами в `target/level-diagnostics/editor/` и подтверждением, что исходный `--project` не изменился.
