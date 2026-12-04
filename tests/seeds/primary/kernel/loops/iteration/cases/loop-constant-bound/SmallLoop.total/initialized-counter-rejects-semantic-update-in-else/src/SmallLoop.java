class SmallLoop { static int total() { int i = 0; int sum = 0; for (i = 0; i < 4; i++) { if (i < 1) { sum += 1; } else { i = i - i; } } return sum; }  }
