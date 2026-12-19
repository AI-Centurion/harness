// Dictation for the Mac app: the microphone's audio goes to Apple's SpeechAnalyzer, which turns it into text on this
// Mac. It needs macOS 26, and neither Siri nor Dictation turned on. src-tauri/build.rs compiles this file into the app;
// src-tauri/src/dictation.rs calls the three functions at the end and receives what `Report` sends.
import AVFoundation
import Foundation
import Speech

/// Tells the app what happened in session `id`: one of the kinds below, and its text.
public typealias Report = @Sendable @convention(c) (UInt64, Int32, UnsafePointer<CChar>) -> Void

// The same numbers as `event` in dictation.rs.
private enum Kind: Int32 {
    /// The microphone is on and what is said is being recognised.
    case started = 0
    /// Everything heard so far in this session, the words still being recognised included.
    case text = 1
    /// Why the session failed: a code the UI has a message for (`not-allowed`, `audio-capture`,
    /// `language-not-supported`), or macOS's own description.
    case error = 2
    /// The session is over; nothing follows.
    case ended = 3
}

private struct Failure: Error {
    let code: String
}

/// One run of the microphone and the recogniser, from a click on the microphone to the next.
@available(macOS 26, *)
private actor Session {
    let id: UInt64
    private let report: Report
    private var over = false
    private let engine = AVAudioEngine()
    private var tapped = false
    private var feed: AsyncStream<AnalyzerInput>.Continuation?
    private var analyzer: SpeechAnalyzer?
    private var results: Task<Void, Never>?

    init(id: UInt64, report: Report) {
        self.id = id
        self.report = report
    }

    private nonisolated func send(_ kind: Kind, _ text: String = "") {
        text.withCString { report(id, kind.rawValue, $0) }
    }

    /// Starts listening in the language `language` (a tag such as `en-GB`). A failure is reported and ends the session.
    func start(language: String) async {
        do {
            try await listen(language: language)
        } catch {
            await fail(error)
        }
    }

    /// Reports `error` and ends the session, unless it is already over.
    func fail(_ error: Error) async {
        if over { return }
        send(.error, (error as? Failure)?.code ?? error.localizedDescription)
        await finish(keep: false)
    }

    // Each step waits on macOS, and the session can be ended meanwhile (the user clicked again, or typed).
    private func listen(language: String) async throws {
        guard await AVCaptureDevice.requestAccess(for: .audio) else { throw Failure(code: "not-allowed") }
        guard let locale = await SpeechTranscriber.supportedLocale(equivalentTo: Locale(identifier: language)) else {
            throw Failure(code: "language-not-supported")
        }
        let transcriber = SpeechTranscriber(locale: locale, transcriptionOptions: [], reportingOptions: [.volatileResults], attributeOptions: [])
        // macOS keeps each language's model; the first use of a language downloads it.
        if let download = try await AssetInventory.assetInstallationRequest(supporting: [transcriber]) {
            try await download.downloadAndInstall()
        }
        guard let format = await SpeechAnalyzer.bestAvailableAudioFormat(compatibleWith: [transcriber]) else {
            throw Failure(code: "language-not-supported")
        }
        if over { return }
        let (audio, feed) = AsyncStream<AnalyzerInput>.makeStream()
        let analyzer = SpeechAnalyzer(modules: [transcriber])
        self.feed = feed
        self.analyzer = analyzer
        results = Task { await self.forward(transcriber) }
        try tap(into: feed, as: format)
        try await analyzer.start(inputSequence: audio)
        if over { return }
        engine.prepare()
        try engine.start()
        send(.started)
    }

    // Sends each buffer the microphone records to the recogniser, converted to the format its model takes.
    private func tap(into feed: AsyncStream<AnalyzerInput>.Continuation, as format: AVAudioFormat) throws {
        let input = engine.inputNode
        let recorded = input.outputFormat(forBus: 0)
        guard recorded.sampleRate > 0, let converter = AVAudioConverter(from: recorded, to: format) else {
            throw Failure(code: "audio-capture")
        }
        let ratio = format.sampleRate / recorded.sampleRate
        input.installTap(onBus: 0, bufferSize: 4096, format: recorded) { buffer, _ in
            let room = AVAudioFrameCount(Double(buffer.frameLength) * ratio) + 32
            guard let converted = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: room) else { return }
            var given = false
            converter.convert(to: converted, error: nil) { _, status in
                status.pointee = given ? .noDataNow : .haveData
                defer { given = true }
                return given ? nil : buffer
            }
            if converted.frameLength > 0 { feed.yield(AnalyzerInput(buffer: converted)) }
        }
        tapped = true
    }

    // The recogniser's results as one text: the finished sentences, then the words it may still change.
    private func forward(_ transcriber: SpeechTranscriber) async {
        var finished = ""
        do {
            for try await result in transcriber.results {
                let words = String(result.text.characters)
                if result.isFinal { finished += words }
                send(.text, result.isFinal ? finished : finished + words)
            }
        } catch {
            if !Task.isCancelled { await fail(error) }
        }
    }

    /// Turns the microphone off and ends the session. With `keep`, the words still being recognised are reported first.
    func finish(keep: Bool) async {
        if over { return }
        over = true
        engine.stop()
        if tapped { engine.inputNode.removeTap(onBus: 0) }
        feed?.finish()
        if keep {
            try? await analyzer?.finalizeAndFinishThroughEndOfInput()
            await results?.value
        } else {
            results?.cancel()
            await analyzer?.cancelAndFinishNow()
        }
        send(.ended)
    }
}

/// The one session that may be listening: starting another ends it.
@available(macOS 26, *)
private actor Sessions {
    static let shared = Sessions()
    private var current: Session?
    /// The highest id started. The app numbers its sessions upwards.
    private var newest: UInt64 = 0
    /// Sessions ended before they started: a start and its finish run as separate tasks, in either order.
    private var endedEarly: Set<UInt64> = []

    func start(id: UInt64, language: String, report: Report) async {
        newest = max(newest, id)
        let session = Session(id: id, report: report)
        if endedEarly.remove(id) != nil { return await session.finish(keep: false) }
        let replaced = current
        current = session
        await replaced?.finish(keep: false)
        await session.start(language: language)
    }

    func finish(id: UInt64, keep: Bool) async {
        if id > newest { endedEarly.insert(id) }
        guard let session = current, session.id == id else { return }
        current = nil
        await session.finish(keep: keep)
    }
}

/// Whether this macOS has the recogniser.
@_cdecl("harness_dictation_supported")
public func dictationSupported() -> Bool {
    if #available(macOS 26, *) { return true }
    return false
}

/// Starts session `id` in `language`, ending any session still listening. Everything it does is told through `report`.
@_cdecl("harness_dictation_start")
public func dictationStart(_ id: UInt64, _ language: UnsafePointer<CChar>, _ report: Report) {
    guard #available(macOS 26, *) else { return }
    let language = String(cString: language)
    Task { await Sessions.shared.start(id: id, language: language, report: report) }
}

/// Ends session `id`, if it is the one listening. With `keep`, the words still being recognised are reported first.
@_cdecl("harness_dictation_finish")
public func dictationFinish(_ id: UInt64, _ keep: Bool) {
    guard #available(macOS 26, *) else { return }
    Task { await Sessions.shared.finish(id: id, keep: keep) }
}
