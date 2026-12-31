//! Native test executable for scripts/p1. Only the public test-vector key works.
//! No product identity store, transport, platform keystore or production plugin mode.
use age_plugin_phone_core::recipient::{
    PairedRecipient, Recipient, STANZA_TAG_V2, TaggedStanza, matches_stanza_v2, tag,
    unwrap_file_key,
};
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD},
};
use chacha20poly1305::{
    KeyInit as _, XChaCha20Poly1305,
    aead::{Aead as _, Payload},
};
use p256::{SecretKey, ecdsa::SigningKey, elliptic_curve::sec1::ToEncodedPoint as _};
use rand_core::{OsRng, RngCore as _};
use std::{
    env, fs,
    io::{self, BufRead as _, Write as _},
    process::{Command, Stdio},
};
use zeroize::Zeroizing;

fn scalar(n: u8) -> SecretKey {
    let mut bytes = [0; 32];
    bytes[31] = n;
    SecretKey::from_slice(&bytes).unwrap()
}

fn paired() -> (PairedRecipient, SigningKey) {
    let desktop = SigningKey::from(scalar(7));
    let recipient = PairedRecipient::from_public_fields(
        scalar(3).public_key().to_encoded_point(true).as_bytes(),
        desktop.verifying_key().to_encoded_point(true).as_bytes(),
        [0x22; 16],
    )
    .unwrap();
    (recipient, desktop)
}

fn tagged() -> String {
    tag::recipient(
        &Recipient::from_public_key_bytes(&paired().0.phone_identity_public_key()).unwrap(),
    )
    .unwrap()
}

