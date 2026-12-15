#if LUMEKEY_BONJOUR_DIAGNOSTICS
import Darwin
import Foundation
import Network
import dnssd

// The developer must explicitly start this isolated bundle in diagnostic mode.
// The saved auto-listen preference alone never grants consent to advertise.
private struct DiagnosticLink: Equatable {
    let index: UInt32
    let address: UInt32
    let mask: UInt32

    // Darwin can omit trailing zero octets from an interface netmask.
    // Only the two-byte sockaddr header is guaranteed before checking sa_len.
    static func netmask(_ mask: UnsafePointer<sockaddr>) -> UInt32? {
        let bytes = UnsafeRawPointer(mask)
        let length = Int(bytes.load(as: UInt8.self))
        let family = Int32(bytes.load(fromByteOffset: 1, as: sa_family_t.self))
        guard family == AF_INET || family == AF_UNSPEC,
              let offset = MemoryLayout<sockaddr_in>.offset(of: \.sin_addr),
              (offset...MemoryLayout<sockaddr_in>.size).contains(length) else { return nil }
        var bits: UInt32 = 0
        withUnsafeMutableBytes(of: &bits) { destination in
            destination.baseAddress?.copyMemory(from: bytes.advanced(by: offset),
                                                byteCount: min(length - offset, destination.count))
        }
        return bits
    }

    static func current(_ index: UInt32) -> Self? {
        var head: UnsafeMutablePointer<ifaddrs>?
        guard index != 0, getifaddrs(&head) == 0, let head else { return nil }
        defer { freeifaddrs(head) }
        var found: Self?
        var cursor: UnsafeMutablePointer<ifaddrs>? = head
        while let node = cursor {
            let entry = node.pointee
            cursor = entry.ifa_next
            guard entry.ifa_flags & UInt32(IFF_UP | IFF_RUNNING) == UInt32(IFF_UP | IFF_RUNNING),
                  let raw = entry.ifa_addr, raw.pointee.sa_family == AF_INET,
                  if_nametoindex(entry.ifa_name) == index else { continue }
            guard raw.pointee.sa_len >= MemoryLayout<sockaddr_in>.size,
                  let mask = entry.ifa_netmask, let bits = netmask(mask) else { return nil }
            let ip = raw.withMemoryRebound(to: sockaddr_in.self, capacity: 1) { $0.pointee.sin_addr.s_addr }
            let prefix = UInt32(bigEndian: bits)
            guard found == nil, (1...30).contains(prefix.nonzeroBitCount),
                  (~prefix & (~prefix &+ 1)) == 0, privateAddress(ip) else { return nil }
            found = Self(index: index, address: ip, mask: bits)
        }
        return found
    }

    private static func privateAddress(_ raw: UInt32) -> Bool {
        let ip = UInt32(bigEndian: raw)
        return ip >> 24 == 10 || ip >> 20 == 0xac1 || ip >> 16 == 0xc0a8
    }

    func accepts(_ source: UInt32, _ info: in_pktinfo) -> Bool {
        let network = address & mask
        let broadcast = network | ~mask
        return info.ipi_ifindex == index && info.ipi_addr.s_addr == address &&
            address != network && address != broadcast && Self.privateAddress(source) &&
            source & mask == network && source != network && source != broadcast && source != address
    }
}

final class WifiDiscoveryResponder {
    private let link: DiagnosticLink
    private let current: () -> Bool
    private let response: (WifiDiscoveryQuery) throws -> Data?
    private let queue = DispatchQueue(label: "io.github.biulight.phone-identity.bonjour")
    private var udp: DispatchSourceRead?
    private var registration: DispatchSourceRead?
    private var onState: ((Bool) -> Void)?
    private var registered = false
    private var ended = false
    private let name = UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased()

    init(path: NWPath?, current: @escaping () -> Bool,
         response: @escaping (WifiDiscoveryQuery) throws -> Data?) throws {
        guard Bundle.main.bundleIdentifier == "io.github.biulight.age-plugin-phone.g3",
              ProcessInfo.processInfo.arguments.contains("--lumekey-bonjour"),
              let path, path.status == .satisfied, path.supportsIPv4,
              let wifi = path.availableInterfaces.first(where: { $0.type == .wifi }),
              let index = UInt32(exactly: wifi.index),
              let link = DiagnosticLink.current(index) else { throw StreamTransportError.unavailable }
        self.link = link
        self.current = current
        self.response = response
    }

    func start(onState: @escaping (Bool) -> Void) {
        queue.async { [weak self] in
            guard let self, !self.ended, self.current() else { return }
            self.onState = onState
            guard self.openSocket(), self.publish() else { self.fail(); return }
            self.queue.asyncAfter(deadline: .now() + 8) { [weak self] in
                guard let self, !self.registered, !self.ended else { return }
                self.fail()
            }
        }
    }

    func cancel() { queue.async { self.stop() } }

    private func stop() {
        ended = true
        registered = false
        onState = nil
        registration?.cancel()
        udp?.cancel()
        registration = nil
        udp = nil
    }

    private func fail() {
        let report = onState
        stop()
        report?(false)
    }

