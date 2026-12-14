#!/bin/sh
set -eu

efi_binary=${1:-target/x86_64-unknown-uefi/release/domi.efi}
image=${2:-build/Domi.img}
partition_blocks=65536
image_size=83886080
esp_image="${image}.esp.tmp"

for tool in sgdisk mkfs.fat mcopy mmd; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        printf 'Error: required image tool not found: %s\n' "$tool" >&2
        exit 1
    fi
done

if [ ! -f "$efi_binary" ]; then
    printf 'Error: UEFI binary not found: %s\n' "$efi_binary" >&2
    exit 1
fi

mkdir -p "$(dirname "$image")"
trap 'rm -f "$esp_image"' EXIT
truncate -s "$image_size" "$image"
sgdisk --clear --new="1:2048:+64M" --typecode=1:EF00 "$image"
truncate -s "$((partition_blocks * 1024))" "$esp_image"
mkfs.fat --invariant "$esp_image" "$partition_blocks"
mmd -i "$esp_image" ::/EFI ::/EFI/BOOT
mcopy -i "$esp_image" "$efi_binary" ::/EFI/BOOT/BOOTX64.EFI
dd if="$esp_image" of="$image" bs=512 seek=2048 conv=notrunc status=none

printf 'Created Domi UEFI boot image: %s\n' "$image"
