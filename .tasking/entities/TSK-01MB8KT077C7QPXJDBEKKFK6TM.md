---
schema: 1
id: TSK-01MB8KT077C7QPXJDBEKKFK6TM
kind: task
title: Создать каркас syringa-visual-editor и реальный wgpu viewport
priority: 2030
parent: STO-01MB8KPM0ZFZ1Q8Y1JE0RPTTF9
created_at: 2027-01-01T12:32:45.7997475Z
updated_at: 2027-01-01T12:32:45.7997475Z
completed_at: null
reopened_at: null
deleted_at: null
---

Добавить workspace package `crates/syringa-visual-editor` с lib/bin, зависящий только от `syringa-p`; реализовать панели, командную модель, векторный UI, клавиатуру/геймпад без обязательной мыши и `--project <content_dir>`. Viewport использует production mesh/material/animation renderer, игровую ортокамеру и orbit, wireframe/normals/collision/sockets overlays. Готово оконным smoke переключения панелей и ввода, а также отсутствием зависимости от пакета `nomatod`.
