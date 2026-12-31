import SwiftUI
import WriterKit

extension Haven {
    /// Haven's socket in the folder that all Slyy apps share.
    static var onThisMac: Haven {
        let shared = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: "W5FXZ96W6V.ai.slyy")
        let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String
        return Haven(path: shared?.appendingPathComponent("haven.sock").path ?? "", version: version ?? "")
    }

    /// Opens the Haven that comes with Writer. It puts itself into Applications, or hands over to the one there
    /// unless that is older: the first Slyy app installs Haven, and all others use the same one.
    static func open() {
        NSWorkspace.shared.open(Bundle.main.bundleURL.appendingPathComponent("Contents/Helpers/Slyy Haven.app"))
    }
}

/// Revise with Haven: what should change, the revision as it is written, and Replace. The document stays as it is
/// until then.
struct RevisionView: View {
    let passage: Passage
    let editor: ViewHandle<NSTextView>
    @Environment(\.dismiss) private var dismiss
    @State private var instruction = ""
    @State private var answer = ""
    @State private var note = "Runs on your Slyy server. Nothing changes until you choose Replace."
    @State private var isProblem = false
    @State private var work: Task<Void, Never>?
    @State private var isDone = false

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(passage.isWhole ? "What should change in the whole document?" : "What should change in the selected text?")
                .font(.headline)
            HStack {
                TextField("Instruction", text: $instruction, prompt: Text("Make it shorter and friendlier"))
                    .onSubmit(revise)
                Button("Revise", action: revise)
                    .disabled(work != nil || instruction.trimmed.isEmpty)
            }
            HStack {
                ProgressView()
                    .controlSize(.small)
                    .opacity(work == nil ? 0 : 1)
                Text(note)
                    .foregroundStyle(isProblem ? .red : .secondary)
                if isProblem {
                    Button("Open Slyy Haven") { Haven.open() }
                }
            }
            ScrollView {
                Text(answer)
                    .font(.body.monospaced())
                    .textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(8)
            }
            .background(.background.secondary, in: .rect(cornerRadius: 6))
            .defaultScrollAnchor(.bottom)
            .accessibilityLabel("Revision")
            HStack {
                Spacer()
                Button(work == nil ? "Close" : "Stop", role: .cancel) {
                    if let work { work.cancel() } else { dismiss() }
                }
                    .keyboardShortcut(.cancelAction)
                Button("Replace", action: replace)
                    .buttonStyle(.borderedProminent)
                    .disabled(!isDone)
            }
        }
        .padding(20)
        .frame(minWidth: 560, minHeight: 420)
        .onDisappear { work?.cancel() }
    }

    private func revise() {
        guard work == nil, !instruction.trimmed.isEmpty else { return }
        (answer, isDone, isProblem, note) = ("", false, false, "Connecting to Slyy Haven…")
        work = Task {
            do {
                for try await update in Haven.onThisMac.revise(passage.text, instruction: instruction) { show(update) }
                if Task.isCancelled { note = "Stopped. The document is unchanged." }
            } catch {
                (note, isProblem) = (error.localizedDescription, true)
            }
            work = nil
        }
    }

    private func show(_ update: HavenUpdate) {
        switch update {
        case .note(let text): note = text
        case .text(let text): answer += text
        case .done(let cut):
            isDone = !answer.trimmed.isEmpty
            note = cut ? "The answer reached its length limit and may be cut off. Check it before you choose Replace."
                : isDone ? "Done. Undo takes the replacement back." : "Haven sent no revision."
        }
    }

    private func replace() {
        if editor.replace(passage, with: Haven.revised(answer, original: passage.text)) {
            dismiss()
        } else {
            (note, isProblem) = ("The document has changed since you asked. Close this and choose Revise again.", true)
        }
    }
}
