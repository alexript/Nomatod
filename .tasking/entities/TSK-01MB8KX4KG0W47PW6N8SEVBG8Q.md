---
schema: 1
id: TSK-01MB8KX4KG0W47PW6N8SEVBG8Q
kind: task
title: Создать объёмный модульный каталог оружия и снарядов
priority: 2058
parent: STO-01MB8KPQRQPMPY37F7T3YZVMSJ
depends_on:
    - TSK-01MB8KR8S4AVBPX6R7JMAJZG86
    - TSK-01MB8KV9VRVZJA2H4BXDEV5W5M
    - TSK-01MB8KVC4YB3Z6RAPPZJVECB6R
    - TSK-01MB8KVDG60Z6VSWFRTHR2BS1F
    - TSK-01MB8KVEMN9WHYR8M7EB2085DJ
    - TSK-01MB8KVFY4R3AYNYTTQZ794686
created_at: 2027-01-01T12:34:28.5921836Z
updated_at: 2027-01-01T12:37:57.1131818Z
completed_at: null
reopened_at: null
deleted_at: null
---

Для каждого `weapon.*` создать отдельную модель с уникальным силуэтом, grip/muzzle/effect sockets и материалом класса Kinetic/Arcane/Explosive/Electric/Energy; смена оружия обязана менять геометрию, а не только цвет. Создать различимые friendly/enemy снаряды и charge states, подключить каталог к операторам через manifest. Готово arsenal и боевые smoke всего оружия, корректный muzzle/урон/timing, совместимость всех разрешённых сочетаний и отсутствие line/rectangle оружия.
