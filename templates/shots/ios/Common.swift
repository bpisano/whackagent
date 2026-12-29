import XCTest

/// Shared navigation for PR screenshots (whackagent). Lives in the wiki (`screenshots/ios/`),
/// copied into `Generated/Nav/` at each run: `screens/` open one screen, `flows/` run a path.
extension ShotCase {
    /// Taps the first of `ids` (accessibility ids, then labels) that shows up: old and new paths both work.
    @MainActor
    func tapFirst(_ app: XCUIApplication, _ ids: [String], timeout: TimeInterval = 20) {
        let deadline = Date().addingTimeInterval(timeout)
        while Date() < deadline {
            for id in ids {
                let element = app.descendants(matching: .any).matching(identifier: id).firstMatch
                let labeled = app.descendants(matching: .any).matching(NSPredicate(format: "label == %@", id)).firstMatch
                for candidate in [element, labeled] where candidate.exists && candidate.isHittable {
                    candidate.tap()
                    return
                }
            }
            RunLoop.current.run(until: Date().addingTimeInterval(0.3))
        }
        XCTFail("none of \(ids) on screen")
    }
}
