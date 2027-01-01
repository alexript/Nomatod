---
schema: 1
id: BUG-01MB8PRRR97E7PJXCBBQNMQD9R
kind: bug
title: Устранить заикания музыки только в меню выбора оператора
priority: 30
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
created_at: 2027-01-01T13:24:31.1136848Z
updated_at: 2027-01-01T13:24:31.1136848Z
completed_at: null
reopened_at: null
deleted_at: null
---

Пользователь после audio fixes сообщает: музыка стала успешной в целом, но в меню выбора оператора остаются заметные заикания, будто не хватает производительности; в других меню всё нормально. Нужно воспроизвести именно operator selection и измерить frame timing, vector draw/tessellation, ApplicationAudio pump, callback budget/underrun и voice/gain transitions. Сравнить с главным меню и другими экранами. Использовать новые debug screenshots для визуального состояния и native tap/спектрограммы для звука. Критерий: подтверждённая корневая причина устранена, выбор оператора не имеет underrun/провалов/щелчков при навигации, performance smoke/тесты и native Windows сценарий зелёные. Ресурсоёмкие проверки выполнять последовательно, CARGO_BUILD_JOBS<=2, без параллельных GPU device.
