import SwiftUI

@main
struct PaperIsleApp: App {
    @Environment(\.scenePhase) private var scenePhase
    @State private var library = Library()

    var body: some Scene {
        WindowGroup {
            Home(library: library)
                .task(id: scenePhase == .active ? library.connection?.token : nil) {
                    if scenePhase == .active { await library.watch() }
                }
        }
    }
}

struct Home: View {
    let library: Library
    @State private var confirmRemoval = false

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 24) {
                    if library.connection == nil {
                        Pairing(library: library)
                    } else if let check = library.check {
                        Island().frame(maxWidth: 340)
                        Text("在 Mac 上确认配对").font(.title2.bold())
                        Text(check)
                            .font(.system(size: 44, weight: .medium, design: .monospaced))
                            .tracking(6).foregroundStyle(Color.accentColor)
                            .accessibilityIdentifier("check")
                        Text("请核对两端的数字，在 Mac 上点「确认配对」。")
                            .foregroundStyle(.secondary).multilineTextAlignment(.center)
                        Button("取消配对") { library.disconnect() }
                    } else {
                        shelf
                    }
                    if let message = library.message {
                        Text(message).font(.callout).foregroundStyle(.secondary)
                            .multilineTextAlignment(.center).accessibilityIdentifier("message")
                    }
                }
                .frame(maxWidth: 480)
                .padding(.horizontal, 26)
                .padding(.top, 26)
                .padding(.bottom, 36)
                .frame(maxWidth: .infinity)
            }
            .scrollDismissesKeyboard(.interactively)
            .background(LinearGradient(
                colors: [Color.accentColor.opacity(0.065), Color(uiColor: .systemBackground)],
                startPoint: .top, endPoint: .center
            ))
            .toolbar(.hidden, for: .navigationBar)
            .safeAreaInset(edge: .top) { header }
            .confirmationDialog("断开与 Mac 的连接？", isPresented: $confirmRemoval, titleVisibility: .visible) {
                Button("断开并移除副本", role: .destructive) { library.disconnect() }
                Button("取消", role: .cancel) {}
            } message: {
                Text("清除这部 iPhone 上的连接和文稿副本。原稿仍保留在 Mac 上。")
            }
            .navigationDestination(for: Book.self) { Reader(book: $0) }
        }
    }

    private var header: some View {
        HStack(spacing: 7) {
            Image(systemName: "paperplane.fill").foregroundStyle(Color.accentColor)
            Text("纸屿").font(.title3.weight(.semibold))
            Spacer()
            if library.connection != nil && library.check == nil {
                Menu {
                    Button("刷新书架", systemImage: "arrow.clockwise") {
                        Task { await library.refresh() }
                    }
                    .disabled(library.busy)
                    Button("断开连接", systemImage: "link.badge.minus", role: .destructive) {
                        confirmRemoval = true
                    }
                } label: {
                    HStack(spacing: 6) {
                        Circle().fill(library.online ? .green : .gray).frame(width: 7, height: 7)
                        Text(library.online ? "Mac 已连接" : "离线").font(.subheadline)
                        Image(systemName: "chevron.down").font(.caption2.bold())
                    }
                    .frame(minHeight: 44)
                    .foregroundStyle(.secondary)
                }
                .accessibilityIdentifier("connection")
            }
        }
        .padding(.horizontal, 26)
        .frame(height: 50)
        .background(.bar)
    }

    @ViewBuilder private var shelf: some View {
        Text("书架").font(.largeTitle.bold()).frame(maxWidth: .infinity, alignment: .leading)
        if let book = library.book {
            NavigationLink(value: book) {
                VStack(alignment: .leading, spacing: 16) {
                    Island().padding(.horizontal, 12)
                    Text(book.name).font(.title2.bold()).multilineTextAlignment(.leading)
                    HStack {
                        Label("已下载", systemImage: "checkmark.circle")
                            .font(.footnote).foregroundStyle(.secondary)
                        Spacer()
                        Label("打开阅读", systemImage: "book").font(.subheadline.weight(.medium))
                            .foregroundStyle(Color.accentColor)
                    }
                }
                .padding(22)
                .background(Color.accentColor.opacity(0.075), in: RoundedRectangle(cornerRadius: 22))
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityIdentifier("book")
        } else {
            Island()
            Text("等待 Mac 分享文稿").font(.title2.bold())
            Text("在 Mac 上打开一篇 Markdown 文稿，前往「设置」中的「连接 iPhone」，点「分享当前文稿」。")
                .multilineTextAlignment(.center).lineSpacing(5).foregroundStyle(.secondary)
        }
        if !library.online {
            Button("重新连接") { Task { await library.refresh() } }.disabled(library.busy)
            Text("若 Mac 已重新生成连接码，请从右上角断开后再配对。")
                .font(.footnote).foregroundStyle(.secondary)
        }
    }
}

