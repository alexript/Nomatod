---
schema: 1
id: SUB-01MB9BFF0Q4N98DBHZG55CM070
kind: subtask
title: Добавить Neurocast Cyrillic, punctuation, currency, math и HUD symbols
priority: 30
parent: TSK-01MB8N22B5WPD35KKV4DBCXJEF
depends_on:
    - SUB-01MB9BFF0Q4N98DBHZG36EVBYC
result: 'Выполнено коммитом fc96892. neurocast-core.json расширен до 577 glyphs и 35 marks: весь U+0400–045F, Ґ/ґ, диакритические формы русского/украинского/белорусского/сербского/болгарского/македонского наборов; U+2000–200A с пустыми контурами и positive advances; весь U+2010–2027; нормативные € £ ¥ ₽ ₴ ₺ ₩ ¢ ₪ ₫; 18 UI arrows; − ± × ÷ ≈ ≠ ≤ ≥ ∞ √ ∑; 11 geometric HUD shapes. Использованы composition/mirror/scale, включая И/Я и противоположные стрелки; Roboto не изменён. Валидатор разрешает пустые Unicode whitespace только в явном диапазоне. Автотест проверяет всю норму, IDs/codes/references/geometry/advances, composition и scale. Обновлён CPU SVG target/visual-diagnostics/fonts/neurocast-extended.svg, а также core/pairs; финальный extended визуально проверен через headless Edge PNG. Проверки: fmt, clippy -p syringa-p --all-targets -D warnings, полный cargo test -p syringa-p -- --test-threads=1 — 203 unit + все integration/GPU + 4 doc tests зелёные.'
created_at: 2027-01-01T19:26:26.3270504Z
updated_at: 2027-01-01T20:29:55.5114211Z
completed_at: 2027-01-01T20:29:55.5114211Z
reopened_at: null
deleted_at: null
---

Третья часть после Latin/Greek. Покрыть полную современную кириллицу из утверждённой нормы (включая русский/украинский/белорусский/сербский/болгарский/македонский наборы и диакритические формы), punctuation/whitespace, перечисленные currencies, UI arrows, −±×÷≈≠≤≥∞√∑ и geometric HUD shapes. Использовать композиции/mirror/scale без ручных дублей. Проверить codes/unique ids/references/geometry/positive advance и полное покрытие нормы автоматическим тестом. Обновить CPU SVG specimen. Не менять Roboto. fmt/clippy/tests, коммит.

<!-- tasking-decompose:fingerprint=ad6de349b582a575a20fc8f5c7047c98e9e62d65962a65c3b4c165d8d2b8201b:index=2 -->
