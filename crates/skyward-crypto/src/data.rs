//! Opening the data partition. A phone encrypts the whole of it with a key
//! its storage hardware holds, and encrypts each user's files again with a
//! key only that user's credential leads to. This is the first of the two:
//! what it opens holds every file, with the names and contents of the ones
//! that are a user's own still encrypted. A phone whose own table has the
//! partition encrypted in neither way keeps it as the plain filesystem it
//! is, which opens with no key and no key service.

use crate::encryption::{self, key_dir, target, Encryption};
use crate::gatekeeper::Gatekeeper;
use crate::keymint::KeyMint;
use crate::keystore::{StoredKey, Unwrap};
use crate::token::Token;
use crate::user::Bound;
use crate::weaver::Weaver;
use anyhow::{Context, Result, ensure};
use skyward_binder::driver::Binder;
use skyward_block::fsck::Checked;
use skyward_block::fstab::Entry;
use skyward_block::{dm, mount};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};

/// Where the data partition is mounted, and the name its decrypted form is
/// given among the device-mapper's devices.
pub const MOUNT: &str = "/data";
pub const MAPPED: &str = "userdata";

/// Where the phone keeps the files its users share between apps, a folder
/// for each user, and where the recovery shows the owner's, the way the
/// phone shows them to apps.
pub const SHARED_STORAGE: &str = "/data/media";
pub const SDCARD: &str = "/sdcard";

/// The phone's owner, the first of its users.
const OWNER: u32 = 0;

/// The second space's user: the phone keeps its files behind the owner's
/// credential, so letting them in is an unlock of its own.
const SECOND_SPACE: u32 = 999;

/// How far an opening has come, for the page that waits on it: the number
/// of the steps below it has taken.
static STEP: AtomicU8 = AtomicU8::new(0);

/// The steps an opening goes through, from the partition being opened to
/// the users' own files being let in.
const STEPS: u8 = 5;

/// Zero the steps for a job about to start.
pub fn restart() {
    STEP.store(0, Ordering::Relaxed);
}

/// How far the opening has come, from 0 to 1, 1 being its end.
pub fn progress() -> f32 {
    f32::from(STEP.load(Ordering::Relaxed)) / f32::from(STEPS)
}

fn at(step: u8) {
    STEP.store(step, Ordering::Relaxed);
}

/// Where the phone keeps the key for the filesystem an entry describes, as
/// this fork's phone names it: a table that names no directory keeps it
/// where the stock storage daemon does.
pub fn key_dir_of(entry: &Entry) -> PathBuf {
    const STOCK: &str = "/metadata/vold/metadata_encryption";
    Path::new(entry.extra("keydirectory").unwrap_or(STOCK)).join("key")
}

/// Whether the partition at `device` holds nothing at all: what a factory
/// reset emptied reads as zeros from its start, and the system that starts
/// next makes the filesystem and the key itself.
pub fn holds_nothing(device: &Path) -> bool {
    use std::io::Read;
    let Ok(mut file) = std::fs::File::open(device) else { return false };
    let mut head = [0u8; 4096];
    match file.read_exact(&mut head) {
        Ok(()) => head.iter().all(|byte| *byte == 0),
        Err(_) => false,
    }
}

/// Unwrap the key the phone keeps for its data partition and give the
/// storage hardware the form of it that lasts until the phone is started
/// again.
pub fn storage_key(service: &KeyMint, entry: &Entry, encryption: &Encryption) -> Result<Vec<u8>> {
    hardware_key(service, &key_dir(entry)?, encryption.wrapped)
}

/// The key a directory holds, in the form the storage hardware takes for
/// this start of the phone. A key the hardware holds never appears as
/// itself: what comes back is wrapped again, for this start only.
fn hardware_key(service: &KeyMint, dir: &Path, wrapped: bool) -> Result<Vec<u8>> {
    let stored = StoredKey::load(dir).with_context(|| format!("read the key in {}", dir.display()))?;
    let key = stored.unwrap(Unwrap::Hardware(service)).with_context(|| format!("unwrap the key in {}", dir.display()))?;
    match wrapped {
        true => service.ephemeral_storage_key(&key).with_context(|| format!("make the key in {} usable now", dir.display())),
        false => Ok(key),
    }
}

