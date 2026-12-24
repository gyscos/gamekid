//! The cartridge reader: a PN532 behind a CH340 USB serial port (`DEVICE_GLOB` under
//! /dev/serial/by-id), polled a few times a second. A cartridge counts as gone after
//! `MISSES_BEFORE_GONE` polls in a row without it, so a single missed read doesn't lock. A reader
//! that stops answering is reopened; the cartridge counts as in until `SILENCE_BEFORE_GONE`, so a
//! lost reply doesn't lock either.

use std::fmt::Write as _;
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use log::{error, info};
use nix::sys::termios::{self, BaudRate, FlushArg, SetArg};

const BY_ID_DIR: &str = "/dev/serial/by-id";
const DEVICE_PREFIX: &str = "usb-1a86_USB2.0-Serial-";
const POLL: Duration = Duration::from_millis(200);
const MISSES_BEFORE_GONE: u32 = 2;
const REPLY_TIMEOUT: Duration = Duration::from_millis(500);
/// Time since the reader's last answer after which the cartridge counts as gone.
const SILENCE_BEFORE_GONE: Duration = Duration::from_secs(3);
/// Between attempts to open a reader that is silent for longer than that.
const RETRY: Duration = Duration::from_secs(2);

/// An NFC tag UID, lower-case hex.
pub type Uid = String;

#[derive(Debug, thiserror::Error)]
pub enum NfcError {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Termios(#[from] nix::Error),
    #[error("no ACK")]
    NoAck,
    #[error("no reply")]
    NoReply,
    #[error("bad frame length")]
    BadLength,
    #[error("bad frame checksum")]
    BadChecksum,
    #[error("unexpected reply {0}")]
    UnexpectedReply(String),
}

/// A PN532 on a serial port (HSU frames at 115200), reading ISO 14443A tags' UIDs.
struct Pn532 {
    port: File,
    buffer: Vec<u8>,
}

impl Pn532 {
    const HOST_TO_PN532: u8 = 0xD4;
    const PN532_TO_HOST: u8 = 0xD5;
    const GET_FIRMWARE_VERSION: &[u8] = &[0x02];
    /// `SAMConfiguration`: normal, IRQ on.
    const SAM_NORMAL_MODE: &[u8] = &[0x14, 0x01, 0x14, 0x01];
    /// `RFConfiguration`: max retries.
    const ONE_ACTIVATION_RETRY: &[u8] = &[0x32, 0x05, 0xFF, 0x01, 0x01];
    /// `InListPassiveTarget`: 1 target, 106 kbps type A.
    const LIST_ONE_TYPE_A: &[u8] = &[0x4A, 0x01, 0x00];

    fn open(path: &Path) -> Result<Self, NfcError> {
        let port = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(nix::libc::O_NOCTTY | nix::libc::O_NONBLOCK)
            .open(path)?;
        let mut attributes = termios::tcgetattr(&port)?;
        termios::cfmakeraw(&mut attributes);
        termios::cfsetspeed(&mut attributes, BaudRate::B115200)?;
        termios::tcsetattr(&port, SetArg::TCSANOW, &attributes)?;
        let mut reader = Self {
            port,
            buffer: Vec::new(),
        };
        // Wakes it from its power-on sleep.
        let mut wake = vec![0x55, 0x55];
        wake.extend([0; 14]);
        reader.port.write_all(&wake)?;
        thread::sleep(Duration::from_millis(50));
        termios::tcflush(&reader.port, FlushArg::TCIFLUSH)?;
        let version = reader.command(Self::GET_FIRMWARE_VERSION)?;
        if version.len() < 3 {
            return Err(NfcError::UnexpectedReply(hex(&version)));
        }
        info!(
            "NFC reader: PN5{:02x} firmware {}.{}",
            version[0], version[1], version[2]
        );
        reader.command(Self::SAM_NORMAL_MODE)?;
        reader.command(Self::ONE_ACTIVATION_RETRY)?;
        Ok(reader)
    }

