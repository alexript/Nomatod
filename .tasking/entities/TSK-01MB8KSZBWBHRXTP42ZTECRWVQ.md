---
schema: 1
id: TSK-01MB8KSZBWBHRXTP42ZTECRWVQ
kind: task
title: Встроить визуальный реестр в игру и подключить presentation к gameplay ID
priority: 2023
parent: STO-01MB8KPK44VD6A90AP24322KEF
depends_on:
    - TSK-01MB8KRE5ZPNCF4DXM96V1SC45
    - TSK-01MB8KREWQ6A1KCD5N23E0DAN8
    - TSK-01MB8KSXTG72PA05RPGXA0KR53
created_at: 2027-01-01T12:32:44.9241856Z
updated_at: 2027-01-01T12:36:54.5595356Z
completed_at: null
reopened_at: null
deleted_at: null
---

Создать `content::visual_resources` по образцу аудиореестра: `include_str!` + `OnceLock`, валидация всего manifest при инициализации, runtime чтение только из памяти и строгие ошибки. Ввести адаптер, который по существующим operator/enemy/weapon/artifact/level ID выбирает модели, материалы, клипы и эффекты без геометрических литералов в gameplay. Готово сквозным smoke после перемещения внешнего `content`: игра и probe запускаются из пустого cwd, все ссылки разрешены, физика/AI/результат симуляции не изменились.
