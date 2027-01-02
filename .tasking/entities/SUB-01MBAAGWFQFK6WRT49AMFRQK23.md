---
schema: 1
id: SUB-01MBAAGWFQFK6WRT49AMFRQK23
kind: subtask
title: Проверить шесть editor panels и общие audio графики
priority: 34
parent: TSK-01MB8NWBNPBW8FN5KW7VPTGH2B
result: Все шесть editor panels, Patch global, Overview Signal/Tracks & FX, resource states и prompts прочитаны на новых PNG 1280×720/1920×1080. Устранены оставшиеся peak-label collisions через фактические rect bounds/collision detection и orphan legend swatch через overflow check до draw. --window-smoke расширен до 36 кадров и всех шести панелей; native audio=true. --ui-snapshot и --scenario-smoke прошли; fmt, clippy -D warnings, полный workspace test --test-threads=1 зелёные. DOC-01MBA2CA3WQMCPEZRM217Z6ZM2 закрывает все baseline-отклонения, DOC-01MBA46W89AYT6JKPQPA8NSSNA содержит статусы «проверено» для каждой панели. Commit b7d29c6.
created_at: 2027-01-02T04:28:58.7437524Z
updated_at: 2027-01-02T05:16:58.5288078Z
completed_at: 2027-01-02T05:16:58.5288078Z
reopened_at: null
deleted_at: null
---

Часть TSK-01MB8NWBNPBW8FN5KW7VPTGH2B. Прочитать новые --ui-snapshot всех EditorPanel::ALL, Overview Signal/Tracks & FX, Patch scopes, Sequencer grid/params, FX, SFX и API Checklist в 1280×720/1920×1080 и реальном --window-smoke. Подтвердить устранение общих effects/spectrum overlap после 62ea086, исправить оставшиеся плотные numeric/table labels без изменения семантики. Прогнать headless acceptance и workspace checks, обновить реестр/отклонения и закоммитить.

<!-- tasking-decompose:fingerprint=6461e2520bcb3d9292c441222056ef30d8c845adac9b4b3af30720b8b2af9430:index=1 -->