// Valid Shine 2.14.2 Hybrid envelope. Only age is selected. The unused GPG
// slot is authenticated opaque test data and a GPG invocation fails the test.
fn hybrid() {
    let mut material = Zeroizing::new([0; 56]);
    OsRng.fill_bytes(material.as_mut());
    let mut age = Command::new(env::var_os("P1_AGE").unwrap())
        .args(["-e", "-r", &tagged()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut wrap = Zeroizing::new(String::from("shine-hybrid-key-v1:"));
    STANDARD.encode_string(material.as_slice(), &mut wrap);
    age.stdin
        .take()
        .unwrap()
        .write_all(wrap.as_bytes())
        .unwrap();
    let output = age.wait_with_output().unwrap();
    assert!(output.status.success() && !output.stdout.is_empty());
    let plain = b"synthetic hybrid";
    let mut header = vec![1, 1];
    header.extend_from_slice(&material[..24]);
    for len in [1, output.stdout.len(), plain.len() + 16] {
        header.extend_from_slice(&u32::try_from(len).unwrap().to_be_bytes());
    }
    header.push(0);
    header.extend_from_slice(&output.stdout);
    let sealed = XChaCha20Poly1305::new_from_slice(&material[24..])
        .unwrap()
        .encrypt(
            (&material[..24]).into(),
            Payload {
                msg: plain,
                aad: &header,
            },
        )
        .unwrap();
    header.extend_from_slice(&sealed);
    print!("hybrid:{}", STANDARD.encode(header));
}

fn marker(name: &str) -> fs::File {
    fs::OpenOptions::new()
        .append(true)
        .open(env::var_os(name).unwrap())
        .unwrap()
}

fn vector() -> serde_json::Value {
    serde_json::from_str(include_str!("../test-vectors/public-identity-stub-v2.json")).unwrap()
}

// Read a single synthetic file from either client. Other stanzas (including
// independent recovery) must never be used by this identity.
fn read_stanza(lines: &mut impl Iterator<Item = String>) -> TaggedStanza {
    let mut identity = false;
    let mut selected = None;
    loop {
        let command = lines.next().unwrap();
        let mut body = String::new();
        loop {
            let part = lines.next().unwrap();
            body.push_str(&part);
            if part.len() < 64 {
                break;
            }
        }
        if command == "-> done" {
            assert_eq!(body.len(), 0);
            assert!(identity);
            return selected.unwrap();
        }
        if let Some(value) = command.strip_prefix("-> add-identity ") {
            let vector = vector();
            let expected = vector["plugin_identity"].as_str().unwrap();
            assert!(!identity && body.is_empty());
            assert!(value == expected || value == expected.to_ascii_lowercase());
            identity = true;
            continue;
        }
        let Some(fields) = command.strip_prefix("-> recipient-stanza 0 ") else {
            continue;
        };
        let mut fields = fields.split(' ');
        let name = fields.next().unwrap();
        if name == STANZA_TAG_V2 || tag::Version::from_tag(name).is_some() {
            assert!(selected.is_none());
            selected = Some(TaggedStanza {
                tag: name.into(),
                args: fields.map(str::to_owned).collect(),
                body: STANDARD_NO_PAD.decode(body).unwrap(),
            });
        }
    }
}

fn send(lines: &mut impl Iterator<Item = String>, command: &str, body: &[u8]) {
    let mut out = io::stdout().lock();
    writeln!(out, "-> {command}").unwrap();
    let encoded = Zeroizing::new(STANDARD_NO_PAD.encode(body));
    for chunk in encoded.as_bytes().chunks(64) {
        out.write_all(chunk).unwrap();
        out.write_all(b"\n").unwrap();
    }
    if encoded.len().is_multiple_of(64) {
        out.write_all(b"\n").unwrap();
    }
    out.flush().unwrap();
    assert!(matches!(lines.next().as_deref(), Some("-> ok")));
    assert!(matches!(lines.next().as_deref(), Some("")));
}

fn worker() {
    let route = env::var("AGE_PLUGIN_PHONE_TRANSPORT").unwrap();
    let flag = env::var("AGE_PLUGIN_PHONE_MESSAGES").unwrap();
    assert!(matches!(route.as_str(), "wifi" | "adb"));
    let mut lines = io::stdin().lock().lines().map(Result::unwrap);
    let stanza = read_stanza(&mut lines);
    if stanza.tag == STANZA_TAG_V2 {
        let (recipient, desktop) = paired();
        assert!(matches_stanza_v2(&recipient, &desktop, &stanza).unwrap());
    }
    match flag.as_str() {
        "1" => send(&mut lines, "msg", b"Synthetic phone progress"),
        "0" => (),
        _ => panic!(),
    }
    let mode = env::var("P1_MODE").unwrap();
    match mode.as_str() {
        "fail" => {
            // An invalid or unrelated file cannot qualify as a simulated cancellation.
            assert!(unwrap_file_key(&scalar(3), &stanza).is_ok());
            send(
                &mut lines,
                "error stanza 0 0",
                env::var("P1_HINT").unwrap().as_bytes(),
            );
        }
        "wrong" => {
            assert!(unwrap_file_key(&scalar(4), &stanza).is_err());
            send(&mut lines, "error stanza 0 0", b"synthetic wrong identity");
        }
        "success" => {
            let key = unwrap_file_key(&scalar(3), &stanza).unwrap();
            send(&mut lines, "file-key 0", key.as_slice());
        }
        _ => panic!(),
    }
    // The caller may close its pipe immediately after the final acknowledgement.
    if let Err(error) = io::stdout().write_all(b"-> done\n\n") {
        assert_eq!(error.kind(), io::ErrorKind::BrokenPipe);
    }
    writeln!(marker("FIXTURE_RECORD"), "{route} {flag} {mode} acked").unwrap();
}

fn main() {
    // No CLI input, panic text, keys or protocol data in test logs.
    std::panic::set_hook(Box::new(|_| {}));
    let exe = env::current_exe().unwrap();
    match exe.file_stem().unwrap().to_str().unwrap() {
        "gpg" | "gpg2" => {
            marker("P1_FALLBACK").write_all(b"called").unwrap();
            std::process::exit(1);
        }
        "p1-dependent" => {
            marker("P1_DEPENDENT").write_all(b"called").unwrap();
            io::stdout()
                .write_all(&fs::read("fixture.out").unwrap())
                .unwrap();
        }
        "age-plugin-phone" => match env::args().nth(1).as_deref() {
            Some("--age-plugin=identity-v1") => {
                marker("FIXTURE_RECORD").write_all(b"start ").unwrap();
                // Drain the ACK even when age terminates its plugin on failure.
                let status = Command::new(exe).arg("worker").status().unwrap();
                std::process::exit(status.code().unwrap_or(2));
            }
            Some("worker") => worker(),
            _ => std::process::exit(2),
        },
        _ => match env::args().nth(1).as_deref() {
            Some("paired") => print!("{}", paired().0.to_string().unwrap()),
            Some("tagged") => print!("{}", tagged()),
            Some("hybrid") => hybrid(),
            _ => {
                // Ordinary cargo test only checks the public synthetic recipient.
                let vector = vector();
                assert_eq!(paired().0.to_string().unwrap(), vector["phone_recipient"]);
                assert_eq!(tagged(), vector["tag_recipient"]);
            }
        },
    }
}
