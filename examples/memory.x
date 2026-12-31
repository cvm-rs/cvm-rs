/* CVM0128 standalone Flash image. See the SDK's CVM0128_flash.ld.
 * The SDK's optional custom section is unused. Keep SRAM contiguous so
 * cortex-m-rt zero-init-ram covers every ECC word, including the stack. */
MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 224K
  RAM   : ORIGIN = 0x20000000, LENGTH = 16K
}

ASSERT(SIZEOF(.vector_table) == 0xc0, "CVM0128 requires 16 core and 32 device vectors");
