import AVFoundation
import CoreGraphics
import ScreenshotKit

/// What the user allows the app to use, and what there is to be used.
enum Permissions {
    static var current: RecorderPermissions {
        // Whether the user has refused or was never asked, the system does not say about the keys.
        RecorderPermissions(microphone: state(of: .audio), camera: state(of: .video), keys: CGPreflightListenEventAccess() ? .granted : .unknown)
    }

    private static func state(of type: AVMediaType) -> AskedPermission {
        switch AVCaptureDevice.authorizationStatus(for: type) {
        case .authorized: .granted
        case .notDetermined: .unknown
        default: .denied
        }
    }

    static var devices: CaptureDevices {
        CaptureDevices(cameras: connected([.builtInWideAngleCamera, .external], .video), microphones: connected([.microphone], .audio))
    }

    private static func connected(_ types: [AVCaptureDevice.DeviceType], _ media: AVMediaType) -> [CaptureDevice] {
        AVCaptureDevice.DiscoverySession(deviceTypes: types, mediaType: media, position: .unspecified).devices.map {
            CaptureDevice(id: $0.uniqueID, name: $0.localizedName)
        }
    }
}
