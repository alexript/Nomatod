---
schema: 1
id: TSK-01MB1M15WPVR7JNSYRDCS61ZYS
kind: task
title: Реализовать векторный текст и элементы UI
priority: 10
parent: STO-01MB1KJX2B12WNBJ4C5HTMXY6J
depends_on:
    - TSK-01MB1KNDRSX95B20P80JYCY9NR
    - TSK-01MB1KNE5GD1YX1A7N1JC5MAPZ
    - TSK-01MB1M15ENK6E3AFPC1B8SJPNH
result: 'Векторный текст и UI реализованы двумя подзадачами по DOC-01MB1TTCTZ8JMP3TX20P23GRKE. Коммиты: d5fb214 (ttf-parser outlines, Roboto OFL, Unicode layout/wrap/alignment/scaling) и 3094804 (panels/focus/icons/HP/energy/cooldown и UI smoke). Растровые texture atlases отсутствуют. Реальный UI smoke отрисовал локализованный текст с 3 wrapped lines и виджеты на двух размерах окна. Восемь новых тестов добавлено; все 118 unit-тестов workspace и стандартные проверки прошли.'
created_at: 2026-12-29T19:21:59.958375Z
updated_at: 2026-12-29T22:56:56.1582847Z
completed_at: 2026-12-29T22:56:37.3796779Z
reopened_at: null
deleted_at: null
---

Добавить отрисовку текста из векторных контуров шрифта, layout, переносы, выравнивание и масштабирование, а также панели, иконки и индикаторы из векторных примитивов по своду стиля. Критерий: интерфейс читается при целевых разрешениях, не использует растровые текстурные атласы и корректно обрабатывает длинные локализованные строки.
