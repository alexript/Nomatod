---
schema: 1
id: SUB-01MBAHNGBDWZ61RJZ4N6XH11XD
kind: subtask
title: Реализовать resource workspace и headless smoke
priority: 30
parent: TSK-01MB8NCRQKD8803BKPT0X9YGQE
depends_on:
    - SUB-01MBAHNGBDWZ61RJZ4N46JEFJV
created_at: 2027-01-02T06:33:50.1894885Z
updated_at: 2027-01-02T06:33:50.1894885Z
completed_at: null
reopened_at: null
deleted_at: null
---

Часть TSK-01MB8NCRQKD8803BKPT0X9YGQE. По образцу audio editor resource_store: --project, чтение entity JSON (enemies/bosses/weapons/artifacts/operators/enemy_behaviors), lenient semantic errors, independent drafts, stable IDs/schema_version=1, unchanged bytes, atomic tmp+rename, Ctrl+S validation/Ctrl+R revert. CLI --resource-smoke <out_dir>: copy real content, edit/save/re-read strict nomatod validation, JSON report в target/visual-diagnostics/entities/, исходники не меняются. Тесты/CLI на реальном content, fmt/clippy/workspace checks, коммит.

<!-- tasking-decompose:fingerprint=ddc1bc96f685c0de31ac71f3c14d7f548d74d1bf5c8ff4b9d7c850b1ed832fab:index=1 -->
