// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// iOS side of the channel 'psalm/alarm' (app/lib/alarm/alarm_channel.dart; the Android counterpart is AlarmScheduler.kt).
// Variant 1 (docs/spec-sleep-and-alarm.md, decision 10): the alarm rings with the system tone through AlarmKit (iOS 26+).
// The playlist starts only when the app is opened (Dart takes the events at start with takeEvents).
//
// NOT COMPILED AND NOT RUN: written on a Linux machine without Xcode, from Apple's AlarmKit documentation.
// Every line marked TODO(unverified) is a guess about an API detail or a behaviour that the documentation does not settle.

import Flutter
import Foundation
#if canImport(AlarmKit)
import AlarmKit
import AppIntents
import SwiftUI
#endif

/// Errors that scheduleAll reports to Dart (PlatformException with this code).
enum AlarmBridgeError: Error {
  case badJSON
  case denied

  var code: String {
    switch self {
    case .badJSON: return "bad_json"
    case .denied: return "denied"
    }
  }

  var message: String {
    switch self {
    case .badJSON: return "Die Weckerliste ist kein gültiges JSON."
    case .denied: return "Wecker sind für Psalm in den Einstellungen nicht erlaubt."
    }
  }
}

enum AlarmBridge {
  static let channelName = "psalm/alarm"
  /// Kept here so that the AlarmKit store can send events to Dart. Set in `register`.
  static var channel: FlutterMethodChannel?

  /// Called from AppDelegate when the Flutter engine is ready.
  static func register(messenger: FlutterBinaryMessenger) {
    let ch = FlutterMethodChannel(name: channelName, binaryMessenger: messenger)
    channel = ch
    ch.setMethodCallHandler { call, result in
      #if canImport(AlarmKit)
      if #available(iOS 26.0, *) {
        handleAlarmKit(call, result)
        return
      }
      #endif
      unsupported(call, result)
    }
    #if canImport(AlarmKit)
    if #available(iOS 26.0, *) {
      Task { @MainActor in AlarmKitStore.startObserving() }
    }
    #endif
  }

  /// Below iOS 26 there are no AlarmKit alarms. scheduleAll says so with the code "unsupported"; the others do nothing.
  private static func unsupported(_ call: FlutterMethodCall, _ result: @escaping FlutterResult) {
    switch call.method {
    case "scheduleAll":
      result(FlutterError(code: "unsupported",
                          message: "Wecker brauchen iOS 26 oder neuer (AlarmKit).",
                          details: nil))
    case "takeEvents":
      result("[]")
    case "cancelAll", "stopRing":
      result(nil)
    default:
      result(FlutterMethodNotImplemented)
    }
  }

  #if canImport(AlarmKit)
  @available(iOS 26.0, *)
  private static func handleAlarmKit(_ call: FlutterMethodCall, _ result: @escaping FlutterResult) {
    // Flutter calls the handler on the main thread; the store is main-actor isolated.
    Task { @MainActor in
      switch call.method {
      case "scheduleAll":
        guard let json = call.arguments as? String else {
          result(FlutterError(code: "bad_json", message: "Die Weckerliste fehlt.", details: nil))
          return
        }
        do {
          try await AlarmKitStore.scheduleAll(json)
          result(nil)
        } catch let error as AlarmBridgeError {
          result(FlutterError(code: error.code, message: error.message, details: nil))
        } catch {
          result(FlutterError(code: "error", message: "\(error)", details: nil))
        }
      case "cancelAll":
        AlarmKitStore.cancelAll()
        result(nil)
      case "stopRing":
        AlarmKitStore.stopRing()
        result(nil)
      case "takeEvents":
        result(AlarmKitStore.takeEvents())
      default:
        result(FlutterMethodNotImplemented)
      }
    }
  }
  #endif
}

// MARK: - AlarmKit

#if canImport(AlarmKit)

/// One alarm as Dart hands it over (same JSON as the Android side; fields that iOS does not use are only decoded).
struct PsalmAlarmSpec: Decodable {
  let id: Int
  let nextFireAt: Int  // Unix ms, computed by the server
  let snoozeS: Int?
  let fadeInS: Int?  // not used on iOS (AlarmKit has no fade-in)
  let volume: Double?  // not used on iOS (the system tone has its own volume)
  let sourceKind: String?
  let sourceId: Int?
}

