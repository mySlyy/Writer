import XCTest
@testable import WriterKit

/// Writer's side of haven.v1, against a socket that plays Haven.
final class HavenTests: XCTestCase {
    private let hello = #"{"id":1,"result":{"protocol":"haven.v1.1","server":{"name":"Slyy Haven","version":"0.3.3"}}}"#
    private let granted = #"{"id":2,"result":{"status":"granted"}}"#

    /// Revises "Old text" and returns the updates; `replies[n]` answers the n-th request.
    private func revise(_ replies: [[String]], 
                        requests: (([[String: Any]]) -> Void)? = nil) async throws -> [HavenUpdate] {
        let server = try FakeHaven(replies)
        var updates: [HavenUpdate] = []
        for try await update in Haven(path: server.path, version: "1").revise("Old text", instruction: "Shorter") {
            updates.append(update)
        }
        requests?(server.requests)
        return updates
    }

    private func failure(_ replies: [[String]]) async -> String? {
        do {
            _ = try await revise(replies)
            return nil
        } catch {
            return error.localizedDescription
        }
    }

    private func delta(_ rest: String, stream: String = "s1") -> String {
        #"{"method":"chat/delta","params":{"stream_id":"\#(stream)",\#(rest)}}"#
    }

    private let started = #"{"id":3,"result":{"stream_id":"s1"}}"#

