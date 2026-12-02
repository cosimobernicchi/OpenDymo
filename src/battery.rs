//! PnP HID telemetry only: ESC A, no printing, feed, cut or driver detachment.
use crate::{printer_model::PrinterModel, printing};
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub percent: u8,
}
pub fn decode(response: &[u8]) -> Result<Reading, String> {
    if response.len() != 8 || response[3] > 100 {
        return Err(crate::i18n::text("Livello batteria non disponibile").into());
    }
    // Original vendor pnpd HID getStatus exposes byte 3 as batteryChargedPercentage.
    Ok(Reading {
        percent: response[3],
    })
}

fn serial_from_uri(uri: &str) -> Result<String, String> {
    let serial = uri
        .split_once('?')
        .into_iter()
        .flat_map(|(_, q)| q.split('&'))
        .find_map(|s| s.strip_prefix("serial="))
        .filter(|s| !s.is_empty())
        .ok_or(crate::i18n::text(
            "Coda PnP senza numero seriale: selezione HID non sicura",
        ))?;
    let mut out = Vec::new();
    let mut i = 0;
    while i < serial.len() {
        if serial.as_bytes()[i] == b'%' {
            let pair = serial
                .get(i + 1..i + 3)
                .ok_or(crate::i18n::text("Seriale USB non valido"))?;
            out.push(
                u8::from_str_radix(pair, 16)
                    .map_err(|_| crate::i18n::text("Seriale USB non valido"))?,
            );
            i += 3;
        } else {
            out.push(serial.as_bytes()[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| crate::i18n::text("Seriale USB non valido").into())
}
fn find_hid(root: &Path, serial: &str) -> Result<PathBuf, String> {
    let entries = fs::read_dir(root)
        .map_err(|_| crate::i18n::text("PnP non collegata: batteria sconosciuta"))?;
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let Ok(path) = entry.path().join("device").canonicalize() else {
            continue;
        };
        for parent in path.ancestors() {
            let text = |name| {
                fs::read_to_string(parent.join(name))
                    .unwrap_or_default()
                    .trim()
                    .to_string()
            };
            if text("idVendor") == "0922" && text("idProduct") == "1002" && text("serial") == serial
            {
                found.push(PathBuf::from("/dev").join(entry.file_name()));
                break;
            }
        }
    }
    match found.as_slice() {
        [node] => Ok(node.clone()),
        [] => Err(crate::i18n::text("PnP non collegata o HID non disponibile").into()),
        _ => Err(crate::i18n::text("Più interfacce HID PnP: lettura annullata").into()),
    }
}
#[repr(C)]
#[derive(Default)]
struct HidInfo {
    bus: u32,
    vendor: i16,
    product: i16,
}
fn read_hid(node: &Path, serial: &str) -> Result<Reading, String> {
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
        .open(node)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                crate::i18n::text(
                    "Permessi HID mancanti: usa Abilita lettura batteria nel selettore stampanti",
                )
                .into()
            } else {
                crate::localized_format!("PnP non disponibile: {e}", "PnP unavailable: {e}")
            }
        })?;
    let fd = file.as_raw_fd();
    let mut info = HidInfo::default();
    // Linux HIDIOCGRAWINFO: metadata only, with an 8-byte repr(C) buffer.
    if unsafe { libc::ioctl(fd, 0x80084803u64 as libc::c_ulong, &mut info) } < 0
        || info.vendor != 0x0922
        || info.product != 0x1002
    {
        return Err(crate::i18n::text("Il nodo HID non corrisponde alla PnP").into());
    }
    let mut unique = [0u8; 256];
    // HIDIOCGRAWUNIQ(256): prevents targeting another PnP after hotplug/reuse.
    if unsafe { libc::ioctl(fd, 0x81004808u64 as libc::c_ulong, unique.as_mut_ptr()) } < 0 {
        return Err(crate::i18n::text("Identità HID non verificabile").into());
    }
    let end = unique.iter().position(|b| *b == 0).unwrap_or(unique.len());
    if unique[..end] != *serial.as_bytes() {
        return Err(
            crate::i18n::text("Il seriale HID non corrisponde alla coda selezionata").into(),
        );
    }
    if unsafe { libc::flock(fd, libc::LOCK_EX | libc::LOCK_NB) } < 0 {
        return Err(crate::i18n::text("Lettura batteria già in corso").into());
    }
    // Discard notifications queued before our request, bounded to avoid a busy loop.
    let mut buffer = [0u8; 64];
    for _ in 0..8 {
        match file.read(&mut buffer) {
            Ok(0) => return Err(crate::i18n::text("PnP scollegata").into()),
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
            Err(e) => return Err(e.to_string()),
        }
    }
    // Unnumbered HID report ID 0 + 64 data bytes, matching vendor status request.
    let mut report = [0u8; 65];
    report[1] = 0x1b;
    report[2] = b'A';
    match file.write(&report) {
        Ok(65) => {}
        _ => {
            return Err(crate::i18n::text(
                "Richiesta batteria non inviata completamente; nessun ritentativo",
            )
            .into());
        }
    }
    let deadline = Instant::now() + Duration::from_secs(1);
    loop {
        match file.read(&mut buffer) {
            Ok(0) => return Err(crate::i18n::text("PnP scollegata").into()),
            Ok(n) => return decode(&buffer[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(e) => return Err(e.to_string()),
        }
        if Instant::now() >= deadline {
            return Err(crate::i18n::text("Nessuna risposta batteria").into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
pub fn query(selected: Option<&str>) -> Result<Reading, String> {
    let listing = printing::run("lpstat", &["-v".into()])?;
    let printers: Vec<_> = printing::printers_from_listing(&listing)
        .into_iter()
        .filter(|p| {
            p.printer_model == Some(PrinterModel::Pnp) && selected.is_none_or(|q| p.queue == q)
        })
        .collect();
    let printer = match printers.as_slice() {
        [p] => p,
        _ => {
            return Err(
                crate::i18n::text("Seleziona una PnP disponibile per leggere la batteria").into(),
            );
        }
    };
    let prefix = format!("device for {}: ", printer.queue);
    let uri = listing
        .lines()
        .find_map(|s| s.strip_prefix(&prefix))
        .ok_or(crate::i18n::text("Coda PnP non disponibile"))?;
    let serial = serial_from_uri(uri)?;
    let jobs = printing::run(
        "lpstat",
        &[
            "-W".into(),
            "not-completed".into(),
            "-o".into(),
            printer.queue.clone(),
        ],
    )?;
    if !jobs.trim().is_empty() {
        return Err(crate::i18n::text("Lavori PnP in corso: lettura batteria sospesa").into());
    }
    let node = find_hid(Path::new("/sys/class/hidraw"), &serial)?;
    read_hid(&node, &serial)
}

#[derive(Default)]
pub struct Monitor {
    pub result: Option<Result<Reading, String>>,
    pending: Option<(String, Receiver<Result<Reading, String>>)>,
    key: Option<String>,
    checked: Option<Instant>,
}
impl Monitor {
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub fn age(&self) -> Option<Duration> {
        self.checked.map(|t| t.elapsed())
    }
    pub fn refresh(&mut self) {
        self.result = None;
        self.checked = None;
    }
    pub fn tick(&mut self, active: bool, queue: Option<String>, idle: bool) {
        let key = if active {
            Some(queue.clone().unwrap_or_else(|| "auto-pnp".into()))
        } else {
            None
        };
        if self.key != key {
            self.key = key.clone();
            self.result = None;
            self.checked = None;
        }
        if let Some((pending_key, rx)) = &self.pending {
            let result = match rx.try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Disconnected) => {
                    Some(Err(crate::i18n::text("Lettura interrotta").into()))
                }
                Err(_) => None,
            };
            if let Some(result) = result {
                if key.as_ref() == Some(pending_key) {
                    self.result = Some(result);
                    self.checked = Some(Instant::now());
                }
                self.pending = None;
            }
        }
        if !active
            || !idle
            || self.busy()
            || self
                .checked
                .is_some_and(|t| t.elapsed() < Duration::from_secs(30))
        {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.pending = Some((key.expect("active model"), rx));
        std::thread::spawn(move || {
            let _ = tx.send(query(queue.as_deref()));
        });
    }
}
