// Puts a plain window of one colour directly under another process's window, so a capture of
// that window's rectangle shows it over a known backdrop and nothing else.
//
// swift backdrop.swift <pid> <rrggbb> <seconds>
//
// Prints `<window number> <x> <y> <width> <height>` of the pid's largest on-screen window, in
// the global top-left points `screencapture -R` takes, then `ordered` once the window list
// shows the backdrop directly behind it, or `not-ordered` and exits 1.
import AppKit

let args = CommandLine.arguments
guard args.count == 4, let pid = Int32(args[1]), let rgb = UInt32(args[2], radix: 16),
      let seconds = Double(args[3]) else {
    FileHandle.standardError.write("usage: backdrop.swift <pid> <rrggbb> <seconds>\n".data(using: .utf8)!)
    exit(2)
}

func onScreen() -> [[String: Any]] {
    (CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID)
        as? [[String: Any]]) ?? []
}

let target = onScreen()
    .filter { ($0[kCGWindowOwnerPID as String] as? Int32) == pid && ($0[kCGWindowLayer as String] as? Int) == 0 }
    .max { a, b in
        let area = { (w: [String: Any]) -> CGFloat in
            let r = CGRect(dictionaryRepresentation: w[kCGWindowBounds as String] as! CFDictionary) ?? .zero
            return r.width * r.height
        }
        return area(a) < area(b)
    }
guard let target, let number = target[kCGWindowNumber as String] as? Int,
      let bounds = CGRect(dictionaryRepresentation: target[kCGWindowBounds as String] as! CFDictionary) else {
    print("no window for pid \(pid)")
    exit(1)
}
print(number, Int(bounds.minX), Int(bounds.minY), Int(bounds.width), Int(bounds.height))

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
// 40 points of margin on each side; Cocoa's origin is the bottom left of the main screen.
let height = NSScreen.screens[0].frame.height
let frame = NSRect(x: bounds.minX - 40, y: height - bounds.maxY - 40,
                   width: bounds.width + 80, height: bounds.height + 80)
let window = NSWindow(contentRect: frame, styleMask: .borderless, backing: .buffered, defer: false)
window.backgroundColor = NSColor(srgbRed: CGFloat(rgb >> 16 & 0xff) / 255,
                                 green: CGFloat(rgb >> 8 & 0xff) / 255,
                                 blue: CGFloat(rgb & 0xff) / 255, alpha: 1)
window.hasShadow = false
window.order(.below, relativeTo: number)

DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) {
    let list = onScreen().compactMap { $0[kCGWindowNumber as String] as? Int }
    if let at = list.firstIndex(of: number), at + 1 < list.count, list[at + 1] == window.windowNumber {
        print("ordered")
    } else {
        print("not-ordered")
        exit(1)
    }
    fflush(stdout)
}
DispatchQueue.main.asyncAfter(deadline: .now() + seconds) { exit(0) }
app.run()