    /// Sends a command and returns the reply's data (after the response code).
    fn command(&mut self, data: &[u8]) -> Result<Vec<u8>, NfcError> {
        let mut body = vec![Self::HOST_TO_PN532];
        body.extend_from_slice(data);
        let length = body.len() as u8;
        let checksum = body
            .iter()
            .fold(0u8, |sum, byte| sum.wrapping_add(*byte))
            .wrapping_neg();
        let mut frame = vec![0x00, 0x00, 0xFF, length, length.wrapping_neg()];
        frame.extend_from_slice(&body);
        frame.extend([checksum, 0x00]);
        self.buffer.clear();
        self.port.write_all(&frame)?;
        let deadline = Instant::now() + REPLY_TIMEOUT;
        if !self.frame(deadline)?.is_empty() {
            return Err(NfcError::NoAck);
        }
        let reply = self.frame(deadline)?;
        if reply.len() < 2 || reply[0] != Self::PN532_TO_HOST || reply[1] != data[0] + 1 {
            return Err(NfcError::UnexpectedReply(hex(&reply)));
        }
        Ok(reply[2..].to_vec())
    }

    /// The UID of a tag in the field, or None.
    fn tag(&mut self) -> Result<Option<Uid>, NfcError> {
        let reply = self.command(Self::LIST_ONE_TYPE_A)?;
        if reply.first().copied().unwrap_or(0) == 0 {
            return Ok(None);
        }
        // Tg, SENS_RES (2), SEL_RES, NFCIDLength, NFCID1
        let uid_length = *reply
            .get(5)
            .ok_or_else(|| NfcError::UnexpectedReply(hex(&reply)))?
            as usize;
        let uid = reply
            .get(6..6 + uid_length)
            .ok_or_else(|| NfcError::UnexpectedReply(hex(&reply)))?;
        Ok(Some(hex(uid)))
    }

    /// The next frame's data (empty for an ACK), checking both checksums.
    fn frame(&mut self, deadline: Instant) -> Result<Vec<u8>, NfcError> {
        loop {
            if let Some(start) = self.buffer.windows(2).position(|pair| pair == [0x00, 0xFF])
                && self.buffer.len() >= start + 4
            {
                let (length, length_check) = (self.buffer[start + 2], self.buffer[start + 3]);
                if length == 0 && length_check == 0xFF {
                    self.buffer.drain(..start + 4);
                    return Ok(Vec::new());
                }
                if length.wrapping_add(length_check) != 0 {
                    return Err(NfcError::BadLength);
                }
                let end = start + 4 + length as usize + 1;
                if self.buffer.len() >= end {
                    let data = self.buffer[start + 4..end - 1].to_vec();
                    let sum = data
                        .iter()
                        .fold(self.buffer[end - 1], |sum, byte| sum.wrapping_add(*byte));
                    if sum != 0 {
                        return Err(NfcError::BadChecksum);
                    }
                    self.buffer.drain(..end);
                    return Ok(data);
                }
            }
            if Instant::now() > deadline {
                return Err(NfcError::NoReply);
            }
            let mut chunk = [0u8; 64];
            match self.port.read(&mut chunk) {
                Ok(0) => thread::sleep(Duration::from_millis(5)),
                Ok(count) => self.buffer.extend_from_slice(&chunk[..count]),
                Err(error) if error.kind() == ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(5));
                }
                Err(error) => return Err(error.into()),
            }
        }
    }
}

/// Lower-case hex.
pub fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(2 * bytes.len()), |mut text, byte| {
            let _ = write!(text, "{byte:02x}");
            text
        })
}

fn find_reader() -> Option<PathBuf> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(BY_ID_DIR)
        .ok()?
        .filter_map(std::result::Result::ok)
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with(DEVICE_PREFIX)
        })
        .map(|entry| entry.path())
        .collect();
    paths.sort();
    paths.into_iter().next()
}

/// The cartridge slot, as far as the reader's answers tell.
struct Slot {
    tag: Option<Uid>,
    /// Answers in a row without a tag.
    misses: u32,
    last_answer: Instant,
}

