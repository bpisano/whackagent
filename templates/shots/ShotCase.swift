import XCTest

/// Base for whackagent PR screenshot tests.
/// Generated tests (`Generated/`, git-ignored) subclass it: one test method per screen state.
class ShotCase: XCTestCase {
    override func setUpWithError() throws {
        continueAfterFailure = false
    }

    /// Attaches a full-screen shot named `<screen>-<state>`.
    @MainActor
    func snap(_ name: String) {
        let shot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        shot.name = name
        shot.lifetime = .keepAlways
        add(shot)
    }

    /// Attaches a shot of one element only, named `<part>-<variant>`.
    @MainActor
    func snap(_ name: String, of element: XCUIElement) {
        let shot = XCTAttachment(screenshot: element.screenshot())
        shot.name = name
        shot.lifetime = .keepAlways
        add(shot)
    }

    /// Shakes the simulator (a debug menu behind a shake): `wa-shake` around the run does it.
    @MainActor
    func shake() {
        let udid = ProcessInfo.processInfo.environment["SIMULATOR_UDID"] ?? "any"
        let flag = "/tmp/wa-shake/\(udid)"
        FileManager.default.createFile(atPath: flag, contents: nil)
        let deadline = Date().addingTimeInterval(10)
        while FileManager.default.fileExists(atPath: flag), Date() < deadline {
            RunLoop.current.run(until: Date().addingTimeInterval(0.2))
        }
        XCTAssertFalse(FileManager.default.fileExists(atPath: flag), "no shake: run the tests through wa-shake")
    }

    /// On failure, attaches the app's UI tree: what was on screen instead.
    override func tearDownWithError() throws {
        guard testRun?.hasSucceeded == false else { return }
        MainActor.assumeIsolated {
            let tree = XCTAttachment(string: XCUIApplication().debugDescription)
            tree.name = "tree"
            tree.lifetime = .keepAlways
            add(tree)
        }
    }
}
