//! Encrypts a key with a secret that only the system has, for the user who's signed in. So a file with it is worthless
//! on another computer, in a backup, or for another user. It doesn't help against a program that already runs as you.

/// `None` where the system can't do it yet.
pub fn lock(text: &str) -> Option<String> {
    Some(system::lock(text.as_bytes())?.iter().map(|b| format!("{b:02x}")).collect())
}

/// `None` if it was locked on another computer or by another user.
pub fn unlock(locked: &str) -> Option<String> {
    let digits =
        locked.as_bytes().chunks(2).map(|two| u8::from_str_radix(str::from_utf8(two).ok()?, 16).ok());
    String::from_utf8(system::unlock(&digits.collect::<Option<Vec<_>>>()?)?).ok()
}

/// The secret of the system has our name, and we had another one before. For `moved.rs` in the program.
pub fn move_secret(before: &str) {
    system::move_secret(before);
}

#[cfg(windows)]
mod system {
    use windows::{
        Win32::{
            Foundation::{HLOCAL, LocalFree},
            Security::Cryptography::{
                CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
            },
        },
        core::w,
    };

    pub fn lock(plain: &[u8]) -> Option<Vec<u8>> {
        let (from, mut to) = (blob(plain), CRYPT_INTEGER_BLOB::default());
        // Safety: `from` points to `plain`, which lives until the end of the call and is only read.
        unsafe {
            CryptProtectData(&from, w!("Clankemon"), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to)
                .ok()?;
        }
        Some(take(to))
    }

    pub fn unlock(locked: &[u8]) -> Option<Vec<u8>> {
        let (from, mut to) = (blob(locked), CRYPT_INTEGER_BLOB::default());
        // Safety: the same as above.
        unsafe {
            CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to).ok()?
        };
        Some(take(to))
    }

    /// Windows finds it without a name.
    pub fn move_secret(_: &str) {}

    fn blob(bytes: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB { cbData: bytes.len() as u32, pbData: bytes.as_ptr().cast_mut() }
    }

    /// Copies what Windows gave us, and gives it back.
    fn take(from: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        if from.pbData.is_null() {
            return Vec::new();
        }
        // Safety: Windows filled `from` with this many bytes, and nobody else has them.
        unsafe {
            let bytes = std::slice::from_raw_parts(from.pbData, from.cbData as usize).to_vec();
            LocalFree(Some(HLOCAL(from.pbData.cast())));
            bytes
        }
    }
}

/// macOS doesn't encrypt anything for us, but it keeps secrets: in the Keychain. So we have one secret there, and encrypt
/// with it. Your Mac may ask you if we can have it, for example after an update: without a signature, each version is
/// another program for it.
#[cfg(target_os = "macos")]
mod system {
    use std::sync::Mutex;

    use security_framework::passwords::{get_generic_password, set_generic_password};

    use super::cipher::{self, Secret};

    const NAME: &str = "Clankemon";
    /// `errSecItemNotFound`
    const NOT_THERE: i32 = -25300;

    /// It's only asked for once. `Some(None)` means that you said no.
    static KNOWN: Mutex<Option<Option<Secret>>> = Mutex::new(None);

    pub fn lock(plain: &[u8]) -> Option<Vec<u8>> {
        cipher::lock(&secret(true)?, plain)
    }

    pub fn unlock(locked: &[u8]) -> Option<Vec<u8>> {
        cipher::unlock(&secret(false)?, locked)
    }

    /// The old one stays. It's of no use without your file.
    pub fn move_secret(before: &str) {
        if !cfg!(test)
            && read(NAME) == Ok(None)
            && let Ok(Some(secret)) = read(before)
        {
            _ = set_generic_password(NAME, NAME, &secret);
        }
    }

    fn secret(makes_one: bool) -> Option<Secret> {
        // Tests must not touch the real one, and never ask you for a password.
        if cfg!(test) {
            return Some([7; 32]);
        }
        let mut known = KNOWN.lock().ok()?;
        if let Some(known) = *known {
            return known;
        }
        let found = match read(NAME) {
            Ok(None) if makes_one => make(NAME),
            // The next one who asks may want to make it.
            Ok(None) => return None,
            Ok(secret) => secret,
            Err(()) => None,
        };
        *known = Some(found);
        found
    }

    /// An error means that we aren't allowed to see it.
    fn read(name: &str) -> Result<Option<Secret>, ()> {
        match get_generic_password(name, name) {
            Ok(secret) => secret.try_into().map(Some).map_err(|_| ()),
            Err(error) if error.code() == NOT_THERE => Ok(None),
            Err(_) => Err(()),
        }
    }

    fn make(name: &str) -> Option<Secret> {
        let secret = cipher::random()?;
        set_generic_password(name, name, &secret).ok()?;
        Some(secret)
    }

    #[cfg(test)]
    mod tests {
        use security_framework::passwords::delete_generic_password;

        use super::*;

        #[test]
        fn the_keychain_keeps_our_secret() {
            let name = format!("Clankemon test {}", std::process::id());
            assert_eq!(read(&name), Ok(None));
            let secret = make(&name).unwrap();
            let again = read(&name);
            delete_generic_password(&name, &name).unwrap();
            assert_eq!(again, Ok(Some(secret)));
            assert_eq!(read(&name), Ok(None));
        }
    }
}

/// XChaCha20-Poly1305. What comes out begins with 24 random bytes, and it notices if somebody changed it.
#[cfg(any(target_os = "macos", target_os = "linux", test))]
mod cipher {
    use chacha20poly1305::{KeyInit as _, XChaCha20Poly1305, aead::Aead as _};

