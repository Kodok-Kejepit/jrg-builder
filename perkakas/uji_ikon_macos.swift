// Ikon yang benar-benar diberikan macOS untuk tiap berkas: `swift uji_ikon_macos.swift berkas...`
// Mencetak "nama jenis bagian-oranye" dan menyimpan gambarnya di sebelah berkasnya.
import AppKit
import UniformTypeIdentifiers

for p in CommandLine.arguments.dropFirst() {
    let u = URL(fileURLWithPath: p)
    let jenis = (try? u.resourceValues(forKeys: [.contentTypeKey]))?.contentType?.identifier ?? "?"
    let b = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: 128, pixelsHigh: 128, bitsPerSample: 8, samplesPerPixel: 4,
                             hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: b)
    NSWorkspace.shared.icon(forFile: p).draw(in: NSRect(x: 0, y: 0, width: 128, height: 128))
    NSGraphicsContext.current?.flushGraphics()
    var oranye = 0, terlihat = 0
    for x in 0..<128 { for y in 0..<128 {
        guard let c = b.colorAt(x: x, y: y), c.alphaComponent > 0.5 else { continue }
        terlihat += 1
        if c.redComponent > 0.58, c.redComponent > c.greenComponent + 0.15, c.greenComponent > c.blueComponent { oranye += 1 }
    } }
    try? b.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: p + ".png"))
    print(u.lastPathComponent, jenis, String(format: "%.2f", terlihat == 0 ? 0 : Double(oranye) / Double(terlihat)))
}
