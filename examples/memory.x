/* Linker memory map for CVM012x.
 *
 * Values from the SEGGER knowledge base page for CVA CHIP CVM012x:
 *
 *   CVM0126, CVM0127: PFLASH up to 128 KB, SRAM 8 KB
 *   CVM0128, CVM0129: PFLASH up to 224 KB, SRAM 16 KB
 *
 * Both PFLASH (0x0000_0000) and SRAM (0x2000_0000) have ECC. Check the numbers
 * against the CVM012x user manual for the exact part.
 *
 * The sizes below are the smaller ones, so the same image runs on all four parts.
 * For CVM0128 / CVM0129 they can be raised to 224K and 16K.
 */
MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 128K
  RAM   : ORIGIN = 0x20000000, LENGTH = 8K
}
