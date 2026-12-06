import XCTest
@testable import ShanjieKit

/// Optional typing behaviors use fake clients and in-memory preferences.
@MainActor
final class TypingBehaviorShellTests: XCTestCase {
    private var resources: URL!

    override func setUp() async throws {
        resources = try XCTUnwrap(TestData.resources())
    }

    private func shell(_ store: MemoryTypingBehaviorStore, runner: RerankRunner = HeldRerankRunner()) -> Shell {
        Shell(resources: resources, panel: FakePanel(), isSecureInput: { false }, layoutStore: MemoryLayoutStore(),
              learningDirectory: nil, dialogs: FakeDialogs(), demoteStore: MemoryDemoteStore(), predictionStore: MemoryPredictionStore(),
              abbreviationStore: MemoryAbbreviationStore(), englishStore: MemoryEnglishStore(), acgPackStore: MemoryAcgPackStore(), quotePackStore: MemoryQuotePackStore(),
              glassTintStore: MemoryGlassTintStore(), candidateOrientationStore: MemoryCandidateOrientationStore(),
              rerankStore: MemoryRerankStore(), rerankRunner: runner, profileModeStore: MemoryProfileModeStore(),
              appProfileStore: MemoryAppProfileStore(), spacingStore: MemorySpacingStore(), typingBehaviorStore: store)
    }

    func testAbsentValuesAreOffAndChangesReachTheOwningClient() {
        let store = MemoryTypingBehaviorStore()
        let s = shell(store), model = SettingsModel(shell: s), c = Controller(s)
        c.session.activate()
        XCTAssertFalse(model.vchewingPunctuation)
        XCTAssertFalse(model.candidateForward)
        XCTAssertEqual(model.spaceBehavior, .original)
        XCTAssertNil(store.spaceBehavior)
        XCTAssertNil(store.vchewingPunctuation)
        XCTAssertNil(store.candidateForward)
        c.type("su3cl3")
        XCTAssertEqual(c.client.marked, "你好")
        model.setVchewingPunctuation(true)
        c.press(Keys.code(for: ","), flags: .control)
        XCTAssertEqual(c.client.marked, "你好，")
        XCTAssertEqual(store.vchewingPunctuation, true)
    }

    func testCandidateDirectionIsIndependentAndSettingsSurviveRebuildAndRestart() {
        let store = MemoryTypingBehaviorStore(vchewingPunctuation: true, candidateForward: true)
        let s = shell(store), model = SettingsModel(shell: s), c = Controller(s)
        c.session.activate()
        c.type("su3cl3")
        c.press(123) // Left: 你|好
        c.press(125) // Down: candidates starting at 好
        XCTAssertTrue(c.panel.items.contains("好"))
        XCTAssertFalse(c.panel.items.contains("你好"))
        model.setCandidateForward(false)
        XCTAssertEqual(store.candidateForward, false)
        XCTAssertTrue(c.panel.items.isEmpty, "changing direction closes the previous window")
        c.press(Keys.esc)
        c.press(Keys.enter)
        c.session.perform(.toggleAcgPack)
        c.type("su3")
        c.press(Keys.code(for: ","), flags: .control)
        XCTAssertEqual(c.client.marked, "你，", "replacement engines receive the current punctuation choice")
        let restarted = SettingsModel(shell: shell(store))
        XCTAssertTrue(restarted.vchewingPunctuation)
        XCTAssertFalse(restarted.candidateForward)
    }

    func testSpaceCommitAndEditableInsertionAreIndependentAndPersist() {
        let store = MemoryTypingBehaviorStore(spaceBehavior: SpaceBehavior.commit.rawValue)
        let s = shell(store), model = SettingsModel(shell: s), c = Controller(s)
        c.session.activate()
        c.type("su3")
        c.press(Keys.space)
        XCTAssertEqual(c.client.text, "你 ")
        XCTAssertEqual(c.client.marked, "")
        model.setSpaceBehavior(.compose)
        c.type("su3")
        c.press(Keys.space)
        c.type("cl3")
        c.press(Keys.space)
        XCTAssertEqual(c.client.marked, "你 好 ")
        XCTAssertEqual(c.client.text, "你 ", "editable spaces do not submit earlier text")
        XCTAssertEqual(store.spaceBehavior, SpaceBehavior.compose.rawValue)
        let restarted = SettingsModel(shell: shell(store))
        XCTAssertEqual(restarted.spaceBehavior, .compose)
        c.press(Keys.enter)
        c.session.perform(.toggleAcgPack)
        c.type("su3")
        c.press(Keys.space)
        XCTAssertEqual(c.client.marked, "你 ", "replacement engines receive the current Space preference")
    }

    func testSpaceSettingPreservesAnOpenCandidateWindowAndUnknownValuesUseOriginal() {
        let store = MemoryTypingBehaviorStore(spaceBehavior: "unknown")
        let s = shell(store), model = SettingsModel(shell: s), c = Controller(s)
        c.session.activate()
        XCTAssertEqual(model.spaceBehavior, .original)
        c.type("su3")
        c.press(Keys.space)
        XCTAssertFalse(c.panel.items.isEmpty)
        model.setSpaceBehavior(.commit)
        XCTAssertEqual(c.client.text, "")
        XCTAssertFalse(c.panel.items.isEmpty, "changing the preference does not choose a candidate")
        c.press(Keys.esc)
        c.press(Keys.space)
        XCTAssertEqual(c.client.text, "你 ")
        XCTAssertEqual(c.client.marked, "")
    }

    func testCommitSpaceStillConfirmsFirstToneBeforeSubmitting() {
        let store = MemoryTypingBehaviorStore(spaceBehavior: SpaceBehavior.commit.rawValue)
        let c = Controller(shell(store))
        c.session.activate()
        c.type("ai")
        c.press(Keys.space)
        XCTAssertEqual(c.client.marked, "摸")
        XCTAssertEqual(c.client.text, "")
        c.press(Keys.space)
        XCTAssertEqual(c.client.text, "摸 ")
        XCTAssertEqual(c.client.marked, "")
    }

    func testReviewCommitSpacePreservesTheAppliedNeuralRerank() {
        let runner = HeldRerankRunner()
        let store = MemoryTypingBehaviorStore(spaceBehavior: SpaceBehavior.commit.rawValue)
        let c = Controller(shell(store, runner: runner), bundle: RerankTests.chatApp)
        c.session.activate()
        c.type(RerankRow.standardKeys)
        XCTAssertEqual(c.client.marked, RerankRow.ngram)
        runner.drain()
        XCTAssertEqual(c.client.marked, RerankRow.reranked)
        c.press(Keys.space)
        XCTAssertEqual(c.client.text, RerankRow.reranked + " ", "Space sends the displayed neural result")
        XCTAssertEqual(c.client.marked, "")
    }

    func testReviewRightSideSelectionRetainsUnfinishedReadingCandidates() {
        let store = MemoryTypingBehaviorStore(candidateForward: true)
        let c = Controller(shell(store), bundle: RerankTests.chatApp)
        c.client.before = "我想"
        c.session.activate()
        c.type(Layouts.keys("ㄏㄜ ㄧ ㄅㄟ", eten: false))
        c.type("s") // pending ㄋ
        XCTAssertEqual(c.client.marked, "喝一杯ㄋ")
        c.press(125) // Down
        let index = c.panel.items.firstIndex(of: "奶茶")
        XCTAssertNotNil(index)
        if let index { XCTAssertTrue(c.session.candidateSelected(at: index)) }
        XCTAssertEqual(c.client.marked, "喝一杯奶茶")
        XCTAssertEqual(c.client.text, "")
    }
}
