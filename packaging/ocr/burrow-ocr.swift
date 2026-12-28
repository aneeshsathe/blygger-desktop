// burrow-ocr: the text in one image, read on this Mac with Apple's Vision
// framework, for Burrow's Post › Scan Text… (crates/blyg-app/src/scan_text/).
//
//   burrow-ocr <image>
//
// Prints one JSON object on stdout:
//
//   {"text": "<the lines, one per line>",
//    "lines": [{"text": "…", "confidence": 0.98,
//               "x": 0.1, "y": 0.2, "w": 0.5, "h": 0.04}, …]}
//
// Each line's box is a fraction of the image, from its top-left corner (Vision
// counts from the bottom; this flips it). The lines come in Vision's order.
//
// Exit status: 0 with the JSON (no lines when the image holds no text), 2 on
// bad usage, 3 when the file can't be read as an image, 4 when Vision fails.
// A failure prints one short line on stderr.
//
// It reads the one file it is given and nothing else: no network (Vision's
// text recognition runs on the device), and it writes no files.
//
// Built by crates/blyg-app/build.rs (for `cargo run` and the tests) and by
// scripts/bundle.sh (into Burrow.app/Contents/Helpers/), both with `swiftc -O`.
import CoreGraphics
import Foundation
import ImageIO
import Vision

func fail(_ message: String, _ code: Int32) -> Never {
  FileHandle.standardError.write(("burrow-ocr: " + message + "\n").data(using: .utf8)!)
  exit(code)
}

let args = CommandLine.arguments
guard args.count == 2, !args[1].hasPrefix("-") else {
  fail("usage: burrow-ocr <image>", 2)
}
let path = args[1]
let url = URL(fileURLWithPath: path)

guard let source = CGImageSourceCreateWithURL(url as CFURL, nil),
  CGImageSourceGetCount(source) > 0,
  let image = CGImageSourceCreateImageAtIndex(source, 0, nil)
else {
  fail("can't read \(url.lastPathComponent) as an image", 3)
}

// The orientation the file was taken in (a phone's photo is often stored on
// its side), so Vision reads the text the right way up.
var orientation = CGImagePropertyOrientation.up
if let props = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
  let raw = props[kCGImagePropertyOrientation] as? UInt32,
  let o = CGImagePropertyOrientation(rawValue: raw)
{
  orientation = o
}

let request = VNRecognizeTextRequest()
request.recognitionLevel = .accurate
request.usesLanguageCorrection = true

// The person's preferred languages, those Vision can read, in their order;
// Vision's own default (English) when none of them is one.
if #available(macOS 12.0, *) {
  let supported = (try? request.supportedRecognitionLanguages()) ?? []
  var chosen: [String] = []
  for preferred in Locale.preferredLanguages {
    let base = preferred.split(separator: "-").first.map(String.init) ?? preferred
    let match =
      supported.first { $0.caseInsensitiveCompare(preferred) == .orderedSame }
      ?? supported.first { $0.split(separator: "-").first.map(String.init) == base }
    if let m = match, !chosen.contains(m) {
      chosen.append(m)
    }
  }
  if !chosen.isEmpty {
    request.recognitionLanguages = chosen
  }
}

let handler = VNImageRequestHandler(cgImage: image, orientation: orientation, options: [:])
do {
  try handler.perform([request])
} catch {
  fail("Vision couldn't read the image: \(error.localizedDescription)", 4)
}

var lines: [[String: Any]] = []
for observation in request.results ?? [] {
  guard let best = observation.topCandidates(1).first else { continue }
  let box = observation.boundingBox
  lines.append([
    "text": best.string,
    "confidence": Double(best.confidence),
    "x": Double(box.minX),
    "y": Double(1 - box.maxY),
    "w": Double(box.width),
    "h": Double(box.height),
  ])
}

let text = lines.compactMap { $0["text"] as? String }.joined(separator: "\n")
let out: [String: Any] = ["text": text, "lines": lines]
guard let data = try? JSONSerialization.data(withJSONObject: out, options: [.sortedKeys])
else {
  fail("couldn't write the result", 4)
}
FileHandle.standardOutput.write(data)
FileHandle.standardOutput.write("\n".data(using: .utf8)!)