/// What the phone's own table says about its data partition: every entry
/// it has for it, the one the system tries first first.
fn table() -> Result<Vec<Entry>> {
    let entries = skyward_block::fstab::read(MOUNT)?;
    anyhow::ensure!(!entries.is_empty(), "the phone's own table says nothing about {MOUNT}");
    Ok(entries)
}

/// Whether opening the data partition takes the phone's key service: it
/// does where the phone's table has the partition encrypted whole or its
/// files encrypted one by one. A partition the table has in neither way
/// opens on a phone whose key service is not running.
pub fn keyed() -> Result<bool> {
    let entries = table()?;
    Ok(encryption::whole(&entries)?.is_some() || encryption::files(&entries))
}

/// The key service a partition the phone encrypts is opened with.
fn key_service<'a, 'b>(keys: Option<&'a KeyMint<'b>>) -> Result<&'a KeyMint<'b>> {
    keys.context("the phone's table has its data partition encrypted, and the key service was not reached for it")
}

/// The data partition as [`open`] leaves it.
pub struct Opened {
    /// The device the partition is read and written through: decrypted
    /// where the phone encrypts the partition whole, and the partition
    /// itself where it does not.
    pub mapped: PathBuf,
    pub filesystem: String,
    /// How the check before mounting ended, where the phone's table asks
    /// for one.
    pub checked: Option<Checked>,
}

/// Open the phone's data partition: where the phone encrypts it whole,
/// unwrap the key it is encrypted with and give that to the storage
/// hardware; check the filesystem where the phone's table asks for it,
/// and mount it writable, as the phone mounts it. The names and contents
/// of each user's own files stay encrypted until that user's key is let in
/// as well. A partition that does not mount leaves no device behind.
fn open(keys: Option<&KeyMint>, entries: &[Entry]) -> Result<Opened> {
    let reached = reach(keys, entries)?;
    let mounted = (|| -> Result<(Option<Checked>, String)> {
        // A phone that names the partition once per filesystem it might
        // hold mounts it with the entry of the one it holds.
        let holds = skyward_block::probe::filesystem(&reached.device)?;
        let entry = entries.iter().find(|e| holds.as_ref() == Some(&e.filesystem)).unwrap_or(&entries[0]);
        let checked = match entry.extras.iter().any(|e| e == "check") {
            true => Some(skyward_block::fsck::check(&reached.device, &entry.filesystem)?),
            false => None,
        };
        std::fs::create_dir_all(MOUNT).with_context(|| format!("make {MOUNT}"))?;
        mount::mount(&reached.device, Path::new(MOUNT), &entry.filesystem, &entry.options)?;
        Ok((checked, entry.filesystem.clone()))
    })();
    match mounted {
        Ok((checked, filesystem)) => Ok(Opened { mapped: reached.device, filesystem, checked }),
        Err(e) => match reached.close() {
            Ok(()) => Err(e),
            Err(r) => Err(e.context(format!("removing {MAPPED} afterwards failed too: {r:#}"))),
        },
    }
}

/// The device the data partition's filesystem is read and written through,
/// with nothing mounted from it.
pub struct Reached {
    pub device: PathBuf,
    /// Whether the device was made for this, to read the partition
    /// decrypted, and goes again once it is done with.
    mapped: bool,
}

impl Reached {
    /// Take the device away again where it was made for this; the
    /// partition itself stays as it is.
    pub fn close(self) -> Result<()> {
        match self.mapped {
            true => dm::remove(MAPPED),
            false => Ok(()),
        }
    }
}

/// Reach the device the data partition's filesystem is read and written
/// through: the partition mapped decrypted, under the key the phone keeps
/// for it, where an entry of its table has it encrypted whole, and the
/// partition itself where none has.
fn reach(keys: Option<&KeyMint>, entries: &[Entry]) -> Result<Reached> {
    let device = skyward_block::fstab::device(&entries[0])?;
    let Some((entry, encryption)) = encryption::whole(entries)? else {
        return Ok(Reached { device: PathBuf::from(device), mapped: false });
    };
    let key = storage_key(key_service(keys)?, entry, &encryption)?;
    let sectors = skyward_block::size_bytes(&device)? / 512;
    let mapped = dm::create(MAPPED, &[target(&device, sectors, &key, &encryption)], false)?;
    Ok(Reached { device: mapped, mapped: true })
}

