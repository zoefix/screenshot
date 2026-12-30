import Foundation
import IOKit.ps

/// Whether there is power for something that nobody is waiting for.
nonisolated enum PowerSupply {
    /// Percent.
    private static let least = 20

    /// Always true at the mains and on a Mac without a battery.
    static var isAmple: Bool {
        guard let snapshot = IOPSCopyPowerSourcesInfo()?.takeRetainedValue(),
              let supply = IOPSGetProvidingPowerSourceType(snapshot)?.takeUnretainedValue(),
              supply as String == kIOPSBatteryPowerValue,
              let list = IOPSCopyPowerSourcesList(snapshot)?.takeRetainedValue() else { return true }
        let sources = list as [CFTypeRef]
        return sources.allSatisfy { source in
            let details = IOPSGetPowerSourceDescription(snapshot, source)?.takeUnretainedValue() as? [String: Any]
            guard let details, details[kIOPSTypeKey] as? String == kIOPSInternalBatteryType,
                  let level = details[kIOPSCurrentCapacityKey] as? Int, let full = details[kIOPSMaxCapacityKey] as? Int
            else { return true }
            return level * 100 >= full * least
        }
    }
}
