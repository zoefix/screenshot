import Foundation

/// Divides work among the cores of the processor.
enum Shares {
    /// The results are in the order of the elements.
    static func map<Element: Sendable, Output: Sendable>(
        _ elements: [Element], _ work: @escaping @Sendable (Element) -> Output
    ) async -> [Output] {
        let count = min(ProcessInfo.processInfo.activeProcessorCount, elements.count)
        guard count > 1 else { return elements.map(work) }
        return await withTaskGroup(of: [(index: Int, output: Output)].self) { group in
            for first in 0..<count {
                group.addTask {
                    // Neighbors are often alike, so each share gets some from everywhere.
                    stride(from: first, to: elements.count, by: count).map { (index: $0, output: work(elements[$0])) }
                }
            }
            var outputs = [Output?](repeating: nil, count: elements.count)
            for await share in group {
                for (index, output) in share { outputs[index] = output }
            }
            return outputs.compactMap { $0 }
        }
    }
}
