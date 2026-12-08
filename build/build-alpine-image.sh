#!/usr/bin/env bash
set -euo pipefail

# Reproducible Alpine Linux (x86_64 musl) build pipeline for OrangeOS.
# Produces:
#   1. dist/orangeos-wsl.tar.gz   (WSL2 / WSO rootfs tarball)
#   2. dist/orangeos-x86_64.iso   (Bootable GRUB ISO for QEMU / VMware / VirtualBox)

ALPINE_BRANCH="${ALPINE_BRANCH:-v3.21}"
ALPINE_VERSION="${ALPINE_VERSION:-3.21.2}"
ARCH="x86_64"
MINIROOTFS_TAR="alpine-minirootfs-${ALPINE_VERSION}-${ARCH}.tar.gz"
MINIROOTFS_URL="https://dl-cdn.alpinelinux.org/alpine/${ALPINE_BRANCH}/releases/${ARCH}/${MINIROOTFS_TAR}"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WORKSPACE_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
WORK_DIR="${WORKSPACE_ROOT}/target/alpine-build"
ROOTFS_DIR="${WORK_DIR}/rootfs"
ISO_STAGING="${WORK_DIR}/iso"
DIST_DIR="${WORKSPACE_ROOT}/dist"

if [[ "$(id -u)" -ne 0 ]]; then
  echo "[build] ERROR: Must run as root (inside Docker or WSL2) to chroot and mknod." >&2
  exit 1
fi

mkdir -p "${WORK_DIR}" "${DIST_DIR}"
rm -rf "${ROOTFS_DIR}" "${ISO_STAGING}"
mkdir -p "${ROOTFS_DIR}" "${ISO_STAGING}/boot/grub"

echo "[1/6] Fetching Alpine ${ALPINE_VERSION} (${ARCH}) minirootfs..."
if [[ ! -f "${WORK_DIR}/${MINIROOTFS_TAR}" ]]; then
  curl -fsSL "${MINIROOTFS_URL}" -o "${WORK_DIR}/${MINIROOTFS_TAR}"
fi
tar -xzf "${WORK_DIR}/${MINIROOTFS_TAR}" -C "${ROOTFS_DIR}"

echo "[2/6] Configuring Alpine APK repositories & DNS..."
cp /etc/resolv.conf "${ROOTFS_DIR}/etc/resolv.conf" || true
cat > "${ROOTFS_DIR}/etc/apk/repositories" <<EOF
https://dl-cdn.alpinelinux.org/alpine/${ALPINE_BRANCH}/main
https://dl-cdn.alpinelinux.org/alpine/${ALPINE_BRANCH}/community
EOF

echo "[3/6] Copying OrangeOS workspace into chroot..."
mkdir -p "${ROOTFS_DIR}/src/orangeos-system"
cp -a "${WORKSPACE_ROOT}/Cargo.toml" "${ROOTFS_DIR}/src/orangeos-system/"
cp -a "${WORKSPACE_ROOT}/crates" "${ROOTFS_DIR}/src/orangeos-system/"

mount --bind /dev "${ROOTFS_DIR}/dev"
mount --bind /proc "${ROOTFS_DIR}/proc"
mount --bind /sys "${ROOTFS_DIR}/sys"
trap 'umount -lf "${ROOTFS_DIR}/dev" "${ROOTFS_DIR}/proc" "${ROOTFS_DIR}/sys" 2>/dev/null || true' EXIT

