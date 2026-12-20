import SwiftUI

/// M0 only: shows the line the shared Rust core returns, proving the core links on iOS.
struct ContentView: View {
  private let line = helloPet()

  var body: some View {
    Text(line)
      .padding()
  }
}
