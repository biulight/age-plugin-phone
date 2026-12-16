import CoreImage
import XCTest
@testable import PhoneIdentityCore

final class QRResponseImageTests: XCTestCase {
    func testResponseHasFourOpaqueWhiteModulesAndUnchangedCenter() throws {
        let context = CIContext(options: [.useSoftwareRenderer: true])
        func raster(_ image: CIImage) -> [UInt8] {
            let side = Int(image.extent.width)
            var bytes = [UInt8](repeating: 0, count: side * side * 4)
            context.render(image, toBitmap: &bytes, rowBytes: side * 4, bounds: image.extent,
                           format: .RGBA8, colorSpace: CGColorSpaceCreateDeviceRGB())
            return bytes
        }
        let response = Data((0..<261).map { UInt8($0 % 251) })
        for chunk in [QRFraming.defaultChunkBytes, 44] {
            for frame in try QRFraming.fragment(response, chunkBytes: chunk) {
                let filter = try XCTUnwrap(CIFilter(name: "CIQRCodeGenerator"))
                filter.setValue(Data(frame.utf8), forKey: "inputMessage")
                filter.setValue("L", forKey: "inputCorrectionLevel")
                let original = try XCTUnwrap(filter.outputImage)
                let image = QRResponseImage.withQuietZone(original)
                let side = Int(image.extent.width)
                XCTAssertEqual(image.extent.width, image.extent.height)
                XCTAssertEqual(side, Int(original.extent.width) + 6)
                let pixels = raster(image)
                let source = raster(original)
                for y in 0..<side {
                    let row = y * side * 4
                    if y >= 3 && y < side - 3 {
                        let start = (y - 3) * (side - 6) * 4
                        XCTAssertTrue(pixels[(row + 12)..<(row + (side - 3) * 4)]
                            .elementsEqual(source[start..<(start + (side - 6) * 4)]))
                    }
                    for x in 0..<side where min(x, y, side - x - 1, side - y - 1) < 4 {
                        let offset = row + x * 4
                        XCTAssertTrue(pixels[offset..<(offset + 4)].allSatisfy { $0 == 255 })
                    }
                }
                XCTAssertEqual(pixels[(4 * side + 4) * 4], 0)
            }
        }
    }
}
