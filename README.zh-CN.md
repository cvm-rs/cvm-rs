# cvm-rs

[English](README.md) | 简体中文

面向曦华科技（CVA CHIP）CVM 系列 MCU 的 Rust PAC、HAL 与 Embassy 生态适配项目。

当前首先适配 **CVM012x（Cortex-M0+）**。项目处于早期 bring-up 阶段，尚无已验证的板级支持；CVM011x、CVM014x 的 feature 仅为占位，不代表芯片已受支持。

## 当前进度

| 部分 | 状态 |
| --- | --- |
| CVM012x SVD → PAC | 已通过 svd2rust 严格生成及 `thumbv6m-none-eabi` 编译检查 |
| PAC 寄存器 API、`Peripherals::take()` | 已接入 |
| PAC `rt` 集成 | 已从 SDK 头文件和启动向量表补齐 32 个 IRQ，尚未上板验证 |
| HAL | 已接入 Embassy `Peri`、同步 GPIO 输入及共享 PORT IRQ 的异步等待；尚未上板验证 |
| 最小 RTT 示例 | 已链接并检查 CVM0128 Flash ELF，尚未上板验证 |
| Embassy executor / time driver | 尚未接入；GPIO 等待使用标准 Future/Waker 接口 |

编译检查通过不等于寄存器语义、启动流程或硬件行为已经验证。

## 项目分层

沿用 Embassy 生态常见的“寄存器访问 → 芯片 HAL → 应用”分层，不在本仓库重新实现 executor 或通用异步接口。

```text
应用与板级示例（examples）
    ├── embassy-executor：异步任务调度（计划接入）
    ├── embassy-time：时间接口（计划接入）
    └── cvm-hal：初始化、外设所有权、驱动、中断与 time driver
            └── cvm-pac：寄存器、外设单例与芯片中断描述
                    └── 厂商 SVD + 后续必要的修补
```

| 目录 | 职责 |
| --- | --- |
| `cvm-pac/` | svd2rust 生成代码的包装、芯片 feature、运行时链接支持 |
| `cvm-hal/` | 芯片级 HAL；后续提供 GPIO、时钟、异步外设与 Embassy time driver |
| `examples/` | 固件入口、内存布局、板级引脚选择与使用示例 |
| `svd/` | PAC 生成入口和 IRQ 修补表，不存放可手改的生成代码 |
| `docs/` | 架构和开发流程文档；本地厂商 PDF 不纳入版本控制 |
| `.cargo/` | 默认编译目标与后续调试配置 |
| `.github/workflows/` | 不依赖厂商私有输入的基础 CI |

### HAL 资源入口

HAL 使用 `embassy-hal-internal = 0.5.0` 的 `peripherals!` 和 `Peri`，资源清单位于
`cvm-hal/src/peripherals.rs`，在 crate 根部展开为 `peripherals` 模块和 `Peripherals`。
当前清单为 PinMux V1.2 的 LQFP-48 引脚及 UART0，不适用于 QFN-32 的引脚集合。

`let p = cvm_hal::init();` 仅获取资源所有权，同时占用 PAC 单例；重复调用或此前已
取得 PAC 都会 panic。目前不配置时钟、引脚或外设。驱动接收 `Peri<'_, T>`，
可使用 `p.PA00.reborrow()` 临时借用资源。可选 `defmt` feature 启用资源格式化。

### GPIO 输入与中断

`gpio::Input::new(pin, pull)` 会打开所选端口时钟，并把引脚配置为 ALT1 数字输入；
它可能替换 reset/debug/晶振功能，应按实际板卡和封装选择引脚，不会配置系统时钟。

启用 HAL 的 `cvm012x,rt`，通过 `cvm_hal::bind_interrupts!` 绑定
`PORT => cvm_hal::exti::InterruptHandler`，然后用
`exti::ExtiInput::new(pin, pull, Irqs)` 创建异步输入。支持高低电平与边沿等待，
实现 `embedded-hal` 1.0 和 `embedded-hal-async` 1.0 的输入接口。
各引脚独立配置中断，不需要 STM32 式 EXTI 通道 token；取消等待仅清理自己的引脚，
共享向量保持启用。这是一次性事件通知接口，不是边沿计数器。

