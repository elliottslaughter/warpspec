## 2026-11-10 13:08 CT sym-aa tla-gpu-model-checker symkvsm A/A: noise 0.877%, REJECT
- Base 65924a36-dirty; ctl bin 4636a233, exp bin 4636a233
- A/A: gpu0 job 932b2936, 6 valid of 6 pairs ABBA (+2 warmup), mean x1.0055, 95% CI x0.9963-1.0147, sd 0.877%; A/A noise 0.877% (this run); REJECT: 95% CI x0.9963-1.0147 lies below the bar x1.0175 (2x A/A noise)
- Metric: KVS Medium BFS (lower is better), median ctl 0.0136 s, exp 0.0135 s; 0 invalid arms
- Accuracy: output fingerprint match identical on all 14 arms
- Env: NVIDIA GeForce RTX 5090, driver 595.99.02, CUDA 13.2; SM 2430-2497 MHz after arms; 42-44 C; no thermal or hardware slowdown; host load <= 18.12
- Record: /home/praveen/code/tla-gpu-model-checker/_scratch/gpu-ab/tla-gpu-model-checker-symkvsm-sym-aa-20261110-1250/result.json