    func testARevisionStreams() async throws {
        let updates = try await revise([[hello], [granted], [
            // Text can come before Haven names the stream, and other streams are not ours.
            delta(#""text":"New ""#), started, delta(#""text":"not ours""#, stream: "s2"), delta(#""text":"täxt""#),
            delta(#""finish":"stop""#),
        ]]) { requests in
            XCTAssertEqual(requests.map { $0["method"] as? String }, ["haven/initialize", "grants/request", "chat/stream"])
            let params = requests[2]["params"] as? [String: Any]
            XCTAssertEqual(params?["class"] as? String, "smart")
            let messages = params?["messages"] as? [[String: String]]
            XCTAssertEqual(messages?.last?["content"], "Instruction: Shorter\n\nDocument:\nOld text")
        }
        XCTAssertEqual(updates, [.note("Writing…"), .text("New "), .text("täxt"), .done(cut: false)])
    }

    func testTheUserIsAskedOnce() async throws {
        let pending = #"{"id":2,"result":{"status":"pending","request_id":"r7"}}"#
        let other = #"{"method":"grants/decided","params":{"request_id":"r1","allowed":false}}"#
        let allowed = #"{"method":"grants/decided","params":{"request_id":"r7","allowed":true}}"#
        let updates = try await revise([[hello], [pending, other, allowed], [started, delta(#""finish":"length""#)]])
        let allow = HavenUpdate.note("Allow Slyy Writer in the window of Slyy Haven.")
        XCTAssertEqual(updates, [allow, .note("Writing…"), .done(cut: true)])
        let denied = await failure([[hello], [pending, allowed.replacingOccurrences(of: "true", with: "false")]])
        XCTAssertEqual(denied, "Slyy Haven did not allow Writer to use AI. You can allow it in Slyy Haven.")
    }

    func testProblemsAreExplained() async {
        let unpaired = #"{"id":3,"error":{"code":-32007,"message":"x","data":{"configured":false}}}"#
        let expected = [
            ([[hello.replacingOccurrences(of: "haven.v1.1", with: "haven.v2")]],
             "This Slyy Haven speaks another protocol version. Update it."),
            ([[hello], [granted], [unpaired]],
             "Slyy Haven is not connected to your Slyy server. Open Slyy Haven to connect it."),
            ([[hello], [granted], [unpaired.replacingOccurrences(of: "false", with: "true")]],
             "Slyy Haven cannot reach your Slyy server: x"),
            ([[hello], [granted], [started, delta(#""finish":"error","error":{"code":-32006,"message":"overloaded"}"#)]],
             "Slyy Haven: overloaded"),
            ([[hello], ["nonsense"]], "Slyy Haven sent something unreadable."),
            ([[hello], [granted]], "Slyy Haven closed the connection."),
        ]
        for (replies, message) in expected {
            let shown = await failure(replies)
            XCTAssertEqual(shown, message)
        }
    }

    func testADartWithoutASmartModelWritesWithTheFastOne() async throws {
        // Haven after 0.3.3: PROVIDER_ERROR, the hint names Slyyd's code.
        let noSmart = #"{"id":3,"error":{"code":-32006,"message":"Slyyd: not offered","data":{"hint":"CAPABILITY_UNAVAILABLE"}}}"#
        let fastGranted = #"{"id":4,"result":{"status":"granted"}}"#
        let fastStarted = #"{"id":5,"result":{"stream_id":"s1"}}"#
        let replies = [[hello], [granted], [noSmart], [fastGranted], [fastStarted, delta(#""text":"Neu""#), delta(#""finish":"stop""#)]]
        let updates = try await revise(replies) { requests in
            XCTAssertEqual(requests.map { $0["method"] as? String },
                           ["haven/initialize", "grants/request", "chat/stream", "grants/request", "chat/stream"])
            let params = requests.map { $0["params"] as? [String: Any] }
            XCTAssertEqual(params[1]?["classes"] as? [String], ["smart"])
            XCTAssertEqual(params[2]?["class"] as? String, "smart")
            XCTAssertEqual(params[3]?["classes"] as? [String], ["fast"])
            XCTAssertEqual(params[4]?["class"] as? String, "fast")
        }
        XCTAssertEqual(updates, [.note("Writing…"), .note("Writing…"), .text("Neu"), .done(cut: false)])
        // Haven 0.3.3 sends it as SLYYD_UNAVAILABLE with configured; a DART without a fast model either says so.
        let old = #"{"id":3,"error":{"code":-32007,"message":"Slyyd: not offered","data":{"hint":"CAPABILITY_UNAVAILABLE (retriable)","configured":true}}}"#
        let noFast = old.replacingOccurrences(of: #""id":3"#, with: #""id":5"#)
        let shown = await failure([[hello], [granted], [old], [fastGranted], [noFast]])
        XCTAssertEqual(shown, "Your Slyy server offers no AI model for this yet.")
    }

    func testNothingIsSentWithoutHavenOrWhenItIsTooLong() async throws {
        let server = try FakeHaven([[hello]])
        let long = String(repeating: "x", count: Haven.maxDocument + 1)
        for (path, text, message) in [("/tmp/no-haven", "x", "Slyy Haven is not set up on this Mac."),
                                      (String(repeating: "/x", count: 99), "x", "Slyy Haven is not set up on this Mac."),
                                      (server.path, long,
                                       "This text is too long to revise in one go. Select a part of it.")] {
            do {
                for try await _ in Haven(path: path, version: "1").revise(text, instruction: "y") {}
                XCTFail("no error for \(message)")
            } catch {
                XCTAssertEqual(error.localizedDescription, message)
            }
        }
        XCTAssertEqual(server.requests.count, 0)
    }

    func testStoppingClosesTheConnection() async throws {
        let server = try FakeHaven([[hello], [granted], [started, delta(#""text":"a""#)]], staysOpen: true)
        for try await update in Haven(path: server.path, version: "1").revise("x", instruction: "y") {
            if update == .text("a") { break }
        }
        await fulfillment(of: [server.closed], timeout: 5)
    }

    func testAFenceAroundTheAnswerGoes() {
        XCTAssertEqual(Haven.revised("```markdown\n# A\n\nb\n```\n", original: "x\n"), "# A\n\nb\n")
        XCTAssertEqual(Haven.revised("# A", original: "x"), "# A")
        XCTAssertEqual(Haven.revised("```swift\nlet a = 1\n```", original: "x"), "```swift\nlet a = 1\n```")
        let two = "```\na\n```\n\n```\nb\n```"
        XCTAssertEqual(Haven.revised(two, original: "x"), two)
    }
}

/// Answers the n-th request with the lines of `replies[n]`, then closes.
private final class FakeHaven: @unchecked Sendable {
    let path = "/tmp/haven-\(UUID().uuidString.prefix(8)).sock"
    let closed = XCTestExpectation(description: "the client closed the connection")
    private(set) var requests: [[String: Any]] = []

    init(_ replies: [[String]], staysOpen: Bool = false) throws {
        #if canImport(Darwin)
        let listener = socket(AF_UNIX, SOCK_STREAM, 0)
        #else
        let listener = socket(AF_UNIX, Int32(SOCK_STREAM.rawValue), 0)
        #endif
        var address = sockaddr_un()
        address.sun_family = sa_family_t(AF_UNIX)
        withUnsafeMutableBytes(of: &address.sun_path) { $0.copyBytes(from: path.utf8) }
        let bound = withUnsafePointer(to: &address) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                bind(listener, $0, socklen_t(MemoryLayout<sockaddr_un>.size))
            }
        }
        guard bound == 0, listen(listener, 1) == 0 else { throw POSIXError(.EADDRNOTAVAIL) }
        DispatchQueue.global().async { [self] in
            let client = accept(listener, nil, nil)
            let file = FileHandle(fileDescriptor: client, closeOnDealloc: true)
            var waiting = Data()
            for lines in replies {
                while !waiting.contains(10) {
                    let more = file.availableData
                    if more.isEmpty { return }
                    waiting += more
                }
                let request = waiting.prefix { $0 != 10 }
                waiting = Data(waiting.dropFirst(request.count + 1))
                requests.append((try? JSONSerialization.jsonObject(with: request) as? [String: Any]) ?? [:])
                file.write(Data((lines.joined(separator: "\n") + "\n").utf8))
            }
            if staysOpen, file.availableData.isEmpty { closed.fulfill() }
            close(listener)
            unlink(path)
        }
    }
}
