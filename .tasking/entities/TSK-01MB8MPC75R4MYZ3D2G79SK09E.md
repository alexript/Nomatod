---
schema: 1
id: TSK-01MB8MPC75R4MYZ3D2G79SK09E
kind: task
title: Реализовать проектное хранилище редактора, undo/redo и атомарные JSON
priority: 2109
parent: STO-01MB8MKWYJKESXGJYSD4TJMQ12
created_at: 2027-01-01T12:48:15.5892655Z
updated_at: 2027-01-01T12:48:15.5892655Z
completed_at: null
reopened_at: null
deleted_at: null
---

Поддержать список карт и связанных ресурсов, dirty/error маркеры, lenient-открытие повреждённых файлов с ошибками без падения, независимые drafts, revert, канонический round-trip и atomic temp+rename. Все пространственные и контентные правки проходят через общую undo/redo командную модель; невалидный уровень нельзя сохранить. Готово CPU-only тестами на несколько открытых карт, откат, неизменённый mtime, блокировку Save и повторное строгое чтение; исходный проект в smoke не перезаписывается.
