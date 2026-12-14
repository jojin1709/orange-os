#!/usr/bin/env bash
set -euo pipefail

# Reproducible Alpine Linux (x86_64 musl) build pipeline for OrangeOS.
# Produces:
#   1. dist/orangeos-wsl.tar.gz   (WSL2 / WSO rootfs tarball)
#   2. dist/orangeos-x86_64.iso   (Bootable GRUB + SquashFS Live ISO for QEMU / VMware / VirtualBox)

ALPINE_BRANCH="${ALPINE_BRANCH:-v3.21}"
ALPINE_VERSION="${ALPINE_VERSION:-3.21.2}"
ARCH="x86_64"
MINIROOTFS_TAR="alpine-minirootfs-${ALPINE_VERSION}-${ARCH}.tar.gz"
MINIROOTFS_URL="https://dl-cdn.alpinelinux.org/alpine/${ALPINE_BRANCH}/releases/${ARCH}/${MINIROOTFS_TAR}"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WORKSPACE_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
WORK_DIR="${WORKSPACE_ROOT}/target/alpine-build"
ROOTFS_DIR="${WORK_DIR}/rootfs"
INITRD_DIR="${WORK_DIR}/initramfs"
ISO_STAGING="${WORK_DIR}/iso"
DIST_DIR="${WORKSPACE_ROOT}/dist"

if [[ "$(id -u)" -ne 0 ]]; then
  echo "[build] ERROR: Must run as root (inside Docker or WSL2) to chroot and mknod." >&2
  exit 1
fi

mkdir -p "${WORK_DIR}" "${DIST_DIR}"
rm -rf "${ROOTFS_DIR}" "${INITRD_DIR}" "${ISO_STAGING}"
mkdir -p "${ROOTFS_DIR}" "${INITRD_DIR}" "${ISO_STAGING}/boot/grub" "${ISO_STAGING}/live"

echo "[1/7] Fetching Alpine ${ALPINE_VERSION} (${ARCH}) minirootfs..."
if [[ ! -f "${WORK_DIR}/${MINIROOTFS_TAR}" ]]; then
  curl -fsSL "${MINIROOTFS_URL}" -o "${WORK_DIR}/${MINIROOTFS_TAR}"
fi
tar -xzf "${WORK_DIR}/${MINIROOTFS_TAR}" -C "${ROOTFS_DIR}"

echo "[2/7] Configuring Alpine APK repositories & DNS..."
cp /etc/resolv.conf "${ROOTFS_DIR}/etc/resolv.conf" || true
cat > "${ROOTFS_DIR}/etc/apk/repositories" <<EOF
https://dl-cdn.alpinelinux.org/alpine/${ALPINE_BRANCH}/main
https://dl-cdn.alpinelinux.org/alpine/${ALPINE_BRANCH}/community
EOF

echo "[3/7] Copying OrangeOS workspace into chroot..."
mkdir -p "${ROOTFS_DIR}/src/orangeos-system"
cp -a "${WORKSPACE_ROOT}/Cargo.toml" "${ROOTFS_DIR}/src/orangeos-system/"
cp -a "${WORKSPACE_ROOT}/Cargo.lock" "${ROOTFS_DIR}/src/orangeos-system/"
cp -a "${WORKSPACE_ROOT}/crates" "${ROOTFS_DIR}/src/orangeos-system/"
cp -a "${WORKSPACE_ROOT}/assets" "${ROOTFS_DIR}/src/orangeos-system/"

mount --bind /dev "${ROOTFS_DIR}/dev"
mount --bind /proc "${ROOTFS_DIR}/proc"
mount --bind /sys "${ROOTFS_DIR}/sys"
trap 'umount -lf "${ROOTFS_DIR}/dev" "${ROOTFS_DIR}/proc" "${ROOTFS_DIR}/sys" 2>/dev/null || true' EXIT

