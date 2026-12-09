//! Standard C2SP p256tag recipients and RFC 9180 base-mode HPKE.
use super::*;
use sha2::Digest as _;

/// Native age stanza type (requires age 1.3+ for plugin-free encryption).
pub const STANZA_TAG: &str = "p256tag";
/// Native tag revision emitted by age 1.4.0 and rage 0.13.0.
pub const STANZA_TAG_V2: &str = "p256tagv2";

/// Stanza name selects both the tag derivation and the HPKE domain.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Version {
    /// Original, frozen p256tag format.
    V1,
    /// Full recipient hash, with a distinct HPKE domain.
    V2,
}

impl Version {
    /// Recognize only the supported P-256 tagged formats.
    #[must_use]
    pub fn from_tag(name: &str) -> Option<Self> {
        match name {
            STANZA_TAG => Some(Self::V1),
            STANZA_TAG_V2 => Some(Self::V2),
            _ => None,
        }
    }

    fn info(self) -> &'static [u8] {
        match self {
            Self::V1 => b"age-encryption.org/p256tag",
            Self::V2 => b"age-encryption.org/p256tagv2",
        }
    }
}

const HRP: &str = "age1tag";
const KEM: &[u8] = b"KEM\x00\x10";
const SUITE: &[u8] = b"HPKE\x00\x10\x00\x01\x00\x03";

/// Encode the same phone public key as a native tagged recipient.
/// # Errors
/// Returns an error if encoding fails.
pub fn recipient(recipient: &Recipient) -> Result<String, Error> {
    bech32::encode(
        HRP,
        recipient.public_key_bytes().to_base32(),
        Variant::Bech32,
    )
    .map_err(|_| Error::RecipientEncoding)
}

/// Strictly decode a canonical native tagged recipient.
/// # Errors
/// Rejects noncanonical encodings, incorrect HRPs and invalid public keys.
pub fn parse_recipient(text: &str) -> Result<Recipient, Error> {
    let (hrp, data, variant) = bech32::decode(text).map_err(|_| Error::NonCanonicalRecipient)?;
    if hrp != HRP || variant != Variant::Bech32 {
        return Err(Error::WrongRecipientHrp);
    }
    let bytes = Vec::<u8>::from_base32(&data).map_err(|_| Error::NonCanonicalRecipient)?;
    let key = Recipient::from_public_key_bytes(&bytes)?;
    if recipient(&key)? != text {
        return Err(Error::NonCanonicalRecipient);
    }
    Ok(key)
}

pub(super) fn parse(stanza: &TaggedStanza) -> Result<(Version, PublicKey), Error> {
    let version = Version::from_tag(&stanza.tag).ok_or(Error::UnknownStanzaType)?;
    let [tag, enc] = stanza.args.as_slice() else {
        return Err(Error::InvalidStanzaArguments);
    };
    decode_base64_exact(tag, 4)?;
    let enc = decode_base64_exact(enc, 65)?;
    if stanza.body.len() != 32 {
        return Err(Error::InvalidBodyLength);
    }
    if enc[0] != 4 {
        return Err(Error::InvalidPublicKey);
    }
    let key = PublicKey::from_sec1_bytes(&enc).map_err(|_| Error::InvalidPublicKey)?;
    if key.to_encoded_point(false).as_bytes() != enc {
        return Err(Error::InvalidPublicKey);
    }
    Ok((version, key))
}

fn selection(version: Version, recipient: &Recipient, enc: &[u8]) -> [u8; 4] {
    let hash = Sha256::digest(recipient.public_key_bytes());
    let digest = match version {
        Version::V1 => &hash[..4],
        Version::V2 => &hash[..],
    };
    let (prk, _) = Hkdf::<Sha256>::extract(Some(version.info()), &[enc, digest].concat());
    prk[..4].try_into().expect("four bytes")
}

/// Public prefilter only; HPKE authentication is still required.
/// # Errors
/// Rejects malformed supported stanzas.
pub fn matches(recipient: &Recipient, stanza: &TaggedStanza) -> Result<bool, Error> {
    let (version, key) = parse(stanza)?;
    let enc = key.to_encoded_point(false);
    Ok(STANDARD_NO_PAD.encode(selection(version, recipient, enc.as_bytes())) == stanza.args[0])
}

fn extract(suite: &[u8], salt: &[u8], label: &[u8], ikm: &[u8]) -> Zeroizing<Vec<u8>> {
    let input = Zeroizing::new([b"HPKE-v1", suite, label, ikm].concat());
    let (mut prk, _) = Hkdf::<Sha256>::extract(Some(salt), &input);
    let result = Zeroizing::new(prk.to_vec());
    prk.zeroize();
    result
}

