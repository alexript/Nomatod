---
schema: 1
id: TSK-01MB8NCRQKD8803BKPT0X9YGQE
kind: task
title: Создать каркас редактора nomatod-entity-editor
priority: 30
parent: STO-01MB8NBS3GV92GKXPM3NSQBTRY
depends_on:
    - TSK-01MB8NCQZS1GAMXZ7CH239VCKN
created_at: 2027-01-01T13:00:29.2996632Z
updated_at: 2027-01-01T13:00:39.8937589Z
completed_at: null
reopened_at: null
deleted_at: null
---

Вторая задача истории STO-01MB8NBS3GV92GKXPM3NSQBTRY. Каркас standalone-редактора сущностей по конвенциям проекта.

Требования:
1. Новый пакет `crates/nomatod-entity-editor` (бинарник `nomatod-entity-editor`), зависимости: `nomatod` (схемы ресурсов, валидаторы, симуляция) + `syringa-p` (окно, ввод, векторный UI). Добавить в workspace members.
2. Ресурсный воркспейс по образцу `syringa-audio-editor/src/resource_store.rs`: открытие каталога `--project <dir>`; чтение `*.json` сущностей (enemies, боссы, weapons/artifacts, операторы, каталог привязок); lenient-открытие семантически невалидных файлов со списком ошибок без падения; независимые drafts на файл при переключении; побайтовое сохранение неизменённых файлов; `schema_version: 1` и стабильные `id`; атомарная запись `<file>.tmp-<pid>-<n>` + rename.
3. Браузер файлов на панели Overview (по образцу аудиоредактора): строки файлов с маркерами несохранённых правок и ошибок; открытие ресурса в панели редактирования; Ctrl+S — атомарное сохранение активного документа с валидацией (ошибки в status без закрытия окна), Ctrl+R — revert к последнему сохранённому.
4. Векторный UI через Scene/VectorFont, полная навигация клавиатурой и геймпадом (Tab/стрелки, South — выбор, Backspace — назад; мышь опциональна). Отображение типа ресурса, id, состояния dirty/error.
5. Headless-режимы CLI: `--resource-smoke <out_dir>` (копия проекта → правки → атомарное сохранение → перечитывание строгим валидатором nomatod → отчёт JSON) и `--window-smoke`; отчёты в `target/visual-diagnostics/entities/` (вне git).
6. Каркас undo/redo моделей редактирования (стек команд на документ).

Критерии готовности:
- `cargo run -p nomatod-entity-editor -- --resource-smoke <dir>` проходит headless на реальном `crates/nomatod/content`; исходные файлы не меняются.
- Оконный smoke открывает окно, браузер показывает все файлы сущностей проекта.
- fmt/clippy/test workspace зелёные; коммит с хешем.
