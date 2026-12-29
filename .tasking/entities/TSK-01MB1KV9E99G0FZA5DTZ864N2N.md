---
schema: 1
id: TSK-01MB1KV9E99G0FZA5DTZ864N2N
kind: task
title: Добавить валидатор уникальности и сложности врагов
priority: 20
parent: STO-01MB1KJW99M4BN5A4440KBDW3D
depends_on:
    - TSK-01MB1KNCHK3SCWG50R1XNNSJGF
    - TSK-01MB1KY3R9MH09TD9ZY08RF4FD
    - TSK-01MB1KY6WV7Z83SGH25GDYSNSX
    - TSK-01MB1KY790YV9TEV7ZMS0YKE19
    - TSK-01MB1KY7M9MP6A16GPFZGSMWPQ
    - TSK-01MB1KY830TYBAGBRZ8PKS2WK8
    - TSK-01MB1KY8EASSFEEEH2P0BEEFMT
created_at: 2026-12-29T19:18:46.985883Z
updated_at: 2026-12-29T19:26:45.454272Z
completed_at: null
reopened_at: null
deleted_at: null
---

Автоматически проверять по данным каждого уровня долю эксклюзивных архетипов среди всех присутствующих типов, включая боссов: unique/total >= 0.60; отдельно отклонять чисто косметические псевдоуникальные типы через явные идентификаторы поведения. Проверять ссылки на бюджет силы и допустимые сопротивления. Критерий: CI падает при нарушении порога и выводит отчёт по каждому из пяти уровней.