/// Reach the data partition's filesystem without mounting it, for it to be
/// repaired. The partition is to be closed, and what this gives is to be
/// closed again once done with.
pub fn reach_unmounted(keys: Option<&KeyMint>) -> Result<Reached> {
    anyhow::ensure!(!mount::is_mount_point(Path::new(MOUNT))? && dm::status(MAPPED)?.is_none(), "the data partition is open");
    reach(keys, &table()?)
}

/// Show the owner's shared storage at /sdcard; shown already, it stays.
fn show_owner_storage() -> Result<()> {
    let at = Path::new(SDCARD);
    if mount::is_mount_point(at)? {
        return Ok(());
    }
    mount::bind(&Path::new(SHARED_STORAGE).join(OWNER.to_string()), at)
}

/// Close what opening the partition opened, where the recovery opened it:
/// /sdcard, the partition's mount, and the device it is read through.
pub fn close() -> Result<()> {
    for at in [SDCARD, MOUNT] {
        if mount::is_mount_point(Path::new(at))? {
            mount::umount(Path::new(at))?;
        }
    }
    if dm::status(MAPPED)?.is_some() {
        dm::remove(MAPPED)?;
    }
    Ok(())
}

/// A user whose own files are still closed: who, the kind of screen lock
/// they set in the phone's numbering, and whether the phone made their
/// credential up, in which case they open behind the owner and nobody is
/// asked for it. `why` says why such a user did not open behind the owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Closed {
    pub user: u32,
    pub lock: i32,
    pub made_up: bool,
    pub why: Option<String>,
}

/// The data partition as far as it opens with nothing a user knows.
pub struct Opening {
    /// How it was mounted, where this mounted it rather than an earlier
    /// run of the recovery.
    pub mounted: Option<Opened>,
    /// The users whose own files are still closed, the owner first.
    pub closed: Vec<Closed>,
}

/// Open the data partition as far as it opens with nothing a user knows:
/// mount it where it is not mounted, let in the keys of the files that
/// belong to no one user and of each user's files readable before they
/// sign in, and open the own files of every user who set no screen lock
/// and, behind the owner's, of those whose credential the phone made up.
/// `keys` is the phone's key service, which a partition the phone's table
/// has encrypted in neither way is opened without.
pub fn open_without_credential(keys: Option<&KeyMint>) -> Result<Opening> {
    at(1);
    let entries = table()?;
    let mounted = match mount::is_mount_point(Path::new(MOUNT))? {
        true => None,
        false => Some(open(keys, &entries)?),
    };
    at(2);
    // A phone whose table has no file of the partition encrypted reads
    // every name and every file as it is: there is no key to let in, and
    // nobody's own files stay closed. The owner's shared storage shows
    // once the system has made it, which it has not on a partition made
    // afresh that the phone has not started from yet.
    if !encryption::files(&entries) {
        if Path::new(SHARED_STORAGE).join(OWNER.to_string()).is_dir() {
            show_owner_storage()?;
        }
        at(5);
        return Ok(Opening { mounted, closed: Vec::new() });
    }
    let service = key_service(keys)?;
    // A partition no system has started from yet keeps no key of its own:
    // there is nothing closed behind one, and the owner's storage shows once
    // the system makes it. Reading it as a partition that lost its key would
    // stop the page at a file that is not there yet.
    if !Path::new(SHARED_KEY).exists() {
        at(5);
        return Ok(Opening { mounted, closed: Vec::new() });
    }
    open_shared(service)?;
    at(3);
    let mut closed = Vec::new();
    let mut owner = Note::default();
    for user in open_users(service)? {
        // The second space's own files are kept behind the owner's
        // credential, so opening them is a second unlock the page is not
        // waiting on.
        if user == SECOND_SPACE {
            continue;
        }
        let protector = protector(user)?;
        // A phone with no screen lock still writes a record of one, saying
        // there is none. That record is what the stand-in credential the
        // phone enrolled in place of one was stretched with; it asks
        // nobody for anything, so the user's own files open here rather
        // than wait for a credential the user never set.
        match protector.lock.as_ref() {
            Some(lock) if lock.kind != crate::user::Lock::NONE => {
                closed.push(Closed { user, lock: lock.kind, made_up: made_up(user, &protector.id), why: None });
            }
            _ => {
                let note = open_user_files(service, user, None, None)?;
                if user == OWNER {
                    owner = note;
                }
            }
        }
    }
    at(4);
    let closed = open_made_up(service, closed, &owner);
    at(5);
    Ok(Opening { mounted, closed })
}

