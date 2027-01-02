---
schema: 1
id: SUB-01MB9ZV32J83S94AEW5QZDF3XQ
kind: subtask
title: Провести визуальный аудит базовых снимков
priority: 31
parent: TSK-01MB8NVHF3GAS2Z37TVYFRC600
depends_on:
    - SUB-01MB9ZTS2Z2491SZF8V3SFCQZP
result: 'Все 44 PNG визуально проверены через 4 contact sheets и полноразмерные критичные кадры. Создан связанный DOC-01MBA2CA3WQMCPEZRM217Z6ZM2 со списком принятых групп и конкретных отклонений: resource long error/path clipping, file row truncation, Effects titles/labels overlap, spectrum 10/20kHz collision, numeric safe inset. Для каждого указаны evidence paths и тип правки. Capture selection исправлен отдельным коммитом ecd3de4; resource error теперь показывает selected file detail. Editor fmt/clippy/tests зелёные (80 unit + integration). Временный generator/browser profile удалены.'
created_at: 2027-01-02T01:22:18.8342218Z
updated_at: 2027-01-02T02:16:03.2134252Z
completed_at: 2027-01-02T02:16:03.2134252Z
reopened_at: null
deleted_at: null
---

Вторая часть после автоматизации. Прочитать полный набор кадров на 1280x720/1920x1080, сравнить с чек-листом DOC-01MB9ZS7V65DZP86RCPGRM5ZTB. Каждое отклонение записать в реестр с экраном и типом правки (layout/size/markup); если отклонений нет, зафиксировать проверенные группы. Закрыть родительскую baseline задачу, коммит при изменениях кода/документа через tasking.
