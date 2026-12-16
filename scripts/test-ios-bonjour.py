#!/usr/bin/env python3
"""Exercise the diagnostic responder on macOS without opening a socket or signing."""
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
IOS = ROOT / "plugins/tauri-plugin-phone-identity/ios/Sources"
diagnostic = (IOS / "BonjourDiagnostics.swift").read_text()
transport = (IOS / "StreamTransport.swift").read_text()
# Compile the real owner, packet parser, ancillary checks and callback transitions.
# Substitute the link snapshot and recvmsg. The signing spy always returns nil.
swift = transport.split("struct StreamMessage")[0]
swift += transport[transport.index("struct WifiDiscoveryQuery"):transport.index("    static func responsePrefix")] + "}\n"
swift += diagnostic[:diagnostic.index("    private static func privateAddress")].replace(
    "static func current(", "static func readSystemLink(")
swift += """
    static func current(_ index: UInt32) -> Self? { fixture }
"""
swift += diagnostic[diagnostic.index("    private static func privateAddress"):diagnostic.index("    init(path:")]

swift += r"""
    private init() {
        link = fixture
        current = { active }
        response = { _ in signatures += 1; return nil }
        onState = { states.append($0) }
    }
"""
swift += diagnostic[diagnostic.index("    func start(onState:"):].replace("return recvmsg(", "return fakeReceive(")
swift += r"""
private let fixture = DiagnosticLink(index: 4, address: inet_addr("192.168.1.8"), mask: inet_addr("255.255.255.0"))
private var active = true
private var signatures = 0
private var states = [Bool]()
private var destination = fixture.address
private var origin = inet_addr("192.168.1.7")
private var index = fixture.index
private var flags: Int32 = 0
private var size = 72
private var purpose: UInt8 = 2

private func fakeReceive(_ fd: Int32, _ msg: inout msghdr, _ options: Int32) -> Int {
    var address = sockaddr_in()
    address.sin_family = sa_family_t(AF_INET)
    address.sin_addr.s_addr = origin
    address.sin_port = UInt16(49152).bigEndian
    msg.msg_name.storeBytes(of: address, as: sockaddr_in.self)
    msg.msg_flags = flags
    var info = in_pktinfo()
    info.ipi_ifindex = index
    info.ipi_addr.s_addr = destination
    let length = MemoryLayout<cmsghdr>.size + MemoryLayout<in_pktinfo>.size
    msg.msg_controllen = socklen_t(length)
    let header = cmsghdr(cmsg_len: socklen_t(length), cmsg_level: IPPROTO_IP, cmsg_type: IP_PKTINFO)
    msg.msg_control.storeBytes(of: header, as: cmsghdr.self)
    msg.msg_control.storeBytes(of: info, toByteOffset: MemoryLayout<cmsghdr>.size, as: in_pktinfo.self)
    let prefix: [UInt8] = [65, 80, 87, 68, 0, 1, 1, purpose]
    prefix.withUnsafeBytes { msg.msg_iov.pointee.iov_base.copyMemory(from: $0.baseAddress!, byteCount: $0.count) }
    return size
}

extension WifiDiscoveryResponder {
    static func exercise() {
        // The last storage byte is deliberately nonzero outside the /24 mask.
        func mask(_ length: UInt8, _ family: Int32) -> UInt32? {
            var address = sockaddr_in()
            address.sin_len = length
            address.sin_family = sa_family_t(family)
            address.sin_addr.s_addr = inet_addr("255.255.255.128")
            return withUnsafePointer(to: &address) { p in
                p.withMemoryRebound(to: sockaddr.self, capacity: 1) { DiagnosticLink.netmask($0) }
            }
        }
        precondition(mask(7, AF_INET) == inet_addr("255.255.255.0"))
        precondition(mask(6, AF_UNSPEC) == inet_addr("255.255.0.0"))
        precondition(mask(16, AF_INET) == inet_addr("255.255.255.128"))
        precondition(mask(3, AF_INET) == nil && mask(17, AF_INET) == nil)
        precondition(mask(7, AF_INET6) == nil)
        let old = WifiDiscoveryResponder()
        old.receive(-1)
        precondition(signatures == 0)
        old.registrationChanged(added: true)
        old.receive(-1)
        precondition(signatures == 1 && states == [true])
        for ip in ["192.168.1.255", "255.255.255.255", "224.0.0.251", "192.168.1.9"] {
            destination = inet_addr(ip); old.receive(-1)
        }
        destination = fixture.address
        for ip in ["192.168.1.0", "192.168.1.255", "192.168.1.8", "192.168.2.7", "127.0.0.1"] {
            origin = inet_addr(ip); old.receive(-1)
        }
        origin = inet_addr("192.168.1.7")
        index = 5; old.receive(-1); index = fixture.index
        flags = MSG_CTRUNC; old.receive(-1); flags = MSG_TRUNC; old.receive(-1); flags = 0
        size = 73; old.receive(-1); size = 71; old.receive(-1); size = 72
        purpose = 1; old.receive(-1); purpose = 2
        active = false; old.receive(-1)
        old.registrationChanged(added: true)
        active = true
        old.registrationChanged(added: true); old.receive(-1)
        let current = WifiDiscoveryResponder()
        precondition(old.name != current.name)
        current.registrationChanged(added: false)
        current.registrationChanged(added: true); current.receive(-1)
        precondition(signatures == 1 && states == [true, false])
    }
}
WifiDiscoveryResponder.exercise()
"""
with tempfile.TemporaryDirectory(prefix="phone-ios-bonjour-") as temp:
    path = Path(temp)
    (path / "main.swift").write_text(swift)
    subprocess.run(["swiftc", "-D", "LUMEKEY_BONJOUR_DIAGNOSTICS", "-module-cache-path",
                    str(path / "modules"), str(path / "main.swift"), "-o", str(path / "test")], check=True)
    subprocess.run([str(path / "test")], check=True)