/// Open the own files of `user` with what they typed at their screen lock
/// and, where `user` is the owner, of each of `closed` whose credential
/// the phone made up behind theirs; give those still closed.
pub fn unlock(service: &KeyMint, closed: &[Closed], user: u32, credential: &[u8]) -> Result<Vec<Closed>> {
    at(1);
    let note = open_user_files(service, user, Some(credential), None)?;
    at(3);
    let rest = closed.iter().filter(|c| c.user != user).cloned().collect();
    let left = match user == OWNER {
        true => open_made_up(service, rest, &note),
        false => rest,
    };
    at(5);
    Ok(left)
}

/// Open the own files of each of `closed` whose credential the phone made
/// up, behind `owner`, the note the owner's own secret gave; give those
/// still closed, a made-up one with why it did not open. Where the secure
/// world wrote no note, none of them is tried and each is left with why.
fn open_made_up(service: &KeyMint, closed: Vec<Closed>, owner: &Note) -> Vec<Closed> {
    let Some(token) = &owner.token else {
        return closed
            .into_iter()
            .map(|c| match c.made_up {
                true => Closed { why: owner.refused.clone(), ..c },
                false => c,
            })
            .collect();
    };
    closed
        .into_iter()
        .filter_map(|c| match c.made_up {
            false => Some(c),
            true => match open_user_files(service, c.user, None, Some(token)) {
                Ok(_) => None,
                Err(e) => Some(Closed { why: Some(format!("{e:#}")), ..c }),
            },
        })
        .collect()
}

/// Whether the phone made up the credential of `user`, whose protector is
/// `id`, keeping it behind the owner's.
fn made_up(user: u32, id: &str) -> bool {
    made_up_record(user, id).is_some()
}

/// Where the phone keeps the key for the files that are readable before
/// anyone signs in, and what it says about how those files are encrypted.
const SHARED_KEY: &str = "/data/unencrypted/key";
const SHARED_NAME: &str = "/data/unencrypted/ref";
const FILE_MODE: &str = "/data/unencrypted/mode";

/// Where the phone keeps each user's own keys.
const USER_KEYS: &str = "/data/misc/vold/user_keys";

/// Let in the key for the files that belong to no one user. Until it is
/// in, most of what the data partition holds reads as scrambled names.
fn open_shared(service: &KeyMint) -> Result<[u8; crate::fscrypt::NAME_BYTES]> {
    let mode = std::fs::read_to_string(FILE_MODE).with_context(|| format!("read {FILE_MODE}"))?;
    let wrapped = crate::fscrypt::hardware_wrapped(mode.trim());
    let raw = hardware_key(service, Path::new(SHARED_KEY), wrapped)?;
    let name = crate::fscrypt::add_key(Path::new(MOUNT), &raw, wrapped)?;
    let recorded = crate::fscrypt::recorded_name(Path::new(SHARED_NAME))?;
    if name != recorded {
        anyhow::bail!("the key in {SHARED_KEY} is not the one {SHARED_NAME} names");
    }
    Ok(name)
}

/// Which users the phone keeps keys for, in order.
fn users() -> Result<Vec<u32>> {
    let dir = Path::new(USER_KEYS).join("de");
    let mut users = Vec::new();
    for entry in std::fs::read_dir(&dir).with_context(|| format!("read {}", dir.display()))? {
        let path = entry.with_context(|| format!("read {}", dir.display()))?.path();
        let Some(user) = path.file_name().and_then(|n| n.to_str()).and_then(|n| n.parse::<u32>().ok()) else { continue };
        users.push(user);
    }
    users.sort_unstable();
    Ok(users)
}

/// Let in the keys for the files of each user that are readable before
/// that user signs in, and give the users they belong to.
fn open_users(service: &KeyMint) -> Result<Vec<u32>> {
    let mode = std::fs::read_to_string(FILE_MODE).with_context(|| format!("read {FILE_MODE}"))?;
    let wrapped = crate::fscrypt::hardware_wrapped(mode.trim());
    let users = users()?;
    for user in &users {
        let dir = Path::new(USER_KEYS).join("de").join(user.to_string());
        let raw = hardware_key(service, &dir, wrapped)?;
        crate::fscrypt::add_key(Path::new(MOUNT), &raw, wrapped)?;
    }
    Ok(users)
}

