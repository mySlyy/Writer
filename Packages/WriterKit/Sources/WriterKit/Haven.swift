import Foundation

/// What went wrong with Slyy Haven, in words for the user.
public struct HavenError: LocalizedError, Equatable {
    let message: String
    public var errorDescription: String? { message }

    static let closed = HavenError(message: "Slyy Haven closed the connection.")
    static let noModel = HavenError(message: "Your Slyy server offers no AI model for this yet.")
}

extension HavenError {
    /// A JSON-RPC error from Haven (codes: haven.v1 `x-errors`; `data.hint`: Slyyd's own code, whatever Haven's).
    init(_ error: [String: Any]) {
        let data = error["data"] as? [String: Any], reason = error["message"] as? String ?? "unknown error"
        switch error["code"] as? Int {
        case _ where (data?["hint"] as? String ?? "").hasPrefix("CAPABILITY_UNAVAILABLE"): self = .noModel
        case -32001: message = "This Slyy Haven speaks another protocol version. Update it."
        case -32003: message = "Slyy Haven did not allow Writer to use AI. You can allow it in Slyy Haven."
        case -32005: message = "The AI budget is used up."
        case -32007: message = data?["configured"] as? Bool != false ? "Slyy Haven cannot reach your Slyy server: \(reason)"
            : "Slyy Haven is not connected to your Slyy server. Open Slyy Haven to connect it."
        default: message = "Slyy Haven: \(reason)"
        }
    }
}

/// How a revision goes on: what is happening, more of the text, the end (`cut`: at its length limit).
public enum HavenUpdate: Equatable, Sendable {
    case note(String), text(String), done(cut: Bool)
}

/// Slyy Haven, the one way from Slyy apps to the user's DART: haven.v1 over a socket on this Mac. Haven asks the user
/// for permission and holds the connection; Writer has no keys and calls no model.
public struct Haven: Sendable {
    /// Longer texts are not sent: a revision that long is no edit.
    static let maxDocument = 512 * 1024
    private static let system = """
        You revise Markdown documents. Apply the instruction to the document and reply with the complete revised \
        Markdown only: no introduction, no explanation, no code fence around it. Keep the document's language, \
        structure and formatting unless the instruction asks otherwise.
        """
    let path: String
    let version: String

    public init(path: String, version: String) {
        (self.path, self.version) = (path, version)
    }

    /// The revision of `markdown`, as it is written. Ending the iteration closes the connection; Haven then stops too.
    public func revise(_ markdown: String, instruction: String) -> AsyncThrowingStream<HavenUpdate, Error> {
        AsyncThrowingStream { updates in
            DispatchQueue.global(qos: .userInitiated).async {
                do {
                    let haven = try HavenConnection(path: path)
                    updates.onTermination = { _ in haven.stop() }
                    try revise(markdown, instruction, over: haven) { updates.yield($0) }
                    updates.finish()
                } catch {
                    updates.finish(throwing: error)
                }
            }
        }
    }

    private func revise(_ markdown: String, _ instruction: String, over haven: HavenConnection,
                        tell: (HavenUpdate) -> Void) throws {
        guard markdown.utf8.count <= Self.maxDocument else {
            throw HavenError(message: "This text is too long to revise in one go. Select a part of it.")
        }
        let app = ["name": "Slyy Writer", "version": version]
        let hello = try haven.call("haven/initialize", ["protocol": "haven.v1", "app": app, "capabilities": [:]])
        guard (hello["protocol"] as? String ?? "").components(separatedBy: ".").prefix(2) == ["haven", "v1"]
        else { throw HavenError(["code": -32001]) }
        let user = "Instruction: \(instruction)\n\nDocument:\n\(markdown)"
        let messages = [["role": "system", "content": Self.system], ["role": "user", "content": user]]
        var started: [String: Any]?
        // A DART without a smart model yet: its fast one writes the revision (asking the user for it first).
        for modelClass in ["smart", "fast"] where started == nil {
            let grant = try haven.call("grants/request", ["classes": [modelClass]])
            if grant["status"] as? String == "pending" {
                tell(.note("Allow Slyy Writer in the window of Slyy Haven."))
                let decision = try haven.next("grants/decided", "request_id", grant["request_id"] as? String)
                guard decision["allowed"] as? Bool == true else { throw HavenError(["code": -32003]) }
            }
            tell(.note("Writing…"))
            do {
                started = try haven.call("chat/stream", ["class": modelClass, "messages": messages, "max_tokens": 8192])
            } catch let error as HavenError where error == .noModel && modelClass == "smart" {}
        }
        var finish: String?
        while finish == nil {
            let delta = try haven.next("chat/delta", "stream_id", started?["stream_id"] as? String)
            if let text = delta["text"] as? String, !text.isEmpty { tell(.text(text)) }
            finish = delta["finish"] as? String
            if let error = delta["error"] as? [String: Any] { throw HavenError(error) }
        }
        guard finish == "stop" || finish == "length" else { throw HavenError.closed }
        tell(.done(cut: finish == "length"))
    }

    /// The answer as the new text: a code fence around all of it taken off, its end as the original's.
    public static func revised(_ answer: String, original: String) -> String {
        var text = answer.trimmed
        let lines = text.components(separatedBy: "\n")
        let fences = lines.filter { $0.trimmed.hasPrefix("```") }
        if fences.count == 2, ["```", "```markdown", "```md"].contains(lines[0].trimmed), lines.last?.trimmed == "```" {
            text = lines.dropFirst().dropLast().joined(separator: "\n").trimmed
        }
        return text + (original.hasSuffix("\n") ? "\n" : "")
    }
}
