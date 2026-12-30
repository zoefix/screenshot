import AppKit

/// Where the captures go. All of them are equally large, and as many as fit are next to each other.
nonisolated struct HistoryLayout: Equatable {
    static let margin: CGFloat = 20
    static let gap: CGFloat = 12
    static let rowGap: CGFloat = 16
    /// Between two days.
    static let dayGap: CGFloat = 26
    static let headerHeight: CGFloat = 38
    /// Room for the name and the time below a picture.
    static let captionHeight: CGFloat = 40
    private static let smallestWidth: CGFloat = 176
    private static let proportion: CGFloat = 0.72

    let columns: Int
    let itemWidth: CGFloat

    init(width: CGFloat) {
        let room = max(width - 2 * Self.margin, Self.smallestWidth)
        columns = max(1, Int((room + Self.gap) / (Self.smallestWidth + Self.gap)))
        itemWidth = ((room - Self.gap * CGFloat(columns - 1)) / CGFloat(columns)).rounded(.down)
    }

    /// Of the part with the picture.
    static func pictureHeight(forWidth width: CGFloat) -> CGFloat { (width * proportion).rounded() }

    var itemHeight: CGFloat { Self.pictureHeight(forWidth: itemWidth) + Self.captionHeight }

    @MainActor
    static func make() -> NSCollectionViewLayout {
        NSCollectionViewCompositionalLayout { _, environment in
            let layout = HistoryLayout(width: environment.container.effectiveContentSize.width)
            let whole = NSCollectionLayoutDimension.fractionalWidth(1)
            let row = NSCollectionLayoutGroup.horizontal(
                layoutSize: NSCollectionLayoutSize(
                    widthDimension: whole, heightDimension: .absolute(layout.itemHeight)),
                subitem: NSCollectionLayoutItem(
                    layoutSize: NSCollectionLayoutSize(widthDimension: whole, heightDimension: .fractionalHeight(1))),
                count: layout.columns)
            row.interItemSpacing = .fixed(gap)
            let section = NSCollectionLayoutSection(group: row)
            section.interGroupSpacing = rowGap
            section.contentInsets = NSDirectionalEdgeInsets(top: 0, leading: margin, bottom: dayGap, trailing: margin)
            section.boundarySupplementaryItems = [NSCollectionLayoutBoundarySupplementaryItem(
                layoutSize: NSCollectionLayoutSize(widthDimension: whole, heightDimension: .absolute(headerHeight)),
                elementKind: NSCollectionView.elementKindSectionHeader, alignment: .top)]
            return section
        }
    }
}
