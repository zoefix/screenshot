import Darwin

/// The Mac this runs on.
public enum Machine {
    /// Virtual machines have no hardware for the models of the system, and not every version of macOS can do without it.
    public static let isVirtual: Bool = {
        var value: Int32 = 0, size = MemoryLayout<Int32>.size
        return sysctlbyname("kern.hv_vmm_present", &value, &size, nil, 0) == 0 && value == 1
    }()
}