详见 [CVM012x EXTI 实现与 Embassy 入门说明](docs/cvm012x-exti.md)，包括使用方法、
所有权、中断绑定、取消处理、硬件来源及与 STM32 的区别。仍需上板验证。

### HAL 的规划结构

仅在实现对应功能时增加模块，不预先创建空壳：

- `lib.rs`：`init(Config)`、外设所有权入口、PAC 导出。
- `clock`：时钟配置及实际外设频率。
- `gpio`：已实现同步输入及引脚映射；输出驱动后续添加。
- `exti`：通过共享 PORT IRQ 实现异步 GPIO 边沿/电平等待。
- `interrupt`：已提供 PORT 的类型化中断绑定；其他 IRQ 随对应驱动添加。
- `time_driver`：对接 `embassy-time-driver` 的硬件时间基准与唤醒。
- `uart`、`spi`、`i2c` 等：先完成轮询路径，再实现中断驱动的 async API。

接口优先兼容 `embedded-hal`、`embedded-hal-async`、`embedded-io` / `embedded-io-async`；相关依赖将在实现时按实际需要引入。Embassy crate 版本需成组选择兼容版本。

## 开发环境

需要 Rust stable、`thumbv6m-none-eabi`、rustfmt、GNU Make、Python 3，以及 **svd2rust 0.37.1**：

```sh
rustup target add thumbv6m-none-eabi
rustup component add rustfmt
cargo install svd2rust --version 0.37.1 --locked
```

本仓库的 `rust-toolchain.toml` 和 `.cargo/config.toml` 已配置默认工具链及目标。

### 厂商输入文件

默认生成输入为本地 SDK 中的：

```text
CVA_MCU_SDK_M01xx_2/utilities/SVD/CVM012x.svd
```

SDK、SVD 和 PDF 的再分发许可尚未确认，因此不随仓库提交。请从合法获取的厂商 SDK 提供输入。生成的 PAC 同样不随仓库提交；**首次检出后必须先生成，再编译**。

## 生成和使用 PAC

在仓库根目录执行：

```sh
make -C svd pac
```

也可以使用其他位置的原始或已修补 SVD：

```sh
make -C svd pac SVD=/absolute/path/to/CVM012x.svd
```

生成结果位于 `cvm-pac/src/gen/cvm012x/`。不要手工编辑；修改应发生在生成配置或 SVD 修补层。

生成使用严格检查和 legacy 命名规则：后者用于避免 ADC 的 `SC2` / `SC_2` 等名称在 Rust 类型转换时发生冲突。当前 Makefile 仅支持 CVM012x，会先用 Python 标准库将 `svd/patches/cvm012x-irqs.json` 的 32 个 IRQ 补入 `target/svd/CVM012x.svd`，再生成 PAC；原始 SVD 保持不变。来源与编号见 [IRQ 核对记录](docs/cvm012x-irqs.md)。

### 编译检查

```sh
cargo check -p cvm-pac --features cvm012x
cargo check -p cvm-pac --features cvm012x,rt
cargo check -p cvm-pac --no-default-features --features cvm012x
cargo check -p cvm-hal --features cvm012x
cargo check -p cvm-hal --features cvm012x,rt,defmt
```

在应用的 `Cargo.toml` 中：

```toml
[dependencies]
cvm-pac = { path = "../cvm-pac", features = ["cvm012x"] }
```

```rust
let peripherals = cvm_pac::Peripherals::take().unwrap();
```

- 芯片 feature 必须且只能选择一个。
- 默认 `critical-section` feature 提供安全的 `Peripherals::take()`；最终应用需提供临界区实现。当前 workspace 的 `cortex-m` 已启用单核实现，后续若接入 RTOS 或其他实现应重新审视，不能重复选择。
- `rt` 启用 `cortex-m-rt/device` 和生成代码的运行时支持，并提供 `device.x` 的链接搜索路径。
- `rt` 已提供外设向量表和中断绑定；使用中断仍需配置外设、清除挂起状态并启用相应 NVIC IRQ，尚未完成硬件验证。

### 可选：查看 SVD

