---
schema: 1
id: TSK-01MB8MNAKZM8QCSGYA14SSE20Y
kind: task
title: Зафиксировать baseline текущих карт и карту level-specific связанности
priority: 2100
parent: STO-01MB8MKWYJKESXGJYSD4TJMQ12
created_at: 2027-01-01T12:47:41.1831659Z
updated_at: 2027-01-01T12:47:41.1831659Z
completed_at: null
reopened_at: null
deleted_at: null
---

Измерить размеры и реальное время текущих пяти уровней, записать маршруты и кадры; перечислить все данные и предположения, зашитые в `campaign_routes.rs`, `levelN_runtime.rs`, `vertical_slice.rs`, загрузчики, валидаторы и smoke. Построить матрицу: существующий JSON/код → новый ресурс/общий runtime → миграционный тест. Готово, когда подтверждены baseline ticks/seconds, количество развилок/петель и все места, которые мешают добавлению большой карты без изменения Rust.
