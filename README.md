# cvm-rs

English | [简体中文](README.zh-CN.md)

Rust PAC, HAL, and Embassy ecosystem integration for CVA CHIP (曦华科技) CVM microcontrollers.

The initial target is **CVM012x (Cortex-M0+)**. This project is in early bring-up, with no hardware-validated board support yet. The CVM011x and CVM014x features are placeholders, not supported-device claims.

## Current status

| Component | Status |
| --- | --- |
| CVM012x SVD → PAC | Passes strict svd2rust generation and compilation checks for `thumbv6m-none-eabi` |
| PAC register API and `Peripherals::take()` | Integrated |
| PAC `rt` integration | 32 IRQs added from the SDK header and startup vectors; not hardware-tested |
| HAL | Embassy `Peri` resources, GPIO input, and async GPIO waits through the shared PORT IRQ implemented; not hardware-tested |
| Minimal RTT example | CVM0128 Flash ELF linked and inspected, awaiting board validation |
| Embassy executor / time driver | Not integrated yet; GPIO wait futures use standard Future/Waker interfaces |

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
| `svd/` | PAC generation entry point and IRQ patches, not hand-edited generated code |
| `docs/` | Architecture and development documentation; local vendor PDFs are excluded from version control |
| `.cargo/` | Default compilation target and future debugging configuration |
| `.github/workflows/` | Basic CI that does not require private vendor inputs |

### HAL resources

The HAL uses `peripherals!` and `Peri` from pinned `embassy-hal-internal = 0.5.0`.
The list in `cvm-hal/src/peripherals.rs` expands at crate root into the
`peripherals` module and `Peripherals` struct. It currently covers the PinMux
V1.2 LQFP-48 pins and UART0, not the QFN-32 pin set.

`let p = cvm_hal::init();` only acquires ownership and reserves the PAC singletons.
It panics on repeated acquisition or if the PAC was already taken. It does not yet
configure clocks, pins, or peripherals. Drivers accept `Peri<'_, T>`; use
`p.PA00.reborrow()` for a temporary borrow. The optional `defmt` feature enables
resource formatting.

### GPIO input and interrupts

`gpio::Input::new(pin, pull)` enables the selected port clock and configures the
pin as an ALT1 digital input. It can replace reset/debug/crystal functions; check
the actual board and package. It does not configure system clocks.

With HAL features `cvm012x,rt`, bind `PORT => cvm_hal::exti::InterruptHandler`
using `cvm_hal::bind_interrupts!`, then construct
`exti::ExtiInput::new(pin, pull, Irqs)`. This supports high/low and edge waits,
plus `embedded-hal` 1.0 and `embedded-hal-async` 1.0 input traits.
Each pin has its own interrupt configuration; no STM32-style EXTI channel token
is required. Cancelling a wait cleans up only its pin, keeping the shared vector
enabled. This is a one-shot notification interface, not an edge counter.

See the [implementation and Embassy introduction (Chinese)](docs/cvm012x-exti.md)
for usage, ownership, interrupt binding, cancellation, hardware evidence, and
the differences from STM32. Board validation remains outstanding.

### Planned HAL layout

Modules will be added when implemented, rather than created as empty scaffolding:

- `lib.rs`: `init(Config)`, peripheral ownership entry point, and PAC export.
- `clock`: clock configuration and actual peripheral frequencies.
- `gpio`: synchronous inputs and pin mappings implemented; output drivers remain to be added.
- `exti`: asynchronous GPIO edge/level waits through the shared PORT IRQ.
- `interrupt`: typed PORT interrupt bindings; extend to other IRQs with their drivers.
- `time_driver`: hardware timekeeping and wakeups for `embassy-time-driver`.
- `uart`, `spi`, `i2c`, etc.: polling paths first, followed by interrupt-driven async APIs.

Interfaces should favor compatibility with `embedded-hal`, `embedded-hal-async`, and `embedded-io` / `embedded-io-async`. Dependencies will be introduced as needed during implementation. Embassy crate versions must be selected as a compatible set.

## Development environment

Required: Rust stable, `thumbv6m-none-eabi`, rustfmt, GNU Make, Python 3, and **svd2rust 0.37.1**:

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

Generation uses strict checks and legacy identifier formatting. The latter prevents Rust type-name collisions between ADC registers such as `SC2` / `SC_2`. The Makefile currently supports only CVM012x. It first uses the Python standard library to add the 32 IRQs from `svd/patches/cvm012x-irqs.json` to `target/svd/CVM012x.svd`, then generates the PAC, leaving the original SVD unchanged. See the [IRQ source record](docs/cvm012x-irqs.md).

