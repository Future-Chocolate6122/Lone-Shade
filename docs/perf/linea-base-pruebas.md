# Línea base de pruebas

Medida el 2026-12-15 en la rama `perf/herramientas`, sobre v0.2.2 (05cf8777), con rustc 1.100.1 y el perfil `dev` de
Cargo (`opt-level = 1`).

```powershell
scripts\cargo.ps1 test -p sce-elf -p rdna --no-fail-fast
```

```powershell
scripts\cargo.ps1 test --workspace --no-fail-fast
```

Todo el workspace compila y pasa. No solo tienen pruebas sce-elf y rdna.

| Crate | Pasan | Fallan | Ignoradas |
| --- | --- | --- | --- |
| dsport (runtime) | 135 | 0 | 5 |
| rdna | 59 | 0 | 0 |
| native (incluye `tests\kernels.rs`) | 49 + 1 | 0 | 0 |
| dsconfig | 28 | 0 | 0 |
| launcher | 15 | 0 | 0 |
| sce-elf | 3 | 0 | 0 |
| **Total** | **290** | **0** | **5** |

- Tiempo: 38 s para sce-elf y rdna, y 246 s para el workspace entero partiendo de esa compilación.
- Ignoradas (`#[ignore]`, se lanzan a mano con `-- --ignored`):
  `gpu::tiling::tests::detile_speed` y `hle::libs::acm_conv::tests::bench_process` son medidas de
  velocidad; `hle::libs::ajm::tests::at9_offline` y `at9_survey` decodifican audio, y
  `pcsettings::prompts::tests::variant_targets_dump` vuelca datos. No las he lanzado: las de
  audio probablemente necesitan archivos del juego, y sus salidas no deben entrar en Git.
- Avisos de compilación: 139 en dsport (tests), 5 en native, 5 en dsconfig y 1 en rdna. Ninguno
  es un error.
- No hay CI. Esta tabla es la referencia: un cambio que rompa una de estas 290 pruebas es una
  regresión.

`detile_speed` mide la conversión de texturas (las subidas aparecen en los tirones). Sirve como
microbenchmark cuando se toque ese código:

```powershell
scripts\cargo.ps1 test --release -p dsport detile_speed -- --ignored --nocapture
```
