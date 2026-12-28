/// Permission states as docs/CONTRACT.md names them.
enum Access: String {
  case granted
  case denied
  /// iOS will not ask again; only the Settings app can change it.
  case blocked
}
