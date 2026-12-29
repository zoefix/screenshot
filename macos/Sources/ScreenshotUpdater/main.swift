import Foundation
import UpdaterKit

exit(await UpdaterCommand.run(Array(ProcessInfo.processInfo.arguments.dropFirst())))
