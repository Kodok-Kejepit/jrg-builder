// Ikon yang benar-benar diberikan macOS untuk tiap berkas: `uji_ikon_macos berkas...` (dibangun dengan swiftc).
// Mencetak "nama jenis bagian-oranye logo|cuplikan TextEdit|-"; gambarnya disimpan di sebelah berkasnya.
import AppKit
import UniformTypeIdentifiers

// Tanpa ini, dan tanpa `cgImage`, yang terambil lembar kosong: ikon jenis dimuat belakangan.
_ = NSApplication.shared

for p in CommandLine.arguments.dropFirst() {
    let u = URL(fileURLWithPath: p)
    let tipe = (try? u.resourceValues(forKeys: [.contentTypeKey]))?.contentType
    let jenis = tipe?.identifier ?? "?"
    // Finder menggambar cuplikan isi, bukan ikon, untuk semua turunan teks polos.
    let tampil = tipe?.conforms(to: .plainText) ?? false ? "cuplikan" : "logo"
    let pembuka = NSWorkspace.shared.urlsForApplications(toOpen: u).map { $0.deletingPathExtension().lastPathComponent }
    var kotak = NSRect(x: 0, y: 0, width: 256, height: 256)
    guard let gambar = NSWorkspace.shared.icon(forFile: u.path).cgImage(forProposedRect: &kotak, context: nil, hints: nil) else {
        print(u.lastPathComponent, jenis, "TANPA-IKON")
        continue
    }
    let b = NSBitmapImageRep(cgImage: gambar)
    var oranye = 0, terlihat = 0
    for x in 0..<b.pixelsWide { for y in 0..<b.pixelsHigh {
        guard let c = b.colorAt(x: x, y: y)?.usingColorSpace(.deviceRGB), c.alphaComponent > 0.5 else { continue }
        terlihat += 1
        if c.redComponent > 0.58, c.redComponent > c.greenComponent + 0.15, c.greenComponent > c.blueComponent { oranye += 1 }
    } }
    try? b.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: p + ".png"))
    print(u.lastPathComponent, jenis, String(format: "%.2f", terlihat == 0 ? 0 : Double(oranye) / Double(terlihat)),
          tampil, pembuka.contains("TextEdit") ? "TextEdit" : "-", pembuka)
}
