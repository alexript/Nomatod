---
schema: 1
id: BUG-01MB8XWK7WN5DH938HK9S7927M
kind: bug
title: 'Разгрузить Overview редактора: графика не должна блокировать музыку'
priority: 30
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
created_at: 2027-01-01T15:28:56.5726834Z
updated_at: 2027-01-01T15:28:56.5726834Z
completed_at: null
reopened_at: null
deleted_at: null
---

Пользователь сообщает: интенсивные графические обновления на вкладке Overview вызывают заикания музыки. Предположение — выделить музыке отдельный поток/ядро, возможно несколько. Сначала измерить LiveAudioCore::advance_frames, SpectrogramAnalyzer/STFT, visualization refresh, Scene tessellation и GPU upload. Реализовать подходящее разделение: фоновый анализ/подготовка графиков и/или отдельный audio production worker с lock-free передачей, без конкуренции за wgpu device. Требования: pump продолжает наполнять PCM при интенсивном Overview, 0 underrun/повторов, корректный tempo; графики обновляются из последних данных без устаревшего backlog; нет нескольких wgpu device, data races или неограниченных очередей. Добавить повторяемый native/CPU сценарий, fmt/clippy/workspace, коммит. Ресурсы: последовательные сборки, CARGO_BUILD_JOBS<=2.
