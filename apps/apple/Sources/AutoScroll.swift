import SwiftUI
import UIKit

/// Moves the scroll view it sits in downwards while `running`: as fast as
/// `speed` says (points per second, from the content and visible heights).
/// A finger on the chart pauses it; it goes on from the new place. At the end
/// it stops and sets `running` back to false.
struct AutoScrollDriver: UIViewRepresentable {
    @Binding var running: Bool
    var speed: (_ content: CGFloat, _ visible: CGFloat) -> CGFloat

    func makeUIView(context: Context) -> DriverView {
        let view = DriverView()
        view.isUserInteractionEnabled = false
        view.isAccessibilityElement = false
        return view
    }

    func updateUIView(_ view: DriverView, context: Context) {
        view.speed = speed
        view.onEnd = { running = false }
        view.running = running
    }

    static func dismantleUIView(_ view: DriverView, coordinator: ()) { view.running = false }

    final class DriverView: UIView {
        var speed: (CGFloat, CGFloat) -> CGFloat = { _, _ in 0 }
        var onEnd: () -> Void = {}
        var running = false {
            didSet { if running != oldValue { running ? start() : stop() } }
        }
        private var link: CADisplayLink?
        private var last: CFTimeInterval = 0
        /// The exact position: a step is often less than a pixel, which
        /// UIKit would round away.
        private var exact: CGFloat = 0
        private weak var scroll: UIScrollView?

        private func enclosingScrollView() -> UIScrollView? {
            var view = superview
            while let v = view {
                if let s = v as? UIScrollView { return s }
                view = v.superview
            }
            return nil
        }

        private func start() {
            guard link == nil, window != nil else { return }
            last = 0
            exact = -1000
            let l = CADisplayLink(target: self, selector: #selector(tick))
            l.add(to: .main, forMode: .common)
            link = l
        }

        private func stop() {
            link?.invalidate()
            link = nil
        }

        override func didMoveToWindow() {
            super.didMoveToWindow()
            if window == nil { stop() } else if running { start() }
        }

        @objc private func tick(_ l: CADisplayLink) {
            defer { last = l.timestamp }
            guard let s = scroll ?? enclosingScrollView() else { return }
            scroll = s
            // Hands on the chart: wait.
            guard last > 0, !s.isTracking, !s.isDecelerating else { return }
            let dt = min(0.1, l.timestamp - last)
            let end = s.contentSize.height + s.adjustedContentInset.bottom - s.bounds.height
            if s.contentOffset.y >= end - 0.5 {
                stop()
                let done = onEnd
                DispatchQueue.main.async { done() }
                return
            }
            // Moved by hand (or by the app): go on from there.
            if abs(s.contentOffset.y - exact) > 1 { exact = s.contentOffset.y }
            exact = min(end, exact + speed(s.contentSize.height, s.bounds.height) * dt)
            s.contentOffset.y = exact
        }
    }
}

/// Auto-scroll speed: the chart goes by in the song's length (with a little
/// left at the end); without a length, about a line every two seconds.
enum AutoScrollSpeed {
    static func pointsPerSecond(content: CGFloat, visible: CGFloat, lengthSecs: Int?, fontSize: Double, factor: Double) -> CGFloat {
        let base: CGFloat
        if let secs = lengthSecs, secs > 20 {
            base = max(4, (content - visible * 0.6) / CGFloat(secs))
        } else {
            base = fontSize * 0.6
        }
        return base * factor
    }

    /// What the setting means: the time the chart takes to go by when the
    /// song has a length, else the speed in percent.
    static func describe(_ factor: Double, lengthSecs: Int?) -> (label: LocalizedStringKey, value: String) {
        let f = min(2, max(0.5, factor))
        if let secs = lengthSecs, secs > 20 {
            let t = Int((Double(secs) / f).rounded())
            return ("Scroll time", String(format: "%d:%02d", t / 60, t % 60))
        }
        return ("Speed", "\(Int((f * 100).rounded()))%")
    }

    /// "3:45" → 225.
    static func seconds(_ text: String?) -> Int? {
        guard let parts = text?.split(separator: ":").compactMap({ Int($0) }), !parts.isEmpty else { return nil }
        return parts.reduce(0) { $0 * 60 + $1 }
    }
}

/// Start/stop and the speed setting, for a menu.
struct AutoScrollControls: View {
    @Binding var running: Bool
    @Binding var showingSpeed: Bool

    var body: some View {
        Button { running.toggle() } label: {
            Label(running ? "Stop scrolling" : "Auto-scroll",
                  systemImage: running ? "pause.circle.fill" : "arrow.down.circle")
        }
        .accessibilityHint("The chart scrolls by itself, as fast as the song is long. Touch the chart to pause.")
        Button { showingSpeed = true } label: {
            Label("Scroll speed…", systemImage: "gauge.with.dots.needle.50percent")
        }
    }
}

/// The scroll time readout ("Scroll time 3:40", or percent without a length).
struct ScrollSpeedReadout: View {
    let lengthSecs: Int?
    @AppStorage("gc.scroll.factor") private var factor = 1.0

    var body: some View {
        let d = AutoScrollSpeed.describe(factor, lengthSecs: lengthSecs)
        Readout(label: d.label, value: d.value, size: 15)
    }
}

/// How long the chart takes to go by, and a slider to change it.
struct ScrollSpeedSheet: View {
    let lengthSecs: Int?
    @AppStorage("gc.scroll.factor") private var factor = 1.0
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        let d = AutoScrollSpeed.describe(factor, lengthSecs: lengthSecs)
        NavigationStack {
            VStack(spacing: 20) {
                Readout(label: d.label, value: d.value, size: 34)
                // Logarithmic: halfway is "as long as the song".
                Slider(value: Binding(get: { log2(min(2, max(0.5, factor))) }, set: { factor = pow(2, $0) }), in: -1...1) {
                    Text("Scroll speed")
                } minimumValueLabel: {
                    Image(systemName: "tortoise").accessibilityLabel("Slower")
                } maximumValueLabel: {
                    Image(systemName: "hare").accessibilityLabel("Faster")
                }
                .accessibilityValue(Text(verbatim: d.value))
                Button("As long as the song") { factor = 1 }
                    .disabled(abs(factor - 1) < 0.01)
                Text(lengthSecs == nil
                     ? "This song has no length, so the speed is in percent. Enter its length in the editor to set the time."
                     : "The time the chart takes to go by. Touch the chart to pause.")
                    .font(.footnote).foregroundStyle(.secondary).multilineTextAlignment(.center)
            }
            .padding()
            .navigationTitle("Scroll speed")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() }.bold() } }
        }
        .presentationDetents([.height(330)])
    }
}
