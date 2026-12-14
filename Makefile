CARGO ?= cargo
TARGET := x86_64-unknown-uefi
HOST_TARGET := x86_64-unknown-linux-gnu
EFI_BINARY := target/$(TARGET)/release/domi.efi
IMAGE := build/Domi.img

.PHONY: all help check test fmt lint build image run clean

all: build

help:
	@printf '%s\n' \
		'Domi development targets:' \
		'  make check   Check the UEFI target' \
		'  make test    Run host-side unit tests' \
		'  make fmt     Format Rust sources' \
		'  make lint    Run Clippy on the UEFI target' \
		'  make build   Build the UEFI loader and freestanding kernel' \
		'  make image   Create a GPT/FAT32 boot image' \
		'  make run     Boot the text terminal in QEMU with OVMF' \
		'  make clean   Remove generated build artifacts'

check:
	$(CARGO) check --target $(TARGET)

test:
	$(CARGO) test --no-default-features --target $(HOST_TARGET)

fmt:
	$(CARGO) fmt --all

lint:
	$(CARGO) clippy --target $(TARGET) -- -D warnings

build:
	$(CARGO) build --release --target $(TARGET)

image: build
	./scripts/create-image.sh "$(EFI_BINARY)" "$(IMAGE)"

run: image
	./scripts/run-qemu.sh "$(IMAGE)"

clean:
	$(CARGO) clean
	rm -f "$(IMAGE)" build/OVMF_VARS.fd build/OVMF_VARS-QEMU.fd
