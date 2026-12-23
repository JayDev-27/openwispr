// Renders the Open Wispr logo into the app icon and the menu-bar template icon.
import AppKit
let bars: [(CGFloat, CGFloat, CGFloat, CGFloat)] = [(345,351,84,555),(464.5,604,84,246),(584,443,84,366),(702.5,604,84,246),(823,351,85,555)]
func draw(_ px: Int, _ path: String, tile: Bool) {
  let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: px, pixelsHigh: px, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
  NSGraphicsContext.saveGraphicsState(); NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
  let s = CGFloat(px)
  var span = s * 0.86
  if tile {
    let r = NSRect(x: s*0.0977, y: s*0.0977, width: s*0.8046, height: s*0.8046)
    NSColor.white.setFill(); NSBezierPath(roundedRect: r, xRadius: s*0.18, yRadius: s*0.18).fill(); span = s*0.42
    NSColor(srgbRed: 19/255, green: 15/255, blue: 26/255, alpha: 1).setFill()
  } else { NSColor.black.setFill() }
  let k = span/563
  for (x,y,w,h) in bars { let r = NSRect(x: s/2+(x-626.5)*k, y: s/2-(y+h-628.5)*k, width: w*k, height: h*k); NSBezierPath(roundedRect: r, xRadius: w*k/2, yRadius: w*k/2).fill() }
  NSGraphicsContext.restoreGraphicsState()
  try! rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: path))
}
let out = CommandLine.arguments[1]
try? FileManager.default.createDirectory(atPath: out+"/icon.iconset", withIntermediateDirectories: true)
for n in [16,32,128,256,512] { draw(n, "\(out)/icon.iconset/icon_\(n)x\(n).png", tile: true); draw(n*2, "\(out)/icon.iconset/icon_\(n)x\(n)@2x.png", tile: true) }
draw(1024, out+"/icon.png", tile: true); draw(36, out+"/tray.png", tile: false)
