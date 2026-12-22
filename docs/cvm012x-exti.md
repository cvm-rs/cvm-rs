# CVM012x GPIO 中断与 Embassy：实现和使用说明

本实现面向当前首个目标 CVM0128，使用共享 CVM012x PAC。提供同步 GPIO 输入和异步边沿/电平等待，尚未上板验证。`exti` 是驱动模块名；CVM 的实际硬件模块叫 PORT，并没有这里所比较的 STM32 EXTI 控制器。

## 1. 先看如何使用

应用依赖需要启用 `cvm012x` 和 `rt`：

```toml
[dependencies]
cvm-hal = { path = "../cvm-hal", features = ["cvm012x", "rt"] }
```

下面是可以编译检查的库代码片段，不是可直接烧录的完整固件。`PA00` 仅为 API 示例，应按实际封装、原理图和电气连接选择引脚。固件仍需要正确的启动代码、链接布局、系统时钟和执行器。

```rust
#![no_std]

use cvm_hal::{bind_interrupts, exti, gpio::Pull, Peripherals};

bind_interrupts!(struct Irqs {
    PORT => exti::InterruptHandler;
});

// 应用在完成板级启动后调用 cvm_hal::init() 一次，取得 p，
// 并由执行器运行这个 async 函数。
pub async fn wait_for_button(p: Peripherals) {
    let mut button = exti::ExtiInput::new(p.PA00, Pull::Up, Irqs);

    loop {
        button.wait_for_falling_edge().await;
        // 检测到下降沿。这里可以通知其他任务；机械按键仍需消抖。
    }
}
```

五种等待接口：

| 接口 | 完成条件 |
| --- | --- |
| `wait_for_high()` | 首次 poll 时已经为高，或者监听后出现上升沿 |
| `wait_for_low()` | 首次 poll 时已经为低，或者监听后出现下降沿 |
| `wait_for_rising_edge()` | 监听后出现新的上升沿；原本为高不会立即完成 |
| `wait_for_falling_edge()` | 监听后出现新的下降沿；原本为低不会立即完成 |
| `wait_for_any_edge()` | 监听后出现任意方向的新边沿 |

电平等待被唤醒后，电平可能已经恢复；它仍应完成，这是 `embedded-hal-async::digital::Wait` 的语义。读取“此刻是什么电平”应使用 `is_high()`、`is_low()` 或 `level()`。

`ExtiInput::from_input(input, Irqs)` 可以把已有 `gpio::Input` 转为异步输入，保留上下拉。两种输入都实现 `embedded-hal 1.0` 的 `InputPin`；`ExtiInput` 额外实现 `embedded-hal-async 1.0` 的 `Wait`。

## 2. Embassy、embedded-hal 和 cvm-hal 分别做什么

这些名字相近，但职责不同：

| 部分 | 职责 | 本实现如何使用 |
| --- | --- | --- |
| `cvm-pac` | 描述寄存器、字段、IRQ 和向量 | 访问 GPIO、PORT、PCC，提供 `Interrupt::PORT` |
| `cvm-hal` | 理解 CVM 硬件并组织成驱动 | 配置输入、边沿检测、清除标志、分发中断 |
| `embassy-hal-internal = 0.5.0` | 给芯片 HAL 复用的基础设施 | `peripherals!`、`Peri`、`interrupt_mod!` |
| `embassy-sync = 0.7.2` | 无需堆分配的同步工具 | `AtomicWaker` 保存并唤醒等待任务 |
| `embedded-hal` / `embedded-hal-async` | 跨芯片通用接口规范 | 让通用外设驱动不必依赖 CVM 专属 API |
| `embassy-executor` | 调度、poll 异步任务 | 应用层后续接入；EXTI 不自己实现执行器 |
| `critical-section` | 保护与中断共享的短操作 | 协调寄存器读改写及等待状态 |

不存在一个替我们实现 CVM 硬件的通用“embassy-hal 库”。`embassy-stm32` 是 STM32 的芯片 HAL，`cvm-hal` 承担相应的 CVM 工作。可以复用公共基础设施，但 PORT 寄存器语义仍须由本项目实现。

