import Foundation

/// Seam for Slyy Haven, the local assistant (not connected yet). The writer will ask it to work on the text;
/// until Haven ships, `HavenUnavailable` answers and the app shows no Haven actions.
public protocol HavenAssistant {
    var isAvailable: Bool { get }
    /// Haven's version of `markdown` for an instruction ("shorten", "translate to German", …).
    func revise(_ markdown: String, instruction: String) async throws -> String
}

public struct HavenError: Error, Equatable {
    public let message: String
}

/// The stand-in until Haven ships: never available, no networking.
public struct HavenUnavailable: HavenAssistant {
    public init() {}

    public var isAvailable: Bool { false }

    public func revise(_ markdown: String, instruction: String) async throws -> String {
        throw HavenError(message: "Slyy Haven is not connected yet.")
    }
}