/// Where a phone keeps what it needs to recover a user's own secret.
const PROTECTORS: &str = "/data/system_de";

/// Read what a user's own credential keeps their secret behind. A phone
/// may keep more than one blob for a user: Android keeps one for each
/// token some part of the phone was given to reach the secret with, and
/// HyperOS, once the owner changes one screen lock for another with a
/// fingerprint enrolled, keeps a second one for a while, so that the
/// credential before can still be used. Which of them the user's current
/// credential opens is the phone's own business, and it writes that down,
/// so this reads it rather than guess.
fn protector(user: u32) -> Result<crate::user::Protector> {
    let dir = blobs(user);
    let mut ids = Vec::new();
    for entry in std::fs::read_dir(&dir).with_context(|| format!("read {}", dir.display()))? {
        let path = entry.with_context(|| format!("read {}", dir.display()))?.path();
        if path.extension().is_some_and(|e| e == "spblob")
            && let Some(id) = path.file_stem().and_then(|s| s.to_str())
        {
            ids.push(id.to_string());
        }
    }
    let id = match crate::locksettings::current_protector(Path::new(crate::locksettings::DATABASE), user)? {
        Some(recorded) => {
            anyhow::ensure!(
                ids.contains(&recorded),
                "the phone keeps user {user}'s secret behind the blob {recorded}, which is not among the {} in {}",
                ids.len(),
                dir.display()
            );
            recorded
        }
        // Where the phone records none, only a blob that is alone is
        // beyond doubt the user's.
        None => match &ids[..] {
            [only] => only.clone(),
            _ => anyhow::bail!(
                "{} holds {} of the user's blobs, and the phone records none of them as the one the user's own credential opens",
                dir.display(),
                ids.len()
            ),
        },
    };
    // A user who has set a screen lock has what the phone recorded about
    // it beside the blob; a user who has set none has nothing there.
    let recorded = dir.join(format!("{id}.pwd"));
    let lock = match recorded.exists() {
        true => Some(crate::user::Lock::of(
            &std::fs::read(&recorded).with_context(|| format!("read {}", recorded.display()))?,
        )?),
        false => None,
    };
    // A phone with a weaver records the slot it keeps for the blob; any
    // other keeps the bytes the blob is bound to beside it.
    let slot = dir.join(format!("{id}.weaver"));
    let bound = match slot.exists() {
        true => Bound::Weaver(crate::user::weaver_slot(&std::fs::read(&slot).with_context(|| format!("read {}", slot.display()))?)?),
        false => Bound::Secdiscardable(
            std::fs::read(dir.join(format!("{id}.secdis"))).with_context(|| format!("read what the blob in {} is bound to", dir.display()))?,
        ),
    };
    Ok(crate::user::Protector {
        blob: std::fs::read(dir.join(format!("{id}.spblob"))).with_context(|| format!("read the blob in {}", dir.display()))?,
        bound,
        id,
        lock,
    })
}

/// Which of the secure world's slots a user's enrolments sit in. What the
/// user types is enrolled a hundred thousand above their own number,
/// keeping it apart from the enrolments made before phones kept
/// credentials this way; the secret behind it is enrolled under the
/// number itself.
const TYPED_SLOT: u32 = 100_000;

/// What the phone calls the enrolment of a user's own secret, among the
/// blobs it keeps for that user.
const BLOBS: &str = "spblob";
const SECRET_HANDLE: &str = "0000000000000000.handle";

/// Where a user's blobs are.
fn blobs(user: u32) -> PathBuf {
    Path::new(PROTECTORS).join(user.to_string()).join(BLOBS)
}

/// Where a phone keeps the credential it made up itself for a user whose
/// screen lock is the owner's. The file holds a nonce and then the
/// credential, encrypted under a key the owner's own secret guards.
const MADE_UP: &str = "/data/system/users";
const MADE_UP_FILE: &str = "gatekeeper.profile.key";

/// The name the key service keeps that key under, the user's number after
/// it.
const MADE_UP_KEY: &str = "profile_key_name_decrypt_";

/// HyperOS keeps the file beside the blob of the user's protector instead,
/// named after the protector with this ending, and puts the protector's
/// name after the user's number in the key's name too.
const MADE_UP_BESIDE_BLOB: &str = "profile_pwd";

