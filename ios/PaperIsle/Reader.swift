import SwiftUI

struct Reader: View {
    let book: Book
    @AppStorage("readerSize") private var fontSize = 19.0
    @AppStorage("readingPosition") private var savedPosition = ""
    @State private var position: Int?
    @State private var lines: [String] = []
    @ScaledMetric private var scale: CGFloat = 1

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 7) {
                ForEach(lines.indices, id: \.self) { index in
                    line(lines[index]).id(index)
                }
            }
            .scrollTargetLayout()
            .padding(.horizontal, 24).padding(.vertical, 16)
            .textSelection(.enabled)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .scrollPosition(id: $position, anchor: .top)
        .onAppear {
            lines = book.text.components(separatedBy: "\n")
            let saved = savedPosition.components(separatedBy: ":")
            if saved.count == 2, saved[0] == book.id.uuidString,
               let index = Int(saved[1]), lines.indices.contains(index) {
                position = index
            }
        }
        .onChange(of: position) { _, index in
            if let index { savedPosition = "\(book.id.uuidString):\(index)" }
        }
        .environment(\.openURL, OpenURLAction { _ in .discarded })
        .navigationTitle(book.name)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            Menu {
                Picker("字号", selection: $fontSize) {
                    Text("小").tag(16.0)
                    Text("标准").tag(19.0)
                    Text("大").tag(22.0)
                    Text("特大").tag(26.0)
                }
            } label: {
                Label("阅读字号", systemImage: "textformat.size")
            }
        }
    }

    // Keep Markdown blocks selectable and local. Never load embedded images or HTML.
    private func line(_ raw: String) -> some View {
        let level = raw.prefix(while: { $0 == "#" }).count
        let heading = (1...6).contains(level) && raw.dropFirst(level).first == " "
        let quote = raw.hasPrefix("> ")
        let content = heading ? String(raw.dropFirst(level + 1)) : quote ? String(raw.dropFirst(2)) : raw
        let styled = try? AttributedString(
            markdown: content,
            options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace, failurePolicy: .returnPartiallyParsedIfPossible)
        )
        let size = fontSize * scale * (heading ? (level == 1 ? 1.55 : 1.22) : 1)
        return Text(styled ?? AttributedString(content))
            .font(.system(size: size, weight: heading ? .bold : .regular, design: .serif))
            .foregroundStyle(quote ? .secondary : .primary)
            .lineSpacing(size * 0.37)
            .padding(.leading, quote ? 14 : 0)
            .overlay(alignment: .leading) { if quote { Capsule().fill(Color.accentColor).frame(width: 3) } }
            .padding(.top, heading ? 12 : 0)
    }
}