    pub type Secret = [u8; 32];
    const START: usize = 24;

    pub fn random<const N: usize>() -> Option<[u8; N]> {
        let mut bytes = [0; N];
        getrandom::fill(&mut bytes).ok()?;
        Some(bytes)
    }

    pub fn lock(secret: &Secret, plain: &[u8]) -> Option<Vec<u8>> {
        let start = random::<START>()?;
        let locked = XChaCha20Poly1305::new(secret.into()).encrypt(&start.into(), plain).ok()?;
        Some([start.as_slice(), &locked].concat())
    }

    pub fn unlock(secret: &Secret, locked: &[u8]) -> Option<Vec<u8>> {
        let (start, locked) = locked.split_first_chunk::<START>()?;
        XChaCha20Poly1305::new(secret.into()).decrypt(&(*start).into(), locked).ok()
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn only_the_same_secret_opens_it() {
            let secret: Secret = random().unwrap();
            let locked = lock(&secret, b"sk-or-v1-secret").unwrap();
            assert_eq!(unlock(&secret, &locked).as_deref(), Some(b"sk-or-v1-secret".as_slice()));
            assert_ne!(lock(&secret, b"sk-or-v1-secret").unwrap(), locked, "never the same twice");
            assert_eq!(unlock(&random().unwrap(), &locked), None);
            let mut changed = locked.clone();
            *changed.last_mut().unwrap() ^= 1;
            assert_eq!(unlock(&secret, &changed), None);
            assert_eq!(unlock(&secret, &locked[..10]), None);
        }
    }
}

/// Linux desktops keep secrets in a keyring: GNOME Keyring, KWallet and others all answer to the same questions, the
/// Secret Service. As on a Mac, we have one secret there, and encrypt with it. Without a keyring, or if you don't unlock
/// it, nothing is encrypted.
#[cfg(target_os = "linux")]
mod system {
    use std::sync::Mutex;

    use oo7::dbus::{Error, Service};

    use super::cipher::{self, Secret};

    const NAME: &str = "Clankemon";
    /// What the keyring finds it by.
    const KIND: (&str, &str) = ("application", "clankemon");

    /// It's only asked for once. `Some(None)` means that there's no keyring, or that you said no.
    static KNOWN: Mutex<Option<Option<Secret>>> = Mutex::new(None);

    pub fn lock(plain: &[u8]) -> Option<Vec<u8>> {
        cipher::lock(&secret(true)?, plain)
    }

    pub fn unlock(locked: &[u8]) -> Option<Vec<u8>> {
        cipher::unlock(&secret(false)?, locked)
    }

    /// The old one stays. It's of no use without your file.
    pub fn move_secret(before: &str) {
        let kind = (KIND.0, &*before.to_lowercase());
        let moves = async {
            if read(KIND).await?.is_none()
                && let Some(secret) = read(kind).await?
            {
                save(NAME, KIND, &secret).await?;
            }
            Ok::<_, Error>(())
        };
        if !cfg!(test) {
            _ = async_io::block_on(moves);
        }
    }

    fn secret(makes_one: bool) -> Option<Secret> {
        // Tests must not touch the real one, and never ask you for a password.
        if cfg!(test) {
            return Some([7; 32]);
        }
        let mut known = KNOWN.lock().ok()?;
        if let Some(known) = *known {
            return known;
        }
        let found = match async_io::block_on(read(KIND)) {
            Ok(None) if makes_one => async_io::block_on(make(NAME, KIND)).ok(),
            // The next one who asks may want to make it.
            Ok(None) => return None,
            Ok(secret) => secret,
            Err(_) => None,
        };
        *known = Some(found);
        found
    }

    /// An error means that no keyring answers, or that you didn't unlock it.
    async fn read(kind: (&str, &str)) -> Result<Option<Secret>, Error> {
        let keyring = Service::new().await?.default_collection().await?;
        let Some(item) = keyring.search_items(&[kind]).await?.into_iter().next() else { return Ok(None) };
        // The keyring asks for your password here, if it has to.
        item.unlock(None).await?;
        Ok(item.secret().await?.as_bytes().try_into().ok())
    }

    async fn make(name: &str, kind: (&str, &str)) -> Result<Secret, Error> {
        let secret: Secret = cipher::random().ok_or(Error::NotFound(name.into()))?;
        save(name, kind, &secret).await?;
        Ok(secret)
    }

    async fn save(name: &str, kind: (&str, &str), secret: &Secret) -> Result<(), Error> {
        let keyring = Service::new().await?.default_collection().await?;
        keyring.unlock(None).await?;
        keyring.create_item(name, &[kind], secret.as_slice(), true, None).await?;
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use std::time::{Duration, Instant};

        use super::*;

        /// With a keyring or without one: it never makes you wait, and looking for a secret never asks you anything.
        #[test]
        fn looking_for_a_secret_is_quick() {
            let start = Instant::now();
            let found = async_io::block_on(read(("application", "clankemon-test-nobody-has-this")));
            assert!(start.elapsed() < Duration::from_secs(5), "{:?}", start.elapsed());
            assert!(matches!(found, Ok(None) | Err(_)), "nobody has made it");
        }
    }
}

/// Other systems don't encrypt it. The key is in a file that only you can read.
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
mod system {
    pub fn lock(_: &[u8]) -> Option<Vec<u8>> {
        None
    }

    pub fn move_secret(_: &str) {}

    pub fn unlock(_: &[u8]) -> Option<Vec<u8>> {
        None
    }
}
