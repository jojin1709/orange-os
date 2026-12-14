use std::fs;
#[cfg(target_os = "linux")]
use std::io::Write;
use std::path::Path;
#[cfg(target_os = "linux")]
use std::path::PathBuf;
#[cfg(target_os = "linux")]
use std::process::{Command, Stdio};
#[cfg(target_os = "linux")]
use std::time::Duration;

pub const MIN_INSTALL_BYTES: u64 = 1_610_612_736; // 1.5 GiB minimum

#[derive(Debug, Clone, PartialEq)]
pub struct DiskCandidate {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub size_label: String,
    pub model: String,
    pub transport: String,
    pub has_partitions: bool,
    pub selectable: bool,
    pub refusal_reason: Option<String>,
}

#[derive(Debug, Clone)]
struct LsblkNode {
    name: String,
    path: String,
    size_bytes: u64,
    model: String,
    tran: String,
    ro: bool,
    dev_type: String,
    mountpoints: Vec<String>,
    children: Vec<LsblkNode>,
}

#[derive(Debug, Clone)]
enum JsonVal {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<JsonVal>),
    Obj(Vec<(String, JsonVal)>),
}

impl JsonVal {
    fn get(&self, key: &str) -> Option<&JsonVal> {
        match self {
            JsonVal::Obj(map) => map.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn as_str(&self) -> Option<&str> {
        match self {
            JsonVal::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    fn as_u64(&self) -> Option<u64> {
        match self {
            JsonVal::Num(n) if *n >= 0.0 => Some(*n as u64),
            JsonVal::Str(s) => s.trim().parse::<u64>().ok(),
            _ => None,
        }
    }

    fn as_bool(&self) -> Option<bool> {
        match self {
            JsonVal::Bool(b) => Some(*b),
            JsonVal::Num(n) => Some(*n != 0.0),
            JsonVal::Str(s) => match s.trim().to_ascii_lowercase().as_str() {
                "true" | "1" => Some(true),
                "false" | "0" => Some(false),
                _ => None,
            },
            _ => None,
        }
    }

    fn as_arr(&self) -> Option<&[JsonVal]> {
        match self {
            JsonVal::Arr(a) => Some(a.as_slice()),
            _ => None,
        }
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.bytes.get(self.pos).copied()
    }

    fn parse_val(&mut self) -> Result<JsonVal, String> {
        match self.peek() {
            Some(b'{') => self.parse_obj(),
            Some(b'[') => self.parse_arr(),
            Some(b'"') => self.parse_str().map(JsonVal::Str),
            Some(b't') => {
                if self.bytes[self.pos..].starts_with(b"true") {
                    self.pos += 4;
                    Ok(JsonVal::Bool(true))
                } else {
                    Err("invalid true".into())
                }
            }
            Some(b'f') => {
                if self.bytes[self.pos..].starts_with(b"false") {
                    self.pos += 5;
                    Ok(JsonVal::Bool(false))
                } else {
                    Err("invalid false".into())
                }
            }
            Some(b'n') => {
                if self.bytes[self.pos..].starts_with(b"null") {
                    self.pos += 4;
                    Ok(JsonVal::Null)
                } else {
                    Err("invalid null".into())
                }
            }
            Some(b'-') | Some(b'0'..=b'9') => self.parse_num(),
            _ => Err("unexpected JSON token".into()),
        }
    }

    fn parse_str(&mut self) -> Result<String, String> {
        self.skip_ws();
        if self.bytes.get(self.pos) != Some(&b'"') {
            return Err("expected '\"'".into());
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            self.pos += 1;
            if b == b'"' {
                return Ok(out);
            }
            if b == b'\\' {
                let esc = *self
                    .bytes
                    .get(self.pos)
                    .ok_or_else(|| "unterminated escape".to_string())?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    _ => out.push(esc as char),
                }
            } else {
                out.push(b as char);
            }
        }
        Err("unterminated JSON string".into())
    }

    fn parse_num(&mut self) -> Result<JsonVal, String> {
        self.skip_ws();
        let start = self.pos;
        while self.pos < self.bytes.len()
            && (self.bytes[self.pos].is_ascii_digit()
                || matches!(self.bytes[self.pos], b'-' | b'+' | b'.' | b'e' | b'E'))
        {
            self.pos += 1;
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| "invalid utf8 number".to_string())?;
        let n = s
            .parse::<f64>()
            .map_err(|_| format!("invalid number: {s}"))?;
        Ok(JsonVal::Num(n))
    }

    fn parse_arr(&mut self) -> Result<JsonVal, String> {
        self.skip_ws();
        self.pos += 1; // '['
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonVal::Arr(items));
        }
        loop {
            items.push(self.parse_val()?);
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err("expected ',' or ']'".into()),
            }
        }
        Ok(JsonVal::Arr(items))
    }

