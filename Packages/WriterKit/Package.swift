// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "WriterKit",
    platforms: [.macOS(.v14)],
    products: [.library(name: "WriterKit", targets: ["WriterKit"])],
    targets: [
        .target(name: "WriterKit"),
        .testTarget(name: "WriterKitTests", dependencies: ["WriterKit"]),
    ]
)
