// The browser version in Safari's own engine (WebKit of this Mac), invisible and silent. Used by tools/web-safari.
//   W and H: another page size in points.   web-safari URL "wait 4; tap 40 180; key Escape; js 1+1; shot a.png; mem"      coordinates in points of an 800 x 360 page
import AppKit
import WebKit
let url = URL(string: CommandLine.arguments[1])!, steps = CommandLine.arguments[2].split(separator: ";").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
setvbuf(stdout, nil, _IOLBF, 0)
func say(_ s: String) { print(s) }
final class Runner: NSObject, WKNavigationDelegate, WKScriptMessageHandler {
    var web: WKWebView!, win: NSWindow!, k = 0; let t0 = Date()
    func go() {
        let c = WKWebViewConfiguration(); c.websiteDataStore = .nonPersistent(); c.mediaTypesRequiringUserActionForPlayback = []
        c.userContentController.add(self, name: "log")
        c.userContentController.addUserScript(WKUserScript(source: "for (const k of ['log','warn','error']) { const o = console[k]; console[k] = (...a) => { webkit.messageHandlers.log.postMessage(k + ' ' + a.join(' ')); o(...a); }; } addEventListener('error', (e) => webkit.messageHandlers.log.postMessage('EXCEPTION ' + e.message + ' ' + (e.error?.stack ?? ''))); addEventListener('unhandledrejection', (e) => webkit.messageHandlers.log.postMessage('REJECTED ' + e.reason));", injectionTime: .atDocumentStart, forMainFrameOnly: true))
        let e = ProcessInfo.processInfo.environment; web = WKWebView(frame: NSRect(x: 0, y: 0, width: Double(e["W"] ?? "") ?? 800, height: Double(e["H"] ?? "") ?? 360), configuration: c); web.navigationDelegate = self
        win = NSWindow(contentRect: web.frame, styleMask: .borderless, backing: .buffered, defer: false); win.contentView = web; if web.responds(to: Selector(("_setWindowOcclusionDetectionEnabled:"))) { web.setValue(false, forKey: "windowOcclusionDetectionEnabled") } /* a locked screen would make the page "hidden": 5 FPS */; win.alphaValue = 0.01; win.ignoresMouseEvents = true; win.level = .init(rawValue: -1000); win.collectionBehavior = [.canJoinAllSpaces, .stationary]; win.orderBack(nil)
        web.load(URLRequest(url: url)); poll()
    }
    func userContentController(_ u: WKUserContentController, didReceive m: WKScriptMessage) { let s = "\(m.body)"; if !s.contains("not played") { say("  " + s.prefix(4000)) } }
    func webViewWebContentProcessDidTerminate(_ w: WKWebView) { say("THE PAGE CRASHED at step \(k): \(k > 0 && k <= steps.count ? steps[k - 1] : "loading"), after \(Int(-t0.timeIntervalSinceNow)) s"); exit(9) }
    func webView(_ w: WKWebView, didFail n: WKNavigation!, withError e: Error) { say("load: \(e)"); exit(2) }
    func webView(_ w: WKWebView, didFailProvisionalNavigation n: WKNavigation!, withError e: Error) { say("load: \(e)"); exit(2) }
    func after(_ s: Double, _ f: @escaping () -> Void) { DispatchQueue.main.asyncAfter(deadline: .now() + s, execute: f) }
    func js(_ s: String, _ f: @escaping (String) -> Void) { web.evaluateJavaScript(s) { r, e in f(r.map { "\($0)" } ?? e.map { "error \(($0 as NSError).userInfo["WKJavaScriptExceptionMessage"] ?? $0)" } ?? "nothing") } }
    func poll() { js("document.getElementById('cover')?.hidden && !!globalThis.M ? 'up' : (document.getElementById('say')?.textContent ?? '')") { r in if r == "up" { say(String(format: "first picture after %.1f s", -self.t0.timeIntervalSinceNow)); self.next() } else if r.contains("stopped") || r.contains("cannot") || -self.t0.timeIntervalSinceNow > 40 { say("NOT STARTED: \(r)"); exit(3) } else { self.after(0.3, self.poll) } } }
    func pid() -> pid_t { (web.value(forKey: "_webProcessIdentifier") as? NSNumber)?.int32Value ?? 0 }
    func megabytes() -> Int { var u = rusage_info_v4(); let r = withUnsafeMutablePointer(to: &u) { $0.withMemoryRebound(to: rusage_info_t?.self, capacity: 1) { proc_pid_rusage(pid(), RUSAGE_INFO_V4, $0) } }; return r == 0 ? Int(u.ri_phys_footprint / 1048576) : -1 }
    func next() {
        if k == steps.count { say("all steps done, page uses \(megabytes()) MB"); exit(0) }; let st = steps[k]; k += 1; let p = st.split(separator: " ", maxSplits: 1).map(String.init), a = p.count > 1 ? p[1] : ""
        switch p[0] {
        case "wait": after(Double(a) ?? 1, next)
        case "tap": let v = a.split(separator: " "); js("(()=>{const c=document.getElementById('canvas');const e=(t)=>c.dispatchEvent(new PointerEvent(t,{pointerId:77,pointerType:'\(ProcessInfo.processInfo.environment["TOUCH"] == nil ? "mouse" : "touch")',clientX:\(v[0]),clientY:\(v[1]),button:0,bubbles:true}));e('pointerdown');setTimeout(()=>e('pointerup'),80)})()") { _ in self.after(0.35, self.next) }
        case "key": js("(()=>{for(const t of ['keydown','keyup'])dispatchEvent(new KeyboardEvent(t,{code:'\(a)',key:'\(a)'}))})()") { _ in self.after(0.15, self.next) }
        case "js": js(a) { r in say("js: \(r)"); self.next() }
        case "jsf": js((try? String(contentsOfFile: a, encoding: .utf8)) ?? "0") { r in say("jsf: \(r)"); self.next() }
        case "mem": js("(()=>{const s=M._gdw_stats()>>2;const h=M.HEAPF32;return `${h[s].toFixed(0)} FPS, ${h[s+1].toFixed(1)} ms per picture, longest ${h[s+2].toFixed(1)}, in use ${M._gdw_in_use().toFixed(0)} of ${M.HEAPU8.length/1048576|0} MB, ${document.getElementById('cover').hidden?'playing':document.getElementById('say').textContent}`})()") { r in say("[\(a)] page \(self.megabytes()) MB, \(r)"); self.next() }
        case "shot": web.takeSnapshot(with: nil) { i, _ in if let t = i?.tiffRepresentation, let b = NSBitmapImageRep(data: t)?.representation(using: .png, properties: [:]) { try? b.write(to: URL(fileURLWithPath: a)) }; self.next() }
        default: say("step? \(st)"); next()
        }
    }
}
let awake = ProcessInfo.processInfo.beginActivity(options: [.userInitiated, .latencyCritical], reason: "test") // no App Nap: the window is invisible
let app = NSApplication.shared; app.setActivationPolicy(.prohibited); let r = Runner(); r.go(); app.run()
