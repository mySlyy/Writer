import SwiftUI
import WebKit
import WriterKit

/// The preview's web view, for the PDF export.
final class PreviewHandle {
    weak var webView: WKWebView?
}

/// The rendered page. A new brand reloads it; typing only replaces the body, so the scroll position stays.
struct PreviewView: NSViewRepresentable {
    let markdown: String
    let title: String
    let brand: Brand?
    let baseURL: URL?
    let handle: PreviewHandle

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> WKWebView {
        let view = WKWebView()
        view.navigationDelegate = context.coordinator
        handle.webView = view
        return view
    }

    func updateNSView(_ view: WKWebView, context: Context) {
        let state = context.coordinator
        if state.page == nil || state.look?.brand != brand || state.look?.title != title {
            view.loadHTMLString(PageTemplate.html(markdown: markdown, title: title, brand: brand, fonts: BrandLibrary.fonts),
                                baseURL: baseURL?.deletingLastPathComponent())
            (state.page, state.look) = (markdown, (brand, title))
        } else if state.page != markdown, let json = try? JSONEncoder().encode(Markdown.html(markdown)) {
            let script = "document.querySelector('main').innerHTML = \(String(decoding: json, as: UTF8.self))"
            view.evaluateJavaScript(script, completionHandler: nil)
            state.page = markdown
        }
    }

    final class Coordinator: NSObject, WKNavigationDelegate {
        var page: String?
        /// The brand and title the page was loaded with.
        var look: (brand: Brand?, title: String)?

        /// Links open in the browser, not in the preview.
        func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
                     decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
            if action.navigationType == .linkActivated, let url = action.request.url {
                NSWorkspace.shared.open(url)
                decisionHandler(.cancel)
            } else {
                decisionHandler(.allow)
            }
        }
    }
}
