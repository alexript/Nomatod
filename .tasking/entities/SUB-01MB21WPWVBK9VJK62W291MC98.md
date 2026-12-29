---
schema: 1
id: SUB-01MB21WPWVBK9VJK62W291MC98
kind: subtask
title: Добавить screen-space фильтры и динамические тени
priority: 20
parent: TSK-01MB1KNEKC7RXR3WJPF623NC62
depends_on:
    - SUB-01MB21WPWVBK9VJK62W1M0MTQF
created_at: 2026-12-29T23:24:13.5956681Z
updated_at: 2026-12-29T23:24:13.5956681Z
completed_at: null
reopened_at: null
deleted_at: null
---

Расширить wgpu рендер runtime screen-space фильтрами с настройкой/байпасом и ограниченным glow; добавить векторные контактные/проекционные тени, вычисляемые из текущих тел и света. Resize, reduced effects и отсутствие baked textures должны покрываться тестами.

<!-- tasking-decompose:fingerprint=33f0c8455916155d15dd5655c5fc2ce39f7fdaa786879b1171f022698aa4d67b:index=1 -->