/// What the phone has planned for an alarm (kept in UserDefaults, used for the missed check).
struct PsalmPlannedRing: Codable {
  let id: Int
  let nextFireAt: Int
}

/// An event for Dart: kind is "ring", "snooze", "off" or "missed".
struct PsalmAlarmEvent: Codable, Equatable {
  let alarmId: Int
  let kind: String
  let atMs: Int
}

/// Metadata for the AlarmKit attributes. Nothing is needed here yet.
struct PsalmAlarmMetadata: AlarmMetadata, Codable, Hashable, Sendable {}

@available(iOS 26.0, *)
@MainActor
enum AlarmKitStore {
  private static let planKey = "psalm.alarm.plan"  // [PsalmPlannedRing]
  private static let eventsKey = "psalm.alarm.events"  // [PsalmAlarmEvent], taken by takeEvents
  private static let answeredKey = "psalm.alarm.answered"  // [String(alarmId): ms of the last off/snooze]
  private static let missedKey = "psalm.alarm.missed"  // [String(alarmId): ring time already reported as missed]

  /// The one repeat after an unanswered ring, 5 minutes later (own AlarmKit alarm, kind 1). It is planned at the same time as the ring
  /// and cancelled by off or snooze. Planning it up front is the iOS form of "the device plans the repeat itself": iOS gives no callback
  /// for an unanswered ring while the app is closed. TODO(unverified): whether the system delivers the stop intent when the phone
  /// is locked and the user presses Aus.
  private static let repeatDelayMs = 5 * 60 * 1000
  /// How long after the repeat an unanswered alarm waits before it is reported as missed (Android: 10 minutes unanswered).
  private static let missedGraceMs = 10 * 60 * 1000
  private static let maxEvents = 200
  private static let ringKind = 0
  private static let repeatKind = 1

  private static var observing = false
  /// The alarms that were alerting at the last update (to report "ring" once per ring).
  private static var alertingNow = Set<String>()

  // MARK: Ids

  static func nowMs() -> Int {
    Int(Date().timeIntervalSince1970 * 1000)
  }

  private static func date(_ ms: Int) -> Date {
    Date(timeIntervalSince1970: TimeInterval(ms) / 1000)
  }

  /// The AlarmKit id of a ring (kind 0) or its repeat (kind 1): a valid UUID that carries the alarm id, so that the id can be read back
  /// from an alarm (`decode`). Layout: kind (8 hex digits) - 0000 - 4000 - 8000 - alarm id (12 hex digits).
  nonisolated static func alarmUUID(alarmId: Int, kind: Int) -> UUID {
    let idPart = alarmId & 0xFFFF_FFFF_FFFF
    let text = String(format: "%08llX-0000-4000-8000-%012llX", kind, idPart)
    return UUID(uuidString: text)!  // the format always yields a valid UUID
  }

  /// The alarm id and the kind of an AlarmKit id made by `alarmUUID`; nil for alarms that this app did not plan.
  nonisolated static func decode(_ id: UUID) -> (alarmId: Int, kind: Int)? {
    let hex = id.uuidString.replacingOccurrences(of: "-", with: "")
    guard hex.count == 32,
          let kind = Int(hex.prefix(8), radix: 16),
          let alarmId = Int(hex.suffix(12), radix: 16) else { return nil }
    return (alarmId, kind)
  }

  // MARK: Storage (UserDefaults, JSON)

  private static func load<T: Decodable>(_ key: String, _ type: T.Type) -> T? {
    guard let data = UserDefaults.standard.data(forKey: key) else { return nil }
    return try? JSONDecoder().decode(T.self, from: data)
  }

  private static func save<T: Encodable>(_ value: T, _ key: String) {
    UserDefaults.standard.set(try? JSONEncoder().encode(value), forKey: key)
  }

  private static func answeredAt(_ alarmId: Int) -> Int {
    (load(answeredKey, [String: Int].self) ?? [:])[String(alarmId)] ?? 0
  }

  private static func setAnswered(_ alarmId: Int, at ms: Int) {
    var answered = load(answeredKey, [String: Int].self) ?? [:]
    answered[String(alarmId)] = ms
    save(answered, answeredKey)
  }

  // MARK: Events

