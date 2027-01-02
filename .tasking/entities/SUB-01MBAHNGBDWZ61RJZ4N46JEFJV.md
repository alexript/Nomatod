---
schema: 1
id: SUB-01MBAHNGBDWZ61RJZ4N46JEFJV
kind: subtask
title: Создать пакет и модель редактирования сущностей
priority: 30
parent: TSK-01MB8NCRQKD8803BKPT0X9YGQE
result: Добавлен workspace package crates/nomatod-entity-editor с bin и зависимостями nomatod/syringa-p/serde_json. EditorState хранит независимые EntityDocument с ResourceBrowserItem kind/file/id/dirty/errors, saved snapshot, JSON draft и per-document command stacks. Реализованы selection, pointer-path edit, noop/missing-path safety, undo/redo, revert и mark_saved с корректным dirty. Добавлены 3 tests для independent history, save/revert semantics и ошибок. AGENTS.md обновлён. Зелёные package tests, fmt, clippy -D warnings и полный workspace test --test-threads=1. Commit 95e2da3.
created_at: 2027-01-02T06:33:50.1894885Z
updated_at: 2027-01-02T06:50:02.5050453Z
completed_at: 2027-01-02T06:50:02.5050453Z
reopened_at: null
deleted_at: null
---

Часть TSK-01MB8NCRQKD8803BKPT0X9YGQE. Добавить crates/nomatod-entity-editor и bin nomatod-entity-editor в workspace с зависимостями nomatod/syringa-p по существующим версиям. Реализовать EditorState: список ResourceBrowserItem kind/file/id/dirty/errors, выбор документа, независимые drafts и per-document undo/redo командный стек. Добавить unit tests модели и package boundary без UI. Не добавлять лишние зависимости. Зелёные fmt/clippy/tests и коммит.

<!-- tasking-decompose:fingerprint=ddc1bc96f685c0de31ac71f3c14d7f548d74d1bf5c8ff4b9d7c850b1ed832fab:index=0 -->
