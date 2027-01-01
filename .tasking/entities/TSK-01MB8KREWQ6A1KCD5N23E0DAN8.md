---
schema: 1
id: TSK-01MB8KREWQ6A1KCD5N23E0DAN8
kind: task
title: Реализовать объёмные риги, клипы, sockets и attachments
priority: 2013
parent: STO-01MB8KPJ83NXX4XRYBA2KRJM65
depends_on:
    - TSK-01MB8KRC47DEZJS50ME700JKT3
    - TSK-01MB8KSVHG51H5JX2EC0PBCW62
created_at: 2027-01-01T12:31:55.287481Z
updated_at: 2027-01-01T12:36:45.2556908Z
completed_at: null
reopened_at: null
deleted_at: null
---

Расширить анимацию `syringa-p` иерархическими 3D-костями, bind pose, жёсткими mesh-партиями и при необходимости skinning, ресурсными ключами/кривыми, crossfade, fixed-tick событиями и render interpolation. Добавить muzzle/grip/attachment sockets, вторичные springs только в presentation и корректное отражение направления без сломанных нормалей. Готово тестами idle/run/jump/attack/hit/landing, смены оружия в клипе, pause/reduced_motion и доказательством неизменности симуляции.
