import SwiftUI

// The musician's reference: keys and the circle of fifths, scales, intervals,
// chords, notation and tunings – built by the Rust core, searchable.

struct ReferenceView: View {
    @State private var query = ""
    @Environment(\.dismiss) private var dismiss

    private var lang: String { Locale.current.language.languageCode?.identifier ?? "en" }

    var body: some View {
        let sections = musicReference(lang: lang, query: query)
        NavigationStack {
            Group {
                if query.trimmingCharacters(in: .whitespaces).isEmpty {
                    List(sections, id: \.id) { section in
                        NavigationLink {
                            ReferenceSectionView(section: section)
                        } label: {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(verbatim: section.title).font(.headline)
                                Text(verbatim: section.intro).font(.caption).foregroundStyle(.secondary)
                            }
                        }
                    }
                } else if sections.isEmpty {
                    ContentUnavailableView.search(text: query)
                } else {
                    // Search: every entry found, under its chapter.
                    ScrollView {
                        LazyVStack(alignment: .leading, spacing: 20) {
                            ForEach(sections, id: \.id) { section in
                                Text(verbatim: section.title).font(.title2.bold()).accessibilityAddTraits(.isHeader)
                                ForEach(section.items, id: \.id) { ReferenceItemView(item: $0) }
                            }
                        }
                        .padding()
                    }
                }
            }
            .searchable(text: $query, prompt: "Search: dorian, drop d, maj7, fermata…")
            .navigationTitle("Music reference")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } }
            }
        }
    }
}

struct ReferenceSectionView: View {
    let section: RefSection

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 24) {
                Text(verbatim: section.intro).foregroundStyle(.secondary)
                ForEach(section.items, id: \.id) { ReferenceItemView(item: $0) }
            }
            .padding()
            .frame(maxWidth: 900, alignment: .leading)
        }
        .navigationTitle(Text(verbatim: section.title))
    }
}

struct ReferenceItemView: View {
    let item: RefItem

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(verbatim: item.title).font(.title3.bold()).accessibilityAddTraits(.isHeader)
            Text(verbatim: item.text).fixedSize(horizontal: false, vertical: true)
            if item.visual == "circle_of_fifths" {
                CircleOfFifths(rows: Array(item.table.dropFirst()))
                    .frame(maxWidth: 360)
                    .frame(maxWidth: .infinity)
            }
            if !item.keys.isEmpty {
                KeyboardView(keys: Array(item.keys), width: 280)
            }
            if let head = item.table.first, item.visual != "circle_of_fifths" {
                ScrollView(.horizontal, showsIndicators: true) {
                    Grid(alignment: .leading, horizontalSpacing: 16, verticalSpacing: 6) {
                        GridRow {
                            ForEach(Array(head.enumerated()), id: \.offset) { _, h in
                                Text(verbatim: h).font(.subheadline.bold())
                            }
                        }
                        Divider()
                        ForEach(Array(item.table.dropFirst().enumerated()), id: \.offset) { _, row in
                            GridRow {
                                ForEach(Array(row.enumerated()), id: \.offset) { _, cell in
                                    Text(verbatim: cell).font(.subheadline)
                                }
                            }
                            .accessibilityElement(children: .combine)
                        }
                    }
                    .padding(.vertical, 4)
                }
            }
        }
    }
}

/// The circle of fifths: majors outside, relative minors inside, signatures in the middle.
struct CircleOfFifths: View {
    let rows: [[String]]

    var body: some View {
        Canvas { ctx, size in
            let side = min(size.width, size.height)
            let c = CGPoint(x: size.width / 2, y: size.height / 2)
            let rOut = side * 0.47, rMid = side * 0.33, rIn = side * 0.2
            for r in [rOut, rMid, rIn] {
                ctx.stroke(Path(ellipseIn: CGRect(x: c.x - r, y: c.y - r, width: r * 2, height: r * 2)),
                           with: .color(.secondary.opacity(0.5)), lineWidth: 1)
            }
            for (i, row) in rows.prefix(12).enumerated() {
                let a = Double(i) / 12 * 2 * .pi - .pi / 2
                let b = a + .pi / 12
                var spoke = Path()
                spoke.move(to: CGPoint(x: c.x + cos(b) * rIn, y: c.y + sin(b) * rIn))
                spoke.addLine(to: CGPoint(x: c.x + cos(b) * rOut, y: c.y + sin(b) * rOut))
                ctx.stroke(spoke, with: .color(.secondary.opacity(0.5)), lineWidth: 1)
                func at(_ r: Double) -> CGPoint { CGPoint(x: c.x + cos(a) * r, y: c.y + sin(a) * r) }
                if row.count >= 3 {
                    ctx.draw(Text(verbatim: row[0]).font(.system(size: side * 0.05, weight: .semibold)), at: at((rOut + rMid) / 2))
                    ctx.draw(Text(verbatim: row[1]).font(.system(size: side * 0.036)).foregroundStyle(Color.chord), at: at((rMid + rIn) / 2))
                    ctx.draw(Text(verbatim: row[2]).font(.system(size: side * 0.028)).foregroundStyle(.secondary), at: at(rIn * 0.62))
                }
            }
        }
        .aspectRatio(1, contentMode: .fit)
        .accessibilityElement()
        .accessibilityLabel("Circle of fifths")
        .accessibilityValue(Text(verbatim: rows.map { $0.prefix(2).joined(separator: " / ") }.joined(separator: ", ")))
    }
}
