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
        XCTAssertFalse(model.englishFirst)
        XCTAssertFalse(model.vchewingPunctuation)
        XCTAssertFalse(model.candidateForward)
        XCTAssertEqual(model.spaceBehavior, .original)
        XCTAssertNil(store.spaceBehavior)
        XCTAssertNil(store.englishFirst)
        c.type("su")
        XCTAssertEqual(c.client.marked, "ㄋㄧ")
        model.setEnglishFirst(true)
        XCTAssertEqual(c.client.marked, "su")
        XCTAssertEqual(store.englishFirst, true)
        c.press(Keys.esc)
        c.type("hellosu3cl3")
        XCTAssertEqual(c.client.marked, "hello你好")
        model.setVchewingPunctuation(true)
        c.press(Keys.code(for: ","), flags: .control)
        XCTAssertEqual(c.client.marked, "hello你好，")
        XCTAssertEqual(store.vchewingPunctuation, true)
    }

    func testCandidateDirectionIsIndependentAndSettingsSurviveRebuildAndRestart() {
        let store = MemoryTypingBehaviorStore(englishFirst: true, vchewingPunctuation: true, candidateForward: true)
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
        model.selectLayout(.eten)
        XCTAssertTrue(model.englishFirst)
        XCTAssertFalse(model.englishFirstEnabled)
        model.selectLayout(.standard)
        c.type("su")
        XCTAssertEqual(c.client.marked, "su")
        c.press(Keys.esc)
        c.session.perform(.toggleAcgPack)
        c.type("su")
        XCTAssertEqual(c.client.marked, "su", "replacement engines receive the current strategy")
        let restarted = SettingsModel(shell: shell(store))
        XCTAssertTrue(restarted.englishFirst)
        XCTAssertTrue(restarted.vchewingPunctuation)
        XCTAssertFalse(restarted.candidateForward)
    }

    func testReadingPreviewIsOptionalLiveReadOnlyAndPersists() {
        let store = MemoryTypingBehaviorStore(englishFirst: true)
        let s = shell(store), model = SettingsModel(shell: s), c = Controller(s)
        c.session.activate()
        XCTAssertFalse(model.englishReadingPreview)
        XCTAssertNil(store.englishReadingPreview)
        c.type("su")
        XCTAssertNil(c.panel.hint)
        model.setEnglishReadingPreview(true)
        XCTAssertEqual(c.panel.hint, "ㄋㄧ")
        XCTAssertEqual(c.client.marked, "su")
        XCTAssertFalse(c.session.candidateSelected(at: 0), "the preview is not a candidate")
        model.setEnglishReadingPreview(false)
        XCTAssertNil(c.panel.hint)
        XCTAssertEqual(c.client.marked, "su")
        model.setEnglishReadingPreview(true)
        c.press(51) // Backspace
        XCTAssertEqual(c.panel.hint, "ㄋ")
        c.type("u3")
        XCTAssertEqual(c.client.marked, "你")
        XCTAssertNil(c.panel.hint)
        c.press(Keys.esc)
        c.type("hello")
        XCTAssertNil(c.panel.hint, "an English suffix must not produce a reading preview")
        c.press(Keys.esc)
        c.type("su")
        c.session.perform(.toggleAcgPack)
        XCTAssertTrue(model.englishReadingPreview)
        let restarted = SettingsModel(shell: shell(store))
        XCTAssertTrue(restarted.englishReadingPreview)
        model.selectLayout(.eten)
        XCTAssertFalse(model.englishReadingPreviewEnabled)
        XCTAssertTrue(model.englishReadingPreview)
    }

    func testSpaceCommitAndEditableInsertionAreIndependentAndPersist() {
        let store = MemoryTypingBehaviorStore(englishFirst: true, spaceBehavior: SpaceBehavior.commit.rawValue)
        let s = shell(store), model = SettingsModel(shell: s), c = Controller(s)
        c.session.activate()
        c.type("hello")
        c.press(Keys.space)
        XCTAssertEqual(c.client.text, "hello ")
        XCTAssertEqual(c.client.marked, "")
        c.type("su3")
        c.press(Keys.space)
        XCTAssertEqual(c.client.text, "hello 你 ")
        XCTAssertEqual(c.client.marked, "")
        model.setSpaceBehavior(.compose)
        c.type("su3")
        c.press(Keys.space)
        c.type("pr")
        c.press(Keys.space)
        XCTAssertEqual(c.client.marked, "你 pr ")
        XCTAssertEqual(c.client.text, "hello 你 ", "editable spaces do not submit earlier text")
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
        let store = MemoryTypingBehaviorStore(englishFirst: true, spaceBehavior: "unknown")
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
        let store = MemoryTypingBehaviorStore(englishFirst: true, spaceBehavior: SpaceBehavior.commit.rawValue)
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

    func testEnglishFirstKeepsUnconfirmedDigitsRawAndStillConvertsCompletedReadings() {
        let c = Controller(shell(MemoryTypingBehaviorStore(englishFirst: true)))
        c.session.activate()
        c.type("12345")
        XCTAssertEqual(c.client.marked, "12345")
        c.press(Keys.enter)
        XCTAssertEqual(c.client.text, "12345")
        XCTAssertEqual(c.client.marked, "")
        c.type("504")
        XCTAssertFalse(c.client.marked.isEmpty)
        XCTAssertFalse(c.client.marked.contains("5"), "a completed accepted reading still converts to Chinese")
        c.press(Keys.enter)
        c.type("su3")
        XCTAssertEqual(c.client.marked, "你", "committing a numeric composition must not affect subsequent Chinese input")
    }
}
