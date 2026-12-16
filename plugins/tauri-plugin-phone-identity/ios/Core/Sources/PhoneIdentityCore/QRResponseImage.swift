import CoreImage

package enum QRResponseImage {
    // CIQRCodeGenerator supplies one white module. Include three more in
    // the image so the four-module border survives dark mode and resizing.
    package static func withQuietZone(_ symbol: CIImage) -> CIImage {
        let bounds = symbol.extent.insetBy(dx: -3, dy: -3)
        return symbol.composited(over: CIImage(color: .white).cropped(to: bounds))
    }
}
