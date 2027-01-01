---
schema: 1
id: SUB-01MB9GFBK3DPF6SWMP1K2W88Y1
kind: subtask
title: Реализовать NativeFont, stroke expansion и packs
priority: 30
parent: TSK-01MB8N24VFEC4Z6PER87E875XC
created_at: 2027-01-01T20:53:45.6991179Z
updated_at: 2027-01-01T20:53:45.6991179Z
completed_at: null
reopened_at: null
deleted_at: null
---

Первая часть TSK-01MB8N24VFEC4Z6PER87E875XC. В graphics/text/native.rs реализовать NativeFont поверх NeurocastResource: конструктор из embedded core, with_packs(&[&str]) с переопределением поздним паком, deterministic fallback. Скомпилированные скелетные strokes превращать в замкнутые ленточные VectorPath с половинной шириной, round/flat caps, round/chamfer joins и корректной winding для nonzero lyon; кривые sampling/flattening должны быть finite. Вернуть существующие GlyphOutline normalized em. Ввести внутренний enum источников VectorFont и VectorFont::neurocast(), не расширяя roboto/from_bytes и не меняя игровые вызовы. Кэширование glyph сохранить. Тесты лент, winding/caps/joins, packs/fallback, tessellation. fmt/clippy/tests syringa-p, коммит.