这里不需要时间驱动才能等待引脚事件；只有添加超时、延时或定时消抖时，才需要相应的时间服务。Future 也不绑定某一个执行器，只要执行器遵守 Rust 的 Future/Waker 协议即可。

## 3. 为什么构造函数要接收 Peri

`p.PA00` 的实际类型是 `Peri<'static, peripherals::PA00>`。

- `peripherals::PA00` 是“这是哪根引脚”的标记。
- `Peri` 表达“谁在独占使用这根引脚”。它不能被安全地复制成两个拥有者。
- `ExtiInput::new` 消耗这个 `Peri`，使调用者不能再把同一个 pin 交给另一个驱动。
- 底层标记可以 `Copy`；复制标记不等于复制所有权，因为驱动接收的是 `Peri`。

若希望驱动释放后继续使用原来的资源，可以从 `mut p` 使用 `p.PA00.reborrow()`。借用期间原 `Peri` 不可再次使用。驱动内部通过 `Peri::into()` 转成 `Peri<AnyPin>`，这样不同引脚可以用相同的驱动类型；保存的端口和 bit 并未丢失。

每个 `wait_for_*` 都要求 `&mut self`，因此同一个输入不能同时拥有两个有效的等待 Future。两根不同引脚可以分别等待，即使它们的 bit 相同，例如 `PA00` 和 `PB00`。

`init()` 仍然只获取 HAL 资源并占用 PAC 单例，不配置系统时钟或全部 GPIO。创建 `Input` 时才配置这一根引脚。不要在 HAL 驱动使用期间通过 PAC 或其他裸寄存器接口重新配置同一资源。

## 4. 与你贴出的 STM32 EXTI 实现有什么区别

这里比较的是所贴代码使用的 STM32 GPIO EXTI 模型，不声称所有 STM32 系列的内部寄存器完全一样。

| 方面 | 所贴 STM32 代码 | 当前 CVM012x 实现 |
| --- | --- | --- |
| 引脚中断配置 | EXTI 加 SYSCFG/AFIO 等端口选择逻辑 | 每个 PORT 的 `PCR[n].IRQ_CFG` |
| 资源冲突 | PA05/PB05 等竞争 EXTI5 | 每个引脚独立配置，无需选择一个端口占用通道 5 |
| 所有权 | 引脚 `Peri` + EXTI 通道 `Peri` | 引脚 `Peri` 已足够 |
| IRQ 入口 | 随系列可能独立或按若干 line 分组 | PORTA/B/C 共用 `PORT`，IRQ 9 |
| pending | EXTI pending 寄存器 | 各端口 `ISFR`，也可从 PCR 的 ISF 观察 |
| 屏蔽 | 示例通过 IMR 屏蔽线并作为完成标记 | 写 `IRQ_CFG = 0` 禁用检测；软件独立记录完成 |
| 状态索引 | line 0–15 | `port * 16 + bit` |
| event 输出 | 示例另有事件使能，描述 WFE/DMA 等用途 | 暂无此 API；不能把 DMA 请求当作等价的事件输出 |

所以本实现没有 `Channel`、`ExtiPin::ExtiChannel`、`EXTI0..15` token、`cpu_regs()`、`exticr_regs()`，也没有复制多种 STM32 系列的条件编译分支。

软件预留 3×16 个状态槽位，其中 `PA05=5`、`PB05=21`；这些数字既不是封装脚号，也不是 IRQ 号。对外引脚清单仍然是已核对的 LQFP-48 的 43 根 GPIO，不代表 QFN-32 也暴露这些引脚。

## 5. 中断绑定为什么写成宏

`bind_interrupts!` 同时完成两件事：

1. 生成名为 `PORT` 的实际入口，供 PAC 的运行时向量表引用。
2. 为 `Irqs` 实现 `Binding<PORT, exti::InterruptHandler>`，证明这个入口会调用驱动 handler。

