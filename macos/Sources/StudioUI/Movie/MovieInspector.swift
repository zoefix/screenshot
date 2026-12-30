import MovieKit
import ScreenshotKit
import SwiftUI

/// What the result will be: its format, its size, how fast it plays and how it sounds.
struct MovieInspector: View {
    private static let scales: [Double] = [1, 0.75, 0.5, 0.25]
    private static let speeds: [Double] = [0.5, 1, 1.25, 1.5, 2, 4]
    private static let limits: [Int64] = [10, 25, 50, 100]

    let model: MovieModel
    @Environment(Studio.self) private var studio

    var body: some View {
        @Bindable var model = model
        let kind = model.job.format, isAnimation = kind.isAnimation, hasSound = (model.summary?.sounds ?? 0) > 0
        Form {
            Section {
                Picker(L("movie.format"), selection: format) {
                    ForEach(MovieJob.Format.allCases.filter { !$0.isSound || hasSound }, id: \.self) { Text($0.name).tag($0) }
                }
            } footer: {
                Footnote(L("movie.format.\(model.job.format.rawValue)"))
            }
            if !kind.isSound {
                Section(L("movie.picture")) {
                    Picker(L("editor.size"), selection: $model.share) {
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
            if !kind.isSound {
                Section {
                    Picker(L("studio.style.style"), selection: $model.style) {
                        ForEach(OutputStyle.allCases.reversed().filter { $0 != .transparent || kind.hasTransparency }, id: \.self) {
                            Text(L("movie.style.\($0.rawValue)")).tag($0)
                        }
                    }
                    PresetMenu(style: $model.style) { $0 != .transparent || kind.hasTransparency }
                    if model.style == .backdrop {
                        BackdropRow()
                        RatioRow()
                        WatermarkRow()
                    }
                } footer: {
                    if model.style != .plain { Footnote(L("movie.style.note")) }
                }
            }
            if !isAnimation, !kind.isSound, kind != .proRes {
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
        .glides(with: model.style)
        .onChange(of: studio.preferences.look(for: model.style)) { model.followSettings() }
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
        guard model.summary != nil else { return "" }
        let size = model.fullSize
        return "\(Int((Double(size.width) * scale).rounded())) × \(Int((Double(size.height) * scale).rounded()))"
    }

    private var format: Binding<MovieJob.Format> {
        Binding { model.job.format } set: { new in
            var job = model.job
            let wasAnimation = job.format.isAnimation
            job.format = new
            if new.isAnimation != wasAnimation { job.framesPerSecond = new.isAnimation ? 15 : nil }
            if new.isAnimation || new.isSound || new == .proRes { job.largestSize = nil }
            model.job = job
            if new.isAnimation != wasAnimation { model.share = new.isAnimation && model.fullSize.width > 1200 ? 0.5 : 1 }
            // Round corners need something behind them where nothing can be seen through.
            if model.style == .transparent, !new.hasTransparency, !new.isSound { model.style = .backdrop }
        }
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
        case .mov: "MOV (HEVC)"
        case .proRes: "MOV (ProRes)"
        case .gif: "GIF"
        case .webp: "WebP"
        case .apng: "APNG"
        case .m4a: L("movie.soundOnly", "M4A")
        case .wav: L("movie.soundOnly", "WAV")
        }
    }
}
