#!/bin/sh
set -eu

image=${1:-build/Domi.img}
firmware_code=${OVMF_CODE:-/usr/share/OVMF/OVMF_CODE_4M.fd}
firmware_vars_template=${OVMF_VARS:-/usr/share/OVMF/OVMF_VARS_4M.fd}
firmware_vars=build/OVMF_VARS.fd

if ! command -v qemu-system-x86_64 >/dev/null 2>&1; then
    printf 'Error: qemu-system-x86_64 is required to run Domi.\n' >&2
    exit 1
fi

for path in "$image" "$firmware_code" "$firmware_vars_template"; do
    if [ ! -f "$path" ]; then
        printf 'Error: required file not found: %s\n' "$path" >&2
        exit 1
    fi
done

mkdir -p build
cp "$firmware_vars_template" "$firmware_vars"
exec qemu-system-x86_64 \
    -machine q35 \
    -m 256M \
    -nographic \
    -monitor none \
    -serial stdio \
    -no-reboot \
    -drive "if=pflash,format=raw,readonly=on,file=$firmware_code" \
    -drive "if=pflash,format=raw,file=$firmware_vars" \
    -drive "format=raw,file=$image"
