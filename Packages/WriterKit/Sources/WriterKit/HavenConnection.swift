import Foundation

/// One connection to Haven's socket: JSON-RPC 2.0, one object per line. Used by one thread; `stop` by any.
final class HavenConnection: @unchecked Sendable {
    private let socketFile: Int32
    private var buffer = Data()
    /// Messages nobody has asked for yet.
    private var waiting: [[String: Any]] = []
    private var lastID = 0

    init(path: String) throws {
        // Writing after Haven has gone is an error, not the end of the app.
        signal(SIGPIPE, SIG_IGN)
        socketFile = socket(AF_UNIX, 1, 0) // 1: SOCK_STREAM, which has another type on Linux
        var address = sockaddr_un()
        address.sun_family = sa_family_t(AF_UNIX)
        let fits = path.utf8.count < MemoryLayout.size(ofValue: address.sun_path)
        withUnsafeMutableBytes(of: &address.sun_path) { $0.copyBytes(from: path.utf8.prefix($0.count - 1)) }
        let connected = withUnsafePointer(to: &address) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                connect(socketFile, $0, socklen_t(MemoryLayout<sockaddr_un>.size))
            }
        }
        // All stored properties are set, so a throw closes the socket in deinit.
        guard fits, connected == 0 else { throw HavenError(message: "Slyy Haven is not set up on this Mac.") }
    }

    deinit { close(socketFile) }

    /// Ends every wait. The file stays open until nobody uses it any more.
    func stop() { shutdown(socketFile, Int32(SHUT_RDWR)) }

    /// The result of `method`.
    func call(_ method: String, _ params: [String: Any]) throws -> [String: Any] {
        lastID += 1
        let request: [String: Any] = ["jsonrpc": "2.0", "id": lastID, "method": method, "params": params]
        let line = try JSONSerialization.data(withJSONObject: request) + Data("\n".utf8)
        guard (try? FileHandle(fileDescriptor: socketFile).write(contentsOf: line)) != nil else { throw HavenError.closed }
        let reply = try first { $0["id"] as? Int == lastID }
        if let error = reply["error"] as? [String: Any] { throw HavenError(error) }
        return reply["result"] as? [String: Any] ?? [:]
    }

    /// The params of the next notification `method` whose `key` is `value`.
    func next(_ method: String, _ key: String, _ value: String?) throws -> [String: Any] {
        func params(_ message: [String: Any]) -> [String: Any]? { message["params"] as? [String: Any] }
        return params(try first { $0["method"] as? String == method && params($0)?[key] as? String == value }) ?? [:]
    }

    /// The first message that `fits`; the others wait until somebody asks for them.
    private func first(where fits: ([String: Any]) -> Bool) throws -> [String: Any] {
        while true {
            if let found = waiting.firstIndex(where: fits) { return waiting.remove(at: found) }
            waiting.append(try read())
        }
    }

    private func read() throws -> [String: Any] {
        while true {
            if let end = buffer.firstIndex(of: 10) {
                let line = buffer[..<end]
                buffer = Data(buffer[(end + 1)...])
                guard let message = try? JSONSerialization.jsonObject(with: line) as? [String: Any] else {
                    throw HavenError(message: "Slyy Haven sent something unreadable.")
                }
                return message
            }
            var chunk = [UInt8](repeating: 0, count: 1 << 16)
            let count = recv(socketFile, &chunk, chunk.count, 0)
            guard count > 0, buffer.count < 8 << 20 else { throw HavenError.closed }
            buffer.append(contentsOf: chunk[..<count])
        }
    }
}
