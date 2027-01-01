---
schema: 1
id: BUG-01MB8XWK7WN5DH938HK9S7927M
kind: bug
title: 'Разгрузить Overview редактора: графика не должна блокировать музыку'
priority: 30
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
result: 'Задача разбита на три последовательные части: engine worker + измерения, интеграция игры/редактора + Overview stress-smoke, полная native/workspace приёмка. Требование выделенного worker в syringa-p предварительно добавлено в DOC-01MB1MEJAQT6SHH97TKD6PKSE7.'
created_at: 2027-01-01T15:28:56.5726834Z
updated_at: 2027-01-01T15:41:45.4087628Z
completed_at: 2027-01-01T15:41:45.4087628Z
reopened_at: null
deleted_at: null
---

Пользователь сообщает: интенсивные графические обновления на вкладке Overview вызывают заикания музыки. Нужно реализовать отдельный audio production worker НЕПОСРЕДСТВЕННО в движке `syringa-p`, а не в игре/редакторе. Движок владеет жизненным циклом worker и lock-free обменом; приложения только передают команды/партитуры и получают актуальные snapshots. Сначала измерить LiveAudioCore::advance_frames, SpectrogramAnalyzer/STFT, visualization refresh, Scene tessellation и GPU upload. Фоновый анализ/подготовка графиков не должны блокировать worker. Требования: pump наполняет PCM при интенсивном Overview, 0 underrun/повторов, корректный tempo; визуализация получает последние данные без устаревшего backlog; нет нескольких wgpu device, data races или неограниченных очередей; нет зависимости syringa-p от игры/редактора. Добавить повторяемый native/CPU сценарий, fmt/clippy/workspace, коммит. Ресурсы: последовательные сборки, CARGO_BUILD_JOBS<=2.
