# Run from any directory: make -C svd pac
# Requires svd2rust 0.37.1 and rustfmt. Override SVD to use another input file.
ROOT := $(abspath $(dir $(lastword $(MAKEFILE_LIST)))/..)
CHIP ?= CVM012x
SVD ?= $(ROOT)/CVA_MCU_SDK_M01xx_2/utilities/SVD/$(CHIP).svd
OUT_DIR := $(ROOT)/cvm-pac/src/gen/cvm012x

.PHONY: all pac
all: pac

pac:
	@test "$(CHIP)" = "CVM012x" || { echo "Only CVM012x is integrated"; exit 1; }
	mkdir -p "$(OUT_DIR)"
	svd2rust --strict --target cortex-m --edition 2021 --ident-formats-theme legacy --make-mod -i "$(SVD)" -o "$(OUT_DIR)"
	rustfmt --edition 2021 "$(OUT_DIR)/mod.rs"
