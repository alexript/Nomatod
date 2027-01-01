---
schema: 1
id: TSK-01MB8MPBHY7AKBH2AQHB76R45N
kind: task
title: Создать каркас nomatod-level-editor с реальным игровым viewport
priority: 2108
parent: STO-01MB8MKWYJKESXGJYSD4TJMQ12
depends_on:
    - TSK-01MB8KRFKJ0CS017H5PQYYK9PA
    - TSK-01MB8MNEJYBRVXDMB57439Z4PM
created_at: 2027-01-01T12:48:14.9109949Z
updated_at: 2027-01-01T12:49:42.6215896Z
completed_at: null
reopened_at: null
deleted_at: null
---

Добавить отдельный package и бинарник `crates/nomatod-level-editor`, использующий схемы/симуляцию `nomatod` и рендеринг/ввод `syringa-p`. Реализовать панели проекта/карты/инспектора, камеру большого мира, production визуал, collision/zone/link overlays и полную навигацию клавиатурой/геймпадом, мышь опциональна. Поддержать `--project <content_dir>`. Готово оконным smoke открытия карты, перемещения по большому миру, выбора зон и переключения режимов без редактирования Rust.