    private func openSocket() -> Bool {
        let fd = socket(AF_INET, SOCK_DGRAM, IPPROTO_UDP)
        guard fd >= 0 else { return false }
        var index = link.index
        var yes: Int32 = 1
        let size = socklen_t(MemoryLayout<UInt32>.size)
        var sa = sockaddr_in()
        sa.sin_len = UInt8(MemoryLayout<sockaddr_in>.size)
        sa.sin_family = sa_family_t(AF_INET)
        sa.sin_port = UInt16(47141).bigEndian
        sa.sin_addr.s_addr = link.address
        guard fcntl(fd, F_SETFL, O_NONBLOCK) == 0,
              setsockopt(fd, IPPROTO_IP, IP_BOUND_IF, &index, size) == 0,
              setsockopt(fd, IPPROTO_IP, IP_PKTINFO, &yes, size) == 0,
              setsockopt(fd, SOL_SOCKET, SO_DONTROUTE, &yes, size) == 0,
              withUnsafePointer(to: &sa, { p in
                  p.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                      Darwin.bind(fd, $0, socklen_t(MemoryLayout<sockaddr_in>.size))
                  }
              }) == 0 else { close(fd); return false }
        let source = DispatchSource.makeReadSource(fileDescriptor: fd, queue: queue)
        source.setEventHandler { [weak self] in self?.receive(fd) }
        source.setCancelHandler { close(fd) }
        udp = source
        source.resume()
        return true
    }

    private func publish() -> Bool {
        var service: DNSServiceRef?
        // No auto-rename, no default device name and no application TXT.
        let status = DNSServiceRegister(&service, 8, link.index, name, "_lumekey._udp", "local.",
                                        nil, UInt16(47141).bigEndian, 0, nil, {
            _, flags, error, _, _, _, context in
            guard let context else { return }
            let owner = Unmanaged<WifiDiscoveryResponder>.fromOpaque(context).takeUnretainedValue()
            owner.registrationChanged(added: error == 0 && flags & 2 != 0)
        }, Unmanaged.passUnretained(self).toOpaque())
        guard status == 0, let service else { return false }
        let fd = DNSServiceRefSockFD(service)
        guard fd >= 0 else { DNSServiceRefDeallocate(service); return false }
        let source = DispatchSource.makeReadSource(fileDescriptor: fd, queue: queue)
        // ProcessResult calls back synchronously. The strong local owner outlives
        // the callback and cancellation releases the service on this same queue.
        source.setEventHandler { [weak self] in
            guard let self, !self.ended else { return }
            withExtendedLifetime(self) {
                if DNSServiceProcessResult(service) != 0 { self.fail() }
            }
        }
        source.setCancelHandler { DNSServiceRefDeallocate(service) }
        registration = source
        source.resume()
        return true
    }

    private func registrationChanged(added: Bool) {
        guard !ended, current() else { stop(); return }
        guard added else { fail(); return }
        registered = true
        onState?(true)
    }

    private func receive(_ fd: Int32) {
        var source = sockaddr_in()
        var data = Data(count: 73)
        var control = [UInt64](repeating: 0, count: 16)
        var msg = msghdr()
        let count = data.withUnsafeMutableBytes { raw in
            control.withUnsafeMutableBytes { ancillary in
                withUnsafeMutablePointer(to: &source) { address in
                    var vector = iovec(iov_base: raw.baseAddress, iov_len: raw.count)
                    return withUnsafeMutablePointer(to: &vector) { io in
                        msg.msg_name = UnsafeMutableRawPointer(address)
                        msg.msg_namelen = socklen_t(MemoryLayout<sockaddr_in>.size)
                        msg.msg_control = ancillary.baseAddress
                        msg.msg_controllen = socklen_t(ancillary.count)
                        msg.msg_iov = io
                        msg.msg_iovlen = 1
                        return recvmsg(fd, &msg, 0)
                    }
                }
            }
        }
        if count < 0 {
            if errno != EAGAIN && errno != EINTR { fail() }
            return
        }
        // Darwin CMSG_DATA rounds to a 32-bit boundary.
        let offset = (MemoryLayout<cmsghdr>.size + 3) & ~3
        let required = offset + MemoryLayout<in_pktinfo>.size
        guard count == 72, registered, !ended, current(),
              msg.msg_flags & (MSG_TRUNC | MSG_CTRUNC) == 0,
              source.sin_family == AF_INET, source.sin_port != 0,
              msg.msg_namelen == MemoryLayout<sockaddr_in>.size,
              msg.msg_controllen >= required, msg.msg_controllen <= 128 else { return }
        let header = control.withUnsafeBytes { $0.load(as: cmsghdr.self) }
        guard header.cmsg_level == IPPROTO_IP, header.cmsg_type == IP_PKTINFO,
              header.cmsg_len >= required, header.cmsg_len <= msg.msg_controllen else { return }
        let info = control.withUnsafeBytes { $0.loadUnaligned(fromByteOffset: offset, as: in_pktinfo.self) }
        guard link.accepts(source.sin_addr.s_addr, info) else { return }
        guard DiagnosticLink.current(link.index) == link else { fail(); return }
        data.removeLast()
        guard let query = try? WifiDiscoveryCodec.parse(data, purpose: .unwrap),
              let signed = try? response(query), current() else { return }
        signed.withUnsafeBytes { bytes in
            withUnsafePointer(to: &source) { p in
                p.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                    _ = sendto(fd, bytes.baseAddress, bytes.count, 0, $0, socklen_t(MemoryLayout<sockaddr_in>.size))
                }
            }
        }
    }
}
#endif
