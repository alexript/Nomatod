---
schema: 1
id: TSK-01MB8MPBHY7AKBH2AQHB76R45N
kind: task
title: Создать каркас nomatod-level-editor с реальным игровым viewport
priority: 2108
parent: STO-01MB8MKWYJKESXGJYSD4TJMQ12
created_at: 2027-01-01T12:48:14.9109949Z
updated_at: 2027-01-01T12:48:14.9109949Z
completed_at: null
reopened_at: null
deleted_at: null
---

Добавить отдельный package и бинарник `crates/nomatod-level-editor`, использующий схемы/симуляцию `nomatod` и рендеринг/ввод `syringa-p`. Реализовать панели проекта/карты/инспектора, камеру большого мира, production визуал, collision/zone/link overlays и полную навигацию клавиатурой/геймпадом, мышь опциональна. Поддержать `--project <content_dir>`. Готово оконным smoke открытия карты, перемещения по большому миру, выбора зон и переключения режимов без редактирования Rust.
