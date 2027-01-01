---
schema: 1
id: SUB-01MB9NDK2H1HD1N9KX06DME0C0
kind: subtask
title: Принять реальные игровые и editor экраны
priority: 30
parent: TSK-01MB8N27N2SY0ST64HP1F5N0RT
depends_on:
    - SUB-01MB9ND8RVCTYZ3V7TXDMYPBPZ
result: 'Выполнено коммитом c0d5249. Добавлен повторяемый cargo run -p nomatod -- --font-acceptance-smoke: настоящее Windows debug окно, synthetic keyboard + F12, 6 кадров menu/operator/playing/pause/F3/dead в target/visual-diagnostics/fonts/game-states/. Первый прогон выявил, что wrapped lines росли вверх и пересекались в operator cards; общий layout исправлен на отрицательный Y и получил regression test. F3 overlay проверен отдельно и отключается перед results, поэтому results текст визуально читаем. Editor --ui-snapshot повторно сохранил 8 PNG, представительные кадры прочитаны. AGENTS содержит команды и инвариант wrap Y. Зелёные fmt, clippy --workspace --all-targets -D warnings, cargo test --workspace -- --test-threads=1: 252+6 Nomatod, 80 editor + integration, 215 engine + integration/GPU, doc tests; штатные ignored.'
created_at: 2027-01-01T22:20:10.7056059Z
updated_at: 2027-01-01T23:32:14.4583657Z
completed_at: 2027-01-01T23:32:14.4583657Z
reopened_at: null
deleted_at: null
---

Вторая часть после постоянных specimens. На Windows debug прочитать реальные кадры: меню, выбор оператора, HUD уровня 1, пауза, результаты, F3 overlay, editor --ui-snapshot. Сохранить снимки в target/visual-diagnostics/fonts/, проверить 18 px/стиль/слипание; исправить расхождения или зафиксировать. Обновить AGENTS/результат, закрыть задачу и историю после всех критериев. Коммит при кодовых изменениях или acceptance commit.