构造函数要求这个 `Binding`，因此忘记绑定、传入 `()` 都不能通过类型检查。`Irqs` 可以复制，也可以传给多个输入：它是“共享中断已经接好”的证明，并不是独占整个 PORT 的 token。

这里的 `Binding`、`Handler`、类型级 `PORT` 都来自所锁定 `embassy-hal-internal` 版本的 `interrupt_mod!`；该版本没有替 HAL 提供完整的绑定宏，因此本仓库补上很小的入口生成宏。`rt` feature 同时接通 PAC 的向量和 `device.x` 支持。

构造函数会启用 NVIC 的 PORT IRQ，但不会清除共享 NVIC pending。一个输入结束等待或被释放时，也不会关闭整个 PORT IRQ。否则可能误伤另一根正在等待的引脚。

同一个应用只能为 PORT 生成一个向量入口。如果同时使用自定义中断处理者，可以在同一绑定中列出多个 handler；各自必须处理自己的来源。异步 handler 只处理软件标记为 `armed` 的引脚，不清除其他引脚的 pending。未被处理的其他中断来源仍可能导致持续进中断。

## 6. 一次 await 内部发生什么

调用 async 函数只创建 Future；执行器第一次 poll 后才开始监听，不会捕获创建 Future 到首次 poll 之间的事件。

```text
首次 poll
  → 禁用该 pin 旧触发，清除该 pin 旧 pending
  → 清除 fired，设置 armed，启用新的边沿触发
  → 电平等待再读取当前电平；边沿等待不作立即完成判断
  → 注册任务的 waker，检查 fired
  → 未完成则返回 Pending，执行器可以调度其他任务

PORT IRQ
  → 对有 armed 引脚的端口读取 ISFR
  → 取 pending 与 armed 的交集
  → 对每个命中引脚禁用触发，只清除该 pin 的 pending
  → 清除 armed，设置 fired
  → 唤醒对应 waker

执行器再次 poll
  → 看到 fired，返回 Ready
  → Future 清理自己的状态，await 后的代码继续执行
```

`Waker` 是通知执行器“这个任务值得再检查一次”的工具，不是在 ISR 内直接运行整个 async 任务。ISR 只更新状态和发出唤醒。

为什么同时需要 `armed` 和 `fired`：

- `armed` 表示该引脚由本驱动等待，供共享 ISR 筛选，不能仅凭硬件中断配置判断归属。
- `fired` 记录事件发生过；即使 ISR 先于首次注册 waker，也不会丢失完成信息。
- 取消等待同样会关闭硬件触发，但不应被解释成“事件成功发生”。因此不通过 `IRQ_CFG == 0` 推断完成。

状态放在 `critical_section::Mutex<Cell<...>>` 中。Cortex-M0+ 不需要为这些状态执行原子读改写指令。`AtomicWaker 0.7.2` 内部也使用临界区，并不要求芯片支持 CAS。

`poll` 必须先注册 waker，再检查完成状态。反过来会出现“检查时未完成，中断随后到达，但此时还没有 waker”的丢唤醒窗口。电平等待同理：先启用边沿检测，再采样，短脉冲可以留在硬件 pending 或软件 fired 中。

## 7. Future 取消、生命周期与限制

如果等待被上层选择操作取消，Future 的 `Drop` 会禁用该引脚的触发、清除该引脚 pending 和软件状态，并释放保存的任务 waker。0.7.2 的 `AtomicWaker` 在 `wake()` 后仍保留 waker，所以取消/完成时用空操作 waker 替换它，避免继续持有任务。

内部 Future 的生命周期实际关联到对输入驱动的可变借用；不是只有一个无约束的 `PhantomData`。等待期间不能释放驱动或再次借用同一 pin。`ExtiInput` 本身也实现 Drop，用于在释放输入时清理这一引脚。

GPIO 输入配置不会在 Drop 时恢复成复位/debug/晶振功能；PORT 时钟也保持开启，避免影响同端口的其他用户。