/// The file holding the credential the phone made up for `user`, whose
/// protector is `id`, and the name of the key it is encrypted under: where
/// Android keeps them, or where HyperOS does. `None` where it made none up.
fn made_up_record(user: u32, id: &str) -> Option<(PathBuf, String)> {
    let android = Path::new(MADE_UP).join(user.to_string()).join(MADE_UP_FILE);
    if android.is_file() {
        return Some((android, format!("{MADE_UP_KEY}{user}")));
    }
    let hyperos = blobs(user).join(format!("{id}.{MADE_UP_BESIDE_BLOB}"));
    hyperos.is_file().then(|| (hyperos, format!("{MADE_UP_KEY}{user}.{id}")))
}

/// The credential a phone made up for `user`, whose protector is `id`,
/// where it made one up. A phone does this for the users it keeps beside
/// the owner's own, such as the one that holds a second copy of an app:
/// nobody ever types their credential, so the phone writes one down for
/// itself and keeps it behind the owner's. `owner` is the note the owner's
/// credential gave.
fn made_up_credential(service: &KeyMint, user: u32, id: &str, owner: Option<&Token>) -> Result<Option<Vec<u8>>> {
    let Some((file, alias)) = made_up_record(user, id) else { return Ok(None) };
    let stored = std::fs::read(&file).with_context(|| format!("read {}", file.display()))?;
    if stored.len() < NONCE_BYTES + TAG_BYTES {
        anyhow::bail!("{} is {} bytes, too few to hold a credential", file.display(), stored.len());
    }
    let (nonce, body) = stored.split_at(NONCE_BYTES);
    let held = crate::keystore2::key_blob(Path::new(crate::keystore2::DATABASE), &alias)?;
    let credential = service.gcm_decrypt(&held, &[], nonce, body, owner).with_context(|| {
        format!("open the credential the phone made up for user {user}, which is kept behind the owner's own")
    })?;
    Ok(Some(credential))
}

/// How long the nonce and the check are on everything the key service
/// encrypts.
const NONCE_BYTES: usize = 12;
const TAG_BYTES: usize = 16;

/// Let in the key for a user's own files, and give the note the secure
/// world wrote for the secret behind their credential, which is what the
/// keys the phone keeps for them are guarded by. `credential` is what the
/// user would type at their screen lock; a user who has set none needs
/// none, and a user the phone made one up for needs `owner`, the note the
/// owner's own secret gave. The owner's files open, their shared storage
/// shows at /sdcard.
fn open_user_files(service: &KeyMint, user: u32, credential: Option<&[u8]>, owner: Option<&Token>) -> Result<Note> {
    let protector = protector(user)?;
    let none = no_lock(protector.lock.as_ref());
    ensure!(!none || credential.is_none(), "user {user} has set no screen lock, and nothing typed opens their files");

    let held = crate::keystore2::key_blob(Path::new(crate::keystore2::DATABASE), &protector.key_alias())?;
    let content = crate::user::content(&protector.blob)?;
    if content.len() < NONCE_BYTES + TAG_BYTES {
        anyhow::bail!("the user's blob is too short to hold anything");
    }
    let (nonce, body) = content.split_at(NONCE_BYTES);

    // The ways the blob may be opened, tried in turn. A wrong guess costs
    // nothing: the key service refuses the note that goes with it, and the
    // next way is taken. A phone with no screen lock has more than one,
    // since which form of the stand-in credential it wrote is its own
    // business and it does not say.
    let tries = candidates(service, user, &protector, credential, owner, none)?;
    let ways = tries.len();
    let noted = tries.iter().filter(|(_, note)| note.is_some()).count();
    let mut last: Option<anyhow::Error> = None;
    for (secret, note) in tries {
        let inner = match service.gcm_decrypt(&held, &[], nonce, body, note.as_ref()) {
            Ok(inner) => inner,
            Err(why) => {
                last = Some(why);
                continue;
            }
        };
        let synthetic_password = match crate::user::open_inner(&secret, &inner) {
            Ok(password) => password,
            Err(why) => {
                last = Some(why);
                continue;
            }
        };
        return finish_user_files(service, user, &synthetic_password);
    }
    Err(last.unwrap_or_else(|| anyhow::anyhow!("the phone keeps no way of opening the user's blob"))).context(format!(
        "open what the secure world holds the user's blob closed with ({ways} ways, {noted} carrying the secure world's note)"
    ))
}

