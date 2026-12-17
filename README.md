# cvm-rs

English | [简体中文](README.zh-CN.md)

Rust PAC, HAL, and Embassy ecosystem integration for CVA CHIP (曦华科技) CVM microcontrollers.

The initial target is **CVM012x (Cortex-M0+)**. This project is in early bring-up, with no hardware-validated board support yet. The CVM011x and CVM014x features are placeholders, not supported-device claims.

## Current status

| Component | Status |
| --- | --- |
| CVM012x SVD → PAC | Passes strict svd2rust generation and compilation checks for `thumbv6m-none-eabi` |
| PAC register API and `Peripherals::take()` | Integrated |
| PAC `rt` integration | Wired up, but the vendor SVD has no interrupt definitions; `Interrupt` is empty |
| HAL | Only re-exports the PAC; no drivers implemented yet |
| Minimal RTT example | Source available; build script and linker configuration still need fixes; not tested on hardware |
| Embassy executor / time driver / async peripherals | Not integrated yet |

Passing compilation checks does not validate register semantics, startup behavior, or hardware operation.

## Architecture

The project follows the register access → chip HAL → application layering common in the Embassy ecosystem. It does not reimplement the executor or generic async interfaces.

```text
Applications and board examples (examples)
    ├── embassy-executor: async task scheduling (planned)
    ├── embassy-time: time API (planned)
    └── cvm-hal: initialization, peripheral ownership, drivers, interrupts, time driver
            └── cvm-pac: registers, peripheral singletons, chip interrupt definitions
                    └── Vendor SVD + any necessary patches
```

| Directory | Responsibility |
| --- | --- |
| `cvm-pac/` | Wrapper for svd2rust output, chip features, and runtime linker support |
| `cvm-hal/` | Chip HAL; planned GPIO, clocks, async peripherals, and Embassy time driver |
| `examples/` | Firmware entry points, memory layout, board pin selection, and usage examples |
| `svd/` | PAC generation entry point and future YAML patches, not hand-edited generated code |
| `docs/` | Architecture and development documentation; local vendor PDFs are excluded from version control |
| `.cargo/` | Default compilation target and future debugging configuration |
| `.github/workflows/` | Basic CI that does not require private vendor inputs |

### Planned HAL layout

Modules will be added when implemented, rather than created as empty scaffolding:

- `lib.rs`: `init(Config)`, peripheral ownership entry point, and PAC export.
- `clock`: clock configuration and actual peripheral frequencies.
- `gpio`: input/output, pin ownership, and alternate-function constraints; synchronous first, interrupt support later.
- `interrupt`: chip IRQs and typed interrupt bindings.
- `time_driver`: hardware timekeeping and wakeups for `embassy-time-driver`.
- `uart`, `spi`, `i2c`, etc.: polling paths first, followed by interrupt-driven async APIs.

Interfaces should favor compatibility with `embedded-hal`, `embedded-hal-async`, and `embedded-io` / `embedded-io-async`. Dependencies will be introduced as needed during implementation. Embassy crate versions must be selected as a compatible set.

## Development environment

Required: Rust stable, `thumbv6m-none-eabi`, rustfmt, GNU Make, and **svd2rust 0.37.1**:

```sh
rustup target add thumbv6m-none-eabi
rustup component add rustfmt
cargo install svd2rust --version 0.37.1 --locked
```

The default toolchain and target are configured in `rust-toolchain.toml` and `.cargo/config.toml`.

### Vendor input files

The default input is the SVD from a local SDK:

```text
CVA_MCU_SDK_M01xx_2/utilities/SVD/CVM012x.svd
```

Redistribution permission for the SDK, SVDs, and PDFs has not been confirmed, so they are not committed. Supply the input from a lawfully obtained vendor SDK. Generated PAC files are also excluded; **generate them before compiling a fresh checkout**.

## Generating and using the PAC

Run from the repository root:

```sh
make -C svd pac
```

To use an original or patched SVD from another location:

```sh
make -C svd pac SVD=/absolute/path/to/CVM012x.svd
```

Output goes to `cvm-pac/src/gen/cvm012x/`. Do not edit it by hand; make changes in the generation configuration or SVD patch layer.

Generation uses strict checks and legacy identifier formatting. The latter prevents Rust type-name collisions between ADC registers such as `SC2` / `SC_2`. The Makefile currently supports only CVM012x and does not yet apply YAML patches automatically.

### Compilation checks

```sh
cargo check -p cvm-pac --features cvm012x
cargo check -p cvm-pac --features cvm012x,rt
cargo check -p cvm-pac --no-default-features --features cvm012x
cargo check -p cvm-hal --features cvm012x
```

In an application's `Cargo.toml`:

```toml
[dependencies]
cvm-pac = { path = "../cvm-pac", features = ["cvm012x"] }
```

```rust
let peripherals = cvm_pac::Peripherals::take().unwrap();
```

- Select exactly one chip feature.
- The default `critical-section` feature provides safe `Peripherals::take()`. The final application must supply a critical-section implementation. The workspace currently enables the single-core implementation in `cortex-m`; revisit this if integrating an RTOS or another implementation, and do not enable conflicting implementations.
- `rt` enables `cortex-m-rt/device`, runtime support in the generated code, and a linker search path for `device.x`.
- **Peripheral IRQ definitions are currently missing. Enabling `rt` alone does not make UART or timer interrupts usable.**

### Optional: inspecting the SVD

Python is not required to generate the PAC. To inspect the register map or work on YAML patches, use the Python svdtools package:

```sh
python3.12 -m venv .venv-svdtools
. .venv-svdtools/bin/activate
python -m pip install --only-binary=lxml svdtools==0.1.27
svd mmap CVA_MCU_SDK_M01xx_2/utilities/SVD/CVM012x.svd
svd interrupts CVA_MCU_SDK_M01xx_2/utilities/SVD/CVM012x.svd
```

The Python package is named `svdtools`, but its CLI is `svd`. Python 3.12 is used for compatibility with this release's lxml 4.x dependency.

## Bring-up sequence

1. Identify the exact chip, package, board, debug probe, and test pins.
2. Verify `examples/memory.x` and fix the example build script and linker configuration.
3. Check watchdog, ECC, and reset-clock requirements against vendor startup code. Some initialization may need to run before the normal Rust entry point.
4. Flash a minimal program and verify reliable entry and RTT output.
5. Validate GPIO through the PAC, then wrap it in a synchronous HAL.
6. Complete the SVD interrupt definitions using vendor IRQ declarations and startup vectors.
7. Integrate the Embassy executor and time driver, then add async UART and other drivers.

There is no generic flashing command yet: flashing and memory layout depend on the actual chip and probe. `cargo check` is not a substitute for firmware linking or hardware validation.

## Checks and CI

After generating the PAC locally:

```sh
cargo fmt --all -- --check
cargo clippy -p cvm-pac -p cvm-hal --features cvm012x -- -D warnings
```

A fresh checkout contains neither the vendor SVD nor generated code. CI therefore checks only workspace metadata and handwritten Rust formatting; it does not claim to validate firmware or full PAC compilation. Reproducible generation and compilation checks can be added once a redistributable SVD / PAC source is available.

## Contribution guidelines

- Register addresses, bit definitions, IRQs, and memory layouts must be grounded in vendor documentation, not guesses.
- Keep the original vendor SVD unchanged and record corrections in reviewable patches.
- Do not commit the SDK, vendor PDFs, local virtual environments, build artifacts, or generated code.
- For hardware-related changes, record the chip, board, and validation results. Distinguish compilation checks from hardware validation.
