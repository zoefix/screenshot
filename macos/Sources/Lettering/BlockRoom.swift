import CoreGraphics

/// How far the translation of a block may reach: translations are often longer than what they replace.
public nonisolated enum BlockRoom {
    /// What stays free between a block and the next one, in points.
    private static let gap: CGFloat = 6

    /// `areas` are the boxes of all blocks, `containers` what each of them stands on: a button, a card, a cell. Nothing
    /// reaches out of its container, over another block or beyond `bounds`.
    public static func rooms(for areas: [CGRect], containers: [CGRect?], alignments: [BlockAlignment], in bounds: CGRect) -> [CGRect] {
        areas.indices.map { index in
            let area = areas[index], container = containers[index].map { $0.intersection(bounds) } ?? bounds
            // The same air on the other side as on the one where the text begins, but not too much of it.
            let air = min(max(min(area.minX - container.minX, container.maxX - area.maxX), 0), 16)
            var left = container.minX + min(air, max(area.minX - container.minX, 0)), right = container.maxX - min(air, max(container.maxX - area.maxX, 0))
            var bottom = container.maxY - min(max(area.minY - container.minY, 0), 10)
            for (other, neighbor) in areas.enumerated() where other != index {
                if neighbor.minY < area.maxY, neighbor.maxY > area.minY {
                    if neighbor.minX >= area.maxX - 1 { right = min(right, neighbor.minX - gap) }
                    if neighbor.maxX <= area.minX + 1 { left = max(left, neighbor.maxX + gap) }
                } else if neighbor.minY >= area.maxY - 1, neighbor.minX < right, neighbor.maxX > area.minX {
                    bottom = min(bottom, neighbor.minY - gap / 2)
                }
            }
            // The place of the original is its own in any case.
            left = min(left, area.minX)
            right = max(right, area.maxX)
            bottom = max(bottom, area.maxY)
            return switch alignments[index] {
            case .leading: CGRect(x: area.minX, y: area.minY, width: right - area.minX, height: bottom - area.minY)
            case .trailing: CGRect(x: left, y: area.minY, width: area.maxX - left, height: bottom - area.minY)
            case .center:
                // Stays in the middle, so the nearer side decides.
                { half in CGRect(x: area.midX - half, y: area.minY, width: 2 * half, height: bottom - area.minY) }(min(area.midX - left, right - area.midX))
            }
        }
    }
}
