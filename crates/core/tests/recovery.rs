//! Offline migration. Only public recipient encryption uses the candidate plugin.
use age_plugin_phone_core::recipient::{
    PairedRecipient, STANZA_TAG_V2, TaggedStanza, matches_stanza_v2, unwrap_file_key,
};
use p256::{SecretKey, ecdsa::SigningKey, elliptic_curve::sec1::ToEncodedPoint as _};
use rand_core::{OsRng, RngCore as _};
use std::{
    io::Write as _,
    path::PathBuf,
    process::{Command, Output, Stdio},
};
use zeroize::Zeroizing;

mod support;

struct Pair {
    phone: SecretKey,
    desktop: SigningKey,
    recipient: PairedRecipient,
}

impl Pair {
    fn fresh() -> Self {
        let phone = SecretKey::random(&mut OsRng);
        let desktop = SigningKey::random(&mut OsRng);
        let mut id = [0; 16];
        OsRng.fill_bytes(&mut id);
        let recipient = PairedRecipient::from_public_fields(
            phone.public_key().to_encoded_point(true).as_bytes(),
            desktop.verifying_key().to_encoded_point(true).as_bytes(),
            id,
        )
        .unwrap();
        Self {
            phone,
            desktop,
            recipient,
        }
    }

    fn selects(&self, stanza: &TaggedStanza) -> bool {
        matches_stanza_v2(&self.recipient, &self.desktop, stanza).unwrap()
    }
}

fn binary(name: &str) -> PathBuf {
    let path = PathBuf::from(std::env::var_os(name).expect("supply absolute tool paths"));
    assert!(path.is_absolute() && path.is_file());
    path
}

fn tool(name: &str) -> Command {
    let mut cmd = Command::new(binary(name));
    cmd.env_clear().env("PATH", "");
    cmd
}

fn run(command: &mut Command, input: &[u8]) -> Output {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

fn encrypt(pair: &Pair, recovery: Option<&str>, input: &[u8]) -> Vec<u8> {
    let plugin = binary("RECOVERY_PLUGIN");
    assert!(plugin.ends_with("age-plugin-phone"));
    let mut cmd = tool("RECOVERY_AGE");
    cmd.env("PATH", plugin.parent().unwrap());
    cmd.args(["-e", "-r", &pair.recipient.to_string().unwrap()]);
    if let Some(public) = recovery {
        cmd.args(["-r", public]);
    }
    let result = run(&mut cmd, input);
    assert!(result.status.success(), "age encryption failed");
    result.stdout
}

fn recover(ciphertext: &[u8], identity: &[u8]) -> Output {
    // Only ciphertext touches disk. The recovery key goes through stdin.
    let path = std::env::temp_dir().join(format!("phone-recovery-{:016x}.age", OsRng.next_u64()));
    std::fs::File::create_new(&path)
        .unwrap()
        .write_all(ciphertext)
        .unwrap();
    let result = run(
        tool("RECOVERY_AGE").args(["-d", "-i", "-"]).arg(&path),
        identity,
    );
    std::fs::remove_file(path).unwrap();
    result
}

fn verify(ciphertext: &[u8], expected: &[u8], owner: &Pair, other: &Pair) {
    let stanzas = support::stanzas(ciphertext, |name| name == STANZA_TAG_V2);
    assert_eq!(stanzas.len(), 1);
    let stanza = &stanzas[0];
    assert!(owner.selects(stanza) && !other.selects(stanza));
    assert!(unwrap_file_key(&other.phone, stanza).is_err());
    let key = unwrap_file_key(&owner.phone, stanza).unwrap();
    support::verify_payload(ciphertext, &key, expected);
}

#[test]
#[ignore = "requires RECOVERY_AGE, RECOVERY_KEYGEN and RECOVERY_PLUGIN absolute paths"]
fn migrate_paired_file_through_independent_recovery() {
    let old = Pair::fresh();
    let new = Pair::fresh();
    let generated = run(tool("RECOVERY_KEYGEN").arg("-pq=false"), &[]);
    assert!(generated.status.success());
    let identity = Zeroizing::new(generated.stdout);
    let exported = run(tool("RECOVERY_KEYGEN").arg("-y"), &identity);
    assert!(exported.status.success());
    let recipient = std::str::from_utf8(&exported.stdout).unwrap().trim();
    let input = b"synthetic recovery fixture";
    let original = encrypt(&old, Some(recipient), input);
    verify(&original, input, &old, &new);
    let restored = recover(&original, &identity);
    assert!(restored.status.success() && restored.stdout == input);
    let migrated = encrypt(&new, Some(recipient), &restored.stdout);
    verify(&migrated, input, &new, &old);
    let checked = recover(&migrated, &identity);
    assert!(checked.status.success() && checked.stdout == input);

    let missing = encrypt(&old, None, input);
    verify(&missing, input, &old, &new);
    let rejected = recover(&missing, &identity);
    assert!(!rejected.status.success() && rejected.stdout.is_empty());
}
