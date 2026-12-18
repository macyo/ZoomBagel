// Render both Finder resolutions using macOS system fonts.
import AppKit

let width = 660, height = 452
let purple = NSColor(srgbRed: 0.46, green: 0.20, blue: 0.91, alpha: 1)
let ink = NSColor(srgbRed: 0.16, green: 0.11, blue: 0.27, alpha: 1)
let muted = NSColor(srgbRed: 0.32, green: 0.28, blue: 0.41, alpha: 1)

func center(_ text: String, y: CGFloat, size: CGFloat, weight: NSFont.Weight, color: NSColor) {
    let attrs: [NSAttributedString.Key: Any] = [
        .font: NSFont.systemFont(ofSize: size, weight: weight), .foregroundColor: color
    ]
    let label = NSAttributedString(string: text, attributes: attrs)
    label.draw(at: NSPoint(x: (660 - label.size().width) / 2, y: 452 - y - label.size().height / 2))
}

for scale in [1, 2] {
    let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: width * scale,
        pixelsHigh: height * scale, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true,
        isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    bitmap.size = NSSize(width: width, height: height)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)!
    let rect = NSRect(origin: .zero, size: bitmap.size)
    let lavender = NSColor(srgbRed: 0.94, green: 0.92, blue: 1, alpha: 1)
    NSGradient(starting: lavender, ending: .white)!.draw(in: rect, angle: 90)
    center("Install ZoomBagel", y: 44, size: 29, weight: .bold, color: ink)
    center("Drag ZoomBagel to Applications, then open it from there.",
           y: 80, size: 16, weight: .regular, color: muted)

    let arrow = NSBezierPath()
    arrow.lineWidth = 9
    arrow.lineCapStyle = .round
    arrow.lineJoinStyle = .round
    arrow.move(to: NSPoint(x: 265, y: 265))
    arrow.line(to: NSPoint(x: 395, y: 265))
    arrow.move(to: NSPoint(x: 367, y: 293))
    arrow.line(to: NSPoint(x: 395, y: 265))
    arrow.line(to: NSPoint(x: 367, y: 237))
    purple.setStroke()
    arrow.stroke()
    purple.withAlphaComponent(0.14).setFill()
    NSRect(x: 56, y: 165, width: 548, height: 1).fill()
    NSGraphicsContext.restoreGraphicsState()
    let file = scale == 1 ? "install.png" : "install@2x.png"
    try bitmap.representation(using: .png, properties: [:])!.write(
        to: URL(fileURLWithPath: CommandLine.arguments[1]).appendingPathComponent(file))
}
