---
schema: 1
id: SUB-01MB9GFPYTBVSN1Q5BM17KEY2D
kind: subtask
title: Добавить combining layout и принять Unicode backend
priority: 30
parent: TSK-01MB8N24VFEC4Z6PER87E875XC
depends_on:
    - SUB-01MB9GFBK3DPF6SWMP1K2W88Y1
result: 'Выполнено коммитом fe8b89f. text.rs документирует cached outline/layout; combining Mn ranges получают zero advance даже при fallback, bbox-center attach к предыдущей базе и top/below/overlay vertical positioning; leading marks и spaces безопасны. Все существующие text tests используют VectorFont::neurocast. Добавлены stepped BMP U+0000–FFFF без panic/NaN, fallback advance, ASCII/Cyrillic/Greek/é/ё/α, leading/multiple marks, mixed Ekran Привет Ω±∞ wrap, tabular digits и tessellation без atlas. AGENTS обновлён. Зелёные fmt, clippy --workspace --all-targets -D warnings и cargo test --workspace -- --test-threads=1: 252+6 Nomatod, 80 editor + integration, 212 syringa-p + integration/GPU, doc tests; штатные ignored сохранены.'
created_at: 2027-01-01T20:53:57.3386561Z
updated_at: 2027-01-01T21:44:10.9643902Z
completed_at: 2027-01-01T21:44:10.9643902Z
reopened_at: null
deleted_at: null
---

Вторая часть после NativeFont. Layout в text.rs: кластеризация Unicode Mn без внешней зависимости для поддерживаемого combining ranges, zero advance и позиционирование относительно предыдущей базы по bbox; любой Unicode вход без паник/NaN и fallback advance. Сохранить max_width/align. Заменить конструктор в существующих text tests на neurocast. Полная/шаговая проверка U+0000–FFFF, ASCII/Cyrillic/Greek nonempty, é/ё/α composition, tabular digits, смешанная строка Ekran Привет Ω±∞, tessellation без atlas. Обновить text docs/AGENTS. fmt, clippy --workspace -D warnings, test --workspace, коммит.
