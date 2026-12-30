---
schema: 1
id: SUB-01MB280GW7G8KV20GA1DQ30W4T
kind: subtask
title: Добавить save/recovery smoke
priority: 20
parent: TSK-01MB1KV5QQT3RPM8CS31Q2RA9Y
depends_on:
    - SUB-01MB280GW7G8KV20GA1C26PNRE
result: Добавлен --save-smoke, коммит 63fc23f. Smoke сохраняет completed/unlocked/artifacts, шесть Loadout и custom Fire binding, повторно открывает новый SaveStore и сравнивает полное состояние. После повреждения primary backup восстанавливает именно последнее сохранённое состояние с warning. При schema99 в обоих файлах получен понятный NoValidSave diagnostic, затем валидное состояние успешно записано повторно. Проверены platform Nomatod root, отсутствие save.tmp и cleanup каталога. Все стандартные проверки и 201 тест прошли.
created_at: 2026-12-30T01:11:09.959277Z
updated_at: 2026-12-30T01:16:12.4412141Z
completed_at: 2026-12-30T01:16:12.4412141Z
reopened_at: null
deleted_at: null
---

Создать --save-smoke с полным прогрессом/экипировкой/настройками, повторным открытием store, повреждением primary, восстановлением backup без потери последнего валидного состояния, schema error и очисткой временных файлов.

<!-- tasking-decompose:fingerprint=0ab9b5b61de6c02641e95b1a3aa06f1e1bdb4fba445bf6ee1727044c7e7fc389:index=1 -->