### Compilation checks

```sh
cargo check -p cvm-pac --features cvm012x
cargo check -p cvm-pac --features cvm012x,rt
cargo check -p cvm-pac --no-default-features --features cvm012x
cargo check -p cvm-hal --features cvm012x
cargo check -p cvm-hal --features cvm012x,rt,defmt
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
- `rt` provides peripheral vectors and handler bindings. Interrupt use still requires peripheral configuration, pending-state handling, and NVIC enabling; hardware behavior has not been tested.

### Optional: inspecting the SVD

IRQ patching requires only the Python 3 standard library. To optionally inspect the register map or work on YAML patches, use the Python svdtools package:

```sh
python3.12 -m venv .venv-svdtools
. .venv-svdtools/bin/activate
python -m pip install --only-binary=lxml svdtools==0.1.27
svd mmap CVA_MCU_SDK_M01xx_2/utilities/SVD/CVM012x.svd
svd interrupts CVA_MCU_SDK_M01xx_2/utilities/SVD/CVM012x.svd
```

The Python package is named `svdtools`, but its CLI is `svd`. Python 3.12 is used for compatibility with this release's lxml 4.x dependency.

## CVM0128 Flash bring-up

After generating the PAC, build the standalone Flash image from the repository
root. The example's `cvm012x` feature uses a **CVM0128-only layout**. Other
variants and applications at a bootloader offset need their own layouts.

```sh
cargo build --locked -p cvm-examples --bin hello --release
arm-none-eabi-objdump -h -s -j .vector_table target/thumbv6m-none-eabi/release/hello
```

`examples/memory.x` follows the SDK's `platform/devices/CVM012x/linker/CVM0128_flash.ld`
with 224 KiB of Flash and 16 KiB of contiguous SRAM. The optional SDK custom
section is unused. The 0xC0-byte vector table stays in Flash at address zero.
Its first word is the initial stack pointer 0x20004000 and its second points
to the Thumb Reset handler. The PAC supplies all 32 external interrupt vectors.

Following `drivers/cpu/startup/startup_M012x.S`, `hello` masks configurable
interrupts before using the stack. The `cortex-m-rt/zero-init-ram` feature
clears all SRAM word by word for ECC, including `.uninit`. The runtime copies
`.data` from Flash before the Rust entry point re-enables interrupts. The
example retains the reset clock and skips the SDK divider changes, Flash
prefetch setup and `SystemInit` clock switch. It leaves the watchdog untouched.

1. Identify the exact chip, package, board, debug probe, and test pins.
2. Inspect the ELF vectors, reset entry and RAM bounds.
3. Verify cold boot, ECC, watchdog and reset-clock behavior on the board.
4. Flash a minimal program and verify reliable entry and RTT output.
5. Validate GPIO through the PAC, then wrap it in a synchronous HAL.
6. Validate the added IRQ vector bindings and actual interrupt behavior.
7. Integrate the Embassy executor and time driver, then add async UART and other drivers.

There is no generic flashing command yet: flashing and memory layout depend on the actual chip and probe. `cargo check` is not a substitute for firmware linking or hardware validation.

## Checks and CI

After generating the PAC locally:

```sh
cargo fmt --all -- --check
cargo clippy -p cvm-pac -p cvm-hal --features cvm012x -- -D warnings
python3 cvm-hal/tests/check_api.py
```

The API check requires generated PAC files and dependencies fetched by the cargo
checks above. Host tests run the production EXTI wait engine against simulated
hardware, without vendor inputs:

```sh
cargo test --manifest-path cvm-hal/tests/host/Cargo.toml \
  --target x86_64-unknown-linux-gnu --target-dir target/hal-host-tests --locked
```

Use your Rust host target on other platforms. The isolated test workspace keeps
the host critical-section implementation out of firmware dependencies.

A fresh checkout contains neither the vendor SVD nor generated code. CI therefore checks workspace metadata, handwritten Rust formatting, IRQ patch regression tests using synthetic inputs, and the EXTI host tests; it does not claim to validate firmware or full PAC compilation. Reproducible generation and compilation checks can be added once a redistributable SVD / PAC source is available.

## Contribution guidelines

- Register addresses, bit definitions, IRQs, and memory layouts must be grounded in vendor documentation, not guesses.
- Keep the original vendor SVD unchanged and record corrections in reviewable patches.
- Do not commit the SDK, vendor PDFs, local virtual environments, build artifacts, or generated code.
- For hardware-related changes, record the chip, board, and validation results. Distinguish compilation checks from hardware validation.
