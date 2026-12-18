"""Host-independent regression fixtures for the Mac archive and promotion checks."""
import contextlib
import gzip
import io
from pathlib import Path
import struct
import tarfile
import tempfile
import unittest

from candidate import Stop
import evidence
import macos


def image():
    path = b'/usr/lib/libSystem.B.dylib\0'.ljust(32, b'\0')
    dylib = struct.pack('<6I', 12, 56, 24, 0, 0, 0) + path
    build = struct.pack('<6I', 0x32, 24, 1, 14 << 16, 0, 0)
    signature = struct.pack('>9I', 0xfade0cc0, 36, 1, 0, 20, 0xfade0c02, 16, 0, 0x20002)
    command = struct.pack('<4I', 0x1d, 16, 128, len(signature))
    return struct.pack('<8I', 0xfeedfacf, 0x100000c, 0, 2, 3, 96, 0, 0) + build + dylib + command + signature


class MacArchive(unittest.TestCase):
    def test_image(self):
        data = image()
        macos.check_image(data)
        for offset, value in ((0, b'FAT!'), (4, b'\x07'), (12, b'\x01'), (36, b'\0'), (46, b'\x0f'),
                              (80, b'/opt/'), (120, b'\xff'), (128, b'x'), (163, b'\x00')):
            invalid = data[:offset] + value + data[offset + len(value):]
            with self.subTest(offset=offset), self.assertRaises(Stop):
                macos.check_image(invalid)

    def test_swift_rpath_requires_exact_system_search_directory(self):
        def fixture(name, search=None):
            data = bytearray(image())
            data[80:112] = name.ljust(32, b'\0')
            if search is not None:
                command = struct.pack('<3I', 0x8000001c, 40, 12) + search.ljust(28, b'\0')
                data[112:112] = command
                struct.pack_into('<II', data, 16, 4, 136)
                struct.pack_into('<I', data, 160, 168)
            return data

        core = b'@rpath/libswiftCore.dylib'
        macos.check_image(fixture(core, b'/usr/lib/swift'))
        for name, search in [(core, None), (core, b'/opt/swift'), (core, b'@loader_path'),
                             (b'@rpath/libswift/extra', b'/usr/lib/swift'),
                             (b'@rpath/libswiftFake', b'/usr/lib/swift')]:
            with self.subTest(name=name, search=search), self.assertRaisesRegex(Stop, 'macos-load-path'):
                macos.check_image(fixture(name, search))

    def test_exact_ustar_only(self):
        with tempfile.TemporaryDirectory() as tmp, contextlib.chdir(tmp):
            version = '0.1.0-beta.8'
            Path('docs/releases').mkdir(parents=True)
            binary = Path(macos.CLI)
            binary.write_bytes(image())
            for path in ('LICENSE', 'docs/macos-quickstart.md', f'docs/releases/v{version}.md'):
                Path(path).write_bytes(b'document')
            blob = macos.pack(version, binary)
            digest = evidence.digest(image())
            raw = gzip.decompress(blob)
            self.assertEqual(blob, macos.pack(version, binary))
            macos.check_archive(io.BytesIO(blob), version, digest)
            with self.assertRaisesRegex(Stop, 'exe-mismatch'):
                macos.check_archive(io.BytesIO(blob), version, '0' * 64)
            for bad in (blob[:-1], blob + blob, gzip.compress(raw[:-1]), gzip.compress(raw + raw),
                        gzip.compress(raw[:1024] + raw), gzip.compress(raw[1024:])):
                with self.assertRaises(Stop):
                    macos.check_archive(io.BytesIO(bad), version, digest)
            for name, kind in (('../outside', b'0'), ('/absolute', b'0'), ('LICENSE', b'0'),
                               (macos.CLI, b'1'), (macos.CLI, b'2'), (macos.CLI, b'5'),
                               (macos.CLI, b'x'), (macos.CLI, b'3')):
                entry = tarfile.TarInfo.frombuf(raw[:512], 'ascii', 'strict')
                entry.name, entry.type = name, kind
                with self.subTest(name=name, kind=kind), self.assertRaises(Stop):
                    macos.check_archive(io.BytesIO(gzip.compress(entry.tobuf() + raw[512:])), version, digest)
