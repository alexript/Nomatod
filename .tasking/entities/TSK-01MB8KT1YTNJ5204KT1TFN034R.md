---
schema: 1
id: TSK-01MB8KT1YTNJ5204KT1TFN034R
kind: task
title: Реализовать браузер ресурсов, drafts, undo/redo и атомарное сохранение
priority: 2031
parent: STO-01MB8KPM0ZFZ1Q8Y1JE0RPTTF9
depends_on:
    - TSK-01MB8KSXTG72PA05RPGXA0KR53
    - TSK-01MB8KT077C7QPXJDBEKKFK6TM
created_at: 2027-01-01T12:32:47.5783884Z
updated_at: 2027-01-01T12:36:57.3435478Z
completed_at: null
reopened_at: null
deleted_at: null
---

По образцу `syringa-audio-editor/src/resource_store.rs` поддержать все visual resource kinds, dirty/error маркеры, lenient открытие невалидных JSON без падения, независимые drafts, revert, побайтово неизменённый round-trip, сохранение schema/id и atomic temp+rename. Добавить общий undo/redo для команд редактирования и блокировку Save при ошибках с выводом причин. Готово CPU-only тестами на независимые правки файлов, откат, сохранение mtime неизменённого документа и восстановление после ошибочного ввода.
