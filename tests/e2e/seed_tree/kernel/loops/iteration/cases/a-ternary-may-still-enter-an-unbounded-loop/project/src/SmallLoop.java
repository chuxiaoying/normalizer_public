class SmallLoop {
  static int total(boolean enabled, int amount) {
    while (enabled ? true : false) { amount++; }
    return amount;
  }
}