fn expand(
    suite: &[u8],
    prk: &[u8],
    label: &[u8],
    info: &[u8],
    len: u16,
) -> Result<Zeroizing<Vec<u8>>, Error> {
    let input = [len.to_be_bytes().as_slice(), b"HPKE-v1", suite, label, info].concat();
    let mut output = Zeroizing::new(vec![0; usize::from(len)]);
    Hkdf::<Sha256>::from_prk(prk)
        .map_err(|_| Error::KeyDerivation)?
        .expand(&input, &mut output)
        .map_err(|_| Error::KeyDerivation)?;
    Ok(output)
}

type KeyAndNonce = (Zeroizing<Vec<u8>>, Zeroizing<Vec<u8>>);

fn schedule(
    version: Version,
    dh: &[u8],
    enc: &[u8],
    recipient: &Recipient,
) -> Result<KeyAndNonce, Error> {
    let eae = extract(KEM, &[], b"eae_prk", dh);
    let context = [enc, recipient.0.to_encoded_point(false).as_bytes()].concat();
    let shared = expand(KEM, &eae, b"shared_secret", &context, 32)?;
    let psk = extract(SUITE, &[], b"psk_id_hash", &[]);
    let info = extract(SUITE, &[], b"info_hash", version.info());
    let context = [&[0], psk.as_slice(), info.as_slice()].concat();
    let secret = extract(SUITE, &shared, b"secret", &[]);
    Ok((
        expand(SUITE, &secret, b"key", &context, 32)?,
        expand(SUITE, &secret, b"base_nonce", &context, 12)?,
    ))
}

/// Software-key reference open for deterministic tests; mobile production uses native hardware.
/// # Errors
/// Rejects malformed stanzas, wrong recipients and authentication failures.
pub fn unwrap(
    identity: &SecretKey,
    stanza: &TaggedStanza,
) -> Result<Zeroizing<[u8; FILE_KEY_BYTES]>, Error> {
    let (version, enc) = parse(stanza)?;
    let recipient = Recipient(identity.public_key());
    let enc_bytes = enc.to_encoded_point(false);
    if STANDARD_NO_PAD.encode(selection(version, &recipient, enc_bytes.as_bytes()))
        != stanza.args[0]
    {
        return Err(Error::Authentication);
    }
    let dh = diffie_hellman(identity.to_nonzero_scalar(), enc.as_affine());
    let (key, nonce) = schedule(
        version,
        dh.raw_secret_bytes(),
        enc_bytes.as_bytes(),
        &recipient,
    )?;
    let plaintext = Zeroizing::new(
        ChaCha20Poly1305::new_from_slice(&key)
            .map_err(|_| Error::KeyDerivation)?
            .decrypt(Nonce::from_slice(&nonce), stanza.body.as_slice())
            .map_err(|_| Error::Authentication)?,
    );
    let mut output = Zeroizing::new([0; FILE_KEY_BYTES]);
    if plaintext.len() != FILE_KEY_BYTES {
        return Err(Error::Authentication);
    }
    output.copy_from_slice(&plaintext);
    Ok(output)
}

/// Deterministic public-vector helper. Never reuse the supplied ephemeral scalar for real data.
/// # Errors
/// Returns an error on key derivation or encryption failure.
pub fn wrap_with_ephemeral(
    recipient: &Recipient,
    file_key: &[u8; FILE_KEY_BYTES],
    ephemeral: &SecretKey,
) -> Result<TaggedStanza, Error> {
    wrap_version_with_ephemeral(Version::V1, recipient, file_key, ephemeral)
}

/// Deterministic public-vector helper for an explicit tagged format.
/// # Errors
/// Returns an error on key derivation or encryption failure.
pub fn wrap_version_with_ephemeral(
    version: Version,
    recipient: &Recipient,
    file_key: &[u8; FILE_KEY_BYTES],
    ephemeral: &SecretKey,
) -> Result<TaggedStanza, Error> {
    let enc = ephemeral.public_key().to_encoded_point(false);
    let dh = diffie_hellman(ephemeral.to_nonzero_scalar(), recipient.0.as_affine());
    let (key, nonce) = schedule(version, dh.raw_secret_bytes(), enc.as_bytes(), recipient)?;
    let body = ChaCha20Poly1305::new_from_slice(&key)
        .map_err(|_| Error::KeyDerivation)?
        .encrypt(Nonce::from_slice(&nonce), file_key.as_slice())
        .map_err(|_| Error::Authentication)?;
    Ok(TaggedStanza {
        tag: match version {
            Version::V1 => STANZA_TAG,
            Version::V2 => STANZA_TAG_V2,
        }
        .into(),
        args: vec![
            STANDARD_NO_PAD.encode(selection(version, recipient, enc.as_bytes())),
            STANDARD_NO_PAD.encode(enc.as_bytes()),
        ],
        body,
    })
}