    fn parse_obj(&mut self) -> Result<JsonVal, String> {
        self.skip_ws();
        self.pos += 1; // '{'
        let mut entries = Vec::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonVal::Obj(entries));
        }
        loop {
            let key = self.parse_str()?;
            if self.peek() != Some(b':') {
                return Err("expected ':'".into());
            }
            self.pos += 1;
            let val = self.parse_val()?;
            entries.push((key, val));
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err("expected ',' or '}'".into()),
            }
        }
        Ok(JsonVal::Obj(entries))
    }
}

fn parse_lsblk_node(v: &JsonVal) -> Option<LsblkNode> {
    let name = v.get("name")?.as_str()?.to_string();
    let path = v
        .get("path")
        .and_then(|x| x.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| format!("/dev/{name}"));
    let size_bytes = v.get("size").and_then(|x| x.as_u64()).unwrap_or(0);
    let model = v
        .get("model")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let tran = v
        .get("tran")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let ro = v.get("ro").and_then(|x| x.as_bool()).unwrap_or(false);
    let dev_type = v
        .get("type")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();

    let mut mountpoints = Vec::new();
    if let Some(mp) = v.get("mountpoint").and_then(|x| x.as_str()) {
        if !mp.trim().is_empty() {
            mountpoints.push(mp.trim().to_string());
        }
    }
    if let Some(mps) = v.get("mountpoints").and_then(|x| x.as_arr()) {
        for item in mps {
            if let Some(mp) = item.as_str() {
                if !mp.trim().is_empty() && !mountpoints.iter().any(|m| m == mp.trim()) {
                    mountpoints.push(mp.trim().to_string());
                }
            }
        }
    }

    let children = v
        .get("children")
        .and_then(|x| x.as_arr())
        .map(|arr| arr.iter().filter_map(parse_lsblk_node).collect())
        .unwrap_or_default();

    Some(LsblkNode {
        name,
        path,
        size_bytes,
        model,
        tran,
        ro,
        dev_type,
        mountpoints,
        children,
    })
}

fn parse_lsblk_json(lsblk_json: &str) -> Result<Vec<LsblkNode>, String> {
    let root = JsonParser::new(lsblk_json).parse_val()?;
    let arr = root
        .get("blockdevices")
        .and_then(|v| v.as_arr())
        .ok_or_else(|| "lsblk JSON missing blockdevices array".to_string())?;
    Ok(arr.iter().filter_map(parse_lsblk_node).collect())
}

fn node_contains_dev(node: &LsblkNode, dev_path: &str) -> bool {
    if node.path == dev_path {
        return true;
    }
    node.children.iter().any(|c| node_contains_dev(c, dev_path))
}

fn find_mounted_reason(node: &LsblkNode) -> Option<String> {
    if let Some(mp) = node.mountpoints.first() {
        return Some(format!("Mounted ({mp})"));
    }
    for child in &node.children {
        if let Some(reason) = find_mounted_reason(child) {
            return Some(reason);
        }
    }
    None
}

pub fn format_disk_size(bytes: u64) -> String {
    let gib = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    if gib >= 1.0 {
        format!("{gib:.1} GiB")
    } else {
        let mib = bytes as f64 / (1024.0 * 1024.0);
        format!("{mib:.0} MiB")
    }
}

pub fn required_install_bytes(squashfs_path: Option<&Path>) -> u64 {
    if let Some(p) = squashfs_path {
        if let Ok(meta) = fs::metadata(p) {
            let sq = meta.len();
            let estimated = sq.saturating_mul(3).saturating_add(512 * 1024 * 1024);
            return estimated.max(MIN_INSTALL_BYTES);
        }
    }
    MIN_INSTALL_BYTES
}