这是一次性事件通知接口，不是事件计数器：

- 两次等待之间的边沿不缓存。
- ISR 处理前连续多次触发可能合并为一个 pending。
- 高频计数、无丢失采样应使用经过核对的定时器捕获等硬件。
- 当前没有机械按键消抖、DMA、低功耗唤醒保证、手动 blocking 中断 API 或 STM32 式 event API。
- 不提供临时构造 Future 后丢弃结果的 `poll_for_*`；应保存并正常 poll/await Future。

## 8. 寄存器操作为什么这样写

### 输入初始化

`Input::new` 在临界区中启用对应 `PCC0.PORTx.CKEN`，解除其软件复位，并解除 `PCC1.GPIO.SWR`。它不会主动拉起复位信号，不会设置 CPU/总线时钟源或频率。

随后只修改所选 pin：

1. `PDDR` 对应位置 0，关闭 GPIO 输出；`PIDR` 对应位置 0，启用输入读取。
2. 检查 PCR 是否锁定；锁定则 panic，不假装配置已经生效。
3. 配置 `MUX=1`（ALT1）、`AEN=0`（数字模式）、上下拉及关闭开漏。
4. 禁用该 pin 的中断/DMA请求，关闭其滤波，清除旧 pending。

PA04 默认是复位；PA05/PA06 是 SWD；PA07/PA08 是晶振；PB03/PB04/PB05 有 JTAG 测试默认功能。PinMux 脚注还指出 PB04 默认输出，以及 PB03/PB05 默认上下拉。代码显式配置方向和输入路径，但是否适合改变这些功能仍取决于真实板卡。不能仅因为存在一个 pin token 就认定接线可用。

### 触发与清除

SDK `pins_drv.h` 和 `port_reg.h` 一致给出：禁止 `0x0`、上升沿中断 `0x9`、下降沿中断 `0xA`、双边沿中断 `0xB`。虽然硬件还有电平和 DMA 配置，本实现只使用上述四种。

`ISF` / `ISFR` 是写 1 清除（W1C）。清除必须直接写目标 mask，不能把读到的整个端口状态通过读改写全部写回。SDK 清除后会读回，本实现保留该读回操作；该处理仍需上板验证。

当前 SVD 没有完整表达 W1C 语义，生成 PAC 的 `isf()` 是普通 `BitWriter`。修改 PCR 的其他字段时，必须显式给 `ISF` 写 0。因此 `w.isf().clear_bit()` 在这里意味着“不要清除中断标志”，不是清 pending。`AEN` 则是模拟模式使能，与清中断无关。

### PAC 访问与已知资料差异

PAC 把 PCR 生成成 `pcr()`、`pcr_1()` … `pcr_15()`，而非数组。内部访问从 PAC 提供的整个 PORT 基地址出发，按已核对的 4 字节步长选择寄存器，不从第一个字段的引用向后越界寻址。A/B/C 的 PORT、GPIO 布局及 PCR 字段已对照当前 SVD 核对一致；这里不对其他 PCR 使用 PCR0 的 reset 值。

SDK 的 `PORT_PCR_COUNT` 为 18，当前 SVD 每端口仅描述 16 个 PCR。实现仅使用既有 PinMux 清单中的 bit 0–15，不据此增加 16、17 号引脚。IRQ 头文件的 PORT 注释出现 ABCDE，而当前 SVD 和资源清单只有 A/B/C；不增加 D/E。

## 9. 源码入口

| 文件 | 阅读重点 |
| --- | --- |
| [gpio.rs](../cvm-hal/src/gpio.rs) | pin 映射、`Input`、寄存器访问和 `Peri<AnyPin>` |
| [exti.rs](../cvm-hal/src/exti.rs) | 对外 API、真实 PORT 寄存器操作、共享 handler |
| [exti/wait.rs](../cvm-hal/src/exti/wait.rs) | armed/fired、waker、Future、取消逻辑 |
| [interrupt_binding.rs](../cvm-hal/src/interrupt_binding.rs) | 实际向量入口与 Binding 证明 |
| [lib.rs](../cvm-hal/src/lib.rs) | 资源获取与 Embassy 中断基础设施接入 |

