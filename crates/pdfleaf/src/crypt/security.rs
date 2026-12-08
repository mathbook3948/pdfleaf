use super::aes::Aes;
use super::aes::cbc_decrypt;
use super::aes::cbc_encrypt;
use super::aes::decrypt_with_leading_iv;
use super::md5::md5;
use super::rc4::rc4;
use super::sha2::sha256;
use super::sha2::sha384;
use super::sha2::sha512;
use crate::error::Error;
use crate::error::ErrorKind;
use crate::error::Result;
use crate::syntax::object::Dictionary;
use crate::syntax::object::Object;

const PADDING: [u8; 32] = [
    0x28, 0xbf, 0x4e, 0x5e, 0x4e, 0x75, 0x8a, 0x41, 0x64, 0x00, 0x4e, 0x56, 0xff, 0xfa, 0x01, 0x08,
    0x2e, 0x2e, 0x00, 0xb6, 0xd0, 0x68, 0x3e, 0x80, 0x2f, 0x0c, 0xa9, 0xfe, 0x64, 0x53, 0x69, 0x7a,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Method {
    Identity,
    Rc4,
    AesV2,
    AesV3,
}

const MAX_NAMED_FILTERS: usize = 64;

/// The keys and crypt filters of a file protected by the Standard security handler.
///
/// It is opened with the empty user password or, failing that, the empty owner password, and decrypts strings and streams by object.
#[derive(Clone, Debug)]
pub(crate) struct Security {
    key: Vec<u8>,
    strings: Method,
    streams: Method,
    named: Vec<(Vec<u8>, Method)>,
    encrypt_metadata: bool,
}

fn needs_password(detail: &str) -> Error {
    Error::new(
        ErrorKind::Encrypted,
        format!("the file needs a password to open: {detail}"),
    )
}

fn unsupported_encryption(detail: impl Into<String>) -> Error {
    Error::new(ErrorKind::Encrypted, detail)
}

fn string_of<'a>(encrypt: &'a Dictionary, key: &str, least: usize) -> Result<&'a [u8]> {
    match encrypt.get(key).and_then(Object::as_string) {
        Some(value) if value.len() >= least => Ok(&value[..least]),
        _ => Err(unsupported_encryption(format!(
            "the Encrypt dictionary has no usable /{key} string"
        ))),
    }
}

fn integer_of(encrypt: &Dictionary, key: &str) -> Option<i64> {
    encrypt.get(key).and_then(Object::as_integer)
}

fn crypt_filter_method(encrypt: &Dictionary, selector: &str) -> Result<Method> {
    let Some(name) = encrypt.get(selector).and_then(Object::as_name) else {
        return Ok(Method::Identity);
    };
    let filter = encrypt
        .get("CF")
        .and_then(Object::as_dictionary)
        .and_then(|filters| filters.iter().find(|(known, _)| *known == name))
        .and_then(|(_, filter)| filter.as_dictionary());
    filter_method(name.as_bytes(), filter)
}

fn filter_method(name: &[u8], filter: Option<&Dictionary>) -> Result<Method> {
    if name == b"Identity" {
        return Ok(Method::Identity);
    }
    let wanted = String::from_utf8_lossy(name).into_owned();
    let filter = filter
        .ok_or_else(|| unsupported_encryption(format!("crypt filter {wanted} is not defined")))?;
    let method = filter
        .get("CFM")
        .and_then(Object::as_name)
        .map(|method| method.as_bytes());
    match method {
        Some(b"None") => Ok(Method::Identity),
        Some(b"V2") => Ok(Method::Rc4),
        Some(b"AESV2") => Ok(Method::AesV2),
        Some(b"AESV3") => Ok(Method::AesV3),
        _ => Err(unsupported_encryption(format!(
            "crypt filter {wanted} uses an unknown method"
        ))),
    }
}

fn named_filters(encrypt: &Dictionary) -> Vec<(Vec<u8>, Method)> {
    let Some(filters) = encrypt.get("CF").and_then(Object::as_dictionary) else {
        return Vec::new();
    };
    filters
        .iter()
        .take(MAX_NAMED_FILTERS)
        .filter_map(|(name, filter)| {
            let method = filter_method(name.as_bytes(), filter.as_dictionary()).ok()?;
            Some((name.as_bytes().to_vec(), method))
        })
        .collect()
}

fn key_length(version: i64, revision: i64, encrypt: &Dictionary) -> Result<usize> {
    if version == 1 || revision == 2 {
        return Ok(5);
    }
    if version == 4 {
        return Ok(16);
    }
    let bits = integer_of(encrypt, "Length").unwrap_or(40);
    if !(40..=128).contains(&bits) || bits % 8 != 0 {
        return Err(unsupported_encryption(format!(
            "an encryption key of {bits} bits is not supported"
        )));
    }
    Ok(bits as usize / 8)
}

