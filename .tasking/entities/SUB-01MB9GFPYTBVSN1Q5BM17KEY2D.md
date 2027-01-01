---
schema: 1
id: SUB-01MB9GFPYTBVSN1Q5BM17KEY2D
kind: subtask
title: Добавить combining layout и принять Unicode backend
priority: 30
parent: TSK-01MB8N24VFEC4Z6PER87E875XC
depends_on:
    - SUB-01MB9GFBK3DPF6SWMP1K2W88Y1
created_at: 2027-01-01T20:53:57.3386561Z
updated_at: 2027-01-01T20:54:05.7721651Z
completed_at: null
reopened_at: null
deleted_at: null
---

Вторая часть после NativeFont. Layout в text.rs: кластеризация Unicode Mn без внешней зависимости для поддерживаемого combining ranges, zero advance и позиционирование относительно предыдущей базы по bbox; любой Unicode вход без паник/NaN и fallback advance. Сохранить max_width/align. Заменить конструктор в существующих text tests на neurocast. Полная/шаговая проверка U+0000–FFFF, ASCII/Cyrillic/Greek nonempty, é/ё/α composition, tabular digits, смешанная строка Ekran Привет Ω±∞, tessellation без atlas. Обновить text docs/AGENTS. fmt, clippy --workspace -D warnings, test --workspace, коммит.