  /// Stores the event and sends it to Dart. It is removed from the store once Dart has answered; if the app is closed it stays
  /// until takeEvents.
  private static func addEvent(_ event: PsalmAlarmEvent) {
    var list = load(eventsKey, [PsalmAlarmEvent].self) ?? []
    list.append(event)
    if list.count > maxEvents { list.removeFirst(list.count - maxEvents) }
    save(list, eventsKey)
    send(event)
  }

  private static func send(_ event: PsalmAlarmEvent) {
    guard let channel = AlarmBridge.channel,
          let data = try? JSONEncoder().encode(event),
          let text = String(data: data, encoding: .utf8) else { return }
    channel.invokeMethod("event", arguments: text) { result in
      let delivered = !(result is FlutterError) && (result as AnyObject?) !== FlutterMethodNotImplemented
      if delivered {
        Task { @MainActor in removeEvent(event) }
      }
    }
  }

  private static func removeEvent(_ event: PsalmAlarmEvent) {
    var list = load(eventsKey, [PsalmAlarmEvent].self) ?? []
    if let index = list.firstIndex(of: event) {
      list.remove(at: index)
      save(list, eventsKey)
    }
  }

  /// The stored events as a JSON array; the store is emptied.
  static func takeEvents() -> String {
    reconcile()
    let list = load(eventsKey, [PsalmAlarmEvent].self) ?? []
    UserDefaults.standard.removeObject(forKey: eventsKey)
    let data = (try? JSONEncoder().encode(list)) ?? Data("[]".utf8)
    return String(data: data, encoding: .utf8) ?? "[]"
  }

  // MARK: Missed alarms

  /// Reports "missed" for planned rings whose time, plus the repeat and the grace time, has passed without an answer.
  /// It runs only when the app runs (scheduleAll, takeEvents, app start): iOS gives no callback for a ring nobody answered.
  /// TODO(unverified): how long AlarmKit keeps an unanswered alarm alerting.
  static func reconcile() {
    let now = nowMs()
    var missed = load(missedKey, [String: Int].self) ?? [:]
    var changed = false
    for planned in (load(planKey, [PsalmPlannedRing].self) ?? []) where now > planned.nextFireAt + repeatDelayMs + missedGraceMs {
      if answeredAt(planned.id) >= planned.nextFireAt { continue }
      if missed[String(planned.id)] == planned.nextFireAt { continue }
      missed[String(planned.id)] = planned.nextFireAt
      changed = true
      addEvent(PsalmAlarmEvent(alarmId: planned.id, kind: "missed", atMs: now))
    }
    if changed { save(missed, missedKey) }
  }

  // MARK: Authorization

  private static func ensureAuthorized() async throws {
    var state = AlarmManager.shared.authorizationState
    if state == .notDetermined {
      state = try await AlarmManager.shared.requestAuthorization()
    }
    guard state == .authorized else { throw AlarmBridgeError.denied }
  }

  // MARK: Scheduling

  /// Replaces the plan with `json`. Future rings are planned again; rings already past (or alerting now) are not touched.
  static func scheduleAll(_ json: String) async throws {
    guard let data = json.data(using: .utf8),
          let specs = try? JSONDecoder().decode([PsalmAlarmSpec].self, from: data) else {
      throw AlarmBridgeError.badJSON
    }
    try await ensureAuthorized()

    let now = nowMs()
    let oldPlan = load(planKey, [PsalmPlannedRing].self) ?? []
    let oldById = Dictionary(oldPlan.map { ($0.id, $0.nextFireAt) }, uniquingKeysWith: { _, last in last })
    let wanted = Set(specs.map { $0.id })

    // Alarms that the server no longer sends: cancel their future ring and repeat (never one that is alerting).
    for old in oldPlan where !wanted.contains(old.id) {
      if old.nextFireAt > now { cancel(alarmId: old.id, kind: ringKind) }
      if old.nextFireAt + repeatDelayMs > now { cancel(alarmId: old.id, kind: repeatKind) }
    }

    for spec in specs where spec.nextFireAt > now {
      // A repeat that is ringing right now (its ring was unanswered, the sync came in between) stays as it is.
      let repeatRinging: Bool = {
        guard let oldFire = oldById[spec.id] else { return false }
        return oldFire <= now && oldFire + repeatDelayMs > now
      }()

      cancel(alarmId: spec.id, kind: ringKind)
      try await scheduleRing(spec)

      if !repeatRinging {
        cancel(alarmId: spec.id, kind: repeatKind)
        if answeredAt(spec.id) < spec.nextFireAt {
          try await scheduleRepeat(alarmId: spec.id, fireMs: spec.nextFireAt + repeatDelayMs)
        }
      }
    }

    save(specs.map { PsalmPlannedRing(id: $0.id, nextFireAt: $0.nextFireAt) }, planKey)
  }