private struct Pairing: View {
    let library: Library
    @State private var input = ""
    @State private var scanning = false
    @FocusState private var typing: Bool

    var body: some View {
        VStack(spacing: 0) {
            Island().frame(maxWidth: 344).padding(.bottom, 26)
            Text("连接你的 Mac").font(.largeTitle.bold())
            Text("在 Mac 上打开纸屿，前往「设置」中的\n「连接 iPhone」，生成连接码。")
                .foregroundStyle(.primary.opacity(0.65)).lineSpacing(5)
                .multilineTextAlignment(.center).padding(.top, 12)
            Button {
                typing = false
                Task {
                    if await Scanner.requestCamera() {
                        scanning = true
                    } else {
                        cameraUnavailable()
                    }
                }
            } label: {
                Label("扫码连接", systemImage: "qrcode.viewfinder")
                    .font(.headline).frame(maxWidth: .infinity).frame(minHeight: 40)
            }
            .buttonStyle(.borderedProminent)
            .buttonBorderShape(.roundedRectangle(radius: 15))
            .padding(.top, 36)
            HStack(spacing: 14) {
                Rectangle().frame(height: 1).foregroundStyle(.quaternary)
                Text("或输入连接码").font(.footnote).foregroundStyle(.secondary).fixedSize()
                Rectangle().frame(height: 1).foregroundStyle(.quaternary)
            }
            .padding(.vertical, 22)
            HStack(spacing: 8) {
                TextField("输入或粘贴完整连接码", text: $input)
                    .keyboardType(.asciiCapable).textInputAutocapitalization(.never)
                    .autocorrectionDisabled().submitLabel(.go).focused($typing)
                    .onSubmit { connect(input) }.accessibilityIdentifier("code")
                if library.busy {
                    ProgressView().frame(width: 44)
                } else {
                    Button { connect(input) } label: {
                        Image(systemName: "arrow.right.circle.fill").font(.system(size: 30))
                            .frame(width: 44, height: 48)
                    }
                    .accessibilityLabel("用连接码配对")
                    .disabled(input.trimmingCharacters(in: .whitespaces).isEmpty)
                }
            }
            .padding(.leading, 16).padding(.trailing, 5).frame(minHeight: 54)
            .background(Color(uiColor: .secondarySystemBackground), in: RoundedRectangle(cornerRadius: 15))
            .overlay(RoundedRectangle(cornerRadius: 15).stroke(typing ? Color.accentColor : .clear, lineWidth: 1.5))
        }
        .disabled(library.busy)
        .sheet(isPresented: $scanning) {
            NavigationStack {
                Scanner { code in
                    scanning = false
                    if let code { connect(code) } else { cameraUnavailable() }
                }
                .navigationTitle("扫描 Mac 上的二维码")
                .navigationBarTitleDisplayMode(.inline)
                .toolbar { Button("取消") { scanning = false } }
            }
        }
    }

    private func connect(_ code: String) {
        typing = false
        Task { await library.pair(code) }
    }

    private func cameraUnavailable() {
        library.message = "相机不可用，请输入连接码，或在系统设置中允许纸屿使用相机。"
    }
}
