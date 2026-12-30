import Foundation

/// A camera or a microphone.
public struct CaptureDevice: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    public var name: String

    public init(id: String, name: String) {
        self.id = id
        self.name = name
    }
}

/// What is connected right now.
public struct CaptureDevices: Codable, Sendable, Equatable {
    public var cameras: [CaptureDevice]
    public var microphones: [CaptureDevice]

    public init(cameras: [CaptureDevice] = [], microphones: [CaptureDevice] = []) {
        self.cameras = cameras
        self.microphones = microphones
    }
}

/// What the user has allowed so far.
public struct RecorderPermissions: Codable, Sendable, Equatable {
    public var microphone: AskedPermission
    public var camera: AskedPermission
    public var keys: AskedPermission

    public init(microphone: AskedPermission, camera: AskedPermission, keys: AskedPermission) {
        self.microphone = microphone
        self.camera = camera
        self.keys = keys
    }
}