pub fn identify_boot_disk(
    boot_device_file: Option<&str>,
    proc_mounts: &str,
    lsblk_json: &str,
) -> Result<String, String> {
    let nodes = parse_lsblk_json(lsblk_json)?;
    let mut candidate_devs = Vec::new();

    if let Some(raw) = boot_device_file {
        let dev = raw.trim();
        if dev.starts_with("/dev/") {
            candidate_devs.push(dev.to_string());
        }
    }

    for line in proc_mounts.lines() {
        let mut parts = line.split_whitespace();
        let src = parts.next().unwrap_or("");
        let target = parts.next().unwrap_or("");
        if src.starts_with("/dev/")
            && (target == "/media/orangeos-live" || target == "/")
            && !candidate_devs.iter().any(|d| d == src)
        {
            candidate_devs.push(src.to_string());
        }
    }

    for dev in candidate_devs {
        for top in &nodes {
            if node_contains_dev(top, &dev) {
                return Ok(top.path.clone());
            }
        }
    }

    Err("Boot media could not be identified for certain; installation refused for safety.".into())
}

pub fn evaluate_disks(
    lsblk_json: &str,
    boot_disk_result: Result<&str, &str>,
    required_bytes: u64,
) -> Result<Vec<DiskCandidate>, String> {
    let boot_disk = boot_disk_result.map_err(|e| e.to_string())?;
    let nodes = parse_lsblk_json(lsblk_json)?;
    let mut out = Vec::new();

    for node in nodes {
        if node.dev_type != "disk" {
            continue;
        }
        let has_partitions = !node.children.is_empty();
        let refusal_reason = if node.path == boot_disk {
            Some("Boot media (protected)".to_string())
        } else if let Some(mounted) = find_mounted_reason(&node) {
            Some(mounted)
        } else if node.ro {
            Some("Read-only device".to_string())
        } else if node.size_bytes < required_bytes {
            Some(format!(
                "Too small (needs >= {})",
                format_disk_size(required_bytes)
            ))
        } else {
            None
        };

        out.push(DiskCandidate {
            name: node.name,
            path: node.path,
            size_bytes: node.size_bytes,
            size_label: format_disk_size(node.size_bytes),
            model: if node.model.is_empty() {
                "Virtual / Block Disk".to_string()
            } else {
                node.model
            },
            transport: if node.tran.is_empty() {
                "block".to_string()
            } else {
                node.tran
            },
            has_partitions,
            selectable: refusal_reason.is_none(),
            refusal_reason,
        });
    }

    Ok(out)
}

pub fn validate_typed_confirmation(disk_name: &str, typed: &str) -> Result<(), String> {
    let expected = format!("INSTALL {disk_name}");
    if typed.trim() == expected {
        Ok(())
    } else {
        Err(format!("Type \"{expected}\" exactly to confirm."))
    }
}

