import SwiftUI
import WriterKit

/// The Markdown text with its syntax in the brand's colours: headings, quotes and code in the headings colour,
/// links, list marks and emphasis in the link colour. Without a brand, the system accent colour.
struct MarkdownEditor: NSViewRepresentable {
    @Binding var text: String
    let brand: Brand?

    func makeNSView(context: Context) -> NSScrollView {
        let scroll = NSTextView.scrollableTextView()
        guard let view = scroll.documentView as? NSTextView else { return scroll }
        view.delegate = context.coordinator
        view.isRichText = false
        view.allowsUndo = true
        view.isAutomaticQuoteSubstitutionEnabled = false
        view.isAutomaticDashSubstitutionEnabled = false
        view.textContainerInset = NSSize(width: 8, height: 10)
        return scroll
    }

    func updateNSView(_ scroll: NSScrollView, context: Context) {
        context.coordinator.parent = self
        guard let view = scroll.documentView as? NSTextView else { return }
        if view.string != text {
            view.string = text
        }
        Self.colour(view, brand: brand)
    }

    func makeCoordinator() -> Coordinator {
        Coordinator(parent: self)
    }

    final class Coordinator: NSObject, NSTextViewDelegate {
        var parent: MarkdownEditor

        init(parent: MarkdownEditor) {
            self.parent = parent
        }

        func textDidChange(_ notification: Notification) {
            guard let view = notification.object as? NSTextView else { return }
            parent.text = view.string
            MarkdownEditor.colour(view, brand: parent.brand)
        }
    }

    /// Colours the whole text again (Markdown marks span lines, e.g. code fences); in dark mode the brand's
    /// colours are lightened so dark ones stay readable.
    static func colour(_ view: NSTextView, brand: Brand?) {
        guard let storage = view.textStorage else { return }
        let dark = view.effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
        func tone(_ hex: String?) -> NSColor {
            let colour = hex.map { NSColor(hex: $0) } ?? .controlAccentColor
            return dark ? colour.blended(withFraction: 0.45, of: .white) ?? colour : colour
        }
        let (primary, secondary) = (tone(brand?.primary), tone(brand?.secondary))
        let plain: [NSAttributedString.Key: Any] = [.font: NSFont.monospacedSystemFont(ofSize: 14, weight: .regular),
                                                    .foregroundColor: NSColor.textColor]
        let bold = NSFont.monospacedSystemFont(ofSize: 14, weight: .bold)
        storage.beginEditing()
        storage.setAttributes(plain, range: NSRange(location: 0, length: storage.length))
        for (range, mark) in Markdown.marks(storage.string) {
            switch mark {
            case .heading:
                storage.addAttributes([.foregroundColor: primary, .font: bold], range: range)
            case .quote:
                storage.addAttribute(.foregroundColor, value: primary, range: range)
            case .code:
                storage.addAttributes([.foregroundColor: primary, .backgroundColor: primary.withAlphaComponent(0.1)],
                                      range: range)
            case .listMarker:
                storage.addAttributes([.foregroundColor: secondary, .font: bold], range: range)
            case .emphasis, .link:
                storage.addAttribute(.foregroundColor, value: secondary, range: range)
            }
        }
        storage.endEditing()
        view.typingAttributes = plain
    }
}
