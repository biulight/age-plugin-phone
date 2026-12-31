//! Single-chunk synthetic age files from the external client tests only.
use age_plugin_phone_core::recipient::TaggedStanza;
use base64::{Engine as _, engine::general_purpose::STANDARD_NO_PAD as B64};

fn header_bounds(ciphertext: &[u8]) -> (usize, usize) {
    let mac_start = ciphertext.windows(4).position(|w| w == b"--- ").unwrap();
    let header_end = mac_start
        + ciphertext[mac_start..]
            .iter()
            .position(|b| *b == b'\n')
            .unwrap()
        + 1;
    (mac_start, header_end)
}

pub fn stanzas(ciphertext: &[u8], keep: impl Fn(&str) -> bool) -> Vec<TaggedStanza> {
    let (end, _) = header_bounds(ciphertext);
    let mut lines = std::str::from_utf8(&ciphertext[..end])
        .unwrap()
        .lines()
        .peekable();
    assert_eq!(lines.next(), Some("age-encryption.org/v1"));
    let mut stanzas = Vec::new();
    while let Some(line) = lines.next() {
        let Some(args) = line.strip_prefix("-> ") else {
            panic!("invalid stanza header")
        };
        let mut args = args.split(' ');
        let name = args.next().unwrap();
        let mut body = String::new();
        while lines.peek().is_some_and(|l| !l.starts_with("-> ")) {
            body.push_str(lines.next().unwrap());
        }
        if keep(name) {
            stanzas.push(TaggedStanza {
                tag: name.into(),
                args: args.map(str::to_owned).collect(),
                body: B64.decode(body).unwrap(),
            });
        }
    }
    stanzas
}

pub fn verify_payload(ciphertext: &[u8], file_key: &[u8; 16], plaintext: &[u8]) {
    use chacha20poly1305::{ChaCha20Poly1305, KeyInit as _, Nonce, aead::Aead as _};
    use hkdf::Hkdf;
    use sha2::Sha256;
    let (mac_start, header_end) = header_bounds(ciphertext);
    let mut mac_key = [0; 32];
    Hkdf::<Sha256>::new(None, file_key)
        .expand(b"header", &mut mac_key)
        .unwrap();
    let (mac, _) = Hkdf::<Sha256>::extract(Some(&mac_key), &ciphertext[..mac_start + 3]);
    // Keep mismatch diagnostics free of header bytes and decrypted payloads.
    let expected_mac = std::str::from_utf8(&ciphertext[mac_start + 4..header_end - 1]).unwrap();
    assert!(B64.encode(mac).eq(expected_mac), "header MAC mismatch");
    let mut payload_key = [0; 32];
    Hkdf::<Sha256>::new(Some(&ciphertext[header_end..header_end + 16]), file_key)
        .expand(b"payload", &mut payload_key)
        .unwrap();
    let mut nonce = [0; 12];
    nonce[11] = 1;
    let opened = ChaCha20Poly1305::new_from_slice(&payload_key)
        .unwrap()
        .decrypt(Nonce::from_slice(&nonce), &ciphertext[header_end + 16..])
        .unwrap();
    assert!(opened.as_slice().eq(plaintext), "payload mismatch");
}
