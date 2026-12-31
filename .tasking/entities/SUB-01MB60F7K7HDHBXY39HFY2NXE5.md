---
schema: 1
id: SUB-01MB60F7K7HDHBXY39HFY2NXE5
kind: subtask
title: 'Приёмка аудиоанализа и tap: 0 аллокаций, переполнение, живой и офлайн сценарии'
priority: 40
parent: TSK-01MB5R8HCZ5AS80MZF1XR534G4
depends_on:
    - SUB-01MB60F7K7HDHBXY39HE6MS9QX
created_at: 2026-12-31T12:16:21.0955658Z
updated_at: 2026-12-31T12:16:21.0955658Z
completed_at: null
reopened_at: null
deleted_at: null
---

Финальная приёмка задачи TSK-01MB5R8HCZ5AS80MZF1XR534G4: интеграционный тест с GlobalAlloc-счётчиком (отдельный тест-файл с одним тестом как audio_voice_allocations.rs) подтверждает 0 аллокаций в горячем цикле audio callback (mix/mix_stereo/process_bus/Sequencer::render + tap push при активном сборе) и отсутствие Mutex в producer-типах tap; тест переполнения ringbuf показывает, что звук не останавливается и не задерживается, а счётчик потерь растёт корректно. Проверить сравнением офлайн-рендера с tap и без tap побитовую/пороговую идентичность звука. Ручной/автоматический smoke на реальном аудиоустройстве Windows (AudioOutput с включённым tap возвращает живые PCM и снимки за интервал). Прогнать cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace и затронутые smoke. Обновить AGENTS.md при необходимости описания публичной диагностики, сделать коммит и записать результат; после закрытия всех подзадач закрыть родительскую задачу TSK-01MB5R8HCZ5AS80MZF1XR534G4 сводным результатом.

<!-- tasking-decompose:fingerprint=0e93f8570d4c2f1c19dc00be520a1e63ed36670e219a865d320c9b474bea893f:index=3 -->