impl Slot {
    fn empty(now: Instant) -> Self {
        Self {
            tag: None,
            misses: 0,
            last_answer: now,
        }
    }

    /// Takes in an answer of the reader: the tag in its field, or None.
    fn answer(&mut self, tag: Option<Uid>, now: Instant) {
        self.last_answer = now;
        if tag.is_some() {
            self.misses = 0;
            self.tag = tag;
            return;
        }
        self.misses += 1;
        if self.misses >= MISSES_BEFORE_GONE {
            self.tag = None;
        }
    }

    /// Takes in a failure of the reader. Returns the time to wait before it is opened again.
    fn failure(&mut self, now: Instant) -> Duration {
        if now.duration_since(self.last_answer) < SILENCE_BEFORE_GONE {
            return POLL;
        }
        self.tag = None;
        RETRY
    }
}

/// Polls the reader until `stop` is set; calls `on_change` with the UID of the tag that is now in
/// the slot, or None once it is gone (or the reader is). Reopens the reader when it fails. Blocks:
/// run it in a thread of its own.
pub fn watch(on_change: impl FnMut(Option<Uid>), stop: &AtomicBool) {
    watch_port(find_reader, on_change, stop);
}

/// `watch` on the serial port that `find_port` returns.
fn watch_port(
    find_port: impl Fn() -> Option<PathBuf>,
    mut on_change: impl FnMut(Option<Uid>),
    stop: &AtomicBool,
) {
    let mut current: Option<Uid> = None;
    let mut report = |uid: &Option<Uid>| {
        if *uid != current {
            current.clone_from(uid);
            on_change(uid.clone());
        }
    };
    let wait = |duration: Duration| {
        let deadline = Instant::now() + duration;
        while !stop.load(Ordering::Relaxed) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(50).min(duration));
        }
    };
    let mut slot = Slot::empty(Instant::now());
    let mut is_missing_logged = false;
    while !stop.load(Ordering::Relaxed) {
        let Some(path) = find_port() else {
            if !is_missing_logged {
                error!("no NFC reader ({BY_ID_DIR}/{DEVICE_PREFIX}*)");
                is_missing_logged = true;
            }
            let delay = slot.failure(Instant::now());
            report(&slot.tag);
            wait(delay);
            continue;
        };
        is_missing_logged = false;
        let mut reader = match Pn532::open(&path) {
            Ok(reader) => reader,
            Err(error) => {
                error!("NFC reader at {}: {error}", path.display());
                let delay = slot.failure(Instant::now());
                report(&slot.tag);
                wait(delay);
                continue;
            }
        };
        while !stop.load(Ordering::Relaxed) {
            match reader.tag() {
                Ok(tag) => {
                    slot.answer(tag, Instant::now());
                    report(&slot.tag);
                }
                Err(error) => {
                    error!("NFC reader failed: {error}");
                    let delay = slot.failure(Instant::now());
                    report(&slot.tag);
                    wait(delay);
                    break;
                }
            }
            wait(POLL);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::AtomicU32;

    use nix::fcntl::OFlag;
    use nix::pty::{PtyMaster, grantpt, posix_openpt, ptsname_r, unlockpt};

    use super::*;

    const UID: [u8; 4] = [0x01, 0x02, 0x03, 0x04];

    /// A reader on a pseudo-terminal, with what the test sets.
    #[derive(Default)]
    struct FakeReader {
        /// Commands to leave without a reply.
        lost_replies: AtomicU32,
        is_slot_empty: AtomicBool,
        stop: AtomicBool,
    }

    impl FakeReader {
        fn serve(&self, mut port: PtyMaster) {
            let mut received = Vec::new();
            let mut chunk = [0u8; 64];
            while !self.stop.load(Ordering::Relaxed) {
                match port.read(&mut chunk) {
                    Ok(count) => received.extend_from_slice(&chunk[..count]),
                    Err(_) => thread::sleep(Duration::from_millis(2)),
                }
                while let Some(command) = next_command(&mut received) {
                    let is_lost = self
                        .lost_replies
                        .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_sub(1))
                        .is_ok();
                    if !is_lost {
                        port.write_all(&self.reply(command)).unwrap();
                    }
                }
            }
        }

        /// The ACK and the reply to a command.
        fn reply(&self, command: u8) -> Vec<u8> {
            let mut body = vec![Pn532::PN532_TO_HOST, command + 1];
            match command {
                0x02 => body.extend([0x32, 0x01, 0x06, 0x07]),
                0x4A if self.is_slot_empty.load(Ordering::Relaxed) => body.push(0),
                0x4A => {
                    body.extend([1, 1, 0x00, 0x04, 0x08, UID.len() as u8]);
                    body.extend(UID);
                }
                _ => {}
            }
            let length = body.len() as u8;
            let sum = body.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte));
            let mut bytes = vec![0x00, 0x00, 0xFF, 0x00, 0xFF, 0x00];
            bytes.extend([0x00, 0x00, 0xFF, length, length.wrapping_neg()]);
            bytes.extend(body);
            bytes.extend([sum.wrapping_neg(), 0x00]);
            bytes
        }
    }

    /// Removes the next whole command frame from `received` and returns its command code.
    fn next_command(received: &mut Vec<u8>) -> Option<u8> {
        let start = received.windows(2).position(|pair| pair == [0x00, 0xFF])?;
        let end = start + 4 + *received.get(start + 2)? as usize + 2;
        if received.len() < end {
            return None;
        }
        let command = received[start + 5];
        received.drain(..end);
        Some(command)
    }

    /// Runs `scenario` while `watch_port` polls a fake reader. Returns the reported changes.
    fn changes_during(scenario: impl FnOnce(&FakeReader)) -> Vec<Option<Uid>> {
        let master = posix_openpt(OFlag::O_RDWR | OFlag::O_NONBLOCK).unwrap();
        grantpt(&master).unwrap();
        unlockpt(&master).unwrap();
        let path = PathBuf::from(ptsname_r(&master).unwrap());
        let reader = FakeReader::default();
        let changes = Mutex::new(Vec::new());
        thread::scope(|scope| {
            scope.spawn(|| reader.serve(master));
            scope.spawn(|| {
                watch_port(
                    || Some(path.clone()),
                    |uid| changes.lock().unwrap().push(uid),
                    &reader.stop,
                );
            });
            thread::sleep(Duration::from_secs(1));
            scenario(&reader);
            reader.stop.store(true, Ordering::Relaxed);
        });
        changes.into_inner().unwrap()
    }

    #[test]
    fn a_lost_reply_keeps_the_cartridge() {
        let changes = changes_during(|reader| {
            reader.lost_replies.store(1, Ordering::Relaxed);
            thread::sleep(Duration::from_secs(2));
            assert_eq!(reader.lost_replies.load(Ordering::Relaxed), 0);
        });
        assert_eq!(changes, [Some(hex(&UID))]);
    }

    #[test]
    fn a_silent_reader_loses_the_cartridge() {
        let changes = changes_during(|reader| {
            reader.lost_replies.store(u32::MAX, Ordering::Relaxed);
            thread::sleep(SILENCE_BEFORE_GONE + Duration::from_millis(1500));
        });
        assert_eq!(changes, [Some(hex(&UID)), None]);
    }

    #[test]
    fn a_removed_cartridge_is_gone_within_a_second() {
        let changes = changes_during(|reader| {
            reader.is_slot_empty.store(true, Ordering::Relaxed);
            thread::sleep(Duration::from_secs(1));
        });
        assert_eq!(changes, [Some(hex(&UID)), None]);
    }

    #[test]
    fn one_missed_read_keeps_the_cartridge() {
        let now = Instant::now();
        let mut slot = Slot::empty(now);
        slot.answer(Some(hex(&UID)), now);
        slot.answer(None, now);
        assert_eq!(slot.tag, Some(hex(&UID)));
        slot.answer(None, now);
        assert_eq!(slot.tag, None);
    }
}
