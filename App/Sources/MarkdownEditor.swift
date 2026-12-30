import SwiftUI
import WriterKit

/// A part of the text as it was when the user asked Haven.
struct Passage: Identifiable {
    let id = UUID()
    let range: NSRange
    let text: String
    let isWhole: Bool
}

extension ViewHandle<NSTextView> {
    /// The selected text, or all of it when nothing is selected.
    var passage: Passage? {
        guard let view else { return nil }
        let all = view.string as NSString
        let selected = view.selectedRange()
        let range = selected.length == 0 ? NSRange(location: 0, length: all.length) : selected
        return Passage(range: range, text: all.substring(with: range), isWhole: range.length == all.length)
    }

    /// One edit, which Undo takes back. False, and no change, if the passage is no longer as it was.
    func replace(_ passage: Passage, with text: String) -> Bool {
        guard let view, let all = view.string as NSString?, NSMaxRange(passage.range) <= all.length,
              all.substring(with: passage.range) == passage.text else { return false }
        view.insertText(text, replacementRange: passage.range)
        return true
    }
}

/// The Markdown text with its syntax in the brand's colours: headings, quotes and code in the headings colour,
/// links, list marks and emphasis in the link colour. Without a brand, the system accent colour.
struct MarkdownEditor: NSViewRepresentable {
    @Binding var text: String
    let brand: Brand?
    let handle: ViewHandle<NSTextView>

    func makeNSView(context: Context) -> NSScrollView {
        let scroll = NSTextView.scrollableTextView()
        guard let view = scroll.documentView as? NSTextView else { return scroll }
        view.delegate = context.coordinator
        handle.view = view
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

    func makeCoordinator() -> Coordinator { Coordinator() }

    final class Coordinator: NSObject, NSTextViewDelegate {
        /// Set by every update, the first right after the view is made.
        var parent: MarkdownEditor?

        func textDidChange(_ notification: Notification) {
            guard let view = notification.object as? NSTextView else { return }
            parent?.text = view.string
            MarkdownEditor.colour(view, brand: parent?.brand)
        }
    }

    /// Colours the whole text again (Markdown marks span lines, e.g. code fences).
    static func colour(_ view: NSTextView, brand: Brand?) {
        guard let storage = view.textStorage else { return }
        let primary = brand.map { readable($0.primary) } ?? .controlAccentColor
        let secondary = brand.map { readable($0.secondary) } ?? .controlAccentColor
        let tint = brand.map { readable($0.primary, alpha: 0.12) } ?? .controlAccentColor.withAlphaComponent(0.12)
        let plain: [NSAttributedString.Key: Any] = [.font: NSFont.monospacedSystemFont(ofSize: 14, weight: .regular),
                                                    .foregroundColor: NSColor.textColor]
        let bold = NSFont.monospacedSystemFont(ofSize: 14, weight: .bold)
        storage.beginEditing()
        storage.setAttributes(plain, range: NSRange(location: 0, length: storage.length))
        for (range, mark) in Markdown.marks(storage.string) {
            let style: [NSAttributedString.Key: Any] = switch mark {
            case .heading: [.foregroundColor: primary, .font: bold]
            case .quote: [.foregroundColor: primary]
            case .code: [.foregroundColor: primary, .backgroundColor: tint]
            case .listMarker: [.foregroundColor: secondary, .font: bold]
            case .emphasis, .link: [.foregroundColor: secondary]
            }
            storage.addAttributes(style, range: range)
        }
        storage.endEditing()
        view.typingAttributes = plain
    }

    /// A brand colour that stays readable in dark and light mode, switching with the appearance: a dark colour
    /// is lightened on the dark background, a light one darkened on the light background.
    static func readable(_ hex: String, alpha: CGFloat = 1) -> NSColor {
        let colour = NSColor(hex: hex)
        return NSColor(name: nil) { appearance in
            let luma = 0.2126 * colour.redComponent + 0.7152 * colour.greenComponent + 0.0722 * colour.blueComponent
            let dark = appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
            let toned = dark && luma < 0.45 ? colour.blended(withFraction: 0.5, of: .white)
                : !dark && luma > 0.6 ? colour.blended(withFraction: 0.4, of: .black) : colour
            return (toned ?? colour).withAlphaComponent(alpha)
        }
    }
}
