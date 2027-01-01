---
schema: 1
id: TSK-01MB8MR43FM6EE51QD2QJQDC7S
kind: task
title: Удалить level-specific runtime и доказать data-only масштабирование до 30+
priority: 2120
parent: STO-01MB8MKWYJKESXGJYSD4TJMQ12
depends_on:
    - TSK-01MB8KYYDK6AV5EK0SGXM6CZNJ
    - TSK-01MB8MR2T77KYZJAQKBW7BSYX3
    - TSK-01MB8MR3EXQ8X59575TK85ETVC
created_at: 2027-01-01T12:49:12.8154029Z
updated_at: 2027-01-01T12:50:05.6260792Z
completed_at: null
reopened_at: null
deleted_at: null
---

Удалить старые `levelN_runtime.rs`, специализированные route enum и разбор пяти файлов в `campaign_balance.rs`/`campaign_routes.rs`, перевести smoke на общий LevelResource registry и ресурсные replay profiles. Убрать старые двухэкранные JSON и обновить документацию. Добавить в редакторе и production тестовые уровни 6–30 только ресурсами, без новых веток Rust. Готово поиском отсутствия level-specific production кода, успешным 30-level manifest/embedded smoke, валидаторами ссылок/проходимости/уникальности и стандартными `cargo fmt`, `clippy -D warnings`, `cargo test --workspace`.
