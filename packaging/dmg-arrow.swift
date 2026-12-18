// Keep the installation hint visible even when Finder suppresses backgrounds.
import AppKit

let icon = NSImage(size: NSSize(width: 512, height: 512), flipped: false) { _ in
    let arrow = NSBezierPath()
    arrow.lineWidth = 46
    arrow.lineCapStyle = .round
    arrow.lineJoinStyle = .round
    arrow.move(to: NSPoint(x: 60, y: 256))
    arrow.line(to: NSPoint(x: 452, y: 256))
    arrow.move(to: NSPoint(x: 320, y: 388))
    arrow.line(to: NSPoint(x: 452, y: 256))
    arrow.line(to: NSPoint(x: 320, y: 124))
    NSColor(srgbRed: 0.56, green: 0.31, blue: 1, alpha: 1).setStroke()
    arrow.stroke()
    return true
}
guard NSWorkspace.shared.setIcon(icon, forFile: CommandLine.arguments[1], options: []) else {
    fatalError("Could not set the installation guide icon")
}
