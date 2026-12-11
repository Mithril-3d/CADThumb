import AppKit
import Foundation
import CoreGraphics
import QuickLookThumbnailing

@objc(ThumbnailProvider)
final class ThumbnailProvider: QLThumbnailProvider {
    override func provideThumbnail(
        for request: QLFileThumbnailRequest,
        _ handler: @escaping (QLThumbnailReply?, Error?) -> Void
    ) {
        let maxDim = max(request.maximumSize.width, request.maximumSize.height)
        let targetPx = UInt32(max(64, min(1024, Int(ceil(maxDim * request.scale)))))

        var raw = CadThumbImage(pixels: nil, len: 0, width: 0, height: 0)
        let rc = request.fileURL.path.withCString { cPath in
            cadthumb_render_file(cPath, targetPx, &raw)
        }

        guard rc == 0, let pixels = raw.pixels, raw.len > 0, raw.width > 0, raw.height > 0 else {
            let err = NSError(
                domain: "io.github.mithril3d.CADThumb",
                code: Int(rc),
                userInfo: [NSLocalizedDescriptionKey: "CADThumb failed to render thumbnail."]
            )
            handler(nil, err)
            return
        }

        let data = Data(bytes: pixels, count: raw.len)
        let width = Int(raw.width)
        let height = Int(raw.height)
        cadthumb_free_image(raw)

        guard let provider = CGDataProvider(data: data as CFData),
              let cgImage = CGImage(
                  width: width,
                  height: height,
                  bitsPerComponent: 8,
                  bitsPerPixel: 32,
                  bytesPerRow: width * 4,
                  space: CGColorSpaceCreateDeviceRGB(),
                  bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.last.rawValue),
                  provider: provider,
                  decode: nil,
                  shouldInterpolate: true,
                  intent: .defaultIntent
              )
        else {
            let err = NSError(
                domain: "io.github.mithril3d.CADThumb",
                code: -3,
                userInfo: [NSLocalizedDescriptionKey: "Failed to create CGImage from RGBA buffer."]
            )
            handler(nil, err)
            return
        }

        let ctxSize = request.maximumSize
        let reply = QLThumbnailReply(contextSize: ctxSize) { () -> Bool in
            guard let ctx = NSGraphicsContext.current?.cgContext else {
                return false
            }
            ctx.interpolationQuality = .high
            ctx.draw(cgImage, in: CGRect(origin: .zero, size: ctxSize))
            return true
        }
        handler(reply, nil)
    }
}
