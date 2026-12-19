# Run from any directory: make -C svd pac
# Requires Python 3, svd2rust 0.37.1 and rustfmt. Override SVD for another input.
ROOT := $(abspath $(dir $(lastword $(MAKEFILE_LIST)))/..)
CHIP ?= CVM012x
SVD ?= $(ROOT)/CVA_MCU_SDK_M01xx_2/utilities/SVD/$(CHIP).svd
OUT_DIR := $(ROOT)/cvm-pac/src/gen/cvm012x
PATCHED_SVD := $(ROOT)/target/svd/CVM012x.svd
PYTHON ?= python3

.PHONY: all pac
all: pac

pac:
	@test "$(CHIP)" = "CVM012x" || { echo "Only CVM012x is integrated"; exit 1; }
	$(PYTHON) "$(ROOT)/svd/patch_irqs.py" "$(SVD)" "$(PATCHED_SVD)"
	mkdir -p "$(OUT_DIR)"
	svd2rust --strict --target cortex-m --edition 2021 --ident-formats-theme legacy --make-mod -i "$(PATCHED_SVD)" -o "$(OUT_DIR)"
	rustfmt --edition 2021 "$(OUT_DIR)/mod.rs"