pub fn list_install_candidates() -> Result<(Vec<DiskCandidate>, u64), String> {
    #[cfg(not(target_os = "linux"))]
    {
        Err("Disk installer is only available when booted on Linux / Live ISO.".to_string())
    }
    #[cfg(target_os = "linux")]
    {
        let sq_path = Path::new("/media/orangeos-live/live/filesystem.squashfs");
        let req_bytes = required_install_bytes(if sq_path.exists() {
            Some(sq_path)
        } else {
            None
        });
        let output = Command::new("lsblk")
            .args([
                "-J",
                "-b",
                "-o",
                "NAME,PATH,SIZE,MODEL,TRAN,RM,RO,TYPE,MOUNTPOINT,MOUNTPOINTS",
            ])
            .output()
            .map_err(|e| format!("Failed to run lsblk: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "lsblk failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        let lsblk_json = String::from_utf8_lossy(&output.stdout);
        let boot_file = fs::read_to_string("/etc/orangeos-boot-device").ok();
        let proc_mounts = fs::read_to_string("/proc/mounts").unwrap_or_default();
        let boot_disk = identify_boot_disk(boot_file.as_deref(), &proc_mounts, &lsblk_json);
        let candidates = evaluate_disks(
            &lsblk_json,
            boot_disk.as_deref().map_err(|s| s.as_str()),
            req_bytes,
        )?;
        Ok((candidates, req_bytes))
    }
}

#[cfg(target_os = "linux")]
fn partition_path_for(disk_path: &str) -> String {
    if disk_path.chars().last().is_some_and(|c| c.is_ascii_digit()) {
        format!("{disk_path}p1")
    } else {
        format!("{disk_path}1")
    }
}

#[cfg(target_os = "linux")]
fn run_cmd_step(step: &str, prog: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(prog)
        .args(args)
        .output()
        .map_err(|e| format!("Step '{step}' failed to launch {prog}: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let detail = if !stderr.is_empty() { stderr } else { stdout };
        return Err(format!("Step '{step}' failed: {detail}"));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn run_install(
    disk_path: &str,
    disk_name: &str,
    typed_confirm: &str,
    mut progress_cb: impl FnMut(&str),
) -> Result<String, String> {
    validate_typed_confirmation(disk_name, typed_confirm)?;

    #[cfg(not(target_os = "linux"))]
    {
        let _ = (disk_path, &mut progress_cb);
        Err("Disk installation is only supported when booted on Linux / Live ISO.".to_string())
    }

    #[cfg(target_os = "linux")]
    {
        progress_cb("Step 1/7: Re-validating target disk & boot media...");
        let (candidates, _) = list_install_candidates()?;
        let target = candidates
            .iter()
            .find(|c| c.path == disk_path && c.name == disk_name)
            .ok_or_else(|| format!("Target disk {disk_path} not found during pre-write check."))?;
        if !target.selectable {
            return Err(format!(
                "Refusing to install to {disk_path}: {}",
                target
                    .refusal_reason
                    .as_deref()
                    .unwrap_or("disk is protected")
            ));
        }

        let sq_path = Path::new("/media/orangeos-live/live/filesystem.squashfs");
        let vmlinuz_src = Path::new("/media/orangeos-live/boot/vmlinuz-lts");
        let initrd_src = Path::new("/media/orangeos-live/boot/initramfs-orangeos");
        if !sq_path.exists() || !vmlinuz_src.exists() || !initrd_src.exists() {
            return Err(
                "Step 'Verify live media' failed: clean SquashFS or kernel files missing in /media/orangeos-live."
                    .to_string(),
            );
        }

        progress_cb("Step 2/7: Creating MBR partition table...");
        let mut sfdisk = Command::new("sfdisk")
            .arg(disk_path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Step 'Partition disk' failed to start sfdisk: {e}"))?;
        if let Some(mut stdin) = sfdisk.stdin.take() {
            stdin
                .write_all(b"label: dos\n, , 83, *\n")
                .map_err(|e| format!("Step 'Partition disk' failed writing sfdisk script: {e}"))?;
        }
        let sfdisk_out = sfdisk
            .wait_with_output()
            .map_err(|e| format!("Step 'Partition disk' failed waiting for sfdisk: {e}"))?;
        if !sfdisk_out.status.success() {
            return Err(format!(
                "Step 'Partition disk' failed: {}",
                String::from_utf8_lossy(&sfdisk_out.stderr).trim()
            ));
        }

        let part_path = partition_path_for(disk_path);
        for _ in 0..15 {
            let _ = Command::new("mdev").arg("-s").status();
            if Path::new(&part_path).exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        if !Path::new(&part_path).exists() {
            return Err(format!(
                "Step 'Partition disk' failed: partition node {part_path} did not appear."
            ));
        }

        progress_cb("Step 3/7: Formatting ext4 root filesystem...");
        run_cmd_step(
            "Format ext4",
            "mkfs.ext4",
            &["-F", "-L", "ORANGEOS_ROOT", &part_path],
        )?;

        let src_mnt = PathBuf::from("/tmp/orangeos-install-src");
        let dst_mnt = PathBuf::from("/tmp/orangeos-install-target");
        let _ = fs::create_dir_all(&src_mnt);
        let _ = fs::create_dir_all(&dst_mnt);

        let cleanup = || {
            let _ = Command::new("umount")
                .arg("/tmp/orangeos-install-src")
                .status();
            let _ = Command::new("umount")
                .arg("/tmp/orangeos-install-target")
                .status();
        };

        let res: Result<String, String> = (|| {
            progress_cb("Step 4/7: Mounting clean SquashFS and target disk...");
            run_cmd_step(
                "Mount clean SquashFS",
                "mount",
                &[
                    "-t",
                    "squashfs",
                    "-o",
                    "loop,ro",
                    "/media/orangeos-live/live/filesystem.squashfs",
                    "/tmp/orangeos-install-src",
                ],
            )?;
            run_cmd_step(
                "Mount target ext4",
                "mount",
                &[
                    "-t",
                    "ext4",
                    "-o",
                    "rw",
                    &part_path,
                    "/tmp/orangeos-install-target",
                ],
            )?;

            progress_cb("Step 5/7: Copying clean OrangeOS system files...");
            run_cmd_step(
                "Copy clean rootfs",
                "cp",
                &[
                    "-a",
                    "/tmp/orangeos-install-src/.",
                    "/tmp/orangeos-install-target/",
                ],
            )?;
            for dir in ["proc", "sys", "dev", "tmp", "run", "var/log", "boot/grub"] {
                fs::create_dir_all(dst_mnt.join(dir))
                    .map_err(|e| format!("Step 'Prepare directories' failed ({dir}): {e}"))?;
            }
            fs::copy(vmlinuz_src, dst_mnt.join("boot/vmlinuz-lts"))
                .map_err(|e| format!("Step 'Copy kernel' failed: {e}"))?;
            fs::copy(initrd_src, dst_mnt.join("boot/initramfs-orangeos"))
                .map_err(|e| format!("Step 'Copy initramfs' failed: {e}"))?;

            progress_cb("Step 6/7: Configuring fstab & installing GRUB bootloader...");
            let uuid = run_cmd_step(
                "Read partition UUID",
                "blkid",
                &["-s", "UUID", "-o", "value", &part_path],
            )?;
            if uuid.is_empty() {
                return Err("Step 'Read partition UUID' failed: empty UUID.".to_string());
            }
            let fstab = format!("UUID={uuid} / ext4 rw,relatime 0 1\n");
            fs::write(dst_mnt.join("etc/fstab"), fstab)
                .map_err(|e| format!("Step 'Write fstab' failed: {e}"))?;

            let ver = env!("CARGO_PKG_VERSION");
            let grub_cfg = format!(
                "set timeout=2\nset default=0\n\nmenuentry \"OrangeOS {ver}\" {{\n    search --no-floppy --fs-uuid --set=root {uuid}\n    linux /boot/vmlinuz-lts root=UUID={uuid} rw loglevel=3 console=tty0 console=ttyS0,115200\n    initrd /boot/initramfs-orangeos\n}}\n\nmenuentry \"OrangeOS {ver} (Software GPU Safe Mode)\" {{\n    search --no-floppy --fs-uuid --set=root {uuid}\n    linux /boot/vmlinuz-lts root=UUID={uuid} rw orangeos.safemode=1 LIBGL_ALWAYS_SOFTWARE=1 SLINT_BACKEND=linuxkms-software console=tty0 console=ttyS0,115200\n    initrd /boot/initramfs-orangeos\n}}\n"
            );
            fs::write(dst_mnt.join("boot/grub/grub.cfg"), grub_cfg)
                .map_err(|e| format!("Step 'Write grub.cfg' failed: {e}"))?;

            run_cmd_step(
                "Install GRUB MBR",
                "grub-install",
                &[
                    "--target=i386-pc",
                    "--boot-directory=/tmp/orangeos-install-target/boot",
                    disk_path,
                ],
            )?;

            progress_cb("Step 7/7: Syncing disk and unmounting...");
            let _ = Command::new("sync").status();
            Ok(format!(
                "Installed OrangeOS to {disk_path} (UUID {uuid}). Remove the live ISO and reboot."
            ))
        })();

        cleanup();
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_lsblk() -> &'static str {
        r#"{
          "blockdevices": [
            {"name":"sr0","path":"/dev/sr0","size":916455424,"model":"QEMU DVD-ROM","tran":"ata","rm":true,"ro":true,"type":"rom","mountpoint":"/media/orangeos-live"},
            {"name":"sda","path":"/dev/sda","size":4294967296,"model":"QEMU HARDDISK","tran":"ata","rm":false,"ro":false,"type":"disk","mountpoint":null},
            {"name":"sdb","path":"/dev/sdb","size":8589934592,"model":"Live USB","tran":"usb","rm":true,"ro":false,"type":"disk","mountpoint":null,"children":[
              {"name":"sdb1","path":"/dev/sdb1","size":916455424,"model":null,"tran":null,"rm":true,"ro":false,"type":"part","mountpoint":"/media/orangeos-live"}
            ]},
            {"name":"sdc","path":"/dev/sdc","size":4294967296,"model":"Mounted Disk","tran":"sata","rm":false,"ro":false,"type":"disk","mountpoint":null,"children":[
              {"name":"sdc1","path":"/dev/sdc1","size":4293918720,"model":null,"tran":null,"rm":false,"ro":false,"type":"part","mountpoint":"/mnt/data"}
            ]},
            {"name":"sdd","path":"/dev/sdd","size":4294967296,"model":"ReadOnly Disk","tran":"sata","rm":false,"ro":true,"type":"disk","mountpoint":null},
            {"name":"sde","path":"/dev/sde","size":536870912,"model":"Tiny Disk","tran":"sata","rm":false,"ro":false,"type":"disk","mountpoint":null},
            {"name":"sdf","path":"/dev/sdf","size":4294967296,"model":"Existing Parts","tran":"sata","rm":false,"ro":false,"type":"disk","mountpoint":null,"children":[
              {"name":"sdf1","path":"/dev/sdf1","size":2147483648,"model":null,"tran":null,"rm":false,"ro":false,"type":"part","mountpoint":null}
            ]}
          ]
        }"#
    }

    #[test]
    fn refuses_usb_boot_disk_and_all_unsafe_disks() {
        let mounts = "/dev/sdb1 /media/orangeos-live iso9660 ro 0 0\n";
        let boot = identify_boot_disk(Some("/dev/sdb1"), mounts, sample_lsblk());
        assert_eq!(boot.as_deref(), Ok("/dev/sdb"));

        let disks = evaluate_disks(
            sample_lsblk(),
            boot.as_deref().map_err(|s| s.as_str()),
            MIN_INSTALL_BYTES,
        )
        .unwrap();

        let sda = disks.iter().find(|d| d.name == "sda").unwrap();
        assert!(sda.selectable);
        assert!(!sda.has_partitions);

        let sdb = disks.iter().find(|d| d.name == "sdb").unwrap();
        assert!(!sdb.selectable);
        assert!(sdb
            .refusal_reason
            .as_deref()
            .unwrap()
            .contains("Boot media"));

        let sdc = disks.iter().find(|d| d.name == "sdc").unwrap();
        assert!(!sdc.selectable);
        assert!(sdc.refusal_reason.as_deref().unwrap().contains("Mounted"));

        let sdd = disks.iter().find(|d| d.name == "sdd").unwrap();
        assert!(!sdd.selectable);
        assert!(sdd.refusal_reason.as_deref().unwrap().contains("Read-only"));

        let sde = disks.iter().find(|d| d.name == "sde").unwrap();
        assert!(!sde.selectable);
        assert!(sde.refusal_reason.as_deref().unwrap().contains("Too small"));

        let sdf = disks.iter().find(|d| d.name == "sdf").unwrap();
        assert!(sdf.selectable);
        assert!(sdf.has_partitions);
    }

    #[test]
    fn refuses_all_installation_when_boot_media_unknown() {
        let boot = identify_boot_disk(None, "proc /proc proc rw 0 0\n", sample_lsblk());
        assert!(boot.is_err());
        let res = evaluate_disks(
            sample_lsblk(),
            boot.as_deref().map_err(|s| s.as_str()),
            MIN_INSTALL_BYTES,
        );
        assert!(res.is_err());
    }

    #[test]
    fn identifies_cdrom_boot_media() {
        let mounts = "/dev/sr0 /media/orangeos-live iso9660 ro 0 0\n";
        let boot = identify_boot_disk(Some("/dev/sr0"), mounts, sample_lsblk());
        assert_eq!(boot.as_deref(), Ok("/dev/sr0"));
    }

    #[test]
    fn typed_confirmation_must_match_exact_disk_name() {
        assert!(validate_typed_confirmation("sda", "INSTALL sda").is_ok());
        assert!(validate_typed_confirmation("sda", "install sda").is_err());
        assert!(validate_typed_confirmation("sda", "INSTALL sdb").is_err());
        assert!(validate_typed_confirmation("sda", "").is_err());
    }
}
