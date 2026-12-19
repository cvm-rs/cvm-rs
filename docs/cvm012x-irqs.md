# CVM012x IRQ 核对记录

来源：本地 `docs/CVA_MCU_SDK_M01xx++CDS.zip`，内部 SDK 根目录为
`CVA_MCU_SDK_M01xx_2/`。未复制厂商源文件到版本控制。

已逐项核对以下两份文件：

- `platform/devices/CVM012x/drivers/cpu/cva/CVM012x.h`：`IRQn_Type`。
- `platform/devices/CVM012x/drivers/cpu/startup/startup_M012x.S`：向量表中第 16 项之后的 32 个外设入口。

两者名称（去除 `_IRQn` / `_Handler`）和编号完全一致，为 0–31，无保留槽。
负编号的 Cortex-M 异常由 `cortex-m-rt` 管理，不加入外设 IRQ 表。

## 生成方式

`make -C svd pac` 使用 Python 3 标准库读取
`svd/patches/cvm012x-irqs.json`，将补齐的 SVD 写入 `target/svd/CVM012x.svd`，
再用 svd2rust 0.37.1 严格生成。原始 SVD 不修改，生成代码不手工编辑。
已有同名同编号 IRQ 可重复应用；冲突或其他芯片输入会报错。

SVD 的 interrupt 必须挂在 peripheral 下。这里使用无寄存器的
`CVM012X_INTERRUPTS` 容器统一保存芯片级 IRQ；其 `baseAddress=0` 仅满足
SVD 结构要求，不代表实际外设地址。已检查 svd2rust 不为此容器生成 MMIO
寄存器、指针或外设单例。此表不描述共享 IRQ 的全部外设来源，也不猜测 TOUCH 的寄存器归属。

## 名称与编号

PAC 名称由现有 legacy 命名规则转换；Rust 中断函数使用 PAC 名称，例如
`use cvm_pac::interrupt;` 后定义
`#[interrupt] fn UART0_RX_TX() { /* service interrupt */ }`
（启用 `cvm012x,rt`）。它不会自动配置外设或启用 NVIC。

| IRQ | SDK 名称（去掉后缀） | PAC 名称 |
| --- | --- | --- |
| 0 | `DMA0` | `DMA0` |
| 1 | `DMA1` | `DMA1` |
| 2 | `DMA2` | `DMA2` |
| 3 | `DMA3` | `DMA3` |
| 4 | `DMA_Error` | `DMA_ERROR` |
| 5 | `FHU` | `FHU` |
| 6 | `RTC_Alarm` | `RTC_ALARM` |
| 7 | `RTC_Seconds` | `RTC_SECONDS` |
| 8 | `LPTMR` | `LPTMR` |
| 9 | `PORT` | `PORT` |
| 10 | `CAN_ORed` | `CAN_ORED` |
| 11 | `CAN_ORed_0_31_MB` | `CAN_ORED_0_31_MB` |
| 12 | `CAN_ORed_32_63_MB` | `CAN_ORED_32_63_MB` |
| 13 | `MFT0_Ch0_Ch5` | `MFT0_CH0_CH5` |
| 14 | `MFT0_Fault` | `MFT0_FAULT` |
| 15 | `MFT0_Ovf_Reload` | `MFT0_OVF_RELOAD` |
| 16 | `MFT1_Ch0_Ch5` | `MFT1_CH0_CH5` |
| 17 | `MFT1_Fault` | `MFT1_FAULT` |
| 18 | `MFT1_Ovf_Reload` | `MFT1_OVF_RELOAD` |
| 19 | `FTFC` | `FTFC` |
| 20 | `PDB` | `PDB` |
| 21 | `LPIT` | `LPIT` |
| 22 | `CMU` | `CMU` |
| 23 | `WDOG` | `WDOG` |
| 24 | `RCM` | `RCM` |
| 25 | `I2C` | `I2C` |
| 26 | `SPI0` | `SPI0` |
| 27 | `SPI1` | `SPI1` |
| 28 | `ADC` | `ADC` |
| 29 | `UART0_RxTx` | `UART0_RX_TX` |
| 30 | `UART1_RxTx` | `UART1_RX_TX` |
| 31 | `TOUCH` | `TOUCH` |

## 厂商注释中的不一致

- `MFT0_Ch0_Ch5` / `MFT1_Ch0_Ch5` 的注释写 0–7；保留两份来源共同使用的 Ch0_Ch5 名称，不推断额外通道。
- PORT 注释写 ABCDE；当前 SVD 只列出 PORTA/B/C，不因此增加 D/E。
- 本次只补齐 PAC IRQ 描述、向量表及默认 handler 链接符号，未实现 HAL 中断驱动或进行上板验证。

## 输入 SHA-256

用于识别本次核对的文件内容：

- `CVM012x.h`：`5a77eb49a57061ddf38eb474fdb2c09963eee4359d9bb927e93bf84895826f9c`
- `startup_M012x.S`：`e0c9e382cfbcaedb3418ef29cc2525aeef6004a27835a69196e1a8bcadb8ca50`
- `CVM012x.svd`：`d5dbfe8eb5bed36367d590c2f1df1358fccd1b6eec53588e2cc97cd7e8faa418`
