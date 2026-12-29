---
schema: 1
id: TSK-01MB1M15ENK6E3AFPC1B8SJPNH
kind: task
title: Реализовать расширяемую систему локализации
priority: 10
parent: STO-01MB1KJX2B12WNBJ4C5HTMXY6J
depends_on:
    - TSK-01MB1KNCHK3SCWG50R1XNNSJGF
    - TSK-01MB1KNDCRXWATRZKKPTBXG7TK
result: 'Добавлены Localizer и LocalizationError, content PluralRule/PluralCategory (English/Slavic/AlwaysOther) с serde default для обратной совместимости. Localizer поддерживает произвольные JSON catalogs, en fallback, active language, named {argument} formatting, plural suffixes one/few/many/other, validate_keys и диагностику missing language/key/argument/template. Добавлен crates/nomatod/content/locales/en.json с UI/HUD/briefing/checkpoint/death/retry, шестью операторами и репликами, стартовыми артефактами и compatibility feedback. Добавлены 4 unit-теста: английские ключи/format, plurals, подключение русской локали данными со Slavic one/few/many и en fallback, missing diagnostics. Пройдены fmt, Clippy -D warnings и cargo test --workspace (102 passed).'
created_at: 2026-12-29T19:21:59.5095435Z
updated_at: 2026-12-29T22:36:47.5542337Z
completed_at: 2026-12-29T22:36:47.5542337Z
reopened_at: null
deleted_at: null
---

Вынести все строки UI, briefing, имена/описания артефактов и реплики в каталоги с ключами, plural/format-правилами при необходимости и проверкой отсутствующих переводов. Добавить английскую локаль и возможность подключать произвольное число языков данными. Критерий: прототип полностью отображается на английском, в коде нет пользовательских строк вне каталога, тестовая дополнительная локаль подключается без изменения логики.
