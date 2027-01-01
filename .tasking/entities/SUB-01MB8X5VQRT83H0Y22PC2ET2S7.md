---
schema: 1
id: SUB-01MB8X5VQRT83H0Y22PC2ET2S7
kind: subtask
title: Реализовать mouse editing в Sequencer с drag и undo/redo
priority: 30
parent: TSK-01MB8J7TRMSSW9VJJZHRS53P9G
depends_on:
    - SUB-01MB8X5VQRT83H0Y22PBD3XTXR
created_at: 2027-01-01T15:16:31.6086042Z
updated_at: 2027-01-01T15:16:31.6086042Z
completed_at: null
reopened_at: null
deleted_at: null
---

Третья часть TSK-01MB8J7TRMSSW9VJJZHRS53P9G. Использовать общий pointer dispatcher: выбор дорожки/ячейки, постановка/снятие нот, перемещение, длительность и velocity drag, wheel scroll/zoom, selection/focus, Esc cancel и существующий undo/redo. Не менять поведение без мыши. Добавить детерминированные unit/headless тесты mapping и mouse правок. Проверки editor package + workspace, коммит.

<!-- tasking-decompose:fingerprint=7b96e14b8e5f511a817b268555e0ea7f812935b244a2d5b7141227010fb0892c:index=2 -->