echo "[4/7] Installing Alpine kernel, Wayland/DRM stack & building Rust binaries (musl)..."
chroot "${ROOTFS_DIR}" /bin/sh -euo pipefail -c '
  apk update
  apk add --no-cache \
    linux-lts openrc alpine-base busybox-static eudev udev-init-scripts \
    seatd libseat libinput libxkbcommon fontconfig freetype ttf-dejavu \
    mesa-dri-gallium mesa-egl mesa-gbm libdrm \
    lsblk sfdisk e2fsprogs grub grub-bios tzdata \
    curl build-base pkgconfig \
    wayland-dev libxkbcommon-dev eudev-dev libinput-dev libseat-dev \
    mesa-dev libdrm-dev fontconfig-dev freetype-dev

  curl --proto "=https" --tlsv1.2 -fsSL https://sh.rustup.rs | sh -s -- -y --default-toolchain stable --profile minimal
  export PATH="/root/.cargo/bin:$PATH"

  cd /src/orangeos-system
  export RUSTFLAGS="-C target-feature=-crt-static"
  cargo build --release --locked --bin orange-compositor --bin orange-shell --bin opa
  install -m 0755 target/release/orange-compositor /usr/local/bin/orange-compositor
  install -m 0755 target/release/orange-shell /usr/local/bin/orange-shell
  install -m 0755 target/release/opa /usr/local/bin/opa

  # Clean build-only packages & caches so rootfs stays lean
  apk del --no-cache build-base pkgconfig \
    wayland-dev libxkbcommon-dev eudev-dev libinput-dev libseat-dev \
    mesa-dev libdrm-dev fontconfig-dev freetype-dev || true
  rm -rf /src/orangeos-system /root/.cargo /root/.rustup /var/cache/apk/* /usr/share/man/* /usr/share/doc/*

  # Verify zero missing shared libraries
  ldd /usr/local/bin/orange-shell
  if ldd /usr/local/bin/orange-shell | grep -q "not found"; then
    echo "[build] ERROR: missing shared library for orange-shell!" >&2
    exit 1
  fi
'

echo "[5/7] Configuring OpenRC auto-login, seatd, udev & OrangeOS boot service..."
install -m 0644 "${SCRIPT_DIR}/openrc/inittab" "${ROOTFS_DIR}/etc/inittab"
install -m 0755 "${SCRIPT_DIR}/openrc/orangeos" "${ROOTFS_DIR}/etc/init.d/orangeos"
install -d -m 0755 "${ROOTFS_DIR}/usr/share/licenses/orangeos"
install -m 0644 "${WORKSPACE_ROOT}/LICENSE" "${ROOTFS_DIR}/usr/share/licenses/orangeos/LICENSE"
install -m 0644 "${WORKSPACE_ROOT}/NOTICE" "${ROOTFS_DIR}/usr/share/licenses/orangeos/NOTICE"
install -m 0644 "${WORKSPACE_ROOT}/THIRD_PARTY_LICENSES" "${ROOTFS_DIR}/usr/share/licenses/orangeos/THIRD_PARTY_LICENSES"
ORANGEOS_VERSION=$(sed -n 's/^version = "\([^"]*\)"/\1/p' "${WORKSPACE_ROOT}/Cargo.toml" | head -n1)
ORANGEOS_VERSION="${ORANGEOS_VERSION:-0.2.0}"

cat > "${ROOTFS_DIR}/etc/os-release" <<OSEOF
NAME="OrangeOS"
ID=orangeos
VERSION_ID=${ORANGEOS_VERSION}
PRETTY_NAME="OrangeOS ${ORANGEOS_VERSION} (GPL-3.0-only)"
HOME_URL="https://jojin1709.github.io/orange-os/"
LICENSE="GPL-3.0-only"
OSEOF
sed "s/OrangeOS 0\.2\.0/OrangeOS ${ORANGEOS_VERSION}/g" "${SCRIPT_DIR}/grub/grub.cfg" > "${ISO_STAGING}/boot/grub/grub.cfg"

chroot "${ROOTFS_DIR}" /bin/sh -euo pipefail -c '
  rc-update add udev sysinit
  rc-update add udev-trigger sysinit
  rc-update add udev-settle sysinit
  rc-update add seatd sysinit
  rc-update add killprocs shutdown
  rc-update add mount-ro shutdown
  mkdir -p /root/.local/share/orangeos/apps
  printf "drm\nbochs\nvirtio_gpu\nevdev\npsmouse\natkbd\nuhci_hcd\nehci_hcd\nxhci_pci\nusbhid\nhid_generic\n" >> /etc/modules
'

cat > "${ROOTFS_DIR}/root/.profile" <<'PROFEOF'
if [ "$(tty 2>/dev/null)" = "/dev/tty1" ]; then
  export XDG_RUNTIME_DIR=/run/user/0
  mkdir -p "$XDG_RUNTIME_DIR" /var/log
  chmod 0700 "$XDG_RUNTIME_DIR"
  if [ -f /etc/TZ ]; then
    export TZ="$(cat /etc/TZ)"
  fi
  for _m in bochs virtio_gpu evdev psmouse atkbd uhci_hcd ehci_hcd xhci_pci usbhid hid_generic; do
    modprobe "$_m" 2>/dev/null || true
  done
  for _i in 1 2 3 4 5 6 7 8 9 10; do
    [ -S /run/seatd.sock ] && { [ -e /dev/dri/card0 ] || [ -e /dev/fb0 ]; } && break
    sleep 0.5
  done
  exec /usr/local/bin/orange-compositor --drm 2>&1 | tee /var/log/orangeos.log
fi
PROFEOF

echo "[6/7] Exporting dist/orangeos-wsl.tar.gz..."
umount -lf "${ROOTFS_DIR}/dev" "${ROOTFS_DIR}/proc" "${ROOTFS_DIR}/sys" 2>/dev/null || true
tar --numeric-owner -czf "${DIST_DIR}/orangeos-wsl.tar.gz" -C "${ROOTFS_DIR}" .

echo "[7/7] Building SquashFS + compact initramfs + bootable GRUB ISO..."
cp "${ROOTFS_DIR}/boot/vmlinuz-lts" "${ISO_STAGING}/boot/vmlinuz-lts"

# Build compact initramfs with static busybox + storage/squashfs/overlay modules
mkdir -p "${INITRD_DIR}"/{bin,sbin,lib,etc,proc,sys,dev,mnt,ro,rw,newroot}
cp -a "${ROOTFS_DIR}/bin/busybox.static" "${INITRD_DIR}/bin/busybox"
chmod +x "${INITRD_DIR}/bin/busybox"
if [[ -d "${ROOTFS_DIR}/lib/modules" ]]; then
  mkdir -p "${INITRD_DIR}/lib/modules"
  cp -a "${ROOTFS_DIR}/lib/modules/"* "${INITRD_DIR}/lib/modules/"
fi
for cmd in sh ash mount umount switch_root mkdir sleep cat ls modprobe depmod insmod uname mdev echo test "[" blkid findfs; do
  ln -sf busybox "${INITRD_DIR}/bin/${cmd}"
done

cat > "${INITRD_DIR}/init" <<'INITEOF'
#!/bin/sh
export PATH=/bin:/sbin
mount -t proc proc /proc
mount -t sysfs sysfs /sys
mount -t devtmpfs devtmpfs /dev
mdev -s || true

echo "[orangeos-init] Loading storage & filesystem modules..."
KVER=$(uname -r)
if [ -d "/lib/modules/${KVER}" ]; then
  [ -f "/lib/modules/${KVER}/modules.dep" ] || depmod -a "${KVER}" 2>/dev/null || true
  for m in ata_piix ahci libahci sd_mod sr_mod cdrom isofs squashfs overlay loop virtio_pci virtio_blk virtio_scsi nvme nvme_core mmc_block sdhci sdhci-pci ext4 mbcache jbd2 crc32c_generic crc16 uas usb_storage ehci_hcd xhci_pci uhci_hcd; do
    modprobe "$m" 2>/dev/null || true
  done
fi
mdev -s || true

ROOT_UUID=""
for param in $(cat /proc/cmdline); do
  case "$param" in
    root=UUID=*)
      ROOT_UUID="${param#root=UUID=}"
      ;;
  esac
done

if [ -n "$ROOT_UUID" ]; then
  echo "[orangeos-init] Booting installed OrangeOS root (UUID=${ROOT_UUID})..."
  ROOT_DEV=""
  for try in 1 2 3 4 5 6 7 8 9 10; do
    mdev -s || true
    ROOT_DEV=$(findfs "UUID=${ROOT_UUID}" 2>/dev/null || true)
    if [ -n "$ROOT_DEV" ] && [ -b "$ROOT_DEV" ]; then
      break
    fi
    ROOT_DEV=""
    sleep 1
  done

  if [ -z "$ROOT_DEV" ]; then
    echo "" > /dev/tty0 2>/dev/null || true
    echo "[orangeos-init] ERROR: Root partition UUID=${ROOT_UUID} not found!" | tee /dev/tty0 2>/dev/null || true
    echo "[orangeos-init] Dropping to recovery shell." | tee /dev/tty0 2>/dev/null || true
    exec /bin/sh
  fi

  if ! mount -t ext4 -o rw "$ROOT_DEV" /newroot; then
    echo "[orangeos-init] ERROR: Failed to mount ext4 root ${ROOT_DEV}!" | tee /dev/tty0 2>/dev/null || true
    exec /bin/sh
  fi

  mkdir -p /newroot/proc /newroot/sys /newroot/dev
  mount --move /proc /newroot/proc
  mount --move /sys /newroot/sys
  mount --move /dev /newroot/dev

  echo "[orangeos-init] Switching root to installed OrangeOS..."
  exec switch_root /newroot /sbin/init
fi

echo "[orangeos-init] Searching for OrangeOS live media..."
FOUND=""
for try in 1 2 3 4 5 6 7 8 9 10; do
  mdev -s || true
  for dev in /dev/sr* /dev/cdrom* /dev/vd* /dev/sd* /dev/nvme*; do
    [ -b "$dev" ] || continue
    if mount -o ro "$dev" /mnt 2>/dev/null; then
      if [ -f /mnt/live/filesystem.squashfs ]; then
        FOUND="$dev"
        break
      fi
      umount /mnt 2>/dev/null || true
    fi
  done
  [ -n "$FOUND" ] && break
  sleep 1
done

if [ -z "$FOUND" ]; then
  echo "[orangeos-init] ERROR: /live/filesystem.squashfs not found! Dropping to shell." | tee /dev/tty0 2>/dev/null || true
  exec /bin/sh
fi

mount -t squashfs -o loop,ro /mnt/live/filesystem.squashfs /ro
mount -t tmpfs tmpfs /rw
mkdir -p /rw/upper /rw/work
mount -t overlay overlay -o lowerdir=/ro,upperdir=/rw/upper,workdir=/rw/work /newroot

mkdir -p /newroot/proc /newroot/sys /newroot/dev /newroot/media/orangeos-live
mount --move /proc /newroot/proc
mount --move /sys /newroot/sys
mount --move /dev /newroot/dev
mount --move /mnt /newroot/media/orangeos-live
echo "$FOUND" > /newroot/etc/orangeos-boot-device

echo "[orangeos-init] Switching root to OrangeOS OpenRC..."
exec switch_root /newroot /sbin/init
INITEOF
chmod +x "${INITRD_DIR}/init"

(cd "${INITRD_DIR}" && find . -print0 | cpio --null -ov --format=newc 2>/dev/null | gzip -6 > "${ISO_STAGING}/boot/initramfs-orangeos")

# Remove /boot from squashfs rootfs (already in ISO /boot) and pack SquashFS
rm -rf "${ROOTFS_DIR}/boot"/*
mksquashfs "${ROOTFS_DIR}" "${ISO_STAGING}/live/filesystem.squashfs" -comp gzip -noappend

grub-mkrescue -V "ORANGEOS" -o "${DIST_DIR}/orangeos-x86_64.iso" "${ISO_STAGING}"

echo "[build] Done!"
ls -lh "${DIST_DIR}/orangeos-wsl.tar.gz" "${DIST_DIR}/orangeos-x86_64.iso"