fn hash_r6(password: &[u8], salt: &[u8], user_data: &[u8]) -> Option<[u8; 32]> {
    let mut seed = password.to_vec();
    seed.extend_from_slice(salt);
    seed.extend_from_slice(user_data);
    let mut current: Vec<u8> = sha256(&seed).to_vec();
    let mut round = 0usize;
    loop {
        let unit = [password, &current, user_data].concat();
        let repeated = unit.repeat(64);
        let aes = Aes::new(current.get(..16)?)?;
        let iv: [u8; 16] = current.get(16..32)?.try_into().ok()?;
        let encrypted = cbc_encrypt(&aes, &iv, &repeated);
        let remainder = encrypted
            .iter()
            .take(16)
            .map(|&byte| usize::from(byte))
            .sum::<usize>()
            % 3;
        current = match remainder {
            0 => sha256(&encrypted).to_vec(),
            1 => sha384(&encrypted).to_vec(),
            _ => sha512(&encrypted).to_vec(),
        };
        round += 1;
        let last = usize::from(*encrypted.last()?);
        if round >= 64 && last <= round - 32 {
            break;
        }
    }
    current.get(..32)?.try_into().ok()
}

fn hash_v5(revision: i64, salt: &[u8], user_data: &[u8]) -> Option<[u8; 32]> {
    if revision == 5 {
        let mut seed = salt.to_vec();
        seed.extend_from_slice(user_data);
        Some(sha256(&seed))
    } else {
        hash_r6(b"", salt, user_data)
    }
}

fn user_passwords_from_empty_owner(owner: &[u8], revision: i64, length: usize) -> Vec<Vec<u8>> {
    let mut digest = md5(&PADDING);
    let mut shortened = digest;
    if revision >= 3 {
        for _ in 0..50 {
            digest = md5(&digest);
            shortened = md5(&shortened[..length]);
        }
    }
    let mut keys = vec![digest[..length].to_vec()];
    if shortened[..length] != digest[..length] {
        keys.push(shortened[..length].to_vec());
    }
    keys.iter()
        .map(|key| {
            if revision == 2 {
                return rc4(key, owner);
            }
            let mut password = owner.to_vec();
            for round in (0..20u8).rev() {
                let round_key: Vec<u8> = key.iter().map(|byte| byte ^ round).collect();
                password = rc4(&round_key, &password);
            }
            password
        })
        .collect()
}

impl Security {
    /// Opens the Standard security handler described by an already resolved `encrypt`
    /// dictionary with the empty user password or the empty owner password.
    ///
    /// `first_id` is the first string of the trailer `/ID`, empty when there is none.
    /// A file that the empty password does not open, or that uses a handler, version, or
    /// revision this reader does not know, fails with [`ErrorKind::Encrypted`].
    pub(crate) fn open(encrypt: &Dictionary, first_id: &[u8]) -> Result<Self> {
        let is_standard = encrypt
            .get("Filter")
            .and_then(Object::as_name)
            .is_some_and(|name| name.is("Standard"));
        if !is_standard {
            return Err(unsupported_encryption(
                "the file uses a security handler other than Standard",
            ));
        }
        let version = integer_of(encrypt, "V").unwrap_or(0);
        let revision = integer_of(encrypt, "R").unwrap_or(0);
        let encrypt_metadata =
            !matches!(encrypt.get("EncryptMetadata"), Some(Object::Boolean(false)));
        let (strings, streams) = match version {
            1 | 2 => (Method::Rc4, Method::Rc4),
            4 | 5 => (
                crypt_filter_method(encrypt, "StrF")?,
                crypt_filter_method(encrypt, "StmF")?,
            ),
            other => {
                return Err(unsupported_encryption(format!(
                    "encryption version {other} is not supported"
                )));
            }
        };
        let key = match (version, revision) {
            (1 | 2, 2 | 3) | (4, 4) => {
                Self::legacy_key(encrypt, version, revision, first_id, encrypt_metadata)?
            }
            (5, 5 | 6) => Self::modern_key(encrypt, revision)?,
            _ => {
                return Err(unsupported_encryption(format!(
                    "encryption revision {revision} with version {version} is not supported"
                )));
            }
        };
        let named = named_filters(encrypt);
        let methods = || {
            [strings, streams]
                .into_iter()
                .chain(named.iter().map(|(_, method)| *method))
        };
        if methods().any(|method| method == Method::AesV2) && key.len() != 16 {
            return Err(unsupported_encryption(
                "AES-128 crypt filters need a 128-bit key",
            ));
        }
        if methods().any(|method| method == Method::AesV3) && key.len() != 32 {
            return Err(unsupported_encryption(
                "AES-256 crypt filters need a 256-bit key",
            ));
        }
        Ok(Self {
            key,
            strings,
            streams,
            named,
            encrypt_metadata,
        })
    }

