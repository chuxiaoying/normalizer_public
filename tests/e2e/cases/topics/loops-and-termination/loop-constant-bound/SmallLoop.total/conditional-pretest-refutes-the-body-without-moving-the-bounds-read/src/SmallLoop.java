class SmallLoop {
  static int total(boolean check, int[] values) {
    while (check ? (values[0] < 0 && values[0] >= 0) : false) { return 1; }
    return 0;
  }
}