`wait.rs` 的私有 `Hardware` trait 只是为了在主机上注入可控的寄存器模型，验证真正的等待代码；它不是一个新的公开 HAL 或异步运行时。

## 10. 验证方法和当前边界

先按仓库 README 生成 PAC，然后运行：

```sh
cargo check -p cvm-hal --features cvm012x
cargo check -p cvm-hal --features cvm012x,rt,defmt
cargo clippy -p cvm-hal --features cvm012x,rt,defmt -- -D warnings
python3 cvm-hal/tests/check_api.py
```

`check_api.py` 检查本文示例和下游调用，还验证以下代码必须编译失败：重复消费 pin、同时等待同一输入、把可复制标记当作 `Peri`、缺少 IRQ 绑定，以及在借用期间重借同一资源。它使用已下载依赖的离线模式，首次运行前应先完成上面的 cargo 检查。

主机状态机测试无需厂商文件，直接编译同一份 `wait.rs` 和 pin 编码：

```sh
cargo test --manifest-path cvm-hal/tests/host/Cargo.toml \
  --target x86_64-unknown-linux-gnu --target-dir target/hal-host-tests --locked
```

其他主机平台请把 `--target` 改为 `rustc -vV` 的 host。独立测试 workspace 避免 `critical-section/std` 与固件使用的 Cortex-M 单核实现发生 Cargo feature 冲突；生产依赖不启用 std 临界区。

8 项测试覆盖事件早于首次 poll、同 bit 跨端口独立性、一次共享 IRQ 处理多个来源、取消与重用、立即电平完成与边沿等待差异、arm 后短脉冲、旧 pending 和空中断。它们验证软件状态和调用顺序，不模拟全部芯片时序或证明实际电气行为。

本次完成编译、静态检查、软件测试和下游 API 检查；未完成真实固件链接、烧录或上板验证。后续应先核对启动/链接/看门狗/时钟，再用信号源验证单引脚边沿、两端口同时触发、取消期间的边沿、滤波与中断延迟。实际封装和板卡仍未确认。

## 11. 硬件证据

来源为本地 SDK archive 中 `CVA_MCU_SDK_M01xx_2/platform/devices/CVM012x/` 下的文件，以及本地 `CVM012x_PinMux_V1.2.xlsx` 的 `PinMux` 页和脚注。只记录结论和输入摘要，不复制厂商原文件。IRQ 证据见 [IRQ 核对记录](cvm012x-irqs.md)。

| SDK 相对路径 | 本次核对用途 | SHA-256 |
| --- | --- | --- |
| `reg/port_reg.h` | PCR 布局、IRQ_CFG、ISF/ISFR W1C、读回 | `f250d18ad3c01adfd6a456e5f7653321c276a0f081a507935d88c51e8ab92d73` |
| `reg/gpio_reg.h` | PDIR/PDDR/PIDR 语义和布局 | `3e81f75b5561a7e8f139dd2a8374be47f2b19afa880fdc160a2da49493cef3aa` |
| `reg/pcc0_reg.h` | PORT 时钟与软件复位 | `dee73cad8cd859b51e89ca93bbd243a54dbedb7859cc64a988052b870bdb29b5` |
| `reg/pcc1_reg.h` | GPIO 软件复位 | `6159b301ade7387acf4b8f1a5efb36dc2cce6a7c7bc23b2e669f362578ffc9ab` |
| `drivers/pins/pins_drv.h` | GPIO mux、触发枚举交叉核对 | `e062203a124baeafe8b052e0a5b015704fb4f03e603bb0c954ac27f7869e765a` |
| `drivers/pins/pins_drv.c` | 数字输入、模拟使能、清 pending 行为 | `438b795d0b47a866e168e9178ace5414af5c8e71c774745620491d89cfbca186` |
