---
schema: 1
id: TSK-01MB5QXZ5ENQRYTSYT81E3KHE5
kind: task
title: Встроить в syringa-p генерацию спектрограмм и сравнение с ожидаемым видом
priority: 40
parent: STO-01MB5QWKSWXFDRYV5PG9PTNGTX
depends_on:
    - TSK-01MB5QXYWKCNTH50HBQHEY4ZQV
    - TSK-01MB5R8HCZ5AS80MZF1XR534G4
result: |-
    Реализован публичный модуль спектрограмм внутри syringa-p — `syringa_p::audio::spectrogram` (`crates/syringa-p/src/audio/spectrogram.rs`), без внешних графических программ и новых зависимостей. Коммит `d36042f`.

    Что сделано:
    - Модель `Spectrogram` + переиспользуемый `SpectrogramAnalyzer` на базе `StftAnalyzer` (собственный radix-2 FFT на предвыделенных буферах, `WindowFunction` получил serde `snake_case`). Источники сэмплов: `from_samples` (офлайн-рендер, drain tap), `from_interleaved` (любое число каналов, сведение в моно), `from_recorded` (`RecordedAudio`), `from_wav_bytes` (PCM16/Float32 WAV) — проверены источники Master/MusicBus/SfxBus через `SignalTapHub` drain, офлайн `FmSynth`, WAV и реальный выход эффектов через `AudioEffects::process_bus` + `EngineTelemetry` (`SignalSource::EffectOutput`).
    - Масштабы `SpectrogramFrequencyScale::{Linear, Logarithmic}` (позиции оси 0..1, интерполяция уровней по частоте), шкала dB (`min_db`/`max_db`), метки оси времени с позициями и подписями (`s`), частотные тики (линейная сетка или лог-распределённые Гц/кГц) и палитра интенсивности `spectrogram_color` с легендой dB.
    - Графическое представление движком: `draw_into` (рисует в существующий `Scene`, учитывая его камеру), `to_scene` -> `Scene`, `to_batched_scene` -> `BatchedScene` через `LayeredScene`, ограничение сетки (`max_columns`/`max_rows`), текст через `VectorFont`. Экспорт средствами syringa-p: `to_svg` / `save_svg` / `save_to_diagnostics` — самодостаточный SVG (heatmap-прямоугольники, оси, тики, подписи с XML-экранированием, шкала dB).
    - Эталонный профиль `SpectrogramProfile` (компактный `serde_json`, `schema_version=1`, метаданные sample_rate/fft_size/hop_size/window/min-max_freq/duration, `bands`, `band_levels_db` по 32 временным окнам, `window_rms_db`, RMS и flux сигнала-эталона и `SpectrogramTolerances` с порогами). Валидация структуры при `from_json` (`validate`).
    - Метрики отличия и детекторы в `compare_with_profile` / `SpectrogramAnalyzer::compare_samples`: средний и максимальный по окнам модуль разницы энергий полос (dB), детектор паразитных гармоник/второго тона (число полос с превышением `parasitic_band_excess_db`), детектор провалов/тишины (оконное RMS относительно окна эталона на `dropout_drop_db` и абсолютный порог `dropout_quiet_dbfs`), детектор щелчков/разрывов фазы (скачки соседних сэмплов выше `click_jump_threshold`), перегрузка/клиппинг (`clip_level`, число сэмплов, `max_abs_sample`), спектральный поток (`spectral_flux_mean`, `spectral_flux_max`, отношение среднего flux и пиковая проверка), нечисловые сэмплы; итоговый `passed` и читаемый список `failures`.

    Проверки (Windows):
    - Тесты подтверждают, что чистый детерминированный FM-рендер проходит профиль без ложных срабатываний, а врезанные дефекты надёжно выявляются каждый своим детектором: тишина 0.5 с (`dropout_detected`, >=3 окон), наложение второго тона 2650 Гц (`parasitic_detected`, полосы с приростом >7 dB), щелчки/разрывы (`click_detected`, >=5 скачков), клиппинг (`clipping_detected`, >100 сэмплов); JSON round-trip и отклонение неверной `schema_version`.
    - Геометрия `Scene` и `BatchedScene` ограничена и тесселируется без NaN/inf, координаты попадают в клип области, SVG структурно проверен и записан/прочитан.
    - Реальный `Renderer` проверен автотестом: бинарник `src/bin/spectrogram_render_smoke.rs` открывает окно через `run_game` и рендерит 16 кадров спектрограмм (`log` и `linear`) через `Renderer` + сохраняет SVG. Интеграционный тест `tests/spectrogram_renderer.rs` запускает его в отдельном процессе (на Linux без display — под `xvfb-run`). Локально (debug и `--release`) smoke прошёл: 16 кадров, `scene_commands=10460`, `batch_indices=68940`, `svg_bytes=742783`. Команда добавлена в платформенные smoke-шаги `.github/workflows/ci.yml` (на Linux под `xvfb-run`).
    - `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` и полный `cargo test --workspace` успешны. Добавлена запись в `AGENTS.md`, `.gitignore` обновлён (`target/` для каталогов всех крейтов).
created_at: 2026-12-31T09:47:06.7986669Z
updated_at: 2026-12-31T13:43:00.5868602Z
completed_at: 2026-12-31T13:43:00.5868602Z
reopened_at: null
deleted_at: null
---

Реализовать генерацию спектрограммы как составную часть движка syringa-p (публичный модуль визуализации/диагностики аудио внутри крейта syringa-p, использующий общие типы графических представлений и средства рендеринга движка — lyon/Scene/vector batch и wgpu при необходимости, без внешних программ построения графиков и отдельного CLI как основной реализации). Модуль принимает сэмплы из любого источника движка (офлайн-рендер, WAV-запись, tap мастер-шины, Music/SFX-шины, выхода эффектов) и строит модель спектрограммы «частота от времени» (STFT на предвыделенных буферах с собственным radix-2 FFT или минимальной кроссплатформенной зависимостью по лицензии MIT/Apache, логарифмический и линейный масштаб частоты, шкала dB, ось времени с метками и цветовая шкала интенсивности), преобразуемую в отображаемую движком геометрию (Scene / батч движка для живого оверлея и просмотра записи) и пригодную для экспорта в SVG/изображение средствами syringa-p. Добавить вычисление метрик отличия от ожидаемой спектрограммы/профиля: разница энергий по частотным полосам и временным окнам, детектор провалов/тишины (dropout), щелчков/разрывов фазы, перегрузки/клиппинга, спектрального потока (spectral flux), появления паразитных гармоник (наслоение второго трека). Эталонный профиль хранится в компактном текстовом виде (JSON, serde уже есть в syringa-p) вместе с метаданными (частота дискретизации, размер FFT, hop, окно, допуски). Критерий: вызов из библиотеки syringa-p формирует спектрограмму и графическое представление для любого внутреннего звука движка; на тестовых сигналах с врезанными дефектами (тишина, наложенный второй тон, щелчок, клиппинг) детекторы и метрики надёжно выявляют каждый дефект по порогу; отображение через Renderer движка и экспорт проверены автотестами.
