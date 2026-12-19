"""Build on macOS. Recheck bounded, canonical archives on every promotion host."""
import gzip
import hashlib
import io
from pathlib import Path
import re
import struct
import tarfile
import zlib

from candidate import Stop, require

CLI = 'age-plugin-phone'
TARGET = 'aarch64-apple-darwin'
BINARY = Path('target') / TARGET / 'release' / CLI
LIMIT = 128 * 1024 * 1024
POLICY = dict(target=TARGET, deployment_target='14.0', signing='ad-hoc', notarized=False)


def members(version):
    return (CLI, 'LICENSE', f'v{version}.md', 'macos-quickstart.md')


def check_image(data):
    """Inspect load commands without running the file. codesign verifies pages on the Mac."""
    require(len(data) >= 32, 'macos-header')
    magic, cpu, subtype, kind, count, size = struct.unpack_from('<6I', data)
    require((magic, cpu, subtype, kind) == (0xfeedfacf, 0x100000c, 0, 2)
            and 32 + size <= len(data), 'macos-arm64')
    offset = 32
    builds, signatures = [], []
    swift_search = swift_relative = False
    for _ in range(count):
        require(offset + 8 <= 32 + size, 'macos-load-command')
        cmd, length = struct.unpack_from('<II', data, offset)
        require(length >= 8 and length % 8 == 0 and offset + length <= 32 + size, 'macos-load-command')
        entry = data[offset:offset + length]
        offset += length
        if cmd == 0x32:  # LC_BUILD_VERSION
            require(length >= 24, 'macos-build-version')
            builds.append(struct.unpack_from('<II', entry, 8))
        elif cmd == 0x1d:  # LC_CODE_SIGNATURE
            require(length == 16, 'macos-signature')
            signatures.append(struct.unpack_from('<II', entry, 8))
        elif cmd in (0xc, 0x80000018, 0x8000001f, 0x80000023, 0x20, 0x8000001c, 0xe):
            # dylib, weak/reexport/upward/lazy dylib, rpath or dynamic linker.
            require(length >= 16, 'macos-load-path')
            start = struct.unpack_from('<I', entry, 8)[0]
            path, nul, _ = entry[start:].partition(b'\0')
            require(nul and start >= (12 if cmd in (0x8000001c, 0xe) else 24)
                    and b'..' not in path.split(b'/'), 'macos-load-path')
            if cmd == 0x8000001c:  # LC_RPATH
                require(path == b'/usr/lib/swift', 'macos-load-path')
                swift_search = True
            elif cmd == 0xe:  # LC_LOAD_DYLINKER
                require(path == b'/usr/lib/dyld', 'macos-load-path')
            elif re.fullmatch(rb'@rpath/libswift[A-Za-z0-9_]+\.dylib', path):
                swift_relative = True
            else:
                require(path.startswith((b'/usr/lib/', b'/System/Library/Frameworks/')), 'macos-load-path')
    require(not swift_relative or swift_search, 'macos-load-path')
    require(offset == 32 + size and builds == [(1, 14 << 16)], 'macos-deployment-target')
    require(len(signatures) == 1, 'macos-signature')
    start, size = signatures[0]
    require(start >= offset and start + size == len(data) and size >= 36, 'macos-signature')
    magic, total, count, slot, cd = struct.unpack_from('>5I', data, start)
    require(magic == 0xfade0cc0 and 36 <= total <= size and count == 1 and slot == 0
            and 20 <= cd <= total - 16, 'macos-signature')
    magic, length, _, flags = struct.unpack_from('>4I', data, start + cd)
    require(magic == 0xfade0c02 and 16 <= length <= total - cd and flags == 0x20002,
            'macos-linker-adhoc')


def header(name, size):
    file = tarfile.TarInfo(name)
    file.mode = 0o755 if name == CLI else 0o644
    file.size = size
    return file.tobuf(format=tarfile.USTAR_FORMAT)


def pack(version, binary):
    # No host paths, extended headers, file timestamps or owner names.
    result = io.BytesIO()
    with gzip.GzipFile(fileobj=result, mode='wb', mtime=0) as stream:
        for name, path in zip(members(version), (binary, Path('LICENSE'), Path(f'docs/releases/v{version}.md'),
                                                Path('docs/macos-quickstart.md')), strict=True):
            require(path.is_file() and not path.is_symlink(), 'macos-input')
            data = path.read_bytes()
            stream.write(header(name, len(data)))
            stream.write(data)
            stream.write(bytes(-len(data) % 512))
        stream.write(bytes(1024))
    return result.getvalue()


def check_archive(archive, version, digest):
    # Require the exact USTAR headers produced above, including name, type, mode
    # and checksum. No filesystem extraction, aliases or hidden extension records.
    decoder = zlib.decompressobj(31)
    try:
        raw = decoder.decompress(archive.read(LIMIT + 1), LIMIT + 1)
        require(len(raw) <= LIMIT and decoder.eof and not decoder.unused_data and not archive.read(1),
                'macos-gzip')
    except zlib.error:
        raise Stop('macos-gzip') from None
    pos = 0
    for name in members(version):
        block = raw[pos:pos + 512]
        require(re.fullmatch(rb'[0-7]{11}\0', block[124:136]), 'macos-layout')
        size = int(block[124:135], 8)
        require(0 < size <= LIMIT and block == header(name, size), 'macos-layout')
        start = pos + 512
        end = start + size
        pos = end + (-size % 512)
        require(pos <= len(raw) and not any(raw[end:pos]), 'macos-padding')
        if name == CLI:
            binary = raw[start:end]
            require(hashlib.sha256(binary).hexdigest() == digest, 'macos-exe-mismatch')
            check_image(binary)
    require(raw[pos:] == bytes(1024), 'macos-trailer')


def package(directory, name, version, rust, command):
    require(command('uname', '-m').strip() == 'arm64', 'macos-runner')
    binary = BINARY.read_bytes()
    check_image(binary)
    digest = hashlib.sha256(binary).hexdigest()
    command('codesign', '--verify', '--strict', str(BINARY))
    require(command(str(BINARY), '--version').strip() == f'{CLI} {version}', 'macos-cli-version')
    command(str(BINARY), '--help')
    command(str(BINARY), 'status')
    tools = dict(rust=rust, xcode=command('xcodebuild', '-version').split()[1],
                 swift=command('xcrun', 'swiftc', '--version').split('version ')[1].split()[0],
                 sdk=command('xcrun', '--sdk', 'macosx', '--show-sdk-version').strip())
    blob = pack(version, BINARY)
    check_archive(io.BytesIO(blob), version, digest)
    directory.mkdir()
    (directory / name).write_bytes(blob)
    return dict(**POLICY, tools=tools, executable_sha256=digest)