echo "[4/6] Installing Alpine kernel, Wayland/DRM stack & building Rust binaries (musl)..."
chroot "${ROOTFS_DIR}" /bin/sh -euo pipefail -c '
  apk update
  apk add --no-cache \
    linux-lts openrc alpine-base eudev udev-init-scripts \
    seatd libinput mesa-dri-gallium mesa-egl libdrm \
    grub grub-bios grub-efi xorriso squashfs-tools mkinitfs \
    curl build-base pkgconfig \
    wayland-dev libxkbcommon-dev eudev-dev libinput-dev libseat-dev \
    mesa-dev libdrm-dev fontconfig-dev freetype-dev

  curl --proto "=https" --tlsv1.2 -fsSL https://sh.rustup.rs | sh -s -- -y --default-toolchain stable --profile minimal
  export PATH="/root/.cargo/bin:$PATH"

  cd /src/orangeos-system
  export RUSTFLAGS="-C target-feature=-crt-static"
  cargo build --release --bin orange-compositor --bin orange-shell --bin opa
  install -m 0755 target/release/orange-compositor /usr/local/bin/orange-compositor
  install -m 0755 target/release/orange-shell /usr/local/bin/orange-shell
  install -m 0755 target/release/opa /usr/local/bin/opa

  # Clean build artifacts, dev headers & toolchain from rootfs to keep ISO and WSL tarball lean
  apk del --no-cache build-base pkgconfig \
    wayland-dev libxkbcommon-dev eudev-dev libinput-dev libseat-dev \
    mesa-dev libdrm-dev fontconfig-dev freetype-dev \
    grub grub-bios grub-efi xorriso || true
  rm -rf /src/orangeos-system /root/.cargo /root/.rustup /var/cache/apk/* /usr/share/man/* /usr/share/doc/*
'

echo "[5/6] Configuring OpenRC auto-login, seatd, udev & OrangeOS boot service..."
install -m 0644 "${SCRIPT_DIR}/openrc/inittab" "${ROOTFS_DIR}/etc/inittab"
install -m 0755 "${SCRIPT_DIR}/openrc/orangeos" "${ROOTFS_DIR}/etc/init.d/orangeos"
cp "${SCRIPT_DIR}/grub/grub.cfg" "${ISO_STAGING}/boot/grub/grub.cfg"

chroot "${ROOTFS_DIR}" /bin/sh -euo pipefail -c '
  rc-update add udev sysinit
  rc-update add seatd default
  rc-update add orangeos default
  mkdir -p /root/.local/share/orangeos/apps

  # Ensure kernel loads GPU + USB tablet + CD-ROM/SquashFS drivers
  printf "drm\nvirtio_gpu\nevdev\nusbhid\nhid_generic\n" >> /etc/modules
  printf "features=\"ata base cdrom ext4 kms scsi squashfs usb virtio\"\n" > /etc/mkinitfs/mkinitfs.conf
  KVER=$(ls /lib/modules | head -n1)
  mkinitfs "$KVER"
'

echo "[6/6] Exporting dist/orangeos-wsl.tar.gz and dist/orangeos-x86_64.iso..."
umount -lf "${ROOTFS_DIR}/dev" "${ROOTFS_DIR}/proc" "${ROOTFS_DIR}/sys" 2>/dev/null || true

# 1. Export WSL2 rootfs tarball
tar --numeric-owner -czf "${DIST_DIR}/orangeos-wsl.tar.gz" -C "${ROOTFS_DIR}" .

# 2. Build SquashFS rootfs + tiny initramfs with switch_root (avoids 896MB BIOS initrd limit)
cp "${ROOTFS_DIR}/boot/vmlinuz-lts" "${ISO_STAGING}/boot/vmlinuz-lts"
mksquashfs "${ROOTFS_DIR}" "${ISO_STAGING}/orangeos.squashfs" -comp gzip -noappend

INITRD_WORK="${WORK_DIR}/initrd"
rm -rf "${INITRD_WORK}" && mkdir -p "${INITRD_WORK}"
(cd "${INITRD_WORK}" && gzip -dc "${ROOTFS_DIR}/boot/initramfs-lts" | cpio -idmu 2>/dev/null)
cat > "${INITRD_WORK}/init" <<'EOF'
#!/bin/sh
export PATH=/bin:/sbin:/usr/bin:/usr/sbin
mount -t proc proc /proc
mount -t sysfs sysfs /sys
mount -t devtmpfs devtmpfs /dev

for mod in sr_mod cdrom isofs squashfs overlay ata_piix ahci virtio_blk virtio_scsi; do
  modprobe "$mod" 2>/dev/null || true
done

mkdir -p /mnt/cdrom /mnt/ro /mnt/rw /mnt/newroot
i=0
while [ ! -b /dev/sr0 ] && [ "$i" -lt 20 ]; do
  sleep 0.25
  i=$((i + 1))
done

mount -t iso9660 -o ro /dev/sr0 /mnt/cdrom || exec /bin/sh
mount -t squashfs -o ro /mnt/cdrom/orangeos.squashfs /mnt/ro || exec /bin/sh
mount -t tmpfs tmpfs /mnt/rw
mkdir -p /mnt/rw/upper /mnt/rw/work
mount -t overlay overlay -o lowerdir=/mnt/ro,upperdir=/mnt/rw/upper,workdir=/mnt/rw/work /mnt/newroot || exec /bin/sh

exec switch_root /mnt/newroot /sbin/init
EOF
chmod 0755 "${INITRD_WORK}/init"
(cd "${INITRD_WORK}" && find . -print0 | cpio --null -ov --format=newc 2>/dev/null | gzip -9 > "${ISO_STAGING}/boot/initramfs-orangeos")

grub-mkrescue -o "${DIST_DIR}/orangeos-x86_64.iso" "${ISO_STAGING}"

echo "[build] Done!"
ls -lh "${DIST_DIR}/orangeos-wsl.tar.gz" "${DIST_DIR}/orangeos-x86_64.iso"