    fn legacy_key(
        encrypt: &Dictionary,
        version: i64,
        revision: i64,
        first_id: &[u8],
        encrypt_metadata: bool,
    ) -> Result<Vec<u8>> {
        let owner = string_of(encrypt, "O", 32)?;
        let user = string_of(encrypt, "U", if revision == 2 { 32 } else { 16 })?;
        let permissions = integer_of(encrypt, "P")
            .ok_or_else(|| unsupported_encryption("the Encrypt dictionary has no /P value"))?;
        let length = key_length(version, revision, encrypt)?;
        let try_user_password = |password: &[u8]| {
            let mut input = password.to_vec();
            input.extend_from_slice(owner);
            input.extend_from_slice(&(permissions as u32).to_le_bytes());
            input.extend_from_slice(first_id);
            if revision >= 4 && !encrypt_metadata {
                input.extend_from_slice(&[0xff; 4]);
            }
            let mut digest = md5(&input);
            if revision >= 3 {
                for _ in 0..50 {
                    digest = md5(&digest[..length]);
                }
            }
            let key = digest[..length].to_vec();
            let matches = if revision == 2 {
                rc4(&key, &PADDING) == user
            } else {
                let mut seed = PADDING.to_vec();
                seed.extend_from_slice(first_id);
                let mut proof = rc4(&key, &md5(&seed));
                for round in 1..=19u8 {
                    let round_key: Vec<u8> = key.iter().map(|byte| byte ^ round).collect();
                    proof = rc4(&round_key, &proof);
                }
                proof[..] == user[..16]
            };
            matches.then_some(key)
        };
        try_user_password(&PADDING)
            .or_else(|| {
                user_passwords_from_empty_owner(owner, revision, length)
                    .iter()
                    .find_map(|password| try_user_password(password))
            })
            .ok_or_else(|| needs_password("the empty password does not open it"))
    }

    fn modern_key(encrypt: &Dictionary, revision: i64) -> Result<Vec<u8>> {
        let user = string_of(encrypt, "U", 48)?;
        let failure = || unsupported_encryption("the AES-256 password hash could not be computed");
        let validation = hash_v5(revision, &user[32..40], b"").ok_or_else(failure)?;
        let (salt, wrapped, user_data): (&[u8], &[u8], &[u8]) = if validation[..] == user[..32] {
            (&user[40..48], string_of(encrypt, "UE", 32)?, b"")
        } else {
            let owner = string_of(encrypt, "O", 48)?;
            let owner_validation = hash_v5(revision, &owner[32..40], user).ok_or_else(failure)?;
            if owner_validation[..] != owner[..32] {
                return Err(needs_password("the empty password does not open it"));
            }
            (&owner[40..48], string_of(encrypt, "OE", 32)?, user)
        };
        let intermediate = hash_v5(revision, salt, user_data).ok_or_else(failure)?;
        let aes = Aes::new(&intermediate).ok_or_else(failure)?;
        Ok(cbc_decrypt(&aes, &[0; 16], wrapped))
    }

    fn object_key(&self, number: u32, generation: u16, aes: bool) -> Vec<u8> {
        let mut input = self.key.clone();
        input.extend_from_slice(&number.to_le_bytes()[..3]);
        input.extend_from_slice(&generation.to_le_bytes());
        if aes {
            input.extend_from_slice(b"sAlT");
        }
        let length = (self.key.len() + 5).min(16);
        md5(&input)[..length].to_vec()
    }

    fn decrypt(&self, method: Method, number: u32, generation: u16, data: &[u8]) -> Vec<u8> {
        match method {
            Method::Identity => data.to_vec(),
            Method::Rc4 => rc4(&self.object_key(number, generation, false), data),
            Method::AesV2 => Aes::new(&self.object_key(number, generation, true))
                .map(|aes| decrypt_with_leading_iv(&aes, data))
                .unwrap_or_default(),
            Method::AesV3 => Aes::new(&self.key)
                .map(|aes| decrypt_with_leading_iv(&aes, data))
                .unwrap_or_default(),
        }
    }

    /// Decrypts a string of the indirect object `number` `generation` with the string crypt filter.
    pub(crate) fn decrypt_string(&self, number: u32, generation: u16, data: &[u8]) -> Vec<u8> {
        self.decrypt(self.strings, number, generation, data)
    }

    /// Decrypts the data of a stream of the indirect object `number` `generation` with the
    /// stream crypt filter.
    ///
    /// A stream that names its own crypt filter in `/Filter` passes that filter's name as
    /// `named`, and an unknown name or `Identity` leaves the data as it is.
    pub(crate) fn decrypt_stream(
        &self,
        number: u32,
        generation: u16,
        data: &[u8],
        named: Option<&[u8]>,
    ) -> Vec<u8> {
        let method = match named {
            None => self.streams,
            Some(name) => self
                .named
                .iter()
                .find(|(known, _)| known == name)
                .map_or(Method::Identity, |(_, method)| *method),
        };
        self.decrypt(method, number, generation, data)
    }

    /// Whether the document metadata stream is encrypted like every other stream.
    pub(crate) fn encrypts_metadata(&self) -> bool {
        self.encrypt_metadata
    }
}

#[cfg(test)]
#[path = "security.test.rs"]
mod tests;
