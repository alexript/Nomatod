---
schema: 1
id: SUB-01MB2A249KZVZRHF96J3J8M5TY
kind: subtask
title: Реализовать DSP delay, reverb и distortion
priority: 20
parent: TSK-01MB1KYB4P8NC59EZ9RT8V67JK
created_at: 2026-12-30T01:46:59.7630674Z
updated_at: 2026-12-30T01:46:59.7630674Z
completed_at: null
reopened_at: null
deleted_at: null
---

Добавить в syringa-p экономичные stereo delay с ограниченным feedback, reverb на comb/all-pass фильтрах и distortion. Параметры должны санитизироваться, bypass сохранять dry-сигнал, буферы выделяться заранее, выход быть finite/bounded. Добавить модульные тесты различимости, chunk-invariance и граничных параметров.

<!-- tasking-decompose:fingerprint=f1d630903aa7f91e97450ab5fef785dbf2d01e508c4cfc989d287cc92a0edd30:index=0 -->
