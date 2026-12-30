---
schema: 1
id: SUB-01MB280GW7G8KV20GA1C26PNRE
kind: subtask
title: Реализовать версионированное атомарное сохранение
priority: 20
parent: TSK-01MB1KV5QQT3RPM8CS31Q2RA9Y
created_at: 2026-12-30T01:11:09.959277Z
updated_at: 2026-12-30T01:11:09.959277Z
completed_at: null
reopened_at: null
deleted_at: null
---

Добавить SaveData schema v1 для completed/unlocked levels, artifacts, six Loadout, language и ControlSettings; platform data root для Windows/Linux/macOS. SaveStore выполняет validated JSON, backup, flush+atomic replace (Windows/Unix), чтение и безопасный fallback на последний валидный backup с понятной диагностикой.

<!-- tasking-decompose:fingerprint=0ab9b5b61de6c02641e95b1a3aa06f1e1bdb4fba445bf6ee1727044c7e7fc389:index=0 -->