  /// The ring: system tone, the stop button ("Aus") and, from iOS 26.1, a snooze button (after snoozeS seconds the alarm rings again).
  /// Why two forms: the alert initializer with a secondary button exists only from iOS 26.1 (CI: "is only available in iOS 26.1 or newer").
  /// On iOS 26.0 the same alarm rings without the snooze button; the stop button stays.
  private static func scheduleRing(_ spec: PsalmAlarmSpec) async throws {
    let uuid = alarmUUID(alarmId: spec.id, kind: ringKind)
    let attributes: AlarmAttributes<PsalmAlarmMetadata>
    let configuration: AlarmManager.AlarmConfiguration<PsalmAlarmMetadata>
    if #available(iOS 26.1, *) {
      let snoozeSeconds = spec.snoozeS ?? 540
      let snooze = AlarmButton(text: "Schlummern", textColor: .blue, systemImageName: "zzz")  // TODO(unverified): exact initializer labels
      let alert = AlarmPresentation.Alert(
        title: "Wecker",
        secondaryButton: snooze,
        secondaryButtonBehavior: .countdown)
      attributes = AlarmAttributes<PsalmAlarmMetadata>(
        presentation: AlarmPresentation(alert: alert),
        metadata: PsalmAlarmMetadata(),
        tintColor: .blue)
      configuration = AlarmManager.AlarmConfiguration<PsalmAlarmMetadata>(
        countdownDuration: Alarm.CountdownDuration(preAlert: nil, postAlert: TimeInterval(snoozeSeconds)),
        schedule: .fixed(date(spec.nextFireAt)),
        attributes: attributes,
        stopIntent: PsalmAlarmOffIntent(alarmID: uuid.uuidString),
        secondaryIntent: PsalmAlarmSnoozeIntent(alarmID: uuid.uuidString),
        sound: .default)  // TODO(unverified): the initializer without appEntityIdentifier; the documentation lists both forms
    } else {
      // iOS 26.0: no snooze button, no countdown, no snooze intent.
      let alert = AlarmPresentation.Alert(title: "Wecker")  // TODO(unverified): the 26.0 initializer without secondary button
      attributes = AlarmAttributes<PsalmAlarmMetadata>(
        presentation: AlarmPresentation(alert: alert),
        metadata: PsalmAlarmMetadata(),
        tintColor: .blue)
      configuration = AlarmManager.AlarmConfiguration<PsalmAlarmMetadata>(
        countdownDuration: nil,
        schedule: .fixed(date(spec.nextFireAt)),
        attributes: attributes,
        stopIntent: PsalmAlarmOffIntent(alarmID: uuid.uuidString),
        secondaryIntent: nil,  // TODO(unverified): whether secondaryIntent exists at all in 26.0; if not, drop this line
        sound: .default)
    }
    _ = try await AlarmManager.shared.schedule(id: uuid, configuration: configuration)
  }

  /// The one repeat: system tone and the stop button only, no snooze, no countdown (so the same form on 26.0 and 26.1).
  private static func scheduleRepeat(alarmId: Int, fireMs: Int) async throws {
    let uuid = alarmUUID(alarmId: alarmId, kind: repeatKind)
    let attributes: AlarmAttributes<PsalmAlarmMetadata>
    let alert: AlarmPresentation.Alert
    if #available(iOS 26.1, *) {
      alert = AlarmPresentation.Alert(title: "Wecker (Wiederholung)", secondaryButton: nil, secondaryButtonBehavior: nil)
    } else {
      alert = AlarmPresentation.Alert(title: "Wecker (Wiederholung)")  // TODO(unverified): the 26.0 initializer without secondary button
    }
    attributes = AlarmAttributes<PsalmAlarmMetadata>(
      presentation: AlarmPresentation(alert: alert),
      metadata: PsalmAlarmMetadata(),
      tintColor: .blue)
    let configuration = AlarmManager.AlarmConfiguration<PsalmAlarmMetadata>(
      countdownDuration: nil,
      schedule: .fixed(date(fireMs)),
      attributes: attributes,
      stopIntent: PsalmAlarmOffIntent(alarmID: uuid.uuidString),
      secondaryIntent: nil,
      sound: .default)
    _ = try await AlarmManager.shared.schedule(id: uuid, configuration: configuration)
  }

  private static func cancel(alarmId: Int, kind: Int) {
    _ = try? AlarmManager.shared.cancel(id: alarmUUID(alarmId: alarmId, kind: kind))
  }

  /// Cancels all alarms of the app and empties the plan. Events stay.
  static func cancelAll() {
    for alarm in (try? AlarmManager.shared.alarms) ?? [] {
      _ = try? AlarmManager.shared.cancel(id: alarm.id)
    }
    save([PsalmPlannedRing](), planKey)
  }

  /// The app has started the music: the alerting alarms are silenced, and the alarm counts as answered (no "missed").
  /// No event is sent for it (Android's stopRing sends none either).
  static func stopRing() {
    let now = nowMs()
    for alarm in (try? AlarmManager.shared.alarms) ?? [] where alarm.state == .alerting {
      guard let info = decode(alarm.id) else { continue }
      _ = try? AlarmManager.shared.stop(id: alarm.id)
      cancel(alarmId: info.alarmId, kind: repeatKind)
      setAnswered(info.alarmId, at: now)
    }
  }

  /// Off or snooze pressed (from the alarm's buttons): the repeat is cancelled, the answer is kept, the event goes to Dart.
  static func answer(alarmId: Int, kind: String) {
    let now = nowMs()
    cancel(alarmId: alarmId, kind: repeatKind)
    setAnswered(alarmId, at: now)
    addEvent(PsalmAlarmEvent(alarmId: alarmId, kind: kind, atMs: now))
  }

  // MARK: Observing (only while the app runs)

  /// Reports "ring" when an alarm starts alerting while the app runs. Without the app, no event comes (see `reconcile`).
  static func startObserving() {
    guard !observing else { return }
    observing = true
    Task { @MainActor in
      for await alarms in AlarmManager.shared.alarmUpdates {
        var nowAlerting = Set<String>()
        for alarm in alarms where alarm.state == .alerting {
          guard let info = decode(alarm.id) else { continue }
          let key = "\(info.alarmId)-\(info.kind)"
          nowAlerting.insert(key)
          if !alertingNow.contains(key) {
            addEvent(PsalmAlarmEvent(alarmId: info.alarmId, kind: "ring", atMs: nowMs()))
          }
        }
        alertingNow = nowAlerting
      }
    }
  }
}

