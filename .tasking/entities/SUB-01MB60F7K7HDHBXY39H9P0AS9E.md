---
schema: 1
id: SUB-01MB60F7K7HDHBXY39H9P0AS9E
kind: subtask
title: Реализовать аналитические модели звука в syringa-p (FFT, STFT, огибающие, фаза, детекторы)
priority: 40
parent: TSK-01MB5R8HCZ5AS80MZF1XR534G4
created_at: 2026-12-31T12:16:21.0955658Z
updated_at: 2026-12-31T12:16:21.0955658Z
completed_at: null
reopened_at: null
deleted_at: null
---

Создать публичный подмодуль syringa_p::audio (например audio/analysis или audio/diagnostics) с аналитическими моделями для графических представлений, вычисляемыми вне audio callback на предвыделенных буферах и без зависимости от правил игры: общие типы рядов (TimeSeries/MinMaxEnvelope для осциллограммы, кривая спектра в дБ, матрица STFT-спектрограммы с осями времени/частоты, облако L/R точек для вектороскопа, TimelineLanes/полосы и события); окна Hann/Hamming, min-max децимация под ширину экрана без потери пиков, RMS/peak огибающие, собственный детерминированный radix-2 FFT (in-place на буферах f32) и спектр в дБ, STFT спектрограмма, фазовая корреляция L/R и Lissajous-точки, детекторы щелчков/скачков (jump derivative + energy spike), перегрузки/клиппинга и провалов энергии (dropout), защита от NaN/Inf на входе и выходе. Unit-тесты точности FFT (частота пика и амплитуда синуса 440/1000 Гц), RMS известного сигнала, min-max децимация сохраняет пики, L/R корреляция (in-phase +1, anti-phase -1), детекторы искусственных щелчка/клиппинга/тишины на синтетических и синтезированных FmSynth сигналах. Не использовать строку названия игры в исходниках syringa-p (тест package_boundaries).

<!-- tasking-decompose:fingerprint=0e93f8570d4c2f1c19dc00be520a1e63ed36670e219a865d320c9b474bea893f:index=0 -->
