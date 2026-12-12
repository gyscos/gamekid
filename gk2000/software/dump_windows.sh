#!/bin/bash
# Compressed dump of the Beelink's Windows disk, run from another Linux machine against the Beelink booted on the
# Arch ISO (root ssh access).
#
# Writes to OUT_DIR: the GPT (sgdisk backup + text listing), the ACPI MSDM table (OEM Windows key), each NTFS
# partition as `ntfsclone --save-image | zstd` (used clusters only), every other partition as raw `dd | zstd`,
# and SHA-256 sums of the compressed files. An NTFS volume that ntfsclone rejects (left dirty or hibernated by
# Windows fast startup) falls back to a raw `dd | zstd` copy; trimmed free space reads as zeros and compresses away.
# Restore a raw copy: zstd -dc pN.img.zst | dd of=/dev/PART bs=4M
# Restore an NTFS partition: zstd -dc pN.ntfsclone.zst | ntfsclone --restore-image --overwrite /dev/PART -
#
# Usage: dump_windows.sh HOST OUT_DIR [DISK]   (DISK defaults to the only non-removable disk, e.g. /dev/nvme0n1)
set -euo pipefail

host=${1:?usage: dump_windows.sh HOST OUT_DIR [DISK]}
out_dir=${2:?usage: dump_windows.sh HOST OUT_DIR [DISK]}
disk=${3:-}
# -n: ssh must not read stdin, or it swallows the partition list fed to the `while read` loop below.
remote() { ssh -n -o StrictHostKeyChecking=accept-new "root@$host" "$@"; }

if [[ -z $disk ]]; then
    mapfile -t disks < <(remote "lsblk -dnpo NAME,TYPE,RM,TRAN | awk '\$2 == \"disk\" && \$3 == 0 && \$4 != \"usb\" {print \$1}'")
    [[ ${#disks[@]} -eq 1 ]] || { echo "pick the disk: ${disks[*]}" >&2; exit 1; }
    disk=${disks[0]}
fi

mkdir -p "$out_dir"
[[ -z $(ls -A "$out_dir") ]] || { echo "$out_dir is not empty" >&2; exit 1; }

remote "lsblk -o NAME,SIZE,FSTYPE,PARTLABEL,LABEL $disk; sgdisk -p $disk" | tee "$out_dir/layout.txt"
remote "sgdisk --backup=/tmp/gpt.bin $disk >/dev/null && cat /tmp/gpt.bin" > "$out_dir/gpt.sgdisk"
remote "cat /sys/firmware/acpi/tables/MSDM 2>/dev/null" > "$out_dir/acpi_msdm.bin" || true
[[ -s $out_dir/acpi_msdm.bin ]] || { rm "${out_dir:?}/acpi_msdm.bin"; echo "no MSDM table (no OEM key in firmware)"; }

while read -r part fstype; do
    name=$(basename "$part")
    if [[ $fstype == ntfs ]]; then
        echo "== $part: ntfsclone"
        # pipefail on the remote side too, or zstd's success hides an ntfsclone failure
        if remote "set -o pipefail; ntfsclone --save-image --output - $part | zstd -T0 -6 -q" \
            > "$out_dir/$name.ntfsclone.zst"; then
            continue
        fi
        echo "== $part: ntfsclone failed, raw copy instead"
        rm "$out_dir/$name.ntfsclone.zst"
    else
        echo "== $part ($fstype): dd"
    fi
    remote "set -o pipefail; dd if=$part bs=4M status=none | zstd -T0 -3 -q" > "$out_dir/$name.img.zst"
done < <(remote "lsblk -lnpo NAME,TYPE,FSTYPE $disk | awk '\$2 == \"part\" {print \$1, \$3}'")

(cd "$out_dir" && sha256sum -- *.zst gpt.sgdisk > SHA256SUMS)
ls -la "$out_dir"
