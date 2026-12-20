import SwiftUI

/// iPhone shell entry point (CLAUDE.md section 3). The pet lives inside the app and its
/// widgets only; it never draws over other apps. No pet logic lives in this shell.
@main
struct PetCompanionApp: App {
  var body: some Scene {
    WindowGroup {
      ContentView()
    }
  }
}
