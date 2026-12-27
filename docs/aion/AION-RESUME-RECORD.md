# EIDOLITH v0.6.0 — AION Resume Record

- **Last verified checkpoint**: Wave 1–3 + Stage 5 C11/C++17 SDK + Stage 6 harnesses + RTX 4070 Vulkan probe (`seam_ok=1 recovery_exact=1`) all passing on `feat/v0.6.0-aion`
- **Active branch**: `feat/v0.6.0-aion`
- **Current stage**: Step 2 — `v0.5.0` vs `v0.6.0` comparison benchmarks, 10-minute NOOSPHERE soak, and 30-minute AION mixed-workload soak
- **Current failures**: None
- **Verified checks**: `aion_{oracle,aegis,atlas,chronos,entropy,genesis,lumen,nexus,system_wide}` all PASS; `aion_nexus` PASS on `default`, `minimal-headless`, `renderer-only`; 11/11 MSVC `/W4 /WX` ABI + LUMEN contract tests PASS; RTX 4070 `lumen_aion_vk_probe` PASS (`cpu_packet_gen_us=36 vulkan_gpu_exec_us=12 seam_ok=1 recovery_exact=1`); `aion_benchmark_suite` `ORACLE_OVERHEAD_STRIDE16=+0.38% parity=PASS`; `aion_system_wide_proof` 5s soak PASS (`h2o_drift=0 sed_drift=0 named_intact=7`).
- **Next command**: Run `v0.6.0` comparison benchmarks, `noosphere_grand_trials -- --soak-secs 600`, and `aion_system_wide_proof -- --soak-secs 1800 --cold-restores 20 --inject-faults`.
