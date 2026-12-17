"""Check the recipient mix and SHA-256 of one unarmored, synthetic age upgrade sample."""
import hashlib
from pathlib import Path
import re
import sys

FORMATS = ("phone-p256-v2", "p256tag", "p256tagv2")


def inspect_sample(stream, expected_format, expected_digest=None):
    # Inventory only. The clients must still authenticate and open the entire file.
    prefix = stream.read(65536)
    header, separator, remainder = prefix.partition(b"\n--- ")
    mac, newline, payload = remainder.partition(b"\n")
    if (expected_format not in FORMATS or not separator or not newline
            or not header.startswith(b"age-encryption.org/v1\n-> ")
            or not re.fullmatch(rb"[A-Za-z0-9+/]{43}", mac)
            or len(payload) < 32):
        raise ValueError("invalid upgrade sample")
    recipients = []
    for line in header.split(b"\n")[1:]:
        if line.startswith(b"-> "):
            tag, *args = line[3:].split(b" ")
            # rage may add non-recipient extension stanzas.
            if tag.endswith(b"-grease"):
                continue
            if len(args) != (1 if tag == b"X25519" else 2) or not all(args):
                raise ValueError("unexpected recipient arguments")
            recipients.append(tag)
        elif not re.fullmatch(rb"[A-Za-z0-9+/]{0,64}", line):
            raise ValueError("unexpected header line")
    if sorted(recipients) != sorted([expected_format.encode("ascii"), b"X25519"]):
        raise ValueError("wrong recipient mix")
    digest = hashlib.sha256(prefix)
    for block in iter(lambda: stream.read(1024 * 1024), b""):
        digest.update(block)
    if expected_digest is not None and digest.hexdigest() != expected_digest.lower():
        raise ValueError("ciphertext changed")
    return digest.hexdigest()


def main(args):
    if len(args) not in (2, 3):
        sys.exit("Usage: check_upgrade_file.py FORMAT FILE [ORIGINAL_SHA256]")
    try:
        with Path(args[1]).open("rb") as stream:
            digest = inspect_sample(stream, args[0], args[2] if len(args) == 3 else None)
    except (OSError, ValueError):
        sys.exit("Check failed. Verify the sample, recipient mix and original SHA-256.")
    print(digest)


if __name__ == "__main__":
    main(sys.argv[1:])
