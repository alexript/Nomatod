---
schema: 1
id: SUB-01MBASZBDA88H2GX34363V35F7
kind: subtask
title: Выполнить round2-before диагностику сборки
priority: 2
parent: TSK-01MBAN2ZJK2TD4ZGRCZ1X96JMJ
created_at: 2027-01-02T08:59:01.4188122Z
updated_at: 2027-01-02T08:59:01.4188122Z
completed_at: null
reopened_at: null
deleted_at: null
---

Выполнить round2-before диагностику без применения оптимизаций: stabilized baseline по одной методике, cargo --timings для build/test/clippy, rustc self-profile дорогих крейтов, доли frontend/codegen/link, feature unification и стоимость тестовых линковок; сырые отчёты в target/build-diagnostics/round2-before/, список мер с ожидаемым вкладом в result.

<!-- tasking-decompose:fingerprint=570716ee1cc7e40cd44b688943c5d67e05247adcd1727813e5f363a6fe782b1f:index=0 -->