// MARK: - Intents of the alarm buttons

/// "Aus" on the alarm (stopIntent). LiveActivityIntent runs in the app.
/// TODO(unverified): whether this intent runs in the app process when the app is closed and the phone is locked.
@available(iOS 26.0, *)
struct PsalmAlarmOffIntent: LiveActivityIntent {
  static var title: LocalizedStringResource = "Wecker ausschalten"

  @Parameter(title: "Wecker")
  var alarmID: String

  init() {}

  init(alarmID: String) {
    self.alarmID = alarmID
  }

  func perform() async throws -> some IntentResult {
    if let uuid = UUID(uuidString: alarmID), let info = AlarmKitStore.decode(uuid) {
      await AlarmKitStore.answer(alarmId: info.alarmId, kind: "off")
    }
    return .result()
  }
}

/// "Schlummern" on the alarm (secondaryIntent). AlarmKit's countdown rings the alarm again after snoozeS.
@available(iOS 26.0, *)
struct PsalmAlarmSnoozeIntent: LiveActivityIntent {
  static var title: LocalizedStringResource = "Wecker schlummern"

  @Parameter(title: "Wecker")
  var alarmID: String

  init() {}

  init(alarmID: String) {
    self.alarmID = alarmID
  }

  func perform() async throws -> some IntentResult {
    if let uuid = UUID(uuidString: alarmID), let info = AlarmKitStore.decode(uuid) {
      await AlarmKitStore.answer(alarmId: info.alarmId, kind: "snooze")
    }
    return .result()
  }
}

#endif