IRQ 修补仅需要 Python 3 标准库，无需安装 Python 包。查看寄存器布局或后续编写 YAML patch 时，可选用 Python 版 svdtools：

```sh
python3.12 -m venv .venv-svdtools
. .venv-svdtools/bin/activate
python -m pip install --only-binary=lxml svdtools==0.1.27
svd mmap CVA_MCU_SDK_M01xx_2/utilities/SVD/CVM012x.svd
svd interrupts CVA_MCU_SDK_M01xx_2/utilities/SVD/CVM012x.svd
```

Python 包名是 `svdtools`，命令名是 `svd`。使用 Python 3.12 是为了兼容该版本依赖的 lxml 4.x。

## CVM0128 Flash 启动

生成 PAC 后，在仓库根目录构建独立的 Flash 镜像。示例的 `cvm012x` feature 使用
**CVM0128 专用布局**，不适用于其他型号或带 Bootloader 偏移的应用。

```sh
cargo build --locked -p cvm-examples --bin hello --release
arm-none-eabi-objdump -h -s -j .vector_table target/thumbv6m-none-eabi/release/hello
```

`examples/memory.x` 依据 SDK 的 `platform/devices/CVM012x/linker/CVM0128_flash.ld`
配置 224 KiB Flash 和 16 KiB 连续 SRAM。示例不用 SDK 的可选自定义段。
向量表保留在 Flash 地址 0，占 0xC0 字节。首字为栈顶 0x20004000，第二字指向
Thumb 模式的 Reset。32 个外部中断向量由 PAC 提供。

参照 `drivers/cpu/startup/startup_M012x.S`，`hello` 在使用栈前屏蔽可屏蔽中断，
由 `cortex-m-rt/zero-init-ram` 逐字清零全部 SRAM 以初始化 ECC（包括 `.uninit`），
再从 Flash 复制 `.data`，进入 Rust 入口后恢复中断。示例沿用复位时钟，未移植
SDK 的分频、Flash 预取和 `SystemInit` 时钟切换，也未配置看门狗。

1. 确定完整芯片型号、封装、开发板、调试器及测试引脚。
2. 检查 ELF 的向量表、复位入口和 RAM 边界。
3. 上板核实冷启动、ECC、看门狗和复位时钟行为。
4. 烧录最小程序，确认能稳定进入入口、输出 RTT。
5. 用 PAC 验证 GPIO，再封装同步 HAL。
6. 验证已补齐的 IRQ 向量绑定与实际中断行为。
7. 接入 Embassy executor、time driver，再扩展异步 UART 等驱动。

当前不提供通用烧录命令：烧录方式和内存布局必须按实际芯片及调试器确定。不要把 `cargo check` 当作固件链接或硬件验证。

## 检查与 CI

本地生成 PAC 后执行：

```sh
cargo fmt --all -- --check
cargo clippy -p cvm-pac -p cvm-hal --features cvm012x -- -D warnings
python3 cvm-hal/tests/check_api.py
```

API 检查需要已生成的 PAC，并先通过上面的 cargo 检查下载依赖。主机测试则直接将
实际 EXTI 等待代码接到模拟硬件，不依赖厂商文件：

```sh
cargo test --manifest-path cvm-hal/tests/host/Cargo.toml \
  --target x86_64-unknown-linux-gnu --target-dir target/hal-host-tests --locked
```

其他平台请替换成自己的 Rust host target。独立测试 workspace 避免主机临界区实现
进入固件依赖。

由于干净检出不包含厂商 SVD 和生成代码，当前 CI 检查 workspace 元数据、手写 Rust 文件格式、IRQ 修补测试和 EXTI 主机测试，不声称验证固件或完整 PAC 编译。后续解决可再分发的 SVD / PAC 来源后，再加入可重复的生成与编译 CI。

## 贡献约束

- 寄存器地址、位定义、IRQ 和内存布局必须有厂商资料依据，不猜测。
- 保持厂商原始 SVD 不变，以可审查的补丁记录修正。
- 不提交 SDK、厂商 PDF、本地虚拟环境、构建产物或生成代码。
- 涉及硬件行为时，记录测试芯片、板卡和验证结果，区分“编译通过”和“硬件验证通过”。
