import MovieKit
import ScreenshotKit
import SwiftUI

/// What the result will be: its format, its size, how fast it plays and how it sounds.
struct MovieInspector: View {
    private static let scales: [Double] = [1, 0.75, 0.5, 0.25]
    private static let speeds: [Double] = [0.5, 1, 1.25, 1.5, 2, 4]
    private static let limits: [Int64] = [10, 25, 50, 100]

    let model: MovieModel

    var body: some View {
        @Bindable var model = model
        let isAnimation = model.job.format.isAnimation, hasSound = (model.summary?.sounds ?? 0) > 0
        Form {
            Section(L("movie.format")) {
                Picker(L("movie.format"), selection: format) {
                    ForEach(MovieJob.Format.allCases.filter { $0 != .m4a || hasSound }, id: \.self) { Text($0.name).tag($0) }
                }
                .labelsHidden()
                Footnote(L("movie.format.\(model.job.format.rawValue)"))
            }
            if model.job.format != .m4a {
                Section(L("movie.picture")) {
                    Picker(L("editor.size"), selection: scale) {
                        ForEach(Self.scales, id: \.self) { Text(verbatim: sizeText($0)).tag($0) }
                    }
                    Picker(L("record.rate"), selection: $model.job.framesPerSecond) {
                        if !isAnimation { Text(L("movie.rate.original")).tag(Int?.none) }
                        ForEach(isAnimation ? [10, 15, 20, 25] : [30, 24, 15], id: \.self) { Text(verbatim: "\($0)").tag(Int?.some($0)) }
                    }
                    if isAnimation { ValueSlider(title: L("studio.style.quality"), value: quality, range: 10...100, text: L("studio.value.percent", Int(quality.wrappedValue))) }
                }
            }
            Section(L("movie.playing")) {
                Picker(L("movie.speed"), selection: $model.job.speed) {
                    ForEach(Self.speeds, id: \.self) { Text(verbatim: $0.formatted() + "×").tag($0) }
                }
                if hasSound, !isAnimation { sounds }
            }
            if !isAnimation, model.job.format != .m4a {
                Section {
                    Picker(L("movie.limit"), selection: $model.job.largestSize) {
                        Text(L("movie.limit.none")).tag(Int64?.none)
                        ForEach(Self.limits, id: \.self) { Text(verbatim: "\($0) MB").tag(Int64?.some($0 * 1_000_000)) }
                    }
                } footer: {
                    Footnote(L("movie.limit.note"))
                }
            }
        }
        .formStyle(.grouped)
        .environment(\.isNarrow, true)
        .disabled(model.phase != .ready || model.progress != nil)
        .glides(with: model.job.format)
    }

    /// One slider for each sound that was recorded.
    @ViewBuilder private var sounds: some View {
        let count = model.summary?.sounds ?? 0
        ForEach(0..<count, id: \.self) { index in
            let name = count == 1 ? L("movie.volume") : L(index == 0 ? "record.systemSound" : "record.microphone")
            ValueSlider(title: name, value: volume(index), range: 0...150, text: L("studio.value.percent", Int(volume(index).wrappedValue)))
        }
    }

    private func sizeText(_ scale: Double) -> String {
        guard let summary = model.summary else { return "" }
        return "\(Int(Double(summary.width) * scale)) × \(Int(Double(summary.height) * scale))"
    }

    private var format: Binding<MovieJob.Format> {
        Binding { model.job.format } set: { new in
            var job = model.job
            job.format = new
            job.framesPerSecond = new.isAnimation ? 15 : nil
            if new.isAnimation, let width = model.summary?.width, width > 1200 { job.width = width / 2 } else if !new.isAnimation { job.width = nil }
            if new.isAnimation || new == .m4a { job.largestSize = nil }
            model.job = job
        }
    }

    private var scale: Binding<Double> {
        let full = Double(model.summary?.width ?? 1)
        return Binding {
            let share = Double(model.job.width ?? Int(full)) / full
            return Self.scales.min { abs($0 - share) < abs($1 - share) } ?? 1
        } set: { model.job.width = $0 == 1 ? nil : Int((full * $0).rounded()) }
    }

    private var quality: Binding<Double> { Binding { (model.job.quality * 100).rounded() } set: { model.job.quality = $0 / 100 } }

    private func volume(_ index: Int) -> Binding<Double> {
        Binding {
            index < model.job.volumes.count ? model.job.volumes[index] * 100 : 100
        } set: { new in
            var volumes = (0..<(model.summary?.sounds ?? 0)).map { $0 < model.job.volumes.count ? model.job.volumes[$0] : 1 }
            // Full volume is easy to find again.
            volumes[index] = abs(new - 100) < 4 ? 1 : new.rounded() / 100
            model.job.volumes = volumes.allSatisfy { $0 == 1 } ? [] : volumes
        }
    }
}

extension MovieJob.Format {
    var name: String {
        switch self {
        case .h264: "MP4 (H.264)"
        case .hevc: "MP4 (HEVC)"
        case .gif: "GIF"
        case .webp: "WebP"
        case .apng: "APNG"
        case .m4a: L("movie.format.sound")
        }
    }
}