/// Whether the phone records no screen lock for a user: what it wrote
/// beside the blob, where it wrote anything, says there is none. A phone
/// with no screen lock still enrols a stand-in credential with the secure
/// world, and the key it keeps for the user's blob still asks what that
/// enrolment writes, so both read as the same here: nothing nobody typed.
fn no_lock(lock: Option<&crate::user::Lock>) -> bool {
    lock.is_none_or(|lock| lock.kind == crate::user::Lock::NONE)
}

/// The ways a user's blob may be opened, as the secret its software layer
/// is closed with and the note the key service is shown, in the order a
/// phone writes them.
///
/// A screen lock the user set has one form, already proved on the phone.
/// A user who set none has the stand-in credential the phone enrolled in
/// its place: written as it stands, stretched with the salt and the cost
/// the phone recorded beside the blob, or as an empty credential — all of
/// which the phone's own writers have done — and each at either of the
/// slots the secure world may hold it in. They lead to the same secret
/// where the phone agrees with itself, so each is tried rather than one
/// guessed. A key the secure world bound to no note at all is tried last:
/// one that asks for a note refuses a missing one, and one that asks for
/// none works.
fn candidates(
    service: &KeyMint,
    user: u32,
    protector: &crate::user::Protector,
    credential: Option<&[u8]>,
    owner: Option<&Token>,
    none: bool,
) -> Result<Vec<(Vec<u8>, Option<Token>)>> {
    // A record of a screen lock the user set, where there is one. A record
    // that names no lock is kept apart: what the phone enrolled in place
    // of a credential is stretched with the salt and cost it holds, so it
    // is read below rather than here.
    let recorded = protector.lock.as_ref().filter(|lock| lock.kind != crate::user::Lock::NONE);
    let mut stretches = Vec::new();
    match recorded {
        Some(lock) => {
            // A credential the phone wrote down for itself is the one its
            // keys were made for, whatever anyone types.
            let typed = match made_up_credential(service, user, &protector.id, owner)? {
                Some(made_up) => made_up,
                None => credential
                    .with_context(|| format!("user {user} has set a screen lock, and their files do not open without it"))?
                    .to_vec(),
            };
            stretches.push(lock.stretched(&typed).context("stretch the credential")?);
        }
        None => stretches.push(crate::user::stretched_without_credential()),
    }
    if none
        && let Some(lock) = protector.lock.as_ref()
    {
        for stand_in in [crate::user::NO_CREDENTIAL, &b""[..]] {
            if let Ok(other) = lock.stretched(stand_in)
                && !stretches.contains(&other)
            {
                stretches.push(other);
            }
        }
    }
    let first = stretches.first().context("a way of stretching what stands in for a credential")?.clone();

    Ok(match &protector.bound {
        // The weaver checks the credential itself, and gives back the value
        // the secret is bound to only for the right one. The key holding
        // the secret is then guarded by nothing else.
        Bound::Weaver(slot) => {
            let binder = Binder::open()?;
            let weaver = Weaver::open(&binder)?;
            let key = crate::user::weaver_key(&first, weaver.config()?.key_bytes)?;
            let value = weaver.read(*slot, &key)?;
            vec![(crate::user::weaver_protector_secret(&first, &value), None)]
        }
        Bound::Secdiscardable(secdiscardable) => {
            let mut out = Vec::new();
            if none {
                // The enrolment is there though the credential is not: the
                // note the secure world writes for it is what the key the
                // blob is kept behind asks to see before it will open.
                let Some(lock) = protector.lock.as_ref() else {
                    anyhow::bail!("user {user} is recorded as having no screen lock, with nothing recorded beside their blob");
                };
                for stretched in &stretches {
                    let secret = crate::user::protector_secret(stretched, secdiscardable);
                    let password = crate::user::gatekeeper_password(stretched);
                    for slot in [TYPED_SLOT + user, user] {
                        let note = (|| -> Result<Token> {
                            let (binder, hardware) = (Binder::open()?, Binder::hardware()?);
                            Gatekeeper::open(&binder, &hardware)?.verify(slot, &lock.enrolled, &password)
                        })();
                        if let Ok(note) = note {
                            out.push((secret.clone(), Some(note)));
                        }
                    }
                    out.push((secret, None));
                }
            } else if protector.lock.is_some() {
                // The key holding this user's secret is guarded by the
                // screen lock, so the secure world has to be shown the
                // credential itself before it will use that key. The note
                // it writes for a right answer is what the key service
                // then asks to see before it hands the key over.
                let lock = protector.lock.as_ref().expect("a lock the user has set");
                let (binder, hardware) = (Binder::open()?, Binder::hardware()?);
                let note = Gatekeeper::open(&binder, &hardware)?.verify(
                    TYPED_SLOT + user,
                    &lock.enrolled,
                    &crate::user::gatekeeper_password(&first),
                )?;
                out.push((crate::user::protector_secret(&first, secdiscardable), Some(note)));
            } else {
                // The phone kept no record of a screen lock beside the
                // blob at all; its key asks for no note.
                out.push((crate::user::protector_secret(&first, secdiscardable), None));
            }
            out
        }
    })
}

