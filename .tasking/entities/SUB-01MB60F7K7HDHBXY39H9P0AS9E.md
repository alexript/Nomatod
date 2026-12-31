---
schema: 1
id: SUB-01MB60F7K7HDHBXY39H9P0AS9E
kind: subtask
title: Реализовать аналитические модели звука в syringa-p (FFT, STFT, огибающие, фаза, детекторы)
priority: 40
parent: TSK-01MB5R8HCZ5AS80MZF1XR534G4
result: |-
    Реализован публичный модуль аналитических моделей звука `syringa_p::audio::analysis` (`crates/syringa-p/src/audio/analysis.rs`), реэкспортирован также напрямую через `syringa_p::audio::*` (коммит be89404). Модель не зависит от правил игры, вычисляется вне audio callback и не содержит упоминаний пакета игры (тест `package_boundaries` проходит).

    - Типы графических рядов/моделей:
      - `TimeSeries` (время-сэмплы) и `MinMaxEnvelope::decimate(samples, columns)` (min-max конверты под ширину экрана — изолированные положительный и отрицательный пики в одной ячейке сохраняются точно).
      - `EnvelopeSeries`/`EnvelopePoint` (оконные RMS и peak по времени, шаг hop), свободные функции `rms_level`, `peak_level`.
      - `SpectrumAnalyzer` + `SpectrumCurve` (частоты, уровни в dB с порогом min_db, peak_bin, peak_frequency_hz, peak_db) — собственный детерминированный итеративный radix-2 FFT (Cooley–Tukey с битреверсом и предвычисленными таблицами twiddle и весами окна Hann/Hamming/Rectangular), нормализация амплитуды `2/sum(window)` даёт точную амплитуду синуса. `spectrum_db` обновляет внутренний `SpectrumCurve` без аллокаций, `magnitudes_into` пишет в вызываемый слайс. Также экспортированы `FftBuffers` и публичная `fft_in_place(real, imag)` без выделений памяти.
      - `StftAnalyzer` + `SpectrogramMatrix` (row-major `[time][freq]` `levels_db`, оси `time_seconds`/`frequencies_hz`, `level_at`, `band_energy_db` для полос, `max_level_db`, `compute`/`compute_windowed` с `&mut self` — переиспользует предвыделенные `real`/`imag` буферы и вместимость векторов матрицы на повторных вызовах).
      - `PhaseCloud`/`PhasePoint` (Lissajous точки и Pearson корреляция L/R) и `stereo_correlation` (in-phase ≈ +1, anti-phase ≈ −1, тишина/нулевая дисперсия → 0 без деления на 0).
      - `TimelineLanes`/`TimelineLane`/`TimelineEvent` (полосы/дорожки, интервальные события в секундах, поиск полосы по ID, `count_intersecting`, `active_at`, автоматический `duration_seconds`).
      - Дополнительно `TriggeredWaveform::capture` (триггер по растущему переходу через ноль для осциллографа), `magnitude_to_db`, `is_power_of_two_fft_size`.
    - Защита от NaN/Inf и защита диапазонов встроена везде (`finite_or_zero`, clamp, min_db). Детекторы `detect_defects(samples, DefectConfig)` возвращают `DefectReport` (click_indices, clip_ranges, dropout_ranges, non_finite_indices) и метод `is_clean()`.
    - Unit-тесты (7 тестов): точность FFT (пик в заданном бине с частотой и амплитудой 0.8 с окном Hann, и 1000 Гц с окном Hamming); сигнал чистой FM-синусоиды, синтезированный самим `FmSynth`, подтверждает частоту и амплитуду по спектру; min-max децимация сохраняет одиночный выброс; RMS синуса ≈ 1/√2; фазовая корреляция ±1; детекторы на чистом FM-сигнале дают 0 ложных срабатываний, а на врезанных щелчке/клиппинге/тишине/NaN находят все дефекты в правильных позициях; STFT различает 250 Гц и 2000 Гц во временных половинах сигнала с разницей полос >25 дБ; модели таймлайнов и триггерной осциллограммы проверены.
    Проверки: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` полностью зелёные (241 unit nomatod, 137 unit syringa-p и все интеграционные/редакторские/doctest тесты).
created_at: 2026-12-31T12:16:21.0955658Z
updated_at: 2026-12-31T12:39:49.1637336Z
completed_at: 2026-12-31T12:39:49.1637336Z
reopened_at: null
deleted_at: null
---

Создать публичный подмодуль syringa_p::audio (например audio/analysis или audio/diagnostics) с аналитическими моделями для графических представлений, вычисляемыми вне audio callback на предвыделенных буферах и без зависимости от правил игры: общие типы рядов (TimeSeries/MinMaxEnvelope для осциллограммы, кривая спектра в дБ, матрица STFT-спектрограммы с осями времени/частоты, облако L/R точек для вектороскопа, TimelineLanes/полосы и события); окна Hann/Hamming, min-max децимация под ширину экрана без потери пиков, RMS/peak огибающие, собственный детерминированный radix-2 FFT (in-place на буферах f32) и спектр в дБ, STFT спектрограмма, фазовая корреляция L/R и Lissajous-точки, детекторы щелчков/скачков (jump derivative + energy spike), перегрузки/клиппинга и провалов энергии (dropout), защита от NaN/Inf на входе и выходе. Unit-тесты точности FFT (частота пика и амплитуда синуса 440/1000 Гц), RMS известного сигнала, min-max децимация сохраняет пики, L/R корреляция (in-phase +1, anti-phase -1), детекторы искусственных щелчка/клиппинга/тишины на синтетических и синтезированных FmSynth сигналах. Не использовать строку названия игры в исходниках syringa-p (тест package_boundaries).

<!-- tasking-decompose:fingerprint=0e93f8570d4c2f1c19dc00be520a1e63ed36670e219a865d320c9b474bea893f:index=0 -->
