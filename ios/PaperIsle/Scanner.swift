import AVFoundation
import SwiftUI
import VisionKit

struct Scanner: UIViewControllerRepresentable {
    let onResult: (String?) -> Void

    static func requestCamera() async -> Bool {
        guard DataScannerViewController.isSupported else { return false }
        let granted = await AVCaptureDevice.requestAccess(for: .video)
        return granted && DataScannerViewController.isAvailable
    }

    func makeCoordinator() -> Coordinator { Coordinator(onResult: onResult) }

    func makeUIViewController(context: Context) -> DataScannerViewController {
        let scanner = DataScannerViewController(
            recognizedDataTypes: [.barcode(symbologies: [.qr])],
            qualityLevel: .balanced,
            recognizesMultipleItems: false,
            isHighlightingEnabled: true
        )
        scanner.delegate = context.coordinator
        let coordinator = context.coordinator
        Task { @MainActor in
            do { try scanner.startScanning() }
            catch { coordinator.finish(nil, in: scanner) }
        }
        return scanner
    }

    func updateUIViewController(_ controller: DataScannerViewController, context: Context) {}

    static func dismantleUIViewController(_ controller: DataScannerViewController, coordinator: Coordinator) {
        controller.stopScanning()
    }

    @MainActor final class Coordinator: NSObject, DataScannerViewControllerDelegate {
        private var onResult: ((String?) -> Void)?
        init(onResult: @escaping (String?) -> Void) { self.onResult = onResult }

        func finish(_ result: String?, in scanner: DataScannerViewController) {
            scanner.stopScanning()
            onResult?(result)
            onResult = nil
        }

        func dataScanner(
            _ scanner: DataScannerViewController, didAdd addedItems: [RecognizedItem],
            allItems: [RecognizedItem]
        ) {
            for case .barcode(let barcode) in addedItems {
                if let text = barcode.payloadStringValue {
                    finish(text, in: scanner)
                    return
                }
            }
        }

        func dataScanner(
            _ scanner: DataScannerViewController, becameUnavailableWithError error: DataScannerViewController.ScanningUnavailable
        ) {
            finish(nil, in: scanner)
        }
    }
}