/// Let in the key for a user's own files once their synthetic password has
/// been recovered, and show the owner's shared storage at /sdcard. What is
/// given back is the note the secure world wrote for the secret behind
/// that credential, which is what the credentials the phone made up for
/// the users it keeps beside the owner are guarded by.
fn finish_user_files(service: &KeyMint, user: u32, synthetic_password: &[u8]) -> Result<Note> {
    let file_secret = crate::user::file_secret(synthetic_password);
    let mode = std::fs::read_to_string(FILE_MODE).with_context(|| format!("read {FILE_MODE}"))?;
    let wrapped = crate::fscrypt::hardware_wrapped(mode.trim());
    let dir = Path::new(USER_KEYS).join("ce").join(user.to_string()).join("current");
    let stored = StoredKey::load(&dir).with_context(|| format!("read the key in {}", dir.display()))?;
    // A phone may keep the key wrapped by its key service rather than by a
    // secret, writing the service's own blob beside it. That wrapping
    // takes no secret at all, so it is tried where the secret does not
    // open the key, the same way a user the phone keeps no blob for is
    // opened.
    let raw = match stored.unwrap(Unwrap::<KeyMint>::Secret(&file_secret)) {
        Ok(raw) => raw,
        Err(why) if stored.key_blob().is_some() => stored.unwrap(Unwrap::Hardware(service)).with_context(|| {
            format!("unwrap the key in {} with the key service, after the secret did not open it ({why:#})", dir.display())
        })?,
        Err(why) => return Err(why).with_context(|| format!("unwrap the key in {}", dir.display())),
    };
    let raw = match wrapped {
        true => service.ephemeral_storage_key(&raw).with_context(|| format!("make the key in {} usable now", dir.display()))?,
        false => raw,
    };
    crate::fscrypt::add_key(Path::new(MOUNT), &raw, wrapped)?;
    if user == OWNER {
        show_owner_storage()?;
    }
    secret_note(user, synthetic_password)
}

/// What the secure world wrote for a user's own secret, which is what the
/// credentials the phone made up for other users are kept behind. A user
/// whose secret the secure world knows nothing about has none, and so has
/// one whose secure world would write none; the user's own files are open
/// either way, and only the users kept behind this one stay closed.
#[derive(Debug, Default)]
struct Note {
    token: Option<Token>,
    /// Why the secure world wrote none, where it was asked and would not.
    refused: Option<String>,
}

/// Have the secure world check the user's own secret, so the keys the
/// phone keeps for that user can be used.
fn secret_note(user: u32, synthetic_password: &[u8]) -> Result<Note> {
    let handle = blobs(user).join(SECRET_HANDLE);
    if !handle.is_file() {
        return Ok(Note::default());
    }
    let enrolled = std::fs::read(&handle).with_context(|| format!("read {}", handle.display()))?;
    let (binder, hardware) = (Binder::open()?, Binder::hardware()?);
    let password = crate::user::secret_gatekeeper_password(synthetic_password);
    let asked = Gatekeeper::open(&binder, &hardware)
        .and_then(|gatekeeper| gatekeeper.verify(user, &enrolled, &password))
        .with_context(|| format!("have the secure world check the secret behind user {user}'s credential"));
    Ok(match asked {
        Ok(token) => Note { token: Some(token), refused: None },
        Err(e) => Note { token: None, refused: Some(format!("{e:#}")) },
    })
}
