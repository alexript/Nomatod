---
schema: 1
id: SUB-01MBA7YCVHSBBT5SSH7ZC323EG
kind: subtask
title: Исправить читаемость F3/F4 и общих audio viz панелей
priority: 33
parent: TSK-01MB8NW7FVPB96SBTK2VTWHC3N
result: 'F3/F4 и общий syringa-p audio viz draw path исправлены. Mini-plot titles используют fit по panel width; numeric ticks получают фактические width/insets; categorical bus labels центрированы и больше не конфликтуют с numeric ticks. Spectrum labels раскладываются справа налево с collision detection: 20kHz сохранён, конфликтующий 10kHz отброшен. Добавлен regression test границ/непересечения. Новые PNG 1280×720/1920×1080 прочитаны, наложений нет. Зелёные hud/ui/game smoke, font acceptance, fmt, clippy -D warnings и полный workspace test --test-threads=1 (включая Live/Recording renderer). DOC-01MBA2CA3WQMCPEZRM217Z6ZM2 и DOC-01MBA46W89AYT6JKPQPA8NSSNA обновлены. Commit 62ea086.'
created_at: 2027-01-02T03:43:55.7613384Z
updated_at: 2027-01-02T04:28:14.8743038Z
completed_at: 2027-01-02T04:28:14.8743038Z
reopened_at: null
deleted_at: null
---

Часть TSK-01MB8NW7FVPB96SBTK2VTWHC3N по DOC-01MBA2CA3WQMCPEZRM217Z6ZM2. В syringa-p audio::viz устранить clipping/overlap Effects & mixer titles/lower labels, столкновение spectrum 10kHz/20kHz и unsafe numeric insets на реальных PNG 1280×720/1920×1080. Сохранить общий Live/Recording draw path и данные графиков, добавить regression checks. Прогнать hud/ui/game smoke, font acceptance и workspace checks, обновить реестр/отклонения и закоммитить.

<!-- tasking-decompose:fingerprint=50c97a3be1729e393e067076c814ef281a931a5e4096dfdb790f720a90e4f954:index=1 -->
