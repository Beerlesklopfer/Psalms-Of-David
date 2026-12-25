import Flutter
import Intents
import UIKit
import UserNotifications
import workmanager_apple

@main
@objc class AppDelegate: FlutterAppDelegate, FlutterImplicitEngineDelegate {
  override func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
  ) -> Bool {
    excludeAppFilesFromBackup()
    registerPhotoBackup()
    // The notifications of the app (new media, the CD inbox: flutter_local_notifications) show while the app is in front too.
    UNUserNotificationCenter.current().delegate = self as? UNUserNotificationCenterDelegate
    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
  }

  /// The channel to Flutter (also used to say "a command is waiting" when a Siri media intent arrives while the app runs).
  var voiceChannel: FlutterMethodChannel?

  /// INPlayMediaIntent answered with .handleInApp by the Intents extension, delivered to an app that plays audio in the background
  /// (`override`: the Flutter version on the CI runner declares it in FlutterAppDelegate; the local engine headers do not show it).
  override func application(
    _ application: UIApplication,
    handle intent: INIntent,
    completionHandler: @escaping (INIntentResponse) -> Void
  ) {
    if intent is INPlayMediaIntent {
      SiriMediaHandoff.handle(intent)
      completionHandler(INPlayMediaIntentResponse(code: .success, userActivity: nil))
    } else {
      completionHandler(INIntentResponse())
    }
  }

  /// The photo backup in the background (docs/spec-photo-sync.md, section 5): the task must be known to iOS before the app has finished
  /// launching, and the background engine needs the plugins (photo_manager, path_provider, connectivity_plus).
  private func registerPhotoBackup() {
    WorkmanagerPlugin.setPluginRegistrantCallback { registry in
      GeneratedPluginRegistrant.register(with: registry)
    }
    WorkmanagerPlugin.registerBGProcessingTask(withIdentifier: "david-photo-backup")
  }

  /// The pairing (server address, certificate, token) and the downloaded parts live in
  /// `Library/Application Support`. They stay out of the iCloud backup: a token must not travel to another
  /// device, and the audio can be loaded again from the server.
  private func excludeAppFilesFromBackup() {
    let manager = FileManager.default
    guard var folder = manager.urls(for: .applicationSupportDirectory, in: .userDomainMask).first else { return }
    try? manager.createDirectory(at: folder, withIntermediateDirectories: true)
    var values = URLResourceValues()
    values.isExcludedFromBackup = true
    try? folder.setResourceValues(values)
  }

  func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {
    GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)
    registerVoiceChannel(engineBridge)
    registerAlarmChannel(engineBridge)
  }

  /// The alarm channel 'psalm/alarm' (AlarmBridge.swift): AlarmKit on iOS 26 and newer.
  private func registerAlarmChannel(_ engineBridge: FlutterImplicitEngineBridge) {
    guard let registrar = engineBridge.pluginRegistry.registrar(forPlugin: "PsalmsAlarm") else { return }
    AlarmBridge.register(messenger: registrar.messenger())
  }

  /// Siri / Shortcuts (PsalmsIntents.swift) leave a JSON command in UserDefaults; Flutter takes it once with `takePending`.
  private func registerVoiceChannel(_ engineBridge: FlutterImplicitEngineBridge) {
    guard let registrar = engineBridge.pluginRegistry.registrar(forPlugin: "PsalmsVoice") else { return }
    let channel = FlutterMethodChannel(
      name: "com.the-abraham-box.psalm/voice", binaryMessenger: registrar.messenger())
    voiceChannel = channel
    channel.setMethodCallHandler { call, result in
      guard call.method == "takePending" else {
        result(FlutterMethodNotImplemented)
        return
      }
      let defaults = UserDefaults.standard
      let pending = defaults.string(forKey: PsalmsVoice.pendingKey)
      defaults.removeObject(forKey: PsalmsVoice.pendingKey)
      result(pending)
    }
  }
}
