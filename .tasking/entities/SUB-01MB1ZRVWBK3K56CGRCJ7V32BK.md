---
schema: 1
id: SUB-01MB1ZRVWBK3K56CGRCJ7V32BK
kind: subtask
title: Добавить векторные UI элементы и UI smoke
priority: 10
parent: TSK-01MB1M15WPVR7JNSYRDCS61ZYS
depends_on:
    - SUB-01MB1ZRVWBK3K56CGRCEXP97M0
result: 'Добавлен graphics::ui по DOC-01MB1TTCTZ8JMP3TX20P23GRKE (разделы 4, 5, 11): chamfered panels, open focus corners/chevron, Confirm/Cancel/Warning/Friendly/GamepadSouth/KeyboardEnter icons, segmented HP, energy ticks и cooldown arc. Все элементы — Scene fills/strokes. Добавлены 3 unit-теста: focused panel, finite indicators, all icons. --ui-smoke использует Roboto outlines и локализованную длинную строку, panels/icons/indicators и resize 1280x720→900x600. Реальная проверка: UI smoke passed: vector text, 3 wrapped lines, panels, icons, indicators, two sizes. Всего 118 unit-тестов, Clippy/fmt зелёные.'
created_at: 2026-12-29T22:47:10.475912Z
updated_at: 2026-12-29T22:56:37.3796779Z
completed_at: 2026-12-29T22:56:37.3796779Z
reopened_at: null
deleted_at: null
---

Добавить panels, focus corners, keyboard/gamepad icons, HP segmented и energy/cooldown indicators по разделам 4, 5 и 11 визуального свода. Добавить --ui-smoke с длинной локализованной строкой, переносами, масштабированием и двумя разрешениями без растровых ресурсов.

<!-- tasking-decompose:fingerprint=58c936ea8600dbe8eeef764acc5f2e9874a128bfd5ea109da713d505f019d298:index=1 -->
